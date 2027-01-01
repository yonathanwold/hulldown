/** Draws what is known about the picture over it: signs on ships, their broadcasts, and fixed structures. */

import { FONT, colors, type Sheet } from '../canvas';
import { title } from '../format';
import type { Answer, Sighting, Spot, Vessel } from '../radar/messages';
import { called } from '../radar/tracks';
import { settle } from './spring';

/** Where the middle of the screen is on the ground, and how many screen pixels a meter takes. */
export interface Camera {
  east: number;
  north: number;
  scale: number;
}

export type Chosen = Sighting | Vessel | null;
export type Filter = 'all' | 'unknown' | 'known';

export interface Shown {
  /** Seconds since the signs started to come in. */
  since: number;
  /** Whether broadcasts are moved to where radar draws their ships, 0 to 1. */
  corrected: number;
  filter: Filter;
  fixed: boolean;
  chosen: Chosen;
  pointed: Chosen;
  /** Parts of the screen under other things, where no names go. */
  covered: Box[];
}

export class Lens {
  constructor(
    readonly camera: Camera,
    readonly width: number,
    readonly height: number,
  ) {}

  screen([east, north]: Spot): [number, number] {
    const { camera } = this;
    return [this.width / 2 + (east - camera.east) * camera.scale, this.height / 2 - (north - camera.north) * camera.scale];
  }

  ground(x: number, y: number): Spot {
    const { camera } = this;
    return [camera.east + (x - this.width / 2) / camera.scale, camera.north - (y - this.height / 2) / camera.scale];
  }
}

type Brush = CanvasRenderingContext2D;
type Dot = [x: number, y: number];
export type Box = [left: number, top: number, right: number, bottom: number];

const SHADE = 'rgb(5 8 10 / 0.55)';
/** Four round lobes, as military maps mark what nobody has identified. */
const LOBES = new Path2D('M-5-5a5 5 0 0 1 10 0a5 5 0 0 1 0 10a5 5 0 0 1-10 0a5 5 0 0 1 0-10z');
const RING = new Path2D('M8.5 0A8.5 8.5 0 1 1-8.5 0A8.5 8.5 0 1 1 8.5 0z');
/** Seconds between one sign and the next, and until one has landed. */
const [APART, LANDING] = [0.09, 0.7];

/** Meters from which on it's worth saying that radar draws a ship somewhere else. */
export const SHIFTED = 15;
export const shift = (own: Vessel) => Math.hypot(own.drawn[0] - own.place[0], own.drawn[1] - own.place[1]);

export const known = (ship: Sighting) => ship.verdict === 'broadcasting' || ship.verdict === 'unclear';
export const tint = (one: Sighting | Vessel) => ('corners' in one ? (known(one) ? colors.known : one.verdict === 'silent' ? colors.unknown : colors.ink) : one.fate === 'missed' ? colors.quiet : colors.known);

/** What moves by itself about one sign. */
interface Own {
  ship: Sighting;
  vessel: Vessel | null;
  name: string;
  order: number;
  alpha: number;
  size: number;
  label: number;
  /** Whether there's room for its name. */
  room: boolean;
}

export class Marks {
  private readonly signs: Own[];
  private readonly heard: Vessel[];
  /** How far the corners around the chosen ship have closed in, from 0 to 1. */
  private closed = 0;
  private around: Chosen = null;

  constructor(
    private readonly answer: Answer,
    ships: Sighting[],
  ) {
    // They land from west to east.
    const order = [...ships].sort((a, b) => a.place[0] - b.place[0]);
    this.signs = ships.map((ship) => ({
      ship,
      vessel: known(ship) ? answer.vessels[ship.matches[0]!.vessel]! : null,
      name: called(ship, answer),
      order: order.indexOf(ship),
      alpha: 1,
      size: 1,
      label: 0,
      room: true,
    }));
    this.heard = answer.vessels.filter((vessel) => vessel.fate !== 'seen' && vessel.fate !== 'outside');
  }

  /** Until all signs have landed, in seconds. */
  get landing() {
    return this.signs.length * APART + LANDING;
  }

