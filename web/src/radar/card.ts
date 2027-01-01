/**
 * Forms slices on the graphics card, with the same two sums as crates/radar/src/form.rs: merge
 * the lines for each tile, then add them up at each pixel. Rust works out everything that needs
 * more than 32 bits beforehand.
 */

import type { Scene } from '../wasm/hulldown_web.js';

interface Plan {
  columns: number;
  rows: number;
  spacing: number;
  tile: number;
  tiles: [across: number, down: number];
  merge: number;
  bins: [tile: number, echo: number];
  rates: [bins: number, turns: number];
  gain: number;
  brighten: number[];
}

/** Bytes for merged lines. More tiles at a time wouldn't be faster, and could make a slow card stutter. */
const ROOM = 48e6;
/** Slices on the card at the same time, so that it never waits for the processor. */
const SLOTS = 2;

const shared = (plan: Plan) => /* wgsl */ `
const TILE = ${plan.tile};
const ACROSS = ${plan.tiles[0]};
const COLUMNS = ${plan.columns};
const ROWS = ${plan.rows};
const MERGE = ${plan.merge};
const BINS = ${plan.bins[0]};
const SIZE = ${plan.bins[1]};
const PER_BIN = f32(${plan.rates[0]});
const TURNS = f32(${plan.rates[1]});
const SPACING = f32(${plan.spacing});
const GAIN = f32(${plan.gain});

struct Batch { tile: i32, pulses: i32, lines: i32 }
@group(0) @binding(0) var<uniform> batch: Batch;

// How the four nearest steps share what lies t of the way between the middle two.
fn spline(t: f32) -> vec4f {
  let s = 1 - t;
  let a = s * s * s / 6;
  let d = t * t * t / 6;
  let b = (4 + t * t * (3 * t - 6)) / 6;
  return vec4f(a, b, 1 - a - b - d, d);
}

fn turned(v: vec2f, by: vec2f) -> vec2f {
  return vec2f(v.x * by.x - v.y * by.y, v.x * by.y + v.y * by.x);
}
`;

/** One line of one tile: every pulse near enough to count, moved to the tile's center. */
const MERGE = /* wgsl */ `
@group(0) @binding(1) var<storage, read> echoes: array<vec2f>;
@group(0) @binding(2) var<storage, read> reads: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> lines: array<vec2f>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let bin = i32(id.x);
  if (bin >= BINS) { return; }
  let line = i32(id.y);
  let tile = batch.tile + i32(id.z);
  var sum = vec2f(0);
  for (var step = 0; step < 4; step++) {
    let group = line - step;
    for (var i = 0; i < MERGE; i++) {
      let pulse = group * MERGE + i;
      if (pulse < 0 || pulse >= batch.pulses) { continue; }
      let read = reads[tile * batch.pulses + pulse];
      let first = i32(read.x) + bin;
      let start = pulse * SIZE;
      let share = spline(read.y);
      let v = echoes[start + (first & (SIZE - 1))] * share.x
        + echoes[start + ((first + 1) & (SIZE - 1))] * share.y
        + echoes[start + ((first + 2) & (SIZE - 1))] * share.z
        + echoes[start + ((first + 3) & (SIZE - 1))] * share.w;
      sum += turned(v, read.zw) * spline(f32(i) / MERGE)[step];
    }
  }
  lines[(i32(id.z) * batch.lines + line) * BINS + bin] = sum;
}
`;

/** One pixel: every line of its tile at the pixel's distance. */
const ADD = /* wgsl */ `
struct Shape { slope: vec2f, curve: vec2f, bend: vec4f }
@group(0) @binding(1) var<storage, read> lines: array<vec2f>;
@group(0) @binding(2) var<storage, read> shapes: array<Shape>;
@group(0) @binding(3) var<storage, read> brighten: array<f32>;
@group(0) @binding(4) var<storage, read_write> picture: array<u32>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let tile = batch.tile + i32(id.z);
  let column = tile % ACROSS * TILE + i32(id.x);
  let row = tile / ACROSS * TILE + i32(id.y);
  if (column >= COLUMNS || row >= ROWS) { return; }
  let half = f32(TILE - 1) / 2;
  let x = (f32(id.x) - half) * SPACING;
  let y = (half - f32(id.y)) * SPACING;
  var sum = vec2f(0);
  for (var line = 0; line < batch.lines; line++) {
    let s = shapes[tile * batch.lines + line];
    // A slope east and north, and the curves: east, both, and north.
    let further = (s.slope.y + s.bend.x * y) * y + x * (s.slope.x + s.curve.y * y + x * s.curve.x);
    let at = further * PER_BIN + f32(BINS / 2);
    let whole = floor(at);
    let k = (i32(id.z) * batch.lines + line) * BINS + i32(whole);
    let share = spline(at - whole);
    let v = lines[k - 1] * share.x + lines[k] * share.y + lines[k + 1] * share.z + lines[k + 2] * share.w;
    let turns = further * TURNS;
    let angle = (turns - round(turns)) * 6.283185307179586;
    sum += turned(v, vec2f(cos(angle), sin(angle)));
  }
  picture[row * COLUMNS + column] = pack2x16float(sum * brighten[id.y * TILE + id.x] * GAIN);
}
`;

