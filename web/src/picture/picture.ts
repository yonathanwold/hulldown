/**
 * Draws the radar picture with the graphics card. Every slice of the pass is a layer of one
 * texture, and adding up any of them takes one trip over the pixels.
 *
 * Nothing here takes longer than a few milliseconds at a time. Slices reach the card in strips,
 * new versions of the picture are added up in bands behind the one on the screen, and then one
 * melts into the other.
 */

import type { Info } from '../radar/messages';

const CORNERS = `#version 300 es
in vec2 corner;
out vec2 at;
void main() {
  at = corner;
  gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}`;

/** Adds slices up as waves within a group, and groups as brightness. */
const ADD = `#version 300 es
precision highp float;
precision highp sampler2DArray;
uniform sampler2DArray slices;
uniform vec2 shares[32];
uniform int from;
uniform int to;
out float strength;
void main() {
  ivec2 at = ivec2(gl_FragCoord.xy);
  vec2 wave = vec2(0.0);
  float power = 0.0;
  float group = shares[from].y;
  for (int i = from; i < to; i++) {
    if (shares[i].y != group) {
      power += dot(wave, wave);
      wave = vec2(0.0);
      group = shares[i].y;
    }
    wave += texelFetch(slices, ivec3(at, i), 0).xy * shares[i].x;
  }
  strength = sqrt(power + dot(wave, wave));
}`;

/** The rough look comes as waves too. */
const ROUGH = `#version 300 es
precision highp float;
uniform sampler2D look;
out float strength;
void main() {
  strength = length(texelFetch(look, ivec2(gl_FragCoord.xy), 0).xy);
}`;

/** The ground as four corners on the screen, which may lie at a slant. */
const GROUND = `#version 300 es
in vec2 corner;
uniform mat3 place;
out vec2 at;
void main() {
  at = corner;
  vec3 spot = place * vec3(corner, 1.0);
  gl_Position = vec4(spot.xy, 0.0, spot.z);
}`;

const SHOW = `#version 300 es
precision highp float;
uniform sampler2D picture;
uniform sampler2D before;
uniform sampler2D echoes;
uniform float melt;
uniform float raw;
uniform float shown;
uniform float soft;
uniform vec2 tone;
in vec2 at;
out vec4 color;
float gray(float strength) {
  float decibels = 20.0 * log(max(strength, 1e-3)) / log(10.0);
  return clamp((decibels - tone.x) / tone.y, 0.0, 1.0);
}
void main() {
  float light = 0.0;
  if (raw < 1.0) {
    light = gray(texture(picture, at).r);
    if (melt < 1.0) light = mix(gray(texture(before, at).r), light, melt);
    light = pow(light, 1.15);
  }
  if (raw > 0.0) light = mix(light, texture(echoes, at).r * 0.55, raw);
  // The picture ends softly, not with an edge.
  vec2 edge = min(at, 1.0 - at);
  float inside = smoothstep(0.0, soft, edge.x) * smoothstep(0.0, soft, edge.y);
  vec3 paper = vec3(0.0196, 0.0314, 0.0392);
  // A little blue in the dark, none in the light.
  vec3 tint = mix(vec3(0.95, 0.99, 1.03), vec3(1.0), light) * light;
  color = vec4(mix(paper, max(paper, tint), shown * inside), 1.0);
}`;

/** Decibels above empty water that are black, and from there to white. */
const TONE = [-8, 34] as const;
/** Bands that a new version of the picture is added up in, one in each frame. */
const BANDS = 8;

export type Dot = [x: number, y: number];
/** Where the northwest, northeast, southeast and southwest corners of the ground are on the screen. */
export type Corners = [Dot, Dot, Dot, Dot];

/** How the ground is shown. */
export interface Look {
  corners: Corners;
  /** From the raw echoes, 1, to the picture, 0. */
  raw: number;
  /** How far all of it has faded in. */
  shown: number;
  /** How much of each side fades out. */
  soft: number;
}

export class Picture {
  readonly canvas = document.createElement('canvas');
  private readonly gl: WebGL2RenderingContext;
  private readonly add: WebGLProgram;
  private readonly rough: WebGLProgram;
  private readonly show: WebGLProgram;
  private readonly slices: WebGLTexture;
  /** Two pictures that take turns, so that one can be added up while the other is on the screen. */
  private readonly pictures: [WebGLTexture, WebGLTexture];
  private readonly echoes: WebGLTexture;
  private readonly frame: WebGLFramebuffer;
  /** What is on the screen, and what it melts away from. */
  private now: WebGLTexture | null = null;
  private before: WebGLTexture | null = null;
  private melted = 1;
  private pace = 1;
  /** The version being added up behind the screen, and how many of its bands are done. */
  private next: { from: number; to: number; shares: Float32Array; seconds: number; bands: number } | null = null;
  /** Slices on their way to the card, and the rows of the first one that are there already. */
  private readonly line: { slice: number; pixels: Uint16Array; done: () => void }[] = [];
  private sent = 0;
  private compiled = false;

