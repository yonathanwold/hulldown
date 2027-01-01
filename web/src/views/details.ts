/** Everything known about one ship, and why it got the verdict it did. */

import { calm } from '../canvas';
import { h, icon, say } from '../dom';
import { bearing, coordinates, kind, knots, lies, meters, point, title } from '../format';
import { type Chosen, SHIFTED, known, shift } from '../picture/marks';
import type { Answer, Fate, Info, Sighting, Spot, Vessel } from '../radar/messages';
import type { Pass } from '../radar/pass';
import { called } from '../radar/tracks';
import { CLOSE, sign, symbol } from './list';

const VERDICTS = { broadcasting: 'Identified by its AIS report', unclear: 'AIS report may be its own', silent: 'No AIS report fits', unchecked: 'No AIS records to compare', fixed: 'Fixed structure' };

/** What the details need from the page around them. */
export interface Around {
  answer: Answer;
  pass: Pass;
  /** What the scene has to say about this ship. */
  notice?: string;
  close(): void;
  choose(one: Chosen): void;
  /** Whether broadcasts are moved to where radar draws their ships. */
  corrected: boolean;
  correct(on: boolean): void;
}

export interface Details {
  element: HTMLElement;
  /** Follows the correction while it moves, from 0 to 1. */
  corrected?(share: number): void;
}

type Row = [name: string, value: string | HTMLElement];

const facts = (rows: Row[]) => h('dl', { class: 'facts' }, ...rows.map(([name, value]) => h('div', {}, h('dt', { textContent: name }), h('dd', {}, value))));
const text = (words: string) => h('p', { textContent: words });
const apart = (a: Spot, b: Spot) => Math.hypot(a[0] - b[0], a[1] - b[1]);

export function details(one: Sighting | Vessel, around: Around): Details {
  const [heading, verdict, inside, corrected] = 'corners' in one ? ship(one, around) : vessel(one, around);
  const element = h(
    'div',
    { class: 'inside' },
    h('header', {}, h('h2', { textContent: heading }), h('button', { type: 'button', class: 'plain', attrs: { 'aria-label': 'Close' }, onclick: around.close }, icon(CLOSE))),
    h('p', { class: `verdict ${sign(one)}` }, symbol(sign(one)), verdict),
    ...inside,
  );
  return { element, corrected };
}

type Inside = [heading: string, verdict: string, inside: HTMLElement[], corrected?: (share: number) => void];

function ship(one: Sighting, around: Around): Inside {
  const { answer, pass, notice } = around;
  const info = pass.info!;
  const own = known(one) ? answer.vessels[one.matches[0]!.vessel]! : null;
  const matched = one.verdict === 'broadcasting' ? own : null;
  const inside: HTMLElement[] = [];
  if (notice) inside.push(text(notice));
  let follow: ((share: number) => void) | undefined;
  const rows: Row[] = [];
  if (matched) {
    const moved = shift(matched) > SHIFTED;
    if (moved) {
      if (!notice) inside.push(text(`At ${knots(matched.speed)}, radar draws it ${meters(shift(matched))} from where it was. Its AIS report says how fast it went, so that can be worked out.`));
      inside.push(correction(around));
    } else if (!notice) inside.push(text(`It lies ${meters(one.matches[0]!.off)} from the position it reported.`));
    const off = h('span', {});
    follow = (share) => {
      const at = [0, 1].map((k) => matched.place[k]! + (matched.drawn[k]! - matched.place[k]!) * share) as Spot;
      say(off, meters(apart(one.place, at)));
    };
    follow(around.corrected ? 1 : 0);
    rows.push(['AIS to radar', off], ['Speed', matched.speed > 0.25 ? knots(matched.speed) : 'lying still']);
    rows.push(['Type', kind(matched.kind)]);
    if (matched.length) rows.push(['Length on AIS', `${Math.round(matched.length)} m`]);
  } else if (own) inside.push(doubts(one, answer));
  else if (one.verdict === 'silent' && !notice) inside.push(text('Something bright is in the water here, but no ship reported this position. That is common, and rarely a secret.'));
  else if (one.verdict === 'unchecked') inside.push(text('There are no AIS records for this place and time, so nothing can be said about who it is.'));
  else if (one.verdict === 'fixed') inside.push(text('OpenStreetMap has it as something that is always there, so it isn’t counted as a ship.'));
  rows.push(['Length on radar', `${Math.round(one.length)} m`]);
  inside.push(facts(rows), film(one, pass));
  const more = (name: string, ...children: HTMLElement[]) => h('details', {}, h('summary', { textContent: name }), ...children);
  if (matched) inside.push(more('Why it’s this ship', ...broadcast(one, matched, answer, info), ...others(one, around)));
  if (one.verdict === 'silent') inside.push(more('What it could be', reasons(one, info), ...others(one, around)));
  if (one.verdict === 'unclear') inside.push(more('What else is nearby', ...others(one, around)));
  inside.push(
    more(
      'Measurements',
      facts([
        ['Size', `${Math.round(one.length)} by ${Math.round(one.width)} m`],
        ['Lies', lies(one.axis)],
        ['Above the water', `${Math.round(one.contrast)} dB`],
        ['Position', coordinates(one.latitude, one.longitude)],
      ]),
    ),
  );
  return [called(one, answer), VERDICTS[one.verdict], inside, follow];
}

