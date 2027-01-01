import { expect, test } from 'vitest';
import { nearby } from '../src/views/nearby';

const table = `MMSI,BaseDateTime,LAT,LON,SOG
1,2023-10-01T13:35:50,39.0,-76.4,0
2,2023-10-01T13:35:50,12.0,-76.4,0
3,2023-10-01T13:35:50,39.05,-76.5,0`;

test('keeps the broadcasts near a place, and the names of the columns', async () => {
  const kept = await nearby(new Blob([table]), 39.0, -76.4, () => {});
  expect(kept.split('\n').map((line) => line.split(',')[0])).toEqual(['MMSI', '1', '3']);
});

test('says so when it isn’t a table of broadcasts', async () => {
  await expect(nearby(new Blob(['a,b\n1,2']), 0, 0, () => {})).rejects.toThrow('no LAT and LON');
});
