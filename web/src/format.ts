/** Numbers and times as words. */

export const plural = (count: number, one: string, many = `${one}s`) => `${count} ${count === 1 ? one : many}`;

export const meters = (value: number) =>
  value < 9.95 ? `${value.toFixed(1)} m` : value < 1000 ? `${Math.round(value)} m` : `${(value / 1000).toFixed(1)} km`;

export const knots = (metersPerSecond: number) => `${(metersPerSecond / 0.514444).toFixed(1)} knots`;

const POINTS = ['north', 'northeast', 'east', 'southeast', 'south', 'southwest', 'west', 'northwest'];

/** The compass point for a direction in degrees. */
export const point = (degrees: number) => POINTS[Math.round((((degrees % 360) + 360) % 360) / 45) % 8]!;

/** Which way something lies, when bow and stern look the same. */
export const lies = (axis: number) => `${point(axis)} to ${point(axis + 180)}`;

export const bearing = ([east, north]: readonly [number, number]) => ((Math.atan2(east, north) * 180) / Math.PI + 360) % 360;

export function coordinates(latitude: number, longitude: number) {
  const part = (value: number, [plus, minus]: string) => `${Math.abs(value).toFixed(5)}° ${value < 0 ? minus : plus}`;
  return `${part(latitude, 'NS')}, ${part(longitude, 'EW')}`;
}

export const day = (seconds: number, timeZone = 'UTC') =>
  new Date(seconds * 1000).toLocaleDateString('en-US', { dateStyle: 'long', timeZone });

export const clock = (seconds: number, timeZone = 'UTC') =>
  new Date(seconds * 1000).toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit', timeZone, ...(timeZone === 'UTC' && { timeZoneName: 'short' }) });

/** Ship types as they are broadcast, by number. */
export function kind(code: number): string {
  if (code === 30) return 'Fishing boat';
  if (code === 31 || code === 32) return 'Towing vessel';
  if (code === 33) return 'Dredger';
  if (code === 34) return 'Diving vessel';
  if (code === 36) return 'Sailing boat';
  if (code === 37) return 'Pleasure boat';
  if (code >= 40 && code < 50) return 'High-speed craft';
  if (code === 50) return 'Pilot boat';
  if (code === 51) return 'Rescue boat';
  if (code === 52) return 'Tug';
  if (code === 53) return 'Port tender';
  if (code >= 60 && code < 70) return 'Passenger ship';
  if (code >= 70 && code < 80) return 'Cargo ship';
  if (code >= 80 && code < 90) return 'Tanker';
  return 'Vessel';
}

/** A name broadcast in capitals the way it’s usually written: BW OSPREY becomes BW Osprey. */
export function title(name: string): string {
  if (name !== name.toUpperCase()) return name;
  const small = (word: string) => ((word.length <= 2 && !/^(AN|OF|DE|LA|EL)$/.test(word)) || /\d/.test(word) || !/[AEIOUY]/.test(word) ? word : word[0] + word.slice(1).toLowerCase());
  return name.split(' ').map(small).join(' ').replace(/\bMcallister\b/, 'McAllister').replace(/ (Of|The|And) /g, (word) => word.toLowerCase());
}
