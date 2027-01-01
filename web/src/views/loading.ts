/** What is on the screen while the image forms: the satellite's pass, as far as it has been added up. */

import type { Corners, Dot } from '../picture/picture';
import { h, say } from '../dom';

const SKY = `<svg fill="none" aria-hidden="true">
<path class="beam"/><path class="orbit"/><path class="flown" pathLength="1" stroke-dasharray="1 1"/>
<g class="satellite"><path d="M-26-5h17V5h-17zM9-5h17V5H9zM-6-8H6V8H-6z"/></g></svg>`;
export const LOGO = '<svg class="logo" viewBox="0 0 30 18" fill="none" aria-hidden="true"><path d="M1 16.8h28M5.5 13.5V10H10V6h3V1.5h4V6h3.4v4h4.1v3.5"/></svg>';

export class Loading {
  readonly element = h('div', { class: 'loading' });
  private readonly words = h('p', { attrs: { role: 'status' } });
  private readonly sky: HTMLElement;
  private readonly foot: HTMLElement;

  constructor(place: string, lead: string) {
    this.sky = h('div', { class: 'sky' });
    this.sky.innerHTML = SKY;
    const name = h('div', { class: 'wordmark' });
    name.innerHTML = `${LOGO}<span>Hulldown</span>`;
    this.foot = h('div', { class: 'foot' }, name, h('b', { textContent: place }), this.words, h('p', { class: 'lead', textContent: lead }));
    this.element.append(this.sky, this.foot);
  }

  say(words: string) {
    say(this.words, words);
  }

  /** Where the ground lies, as if seen from behind the satellite. */
  corners(width: number, height: number): Corners {
    const [x, y] = this.measure(width, height);
    return [[x(-316), y(340)], [x(316), y(340)], [x(470), y(600)], [x(-470), y(600)]];
  }

  private measure(width: number, height: number) {
    const unit = Math.min(Math.max(width / 1440, height / 860), width / 1000, height / 720);
    const top = Math.max(0, (height - 860 * unit) * 0.4);
    return [(x: number) => width / 2 + x * unit, (y: number) => top + y * unit] as const;
  }

  /** `pass` is how far the satellite has come and `shown` how visible all of this still is, both 0 to 1. */
  draw(width: number, height: number, pass: number, shown: number) {
    const part = (name: string) => this.sky.querySelector<SVGElement>(name)!;
    const [, y] = this.measure(width, height);
    const [a, b, c]: Dot[] = [[-30, y(196)], [width / 2, y(-34)], [width + 30, y(196)]];
    const s = 0.12 + 0.76 * pass;
    const at = [0, 1].map((k) => (1 - s) ** 2 * a![k]! + 2 * s * (1 - s) * b![k]! + s * s * c![k]!) as Dot;
    const way = [0, 1].map((k) => (1 - s) * (b![k]! - a![k]!) + s * (c![k]! - b![k]!)) as Dot;
    const arc = `M${a}Q${b} ${c}`;
    const [nw, ne, se, sw] = this.corners(width, height);
    part('.orbit').setAttribute('d', arc);
    part('.flown').setAttribute('d', arc);
    // The part of the line behind the satellite isn't quite the same share of its length.
    part('.flown').setAttribute('stroke-dashoffset', String(1 - along(a!, b!, c!, s)));
    part('.beam').setAttribute('d', `M${at}L${nw}L${sw}L${se}L${ne}z`);
    part('.satellite').setAttribute('transform', `translate(${at}) rotate(${(Math.atan2(way[1], way[0]) * 180) / Math.PI})`);
    this.sky.style.opacity = String(shown);
    this.foot.style.opacity = String(shown);
    this.foot.style.top = `${Math.min(y(632), height - 170)}px`;
  }
}

/** Which share of a curve's length lies before a point on it. */
function along(a: Dot, b: Dot, c: Dot, until: number): number {
  const steps = 32;
  let [all, before] = [0, 0];
  let last = a;
  for (let i = 1; i <= steps; i++) {
    const s = i / steps;
    const next = [0, 1].map((k) => (1 - s) ** 2 * a[k]! + 2 * s * (1 - s) * b[k]! + s * s * c[k]!) as Dot;
    const long = Math.hypot(next[0] - last[0], next[1] - last[1]);
    before += long * Math.max(0, Math.min(1, until * steps - i + 1));
    all += long;
    last = next;
  }
  return before / all;
}