/** The switch between where a ship said it was and where radar draws it. */
function correction({ corrected, correct }: Around): HTMLElement {
  const button = h('button', { type: 'button', class: 'switch', attrs: { role: 'switch', 'aria-checked': String(corrected) } }, h('span', { textContent: 'Correct for its speed' }), h('i', {}));
  button.onclick = () => {
    const on = button.getAttribute('aria-checked') !== 'true';
    button.setAttribute('aria-checked', String(on));
    correct(on);
  };
  return button;
}

/** How likely each broadcast nearby is to be this ship's. */
function others(one: Sighting, { answer, choose }: Around): HTMLElement[] {
  const near = one.matches.filter((match) => match.off < 1500).slice(0, 4);
  if (!near.length) return [text('Nobody reported a position within 1.5 km.')];
  return [
    h('h3', { textContent: 'AIS reports nearby' }),
    h(
      'ul',
      { class: 'chances' },
      ...near.map((match) => {
        const other = answer.vessels[match.vessel]!;
        const chance = match.chance > 0.995 ? '100%' : match.chance < 0.01 ? '0%' : `${Math.round(match.chance * 100)}%`;
        const bar = h('i', {});
        bar.style.setProperty('--share', String(match.chance));
        return h('li', {}, h('button', { type: 'button', onclick: () => choose(other.sighting === null ? other : answer.sightings[other.sighting]!) }, h('b', { textContent: title(other.name) || `Ship ${other.id}` }), h('span', { textContent: chance }), bar, h('small', { textContent: `${meters(match.off)} off` })));
      }),
    ),
  ];
}

/** Whether it's long, thin and right along the satellite's path. */
function streak(one: Sighting, [east, north]: Spot): boolean {
  const axis = (one.axis * Math.PI) / 180;
  return one.length > 2.5 * one.width && Math.abs(east * Math.sin(axis) + north * Math.cos(axis)) > 0.985;
}

/** Why a broadcast is thought to be this ship's own. */
function broadcast(one: Sighting, own: Vessel, answer: Answer, { seconds, along }: Info): HTMLElement[] {
  const best = one.matches[0]!;
  const out: HTMLElement[] = [];
  out.push(text(shift(own) > SHIFTED ? `Its reported course and speed put it ${meters(best.off)} from where radar shows a shape. No other report comes as close.` : `The shape is centered ${meters(best.off)} from the position it reported, which is where its antenna sits, not its middle.`));
  // A moving ship smears by as far as it slides during the pass.
  const smear = one.motion ? Math.abs(one.motion.slide) * seconds : 0;
  if (own.length > 0 && one.length - smear > own.length * 1.8 && one.length - smear > own.length + 40 && [31, 32, 52].includes(own.kind)) {
    out.push(text(`The shape is much longer than the vessel. Tugs are often tied to a barge, and a barge sends nothing itself.`));
  }
  if (own.length > 0 && own.length < 30 && one.length > own.length * 2 && streak(one, along)) {
    out.push(text('It looks much longer than it is. Small boats rock in the waves, and that smears them into streaks along the satellite’s path.'));
  }
  const beside = answer.vessels.filter((vessel) => vessel.fate === 'beside' && answer.sightings[vessel.sighting!] === one);
  if (beside.length) out.push(text(`${beside.map((vessel) => title(vessel.name)).join(' and ')} was right next to it, and radar shows them as one.`));
  return out;
}

function doubts(one: Sighting, answer: Answer): HTMLElement {
  const [first, second] = one.matches.map((match) => ({ match, vessel: answer.vessels[match.vessel]! }));
  if (first && second && second.match.chance > 0.15) return text(`Both ${title(first.vessel.name)} and ${title(second.vessel.name)} could be this one.`);
  const reasons = [];
  if (first!.match.off > 2 * first!.match.normal) reasons.push(`it’s ${meters(first!.match.off)} from where that ship should be`);
  if (first!.match.length < 0.4) reasons.push(`the length doesn’t fit the ${Math.round(first!.vessel.length)} m it reports`);
  if (first!.match.axis < 0.4) reasons.push('it lies another way');
  if (first!.match.motion < 0.4) reasons.push('it moves differently');
  return text(`The closest AIS report is from ${title(first!.vessel.name)}${reasons.length ? `, but ${reasons.join(' and ')}` : ''}.`);
}

