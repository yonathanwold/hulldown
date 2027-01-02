/** How it works, how often it’s right, and where it goes wrong. */

import { h } from '../dom';
import measured from '../measured.json';
import { fresh, seen } from '../../../evaluation/results.json';
import { author } from './author';
import { LiningUp, WrongPlace } from './figures';
import type { View } from './view';

const link = (textContent: string, href: string) => h('a', { href, target: '_blank', rel: 'noopener', textContent });
const p = (...inside: (Node | string)[]) => h('p', {}, ...inside);

export class HowView implements View {
  readonly title = 'How it works · Hulldown';
  readonly element: HTMLElement;
  private readonly figures = [new LiningUp(), new WrongPlace()] as const;

  constructor() {
    const section = (title: string, ...inside: Node[]) => h('section', {}, h('h2', { textContent: title }), h('div', {}, ...inside));
    this.element = h(
      'main',
      { class: 'how' },
      h('h1', { textContent: 'From raw echoes to a list of ships' }),
      h('p', {
        class: 'lead',
        textContent: 'Every image here is computed in your browser from what the satellite’s antenna recorded. These are the numbers for the Key Bridge, and how each step works.',
      }),
      h(
        'ol',
        { class: 'stages' },
        ...(
          [
            ['1.8 GB', 'the recording as the satellite company shares it'],
            ['19 MB', 'after keeping only the echoes from this patch of ground'],
            ['15.7 billion', 'steps to add them all up directly, done in tiles instead'],
            ['7', 'detections, after setting aside 13 fixed structures'],
            ['3 of 7', 'match an AIS position once movement is accounted for'],
          ] as const
        ).map(([value, text]) => h('li', {}, h('b', { textContent: value }), text)),
      ),
      section(
        'An image made of echoes',
        p('A radar satellite sends out thousands of pulses while it flies past, and records what comes back. It works at night and through clouds. But a single echo only tells how far away something is, not in which direction.'),
        p('The image comes from adding them up. This is synthetic aperture radar: the flight path does the work of an antenna kilometers long. For every spot on the ground, the app works out how long each pulse would have taken to get there and back, turns that echo by just the right amount, and adds it to the others. Where something is, thousands of echoes agree. Everywhere else they cancel.'),
        this.figures[0].element,
        p('Done directly, that is one step for every pulse and every pixel. The app forms small tiles from groups of pulses first and adds those up, which gives the same image to within about a five hundredth of its brightness, thousands of times faster. It uses every processor core, and the graphics card if there is one, but only after the card’s first slice has been checked against the processor’s.'),
      ),
      section(
        'What stands out from the water',
        p('Water is never quite dark, and wind changes it from place to place. So each spot is compared with a ring of water around it, and it has to be brighter than chance allows for the roughness measured there. Bright spots that belong together become one ship, with a length, a width and a direction.'),
        p('Land is masked with a map, and so is a strip along the shore. Piers, bridges, towers, breakwaters and buoys come from OpenStreetMap. They’re found like everything else, but not counted as ships.'),
      ),
      section(
        'Moving ships show up in the wrong place',
        p('Radar tells left from right by how the distance to something changes while the satellite flies by. A ship that moves changes that distance too, so it ends up somewhere else in the image, often hundreds of meters away.'),
        this.figures[1].element,
        p('Most of the work of matching ships to AIS is getting this right. The app takes each ship’s broadcast course and speed, and works out where radar would have drawn it. In the Los Angeles scene, that brings the tug ', h('a', { href: '#/scene/los-angeles/T16', textContent: 'Brooks M Hamilton' }), ' from 224 m away to 34 m.'),
        p('The pass also makes a short film. Cut into eight looks, a ship under way slides from one to the next. That shows movement without any broadcast, but only the part along the satellite’s path, and only over several seconds.'),
      ),
      section(
        'Whose ship is it?',
        p('Large ships have to broadcast their name, position, course and speed over AIS, the automatic identification system. For every detection and every AIS position nearby, the app weighs how well the place, length, direction and movement fit. Then it settles all of them together, since two ships can’t share one broadcast.'),
        p('If one broadcast clearly wins, the ship is matched. If none fits, it says “no AIS report fits”. If it could go either way, it says so.'),
        p('That’s all it says. People who watch the sea for a living call these dark vessels, but dark doesn’t mean hiding: most are barges, moorings or small boats that don’t need a transmitter, and public records have gaps.'),
      ),
      section(
        'How often it’s right',
        p(`Real scenes come without a complete answer key, so this was measured on ${measured.harbors} simulated harbors with ${measured.ships} ships, going through the same steps as the real ones. The ships range from fainter to about as bright as the ones in the real scenes.`),
        results(),
        h('h3', { textContent: 'Is all that matching worth it?' }),
        p(
          `The simple way is to give each detection the nearest AIS position within some distance. With the distance that works best for it, ${measured.nearestWithin} m, that’s right for ${share(measured.nearest)} of the ships found. Hulldown is right for ${share(measured.right)}. The difference is ships under way: ${share(measured.nearestUnderWay)} against ${share(measured.rightUnderWay)}.`,
        ),
        h('h3', { textContent: 'On real recordings' }),
        ...real(),
      ),
      section(
        'Where it goes wrong',
        p('Small boats. Many are fainter than the water around them, and a gust or a wave can look like one.'),
        p('Anything near land. Ships tied to a pier can’t be told from the pier, so they’re left out.'),
        p('Rough water and bright echoes. A very bright ship leaves faint copies of itself, and wakes and wave crests can pass for something small. Boats that rock are smeared into long streaks.'),
        p('Ships side by side. Radar often shows them as a single shape, so one of the two broadcasts has nothing left to match.'),
      ),
      h(
        'footer',
        {},
        author(),
        p('Everything from the echoes to the verdicts is written from scratch in Rust, with no signal processing libraries, and runs here as WebAssembly. Recordings you open never leave your computer.'),
        p('Radar echoes: ', link('Umbra open data', 'https://umbra.space/open-data/'), ' (CC BY 4.0), cut out and packed smaller. Broadcasts: ', link('MarineCadastre', 'https://marinecadastre.gov/ais/'), ', by NOAA and BOEM. Water: ', link('ESA WorldCover 2021', 'https://esa-worldcover.org/'), ' (CC BY 4.0, contains modified Copernicus Sentinel data). Fixed things: © ', link('OpenStreetMap contributors', 'https://www.openstreetmap.org/copyright'), '.'),
        p('In a scene, the arrow keys and plus and minus move the image, 0 shows all of it, and escape goes back to all ships.'),
      ),
    );
  }