  /** Moves everything on. Returns whether anything did. */
  step(seconds: number, shown: Shown, still: boolean): boolean {
    let moved = shown.since < this.landing;
    const share = still ? 1 : 1 - Math.exp(-seconds * 9);
    const toward = (own: Own, key: 'alpha' | 'size' | 'label', goal: number) => {
      if (own[key] === goal) return;
      own[key] = Math.abs(goal - own[key]) < 0.004 ? goal : own[key] + (goal - own[key]) * share;
      moved = true;
    };
    for (const own of this.signs) {
      const { ship } = own;
      const fits = shown.filter === 'all' || (shown.filter === 'known') === known(ship);
      const pointed = shown.pointed === ship;
      toward(own, 'alpha', shown.chosen === ship ? 0 : pointed ? 1 : !fits ? 0.1 : shown.chosen ? 0.4 : 1);
      toward(own, 'size', pointed ? 1.2 : 1);
      toward(own, 'label', own.room || pointed ? 1 : 0);
    }
    if (this.around !== shown.chosen) {
      this.around = shown.chosen;
      this.closed = 0;
    }
    if (this.around && this.closed < 1) {
      this.closed = still ? 1 : Math.min(1, this.closed + seconds / 0.8);
      moved = true;
    }
    return moved;
  }

  draw({ ctx, width, height }: Sheet, camera: Camera, shown: Shown) {
    const lens = new Lens(camera, width, height);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    if (shown.fixed) this.structures(ctx, lens);
    this.quiet(ctx, lens, shown);
    for (const own of this.signs) if (own.vessel) this.broadcast(ctx, lens, own, own.vessel, shown);
    for (const own of this.signs) this.sign(ctx, lens, own, shown);
    this.names(ctx, lens, shown);
    if (this.around) this.corners(ctx, lens, this.around);
  }