  constructor(private readonly info: Info) {
    const gl = this.canvas.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'high-performance' });
    if (!gl || !(gl.getExtension('EXT_color_buffer_float') ?? gl.getExtension('EXT_color_buffer_half_float'))) {
      throw new Error('This browser can’t draw the picture, because WebGL 2 is off or missing.');
    }
    this.gl = gl;
    this.add = program(gl, CORNERS, ADD);
    this.rough = program(gl, CORNERS, ROUGH);
    this.show = program(gl, GROUND, SHOW);
    this.frame = gl.createFramebuffer();
    const corners = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, corners);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.clearColor(0.0196, 0.0314, 0.0392, 1);
    // All memory is taken now, before anything moves.
    const { columns, rows, blocks } = info;
    this.slices = gl.createTexture();
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.slices);
    gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 1, gl.RG16F, columns, rows, blocks.length - 1);
    plain(gl, gl.TEXTURE_2D_ARRAY);
    this.pictures = [blank(gl, columns, rows), blank(gl, columns, rows)];
    this.echoes = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.echoes);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, 1, 1, 0, gl.RED, gl.UNSIGNED_BYTE, new Uint8Array([0]));
    smooth(gl, gl.LINEAR);
  }

  /**
   * Whether the card's programs are ready. Compiling them can take a tenth of a second, and
   * asking for anything else before that would hold up the page.
   */
  ready(): boolean {
    if (this.compiled) return true;
    const { gl } = this;
    const all = [this.show, this.rough, this.add];
    const side = gl.getExtension('KHR_parallel_shader_compile');
    if (side && !all.every((one) => gl.getProgramParameter(one, side.COMPLETION_STATUS_KHR))) return false;
    for (const one of all) {
      if (gl.getProgramParameter(one, gl.LINK_STATUS)) continue;
      const logs = (gl.getAttachedShaders(one) ?? []).map((shader) => gl.getShaderInfoLog(shader));
      throw new Error(`The picture can’t be drawn here. ${logs.join(' ')}`);
    }
    return (this.compiled = true);
  }

  /** Whether a new version of the picture is on its way. */
  get changing() {
    return this.next !== null || this.melted < 1;
  }

  setEchoes(gray: Uint8Array, columns: number, rows: number) {
    const { gl } = this;
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.echoes);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, columns, rows, 0, gl.RED, gl.UNSIGNED_BYTE, gray);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
  }

  /** The first look, a quarter as sharp. */
  setRough(pixels: Uint16Array) {
    if (this.now) return;
    const { gl } = this;
    const [width, height] = [Math.floor(this.info.columns / 4), Math.floor(this.info.rows / 4)];
    const look = gl.createTexture();
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, look);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RG16F, width, height);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, width, height, gl.RG, gl.HALF_FLOAT, pixels);
    plain(gl, gl.TEXTURE_2D);
    this.now = blank(gl, width, height);
    gl.bindTexture(gl.TEXTURE_2D, look);
    gl.useProgram(this.rough);
    gl.uniform1i(gl.getUniformLocation(this.rough, 'look'), 0);
    this.into(this.now, width, 0, height);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.now);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.deleteTexture(look);
  }

  /** Sends a slice to the card over the next frames. Done once all of it is there. */
  setSlice(slice: number, pixels: Uint16Array): Promise<void> {
    return new Promise((done) => this.line.push({ slice, pixels, done }));
  }

  /** Has some slices added up. `shares` has a weight and a group for each. The result takes some seconds to replace what is there. */
  sum(from: number, to: number, shares: Float32Array, seconds: number) {
    if (to <= from) return;
    const all = new Float32Array(64);
    all.set(shares, from * 2);
    this.next = { from, to, shares: all, seconds, bands: 0 };
  }

  /** Does a little of everything that is waiting. Returns whether the screen has to follow. */
  step(seconds: number, all = false): boolean {
    this.send(all ? Infinity : 3);
    if (this.melted < 1) {
      this.melted = this.pace > 0 ? Math.min(1, this.melted + seconds / this.pace) : 1;
      return true;
    }
    if (!this.next) return false;
    const { gl, next } = this;
    const { columns, rows } = this.info;
    const target = this.pictures[this.now === this.pictures[0] ? 1 : 0];
    gl.useProgram(this.add);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.slices);
    gl.uniform1i(gl.getUniformLocation(this.add, 'slices'), 1);
    gl.uniform2fv(gl.getUniformLocation(this.add, 'shares'), next.shares);
    gl.uniform1i(gl.getUniformLocation(this.add, 'from'), next.from);
    gl.uniform1i(gl.getUniformLocation(this.add, 'to'), next.to);
    // The fewer slices, the more bands fit into one frame.
    const more = all ? BANDS : Math.max(1, Math.floor(6 / (next.to - next.from)));
    const until = Math.min(BANDS, next.bands + more);
    const row = (band: number) => Math.round((band / BANDS) * rows);
    this.into(target, columns, row(next.bands), row(until));
    next.bands = until;
    if (until < BANDS) return false;
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, target);
    gl.generateMipmap(gl.TEXTURE_2D);
    this.before = this.now;
    this.now = target;
    this.pace = next.seconds;
    this.melted = next.seconds > 0 && this.before ? 0 : 1;
    this.next = null;
    return true;
  }

  /** Sends strips of slices until the time is up. */
  private send(milliseconds: number) {
    const { gl, line } = this;
    const { columns, rows } = this.info;
    const strip = Math.ceil(rows / 16);
    const until = performance.now() + milliseconds;
    while (line.length && performance.now() < until) {
      const { slice, pixels, done } = line[0]!;
      const high = Math.min(strip, rows - this.sent);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.slices);
      gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, this.sent, slice, columns, high, 1, gl.RG, gl.HALF_FLOAT, pixels, this.sent * columns * 2);
      this.sent += high;
      if (this.sent < rows) continue;
      this.sent = 0;
      line.shift();
      done();
    }
  }

  /** Fills some rows of a texture with whatever the program in use paints. */
  private into(target: WebGLTexture, width: number, top: number, bottom: number) {
    const { gl } = this;
    const height = target === this.pictures[0] || target === this.pictures[1] ? this.info.rows : bottom;
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.frame);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, target, 0);
    gl.viewport(0, 0, width, height);
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(0, top, width, bottom - top);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.disable(gl.SCISSOR_TEST);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  draw({ corners, raw, shown, soft }: Look) {
    const { gl, canvas, show } = this;
    const ratio = Math.min(window.devicePixelRatio || 1, 2);
    const { clientWidth, clientHeight } = canvas;
    const [width, height] = [Math.round(clientWidth * ratio), Math.round(clientHeight * ratio)];
    if (canvas.width !== width || canvas.height !== height) [canvas.width, canvas.height] = [width, height];
    gl.viewport(0, 0, width, height);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(show);
    const set = (name: string, value: number) => gl.uniform1f(gl.getUniformLocation(show, name), value);
    gl.uniformMatrix3fv(gl.getUniformLocation(show, 'place'), false, plane(corners, clientWidth, clientHeight));
    gl.uniform2f(gl.getUniformLocation(show, 'tone'), ...TONE);
    set('shown', shown);
    set('raw', this.now ? raw : 1);
    set('soft', soft);
    // Slow at both ends.
    set('melt', this.melted * this.melted * (3 - 2 * this.melted));
    [this.now ?? this.echoes, this.before ?? this.now ?? this.echoes, this.echoes].forEach((texture, i) => {
      const unit = [0, 2, 3][i]!;
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.uniform1i(gl.getUniformLocation(show, ['picture', 'before', 'echoes'][i]!), unit);
    });
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  /** Gives the graphics card its memory back right away. */
  close() {
    this.line.length = 0;
    this.gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
}

/** The matrix that takes a unit square to four corners on the screen, column after column. */
export function plane([a, b, c, d]: Corners, width: number, height: number): Float32Array {
  const [dx1, dx2, dx3] = [b[0] - c[0], d[0] - c[0], a[0] - b[0] + c[0] - d[0]];
  const [dy1, dy2, dy3] = [b[1] - c[1], d[1] - c[1], a[1] - b[1] + c[1] - d[1]];
  const area = dx1 * dy2 - dx2 * dy1;
  const [g, h] = [(dx3 * dy2 - dx2 * dy3) / area, (dx1 * dy3 - dx3 * dy1) / area];
  // From pixels to the card's own measure, which goes from -1 to 1 and up.
  const column = (x: number, y: number, w: number) => [(2 * x) / width - w, w - (2 * y) / height, w];
  return new Float32Array([
    ...column(b[0] - a[0] + g * b[0], b[1] - a[1] + g * b[1], g),
    ...column(d[0] - a[0] + h * d[0], d[1] - a[1] + h * d[1], h),
    ...column(a[0], a[1], 1),
  ]);
}

function program(gl: WebGL2RenderingContext, place: string, paint: string): WebGLProgram {
  const made = gl.createProgram();
  for (const [kind, text] of [[gl.VERTEX_SHADER, place], [gl.FRAGMENT_SHADER, paint]] as const) {
    const shader = gl.createShader(kind)!;
    gl.shaderSource(shader, text);
    gl.compileShader(shader);
    gl.attachShader(made, shader);
  }
  gl.bindAttribLocation(made, 0, 'corner');
  gl.linkProgram(made);
  return made;
}

/** For reading pixels exactly as they are. */
function plain(gl: WebGL2RenderingContext, kind: number) {
  gl.texParameteri(kind, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(kind, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
}

function smooth(gl: WebGL2RenderingContext, small: number) {
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, small);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
}

/** An empty picture that also keeps smaller copies of itself, for zooming out. */
function blank(gl: WebGL2RenderingContext, width: number, height: number): WebGLTexture {
  const texture = gl.createTexture();
  gl.activeTexture(gl.TEXTURE0);
  gl.bindTexture(gl.TEXTURE_2D, texture);
  gl.texStorage2D(gl.TEXTURE_2D, 1 + Math.floor(Math.log2(Math.max(width, height))), gl.R16F, width, height);
  smooth(gl, gl.LINEAR_MIPMAP_LINEAR);
  return texture;
}
