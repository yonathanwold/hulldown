/** How much of the pass goes into the image: more of it, and the image gets sharper. */

import { h, icon, say } from '../dom';
import { ease } from '../picture/spring';
import type { Info } from '../radar/messages';

const GO = 'M5.5 3.3v13.4L16.5 10z';
/** Seconds that the whole pass takes when it's played. */
const PLAY = 5;

export class Focus {
  readonly element: HTMLElement;
  /** How many slices to use. */
  count = 1;
  /** Seconds that the image may take to follow. */
  pace = 0.25;
  private readonly slider = h('input', { type: 'range', id: 'use', min: '1', step: 'any', disabled: true });
  private readonly used = h('label', { textContent: 'The whole pass' });
  private readonly sharp = h('output', {});
  private info: Info | null = null;
  private playing: number | null = null;

  constructor(
    private readonly on: () => void,
    ...tools: HTMLElement[]
  ) {
    this.used.htmlFor = 'use';
    this.slider.oninput = () => {
      this.playing = null;
      this.on();
      this.set(this.slider.valueAsNumber, 0.25);
    };
    const play = h('button', { type: 'button', class: 'text play', onclick: () => this.play() }, icon(GO), 'Play the pass');
    this.element = h('section', { class: 'focus', attrs: { 'aria-label': 'Part of the pass used' } }, h('div', {}, play, h('div', { class: 'tools' }, ...tools)), h('div', {}, this.used, this.sharp), this.slider);
  }

  begin(info: Info) {
    this.info = info;
    this.slider.max = String(info.blocks.length - 1);
    this.set(info.blocks.length - 1, 0);
  }

  /** All of the pass is there, so any part can be shown. */
  ready() {
    this.slider.disabled = false;
  }

  /** From a sixteenth of the pass to all of it, slowly. */
  play() {
    if (this.slider.disabled) return;
    this.on();
    this.playing = 0;
  }

  stop() {
    if (this.playing === null) return;
    this.playing = null;
    this.set(Number(this.slider.max), 0.25);
  }

  frame(seconds: number) {
    if (this.playing === null) return;
    this.playing += seconds / PLAY;
    // Every doubling looks like the same step, so the first slices get the most time.
    this.set(Number(this.slider.max) ** ease(this.playing), 0.45);
    if (this.playing >= 1) this.playing = null;
  }

  private set(value: number, pace: number) {
    const { info } = this;
    if (!info) return;
    const all = info.blocks.length - 1;
    this.count = Math.max(1, Math.min(all, Math.round(value)));
    this.pace = pace;
    this.slider.value = String(value);
    this.slider.style.setProperty('--at', String((value - 1) / (all - 1)));
    const whole = this.count === all;
    const words = `${whole ? 'All ' : ''}${((this.count / all) * info.seconds).toFixed(1)} seconds of the pass`;
    say(this.used, words);
    this.slider.setAttribute('aria-valuetext', words);
    // Parts that are added up as waves together, and the taper that keeps streaks away.
    const waves = this.count / Math.ceil(this.count / info.together);
    const along = ((info.sharpness[1] * all) / waves) * (waves >= 3 ? 1.35 : 0.9);
    const finest = Math.max(along, info.sharpness[0] * 1.2);
    say(this.sharp, `${finest < 9.95 ? finest.toFixed(1) : Math.round(finest)} m sharp`);
  }
}
