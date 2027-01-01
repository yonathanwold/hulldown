/** Gives detections their numbers and names, and sums up what came out. */

import { plural, title } from '../format';
import type { Answer, Sighting } from './messages';

const ORDER = { silent: 0, unclear: 1, unchecked: 2, broadcasting: 3, fixed: 4 };

/** The detections that aren't fixed structures, numbered with the most interesting ones first. */
export function tracks(answer: Answer, compared: boolean): Sighting[] {
  const ships = answer.sightings.filter((ship) => ship.verdict !== 'fixed');
  // Without broadcasts, having none says nothing about a ship.
  if (!compared) for (const ship of ships) ship.verdict = 'unchecked';
  ships.sort((a, b) => ORDER[a.verdict] - ORDER[b.verdict] || b.length - a.length);
  ships.forEach((ship, i) => (ship.track = `T${String(i + 1).padStart(2, '0')}`));
  return ships;
}

export const count = (ships: Sighting[], ...verdicts: Sighting['verdict'][]) => ships.filter((ship) => verdicts.includes(ship.verdict)).length;

/** What a ship is called: by its broadcast, or by a number. */
export function called(ship: Sighting, answer: Answer): string {
  const own = ship.matches[0] && answer.vessels[ship.matches[0].vessel];
  const name = own && (title(own.name) || `Ship ${own.id}`);
  if (ship.verdict === 'broadcasting' && name) return name;
  if (ship.verdict === 'unclear' && name) return `Maybe ${name}`;
  if (ship.verdict === 'fixed') return ship.fixed ?? 'Fixed structure';
  return `${ship.verdict === 'silent' ? 'Unknown' : 'Ship'} ${Number(ship.track.slice(1))}`;
}

/** The result in a few words. */
export function outcome(ships: Sighting[], compared: boolean): string {
  const all = plural(ships.length, 'ship');
  if (ships.length === 0) return 'No ships found';
  if (!compared) return `${all} found`;
  const [silent, unclear] = [count(ships, 'silent'), count(ships, 'unclear')];
  if (silent === 0 && unclear > 0) return `${all}, ${unclear} uncertain`;
  if (silent === 0) return ships.length === 1 ? 'One ship, and it’s on AIS' : `${all}, all on AIS`;
  return silent === ships.length ? `${all}, none on AIS` : `${all}, ${silent} with no AIS report`;
}