  /** The dot where a ship says it was, and a line to where radar draws it. */
  private broadcast(ctx: Brush, lens: Lens, own: Own, vessel: Vessel, shown: Shown) {
    const chosen = shown.chosen === own.ship || shown.chosen === vessel;
    const [home, drawn] = [lens.screen(vessel.place), lens.screen(vessel.drawn)];
    const far = Math.hypot(drawn[0] - home[0], drawn[1] - home[1]);
    if (!chosen && far < 16) return;
    const landed = settle((shown.since - own.order * APART - 0.3) / LANDING);
    if (landed <= 0) return;
    const color = colors.known;
    if (chosen && vessel.speed > 0.25) {
      // The way it came.
      const past = vessel.trail.filter(([seconds]) => seconds <= 0 && seconds > -600).map(([, east, north]) => lens.screen([east, north]));
      ctx.globalAlpha = 0.55;
      ctx.strokeStyle = color;
      ctx.lineWidth = 1.5;
      ctx.setLineDash([1, 6]);
      ctx.beginPath();
      [...past, home].forEach((dot, i) => (i ? ctx.lineTo(...dot) : ctx.moveTo(...dot)));
      ctx.stroke();
      ctx.setLineDash([]);
    }
    const share = landed * shown.corrected;
    const at: Dot = [home[0] + (drawn[0] - home[0]) * share, home[1] + (drawn[1] - home[1]) * share];
    ctx.globalAlpha = chosen ? 1 : own.alpha * landed;
    for (const [stroke, wide] of [[SHADE, 5], [color, 2]] as const) {
      ctx.strokeStyle = stroke;
      ctx.lineWidth = wide;
      ctx.beginPath();
      ctx.moveTo(...home);
      ctx.lineTo(...at);
      ctx.stroke();
    }
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.arc(...home, 4, 0, 7);
    ctx.fill();
    if (chosen) {
      ctx.beginPath();
      ctx.arc(...at, 6.5, 0, 7);
      ctx.fillStyle = colors.paper;
      ctx.fill();
      ctx.lineWidth = 2;
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
  }

  private sign(ctx: Brush, lens: Lens, own: Own, shown: Shown) {
    const since = (shown.since - own.order * APART) / LANDING;
    if (since <= 0 || own.alpha < 0.005) return;
    const landed = settle(since);
    const size = own.size * (2.1 - 1.1 * landed);
    ctx.save();
    ctx.globalAlpha = own.alpha * landed;
    ctx.translate(...lens.screen(own.ship.place));
    ctx.scale(size, size);
    const path = known(own.ship) ? RING : LOBES;
    ctx.strokeStyle = SHADE;
    ctx.lineWidth = 5;
    ctx.stroke(path);
    // A broken line is the usual sign for something that isn't certain.
    if (own.ship.verdict === 'unclear') ctx.setLineDash([4.6, 4.3]);
    ctx.strokeStyle = tint(own.ship);
    ctx.lineWidth = 2;
    ctx.stroke(path);
    ctx.restore();
  }

  private names(ctx: Brush, lens: Lens, shown: Shown) {
    const taken = [...shown.covered];
    const first = (own: Own) => (own.ship === shown.pointed ? 0 : known(own.ship) ? 1 : 2);
    ctx.font = `550 15px ${FONT}`;
    for (const own of [...this.signs].sort((a, b) => first(a) - first(b))) {
      const [x, y] = lens.screen(own.ship.place);
      const wide = ctx.measureText(own.name).width;
      const left = x + 20 + wide > lens.width - 10 ? x - 20 - wide : x + 20;
      const box: Box = [left - 4, y - 10, left + wide + 4, y + 10];
      own.room = own.ship !== shown.chosen && !taken.some((other) => box[0] < other[2] && other[0] < box[2] && box[1] < other[3] && other[1] < box[3]);
      if (own.room) taken.push(box);
      const landed = settle((shown.since - own.order * APART - 0.15) / LANDING);
      ctx.globalAlpha = own.alpha * own.label * landed;
      if (ctx.globalAlpha < 0.01) continue;
      ctx.strokeStyle = SHADE;
      ctx.lineWidth = 4;
      ctx.strokeText(own.name, left, y + 5);
      ctx.fillStyle = tint(own.ship);
      ctx.fillText(own.name, left, y + 5);
    }
    ctx.globalAlpha = 1;
  }

  /** Ships that were heard but have no shape of their own, once somebody points at one. */
  private quiet(ctx: Brush, lens: Lens, { chosen, pointed }: Shown) {
    for (const vessel of this.heard) {
      if (vessel !== chosen && vessel !== pointed) continue;
      const at = lens.screen(vessel.drawn);
      ctx.fillStyle = tint(vessel);
      ctx.beginPath();
      ctx.arc(...at, 4.5, 0, 7);
      ctx.fill();
      if (vessel === chosen) continue;
      ctx.font = `550 15px ${FONT}`;
      ctx.strokeStyle = SHADE;
      ctx.lineWidth = 4;
      ctx.strokeText(title(vessel.name), at[0] + 14, at[1] + 5);
      ctx.fillText(title(vessel.name), at[0] + 14, at[1] + 5);
    }
  }

  /** Four corners that close in on the chosen ship. */
  private corners(ctx: Brush, lens: Lens, one: Sighting | Vessel) {
    const { scale } = lens.camera;
    const ship = 'corners' in one;
    const [x, y] = lens.screen(ship ? one.place : one.drawn);
    const open = 1 + 1.3 * (1 - settle(this.closed));
    const long = ((Math.max(ship ? one.length * scale : 0, 40) + 34) / 2) * open;
    const wide = ((Math.max(ship ? one.width * scale : 0, 26) + 34) / 2) * open;
    ctx.save();
    ctx.globalAlpha = settle(this.closed * 1.6);
    ctx.translate(x, y);
    ctx.rotate(((ship ? one.axis : 0) * Math.PI) / 180);
    ctx.beginPath();
    for (const [a, b] of [[-1, -1], [1, -1], [1, 1], [-1, 1]] as const) {
      ctx.moveTo(a * wide, b * (long - 11));
      ctx.lineTo(a * wide, b * long);
      ctx.lineTo(a * (wide - 11), b * long);
    }
    ctx.lineCap = 'butt';
    ctx.lineJoin = 'miter';
    ctx.strokeStyle = SHADE;
    ctx.lineWidth = 5;
    ctx.stroke();
    ctx.strokeStyle = tint(one);
    ctx.lineWidth = 2;
    ctx.stroke();
    ctx.restore();
  }

  private structures(ctx: Brush, lens: Lens) {
    ctx.strokeStyle = ctx.fillStyle = colors.quiet;
    ctx.lineWidth = 1.5;
    ctx.globalAlpha = 0.8;
    for (const [, line] of this.answer.fixed) {
      ctx.beginPath();
      line.map((spot) => lens.screen(spot)).forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
      if (line.length > 1) ctx.stroke();
      else {
        ctx.arc(...lens.screen(line[0]!), 2.5, 0, 7);
        ctx.fill();
      }
    }
    ctx.globalAlpha = 1;
  }

  /** The ship at a point of the screen. */
  find(lens: Lens, x: number, y: number, filter: Filter): Sighting | null {
    let best: Sighting | null = null;
    let least = 22;
    const [east, north] = lens.ground(x, y);
    for (const { ship } of this.signs) {
      if (filter !== 'all' && (filter === 'known') !== known(ship)) continue;
      const angle = (ship.axis * Math.PI) / 180;
      const [e, n] = [east - ship.place[0], north - ship.place[1]];
      const along = Math.abs(e * Math.sin(angle) + n * Math.cos(angle)) - ship.length / 2;
      const across = Math.abs(e * Math.cos(angle) - n * Math.sin(angle)) - ship.width / 2;
      const shape = Math.hypot(Math.max(0, along), Math.max(0, across)) * lens.camera.scale + 6;
      const off = Math.min(shape, Math.hypot(e, n) * lens.camera.scale);
      if (off < least) [best, least] = [ship, off];
    }
    return best;
  }
}