/** Ordinary explanations come first, because one of them is nearly always right. */
function reasons(one: Sighting, { along }: Info): HTMLElement {
  const list = [one.motion?.sure ? 'A barge under tow, which has no transmitter' : 'A barge or a mooring, which has no transmitter'];
  if (streak(one, along)) list.unshift('A small boat rocking in the waves, which smears it into a streak along the satellite’s path');
  else if (one.length < 45) list.unshift('A small boat: most under 65 feet don’t have to report');
  else list.push('A ship with its transmitter off or broken');
  list.push('A gap in the public AIS records');
  if (one.contrast < 14) list.push('Rough water, or a faint copy of something bright');
  return h('ul', { class: 'reasons' }, ...list.map((words) => h('li', { textContent: words })));
}

const FATES: Record<Fate, string> = {
  seen: '',
  outside: 'It was outside of the image.',
  beside: 'It was tied up next to another ship, and radar shows them as one.',
  ashore: 'It was too close to land, where boats can’t be told from piers.',
  small: 'Nothing is drawn where it should be. Boats this small often don’t stand out from the water.',
  missed: 'Nothing is drawn where it should be, though something this large should show.',
};

function vessel(one: Vessel, { answer, choose, notice }: Around): Inside {
  const seen = one.sighting === null ? null : answer.sightings[one.sighting]!;
  const inside: HTMLElement[] = [notice ? text(notice) : text(FATES[one.fate])];
  inside.push(
    facts([
      ['Type', kind(one.kind)],
      ['Length on AIS', one.length ? `${Math.round(one.length)} m` : 'not given'],
      ['Speed', one.speed > 0.25 ? knots(one.speed) : 'lying still'],
      ['Nearest report', `${Math.round(Math.abs(one.gap))} s ${one.gap < 0 ? 'before' : 'after'} the pass`],
    ]),
  );
  if (seen) inside.push(h('button', { type: 'button', class: 'second', textContent: 'Show the ship next to it', onclick: () => choose(seen) }));
  return [title(one.name) || `Ship ${one.id}`, 'On AIS, but not found', inside];
}

/** Seconds that one look of the film takes to turn into the next. */
const LOOK = 0.42;

/** The pass as a short film around the ship. It runs back and forth, so it never jumps. */
function film(one: Sighting, pass: Pass): HTMLElement {
  const canvas = h('canvas', {});
  const { spacing, seconds } = pass.info!;
  const motion = one.motion;
  const wide = Math.max(one.length * 1.85, 90) + (motion ? Math.abs(motion.slide) * seconds : 0);
  const size = Math.round(Math.min(320, Math.max(48, wide / spacing)));
  const bar = h('i', {});
  const figure = h('figure', { class: 'film' }, h('div', {}, canvas, h('span', {}, bar)), h('figcaption', { textContent: movement(one, seconds) }));
  void pass.film(one.place, size).then(({ gray, size }) => {
    const looks = gray.length / size ** 2;
    canvas.width = canvas.height = size;
    const ctx = canvas.getContext('2d')!;
    const image = ctx.createImageData(size, size);
    const pixels = new Uint32Array(image.data.buffer);
    const draw = (at: number) => {
      const look = Math.min(looks - 2, Math.floor(at));
      const [a, b] = [look * size ** 2, (look + 1) * size ** 2];
      const share = (at - look) * (at - look) * (3 - 2 * (at - look));
      for (let i = 0; i < pixels.length; i++) {
        const value = gray[a + i]! + (gray[b + i]! - gray[a + i]!) * share;
        pixels[i] = (0xff << 24) | (value << 16) | (value << 8) | value;
      }
      ctx.putImageData(image, 0, 0);
      bar.style.transform = `scaleX(${(at + 0.5) / looks})`;
    };
    figure.dataset.there = '';
    draw(0);
    if (calm() || looks < 2) return;
    const began = performance.now();
    const next = (now: number) => {
      if (!canvas.isConnected) return;
      const round = ((now - began) / 1000 / LOOK) % (2 * (looks - 1));
      draw(round < looks - 1 ? round : 2 * (looks - 1) - round);
      requestAnimationFrame(next);
    };
    requestAnimationFrame(next);
  });
  return figure;
}

function movement({ motion }: Sighting, seconds: number): string {
  if (!motion || !motion.useful) return seconds < 2 ? `The pass lasted ${seconds.toFixed(1)} s, too short to tell if it moves.` : 'It changes too much during the pass to tell if it moves.';
  if (!motion.sure) return 'It stays in place during the pass, so it’s most likely lying still.';
  const way = bearing([motion.way[0] * Math.sign(motion.speed), motion.way[1] * Math.sign(motion.speed)]);
  return `It slides during the pass, so it’s moving: at least ${knots(Math.abs(motion.speed))} toward the ${point(way)}.`;
}
