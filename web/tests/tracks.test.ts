import { expect, test } from 'vitest';
import type { Answer, Sighting } from '../src/radar/messages';
import { called, outcome, tracks } from '../src/radar/tracks';

const ship = (verdict: Sighting['verdict'], length = 50) => ({ verdict, length, matches: [] as Sighting['matches'] }) as Sighting;
const answer = (...sightings: Sighting[]) => ({ sightings, vessels: [], fixed: [] }) as Answer;

test('tracks start with what has no match, and leave out fixed structures', () => {
  const ships = tracks(answer(ship('broadcasting', 200), ship('fixed'), ship('silent', 20), ship('unclear'), ship('silent', 90)), true);
  expect(ships.map(({ track, verdict, length }) => [track, verdict, length])).toEqual([
    ['T01', 'silent', 90],
    ['T02', 'silent', 20],
    ['T03', 'unclear', 50],
    ['T04', 'broadcasting', 200],
  ]);
});

test('the result only says what is known', () => {
  expect(outcome([ship('silent'), ship('unclear')], true)).toBe('2 ships, 1 with no AIS report');
  expect(outcome([ship('unclear'), ship('broadcasting')], true)).toBe('2 ships, 1 uncertain');
  expect(outcome([ship('broadcasting'), ship('broadcasting')], true)).toBe('2 ships, all on AIS');
  expect(outcome([ship('silent')], true)).toBe('1 ship, none on AIS');
  expect(outcome([], true)).toBe('No ships found');
});

test('ships are called by their broadcast, and the others by a number', () => {
  const own = { ...ship('broadcasting'), matches: [{ vessel: 0 }] } as Sighting;
  const all = { ...answer(own, ship('silent', 90), ship('silent', 20)), vessels: [{ id: 1, name: 'LADY LIBERTY' }] } as Answer;
  expect(tracks(all, true).map((one) => called(one, all))).toEqual(['Unknown 1', 'Unknown 2', 'Lady Liberty']);
});

test('without AIS records, no ship is called unmatched', () => {
  const ships = tracks(answer(ship('silent')), false);
  expect(ships[0]!.verdict).toBe('unchecked');
  expect(outcome(ships, false)).toBe('1 ship found');
});
