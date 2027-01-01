/** What the page and its workers say to each other, and what the Rust side sends as JSON. */

export type Spot = [east: number, north: number];

export interface Info {
  name: string;
  source: string;
  began: number;
  seconds: number;
  latitude: number;
  longitude: number;
  columns: number;
  rows: number;
  spacing: number;
  pulses: number;
  samples: number;
  bits: number;
  blocks: { from: number; to: number; slice: number | null }[];
  together: number;
  sharpness: [toward: number, along: number];
  toward: Spot;
  along: Spot;
  elevation: number;
  distance: number;
  broadcasts: number;
  mapped: boolean;
}

/** `unchecked` is only set here, when there were no broadcasts to compare with. */
export type Verdict = 'broadcasting' | 'unclear' | 'silent' | 'unchecked' | 'fixed';

export interface Motion {
  slide: number;
  doubt: number;
  speed: number;
  way: Spot;
  sure: boolean;
  useful: boolean;
}

export interface Match {
  vessel: number;
  chance: number;
  off: number;
  normal: number;
  length: number;
  axis: number;
  motion: number;
}

export interface Sighting {
  /** What the page calls it, such as T07. */
  track: string;
  place: Spot;
  latitude: number;
  longitude: number;
  length: number;
  width: number;
  axis: number;
  contrast: number;
  shore: number | null;
  corners: [Spot, Spot, Spot, Spot];
  fixed: string | null;
  motion: Motion | null;
  verdict: Verdict;
  silent: number;
  matches: Match[];
}

export type Fate = 'seen' | 'beside' | 'outside' | 'ashore' | 'small' | 'missed';

export interface Vessel {
  id: number;
  name: string;
  kind: number;
  length: number;
  width: number;
  place: Spot;
  drawn: Spot;
  speed: number;
  heading: number | null;
  slide: Spot;
  gap: number;
  spread: number;
  fate: Fate;
  sighting: number | null;
  trail: [seconds: number, east: number, north: number][];
}

export interface Answer {
  sightings: Sighting[];
  vessels: Vessel[];
  fixed: [name: string, line: Spot[]][];
}

export type ToWorker =
  | { kind: 'open'; description: Uint8Array }
  /** Forms slices on the graphics card, if there is one. With `any`, also on one that is only pretended. */
  | { kind: 'card'; description: Uint8Array; any: boolean }
  | { kind: 'form'; block: number; bytes: Uint8Array }
  | { kind: 'echoes'; block: number; bytes: Uint8Array; columns: number; rows: number }
  | { kind: 'find'; description: Uint8Array }
  | { kind: 'add'; slice: number; pixels: Uint16Array }
  | { kind: 'judge' }
  | { kind: 'film'; id: number; east: number; north: number; size: number };

export type FromWorker =
  /** With the name of the graphics card, if it's the one that forms on it. */
  | { kind: 'ready'; card?: string }
  /** The graphics card can't be used, so somebody else has to form this block, if any. */
  | { kind: 'unable'; block: number | null; reason: string }
  /** The first block from the graphics card also says how far it is from the processor's, in decibels. */
  | { kind: 'formed'; block: number; pixels: Uint16Array; took: number; off?: number }
  | { kind: 'echoes'; gray: Uint8Array; columns: number; rows: number }
  | { kind: 'answer'; answer: Answer }
  | { kind: 'film'; id: number; gray: Uint8Array; size: number }
  | { kind: 'failed'; reason: string };
