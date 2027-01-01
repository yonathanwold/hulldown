import { expect, test } from 'vitest';
import { bearing, clock, coordinates, day, knots, lies, meters, point, title } from '../src/format';

test('names are written the way people write them', () => {
  expect(title('BW OSPREY')).toBe('BW Osprey');
  expect(title('RONG AN CHENG')).toBe('Rong An Cheng');
  expect(title('ERIC MCALLISTER')).toBe('Eric McAllister');
  expect(title('STATUE OF LIBERTY V')).toBe('Statue of Liberty V');
  expect(title('Practice Tug')).toBe('Practice Tug');
});

test('directions', () => {
  expect(point(-10)).toBe('north');
  expect(point(200)).toBe('south');
  expect(lies(50)).toBe('northeast to southwest');
  expect(bearing([1, 0])).toBe(90);
  expect(bearing([-1, 0])).toBe(270);
});

test('numbers', () => {
  expect(meters(4.04)).toBe('4.0 m');
  expect(meters(228.4)).toBe('228 m');
  expect(meters(1530)).toBe('1.5 km');
  expect(knots(3.5)).toBe('6.8 knots');
  expect(coordinates(33.71572, -118.23703)).toBe('33.71572° N, 118.23703° W');
});

test('times on the clocks where it happened', () => {
  expect(day(1711596537.4, 'America/New_York')).toBe('March 27, 2024');
  expect(clock(1711596537.4, 'America/New_York').replace(/\s/g, ' ')).toBe('11:28 PM');
  expect(clock(1711596537.4).replace(/\s/g, ' ')).toBe('3:28 AM UTC');
});
