/** All ships as a list, for finding one by name and for getting to them without a mouse. */

import { h, icon } from '../dom';
import { clock, meters, plural, title } from '../format';
import { type Chosen, known } from '../picture/marks';
import type { Answer, Info, Sighting, Vessel } from '../radar/messages';
import { called } from '../radar/tracks';

export const CLOSE = 'M4.6 3.5 10 8.9l5.4-5.4 1.1 1.1L11.1 10l5.4 5.4-1.1 1.1L10 11.1l-5.4 5.4-1.1-1.1L8.9 10 3.5 4.6z';

/** Which sign a ship has. style.css draws them. */
export const sign = (one: Sighting | Vessel) => ('corners' in one ? (one.verdict === 'unclear' ? 'known unsure' : known(one) ? 'known' : one.verdict === 'silent' ? 'unknown' : 'unchecked') : one.fate === 'missed' ? 'missed' : 'heard');
export const symbol = (kind: string) => h('i', { class: `symbol ${kind}` });

export class List {
  readonly element = h('section', { class: 'drawer', inert: true, attrs: { 'aria-label': 'All ships' } });
  private readonly buttons = new Map<Sighting | Vessel, HTMLButtonElement>();

  constructor(private readonly on: { choose(one: Chosen): void; point(one: Chosen): void; fixed(shown: boolean): void }) {}

  get open() {
    return !this.element.inert;
  }

  toggle(open = !this.open) {
    this.element.inert = !open;
    if (open) this.element.querySelector<HTMLElement>('button')?.focus({ preventScroll: true });
  }

  set(answer: Answer, ships: Sighting[], info: Info, zone: string) {
    const row = (one: Sighting | Vessel, name: string, value: string) => {
      const button = h('button', { type: 'button', attrs: { 'aria-pressed': 'false' }, onclick: () => this.on.choose(one) }, symbol(sign(one)), h('b', { textContent: name }), h('span', { textContent: value }));
      button.addEventListener('pointerenter', () => this.on.point(one));
      button.addEventListener('pointerleave', () => this.on.point(null));
      this.buttons.set(one, button);
      return h('li', {}, button);
    };
    const structures = answer.sightings.filter((ship) => ship.verdict === 'fixed').length;
    const unseen = answer.vessels.filter((vessel) => !['seen', 'outside'].includes(vessel.fate));
    const WHY = { missed: 'not found', small: 'too small', ashore: 'near land', beside: 'alongside', seen: '', outside: '' };
    const toggle = h('input', { type: 'checkbox', onchange: () => this.on.fixed(toggle.checked) });
    this.element.replaceChildren(
      h('header', {}, h('h2', { textContent: plural(ships.length, 'ship') }), h('button', { type: 'button', class: 'plain', attrs: { 'aria-label': 'Close the list' }, onclick: () => this.toggle(false) }, icon(CLOSE))),
      h(
        'div',
        { class: 'scroll' },
        h('ul', { class: 'rows' }, ...ships.map((ship) => row(ship, called(ship, answer), meters(ship.length)))),
        unseen.length > 0 && h('h3', { textContent: 'On AIS, but not found' }),
        unseen.length > 0 && h('ul', { class: 'rows' }, ...unseen.map((vessel) => row(vessel, title(vessel.name) || `Ship ${vessel.id}`, vessel.fate === 'small' && !vessel.length ? 'size unknown' : WHY[vessel.fate]))),
        structures > 0 && h('label', { class: 'check' }, toggle, h('span', { textContent: `Show ${plural(structures, 'fixed structure')} from the map` })),
        h('p', {
          class: 'note',
          textContent: `The pass began at ${clock(info.began, zone)} and lasted ${info.seconds.toFixed(1)} s, ${Math.round(info.distance)} km away and ${Math.round(info.elevation)}° above the horizon. The image covers ${((info.columns * info.spacing) / 1000).toFixed(1)} by ${((info.rows * info.spacing) / 1000).toFixed(1)} km.`,
        }),
      ),
    );
  }

  mark(one: Chosen) {
    for (const [own, button] of this.buttons) {
      button.setAttribute('aria-pressed', String(own === one));
      if (own === one && this.open) button.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    }
  }

  point(one: Chosen) {
    for (const [own, button] of this.buttons) button.classList.toggle('pointed', own === one);
  }
}