interface Slot {
  echoes: GPUBuffer | null;
  reads: GPUBuffer | null;
  shapes: GPUBuffer | null;
  picture: GPUBuffer;
  back: GPUBuffer;
}

export class Card {
  private readonly slots: Slot[];
  private readonly lines: GPUBuffer;
  private readonly brighten: GPUBuffer;
  /** What went wrong, if anything did. */
  private problem: string | null = null;

  private constructor(
    readonly name: string,
    private readonly device: GPUDevice,
    private readonly scene: Scene,
    private readonly plan: Plan,
    private readonly merge: GPUComputePipeline,
    private readonly add: GPUComputePipeline,
  ) {
    const { STORAGE, COPY_SRC, COPY_DST, MAP_READ } = GPUBufferUsage;
    const size = plan.columns * plan.rows * 4;
    this.slots = Array.from({ length: SLOTS }, () => ({
      echoes: null,
      reads: null,
      shapes: null,
      picture: device.createBuffer({ size, usage: STORAGE | COPY_SRC }),
      back: device.createBuffer({ size, usage: MAP_READ | COPY_DST }),
    }));
    this.lines = device.createBuffer({ size: ROOM, usage: STORAGE });
    this.brighten = this.fill(null, new Float32Array(plan.brighten));
    void device.lost.then(({ message }) => (this.problem = message || 'The graphics card went away.'));
    device.addEventListener('uncapturederror', ({ error }) => (this.problem = error.message));
  }

  /** The graphics card, or nothing if there is none worth using. */
  static async open(scene: Scene, any: boolean): Promise<Card | null> {
    const adapter = await navigator.gpu?.requestAdapter({ powerPreference: 'high-performance' });
    // Some browsers offer a card that is really the processor pretending.
    if (!adapter || (adapter.info.isFallbackAdapter && !any)) return null;
    const device = await adapter.requestDevice();
    const plan = JSON.parse(scene.card()) as Plan;
    const build = (code: string) =>
      device.createComputePipelineAsync({ layout: 'auto', compute: { module: device.createShaderModule({ code: shared(plan) + code }) } });
    const [merge, add] = await Promise.all([build(MERGE), build(ADD)]);
    const { description, vendor, architecture } = adapter.info;
    return new Card(description || [vendor, architecture].filter(Boolean).join(' ') || 'Graphics card', device, scene, plan, merge, add);
  }

  /** Puts numbers on the card, in the buffer from last time if they fit. */
  private fill(buffer: GPUBuffer | null, data: Float32Array<ArrayBuffer>): GPUBuffer {
    if (!buffer || buffer.size < data.byteLength) {
      buffer?.destroy();
      buffer = this.device.createBuffer({ size: data.byteLength, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST });
    }
    this.device.queue.writeBuffer(buffer, 0, data);
    return buffer;
  }

  /** Forms one block, as two 16-bit numbers for each pixel. */
  async form(block: number, bytes: Uint8Array): Promise<Uint16Array<ArrayBuffer>> {
    const { device, plan } = this;
    const slot = this.slots.pop();
    if (!slot) throw new Error('The graphics card is busy.');
    const load = this.scene.load(block, bytes);
    const [pulses, lines] = [load.pulses(), load.lines()];
    slot.echoes = this.fill(slot.echoes, load.echoes() as Float32Array<ArrayBuffer>);
    slot.reads = this.fill(slot.reads, load.reads() as Float32Array<ArrayBuffer>);
    slot.shapes = this.fill(slot.shapes, load.shapes() as Float32Array<ArrayBuffer>);
    load.free();

    const all = plan.tiles[0] * plan.tiles[1];
    const most = Math.max(1, Math.floor(ROOM / (lines * plan.bins[0] * 8)));
    const group = (pipeline: GPUComputePipeline, ...buffers: GPUBuffer[]) =>
      device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: buffers.map((buffer, binding) => ({ binding, resource: { buffer } })) });
    for (let tile = 0; tile < all; tile += most) {
      const count = Math.min(most, all - tile);
      const batch = device.createBuffer({ size: 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
      device.queue.writeBuffer(batch, 0, new Int32Array([tile, pulses, lines, 0]));
      const orders = device.createCommandEncoder();
      const pass = orders.beginComputePass();
      pass.setPipeline(this.merge);
      pass.setBindGroup(0, group(this.merge, batch, slot.echoes, slot.reads, this.lines));
      pass.dispatchWorkgroups(Math.ceil(plan.bins[0] / 64), lines, count);
      pass.setPipeline(this.add);
      pass.setBindGroup(0, group(this.add, batch, this.lines, slot.shapes, this.brighten, slot.picture));
      pass.dispatchWorkgroups(Math.ceil(plan.tile / 8), Math.ceil(plan.tile / 8), count);
      pass.end();
      if (tile + count === all) orders.copyBufferToBuffer(slot.picture, 0, slot.back, 0, slot.back.size);
      device.queue.submit([orders.finish()]);
    }
    await slot.back.mapAsync(GPUMapMode.READ);
    const pixels = new Uint16Array(slot.back.getMappedRange().slice(0));
    slot.back.unmap();
    this.slots.push(slot);
    if (this.problem) throw new Error(this.problem);
    return pixels;
  }
}