  frame() {
    for (const figure of this.figures) figure.frame();
  }

  resized() {
    for (const figure of this.figures) figure.changed();
  }
}

const share = ([right, all]: number[]) => (all ? `${Math.round((right! / all) * 100)}%` : '');
const of = ([right, all]: number[]) => `${right} of ${all}`;

function table(rows: [name: string, value: string, detail: string][]) {
  return h(
    'table',
    {},
    h('tbody', {}, ...rows.map(([name, value, detail]) => h('tr', {}, h('th', { textContent: name, attrs: { scope: 'row' } }), h('td', {}, h('b', { textContent: value })), h('td', { textContent: detail })))),
  );
}

function results() {
  const [matched, unclear, missed] = measured.broadcasting as [number, number, number];
  const [wrongly, unsure, silent] = measured.silent as [number, number, number];
  return table([
    ['Ships found', share([measured.found, measured.ships]), of([measured.found, measured.ships])],
    ['Detections that are ships', share([measured.found, measured.found + measured.falseFinds]), `${measured.falseFinds} false ones in ${measured.squareKilometers} km² of water`],
    ['Over 100 m', share(measured.over100), of(measured.over100)],
    ['30 to 100 m', share(measured.from30to100), of(measured.from30to100)],
    ['Under 30 m', share(measured.under30), of(measured.under30)],
    ['Faintest third', share(measured.faint), `${of(measured.faint)}. This is where most of the misses are.`],
    ['Brightest third', share(measured.bright), of(measured.bright)],
    ['Broadcasting ships matched', share([matched, matched + unclear + missed]), `${of([matched, matched + unclear + missed])}, ${measured.wrongName || 'none'} with the wrong name`],
    ['Silent ships noticed', share([silent, wrongly + unsure + silent]), of([silent, wrongly + unsure + silent])],
    ['Moving ships recognized', share(measured.moving), `${of(measured.moving)}. Speed along the path is typically ${measured.speedError.toFixed(2)} m/s off.`],
    ['Still ships left alone', share(measured.still), of(measured.still)],
    ['Length', `±${Math.round(measured.lengthError)}%`, 'Typical error for ships at anchor'],
  ]);
}

/** Counted on real recordings, with AIS as the answer key. */
function real(): Node[] {
  const row = (name: string, key: 'all' | 'over100' | 'from30to100' | 'under30' | 'underWay') => {
    const cells = [fresh, seen].map((set) => h('td', {}, h('b', { textContent: share(set[key]) || '–' }), h('span', { textContent: of(set[key]) })));
    return h('tr', {}, h('th', { textContent: name, attrs: { scope: 'row' } }), ...cells);
  };
  const head = (textContent: string) => h('th', { textContent, attrs: { scope: 'col' } });
  return [
    p('A ship that broadcasts should show up where its report puts it, so AIS can stand in for an answer key. Ships at piers are left out, as in the app.'),
    p(
      `The finder was improved while looking at ${seen.recordings} recordings, so those may flatter it. ${fresh.recordings} others were then picked by rules written down beforehand, out of the 4,070 that Umbra shares, and run once. Nothing was changed afterwards.`,
    ),
    h(
      'table',
      { class: 'sets' },
      h('thead', {}, h('tr', {}, head('Ships matched to their AIS position'), head(`${fresh.recordings} fresh recordings`), head(`${seen.recordings} seen before`))),
      h('tbody', {}, row('All', 'all'), row('Over 100 m', 'over100'), row('30 to 100 m', 'from30to100'), row('Under 30 m, or no length given', 'under30'), row('Under way', 'underWay')),
    ),
    p(`Only ${fresh.withShips} of the fresh recordings had a ship on AIS in open water, so these are small numbers. Most detections match no report at all, ${fresh.withoutAis} of ${fresh.detections} in the fresh set. Some are boats, barges and moorings without AIS and some are false, and this check can’t tell which.`),
    p('The recordings also turned up a mistake that no simulation had. Some give their height above the sea, others above the ellipsoid that satellites use, and around New York those are 33 m apart. That put every ship there about 70 m out of place, and none matched. Now the image is always formed at sea level, taken from a model of the Earth’s gravity.'),
  ];
}
