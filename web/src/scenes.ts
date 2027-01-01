/** The scenes that come with the app. */

export interface Item {
  id: string;
  title: string;
  /** A file that comes with the app, or bytes made here. */
  file: string | Uint8Array;
  thumb: string;
  /** The whole image, for the first page. */
  wide?: string;
  place: string;
  /** For showing local time. */
  zone: string;
  /** Seconds since 1970. */
  time: number;
  kind: string;
  lead: string;
  /** What to say about some of its vessels. The first one is shown once the ships are found. */
  notice: { vessel: string; text: string }[];
  /** How many ships it has, and how many of them no broadcast fits. */
  result?: [ships: number, unknown: number];
}

import { clock, day } from './format';
import bridge from './thumbs/key-bridge.jpg';
import harbor from './thumbs/los-angeles.jpg';
import york from './thumbs/new-york.jpg';
import practice from './thumbs/practice.jpg';
import wideBridge from './wide/key-bridge.webp';
import wideHarbor from './wide/los-angeles.webp';
import wideYork from './wide/new-york.webp';
import widePractice from './wide/practice.webp';

export const scenes: Item[] = [
  {
    id: 'new-york',
    title: 'New York Harbor',
    file: 'new-york.hull',
    thumb: york,
    wide: wideYork,
    place: 'Upper Bay, New York',
    zone: 'America/New_York',
    time: 1686754070,
    kind: 'Recorded',
    result: [12, 5],
    lead: 'A June morning around the Statue of Liberty. Ferries cross at speed, so radar draws every one of them in the wrong place.',
    notice: [
      { vessel: 'LADY LIBERTY', text: 'This tour boat makes 13 knots, so radar draws it 108 m from where it was. Its own AIS report says how fast it went, and that puts it right.' },
      { vessel: 'SPIRIT OF AMERICA', text: 'The Staten Island Ferry is drawn about 90 m from where it was, ahead of its own wake.' },
      { vessel: 'H200', text: 'A fast ferry whose wake is as bright as the boat, so radar sees one shape 152 m long. At 19 knots it’s drawn 145 m from where it was, and its report still fits.' },
    ],
  },
  {
    id: 'key-bridge',
    title: 'Key Bridge, Baltimore',
    file: 'key-bridge.hull',
    thumb: bridge,
    wide: wideBridge,
    place: 'Patapsco River, Maryland',
    zone: 'America/New_York',
    time: 1711596537,
    kind: 'Recorded',
    result: [7, 4],
    lead: 'The container ship Dali, two nights after it brought down the Francis Scott Key Bridge. The bridge lies in the water next to it.',
    notice: [
      { vessel: 'DALI', text: 'The container ship that brought down the Francis Scott Key Bridge two nights earlier. It still reports from where it’s stuck, with the bridge lying across its bow.' },
      { vessel: 'ERIC MCALLISTER', text: 'Two tugs lie side by side here. Radar sees one shape, and both AIS positions fit it.' },
    ],
  },
  {
    id: 'los-angeles',
    title: 'Los Angeles at night',
    file: 'los-angeles.hull',
    thumb: harbor,
    wide: wideHarbor,
    place: 'San Pedro Bay, California',
    zone: 'America/Los_Angeles',
    time: 1701500564,
    kind: 'Recorded',
    result: [16, 12],
    lead: 'Large ships at anchor inside the breakwater, a tug on its way out, and a cluster near the shore that reports nothing.',
    notice: [
      { vessel: 'BROOKS M HAMILTON', text: 'This tug is on its way out to sea, so radar draws it 196 m from where it really was.' },
      { vessel: 'INNOVATION', text: 'This tug says it’s 41 m long, but the shape here is 209 m. It’s most likely tied to a barge.' },
    ],
  },
  {
    id: 'practice',
    title: 'Practice harbor',
    file: 'practice.hull',
    thumb: practice,
    wide: widePractice,
    place: 'Made up',
    zone: 'UTC',
    time: 1772000000,
    kind: 'Simulated',
    result: [8, 3],
    lead: 'Eight made-up ships with known answers: three send nothing, and three are moving. The finder gets all of them right.',
    notice: [{ vessel: 'Practice Coaster', text: 'This coaster makes 10 knots, and radar draws it about 300 m from where it really is.' }],
  },
];

/** When a scene was recorded, on the clocks there. */
export const when = ({ kind, time, zone }: Item) => (kind === 'Simulated' ? 'Simulated, with known answers' : `${day(time, zone)} at ${clock(time, zone)}`);

/** Scenes that were opened from a file, for as long as the page stays open. */
const opened: Item[] = [];

export const find = (id: string) => [...scenes, ...opened].find((item) => item.id === id);

export function keep(item: Item) {
  opened.push(item);
}
