import { readFileSync } from 'node:fs';
import { beforeAll, expect, test } from 'vitest';
import type { Answer, Info } from '../src/radar/messages';
import init, { Finder, Scene, length, start } from '../src/wasm/hulldown_web.js';

const read = (path: string) => readFileSync(new URL(path, import.meta.url));
beforeAll(() => init({ module_or_path: read('../src/wasm/hulldown_web_bg.wasm') }));

test('the practice harbor comes out right, from its echoes to its verdicts', { timeout: 60_000 }, () => {
  const file = read('../public/scenes/practice.hull');
  const description = file.subarray(0, length(file.subarray(0, start())));
  const scene = new Scene(description);
  const info = JSON.parse(scene.info()) as Info;
  const finder = new Finder(description);
  for (const [block, { from, to, slice }] of info.blocks.entries()) {
    if (slice !== null) finder.add(slice, scene.form(block, file.subarray(from, to)));
  }
  const answer = JSON.parse(finder.judge()) as Answer;
  const names = answer.sightings.map((ship) => (ship.verdict === 'broadcasting' ? answer.vessels[ship.matches[0]!.vessel]!.name : ship.verdict));
  expect(names.sort()).toEqual(['Practice Anchor', 'Practice Bulk', 'Practice Coaster', 'Practice Tanker', 'Practice Tug', 'silent', 'silent', 'silent']);
  const moving = answer.sightings.filter((ship) => ship.motion?.sure);
  expect(moving).toHaveLength(3);
});

test('what isn’t a scene is turned down', () => {
  expect(() => new Scene(new Uint8Array(500))).toThrow();
});
