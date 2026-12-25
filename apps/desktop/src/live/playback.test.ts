import { expect, test } from 'vitest';

import { curve, INTERVAL_MS, Playhead, valueAt, type Reading } from './playback';

const FRAME = 1000 / 60;
const WINDOW = 60_000;

/** Plays `arrivals` back at 60 frames a second and returns how far each frame moved. */
function play(arrivals: { at: number; arrives: number }[], until: number): number[] {
  const playhead = new Playhead();
  const steps: number[] = [];
  let previous: number | null = null;
  for (let now = 0; now < until; now += FRAME) {
    const limit = arrivals.filter((a) => a.arrives <= now).at(-2)?.at;
    if (limit === undefined) continue;
    const position = playhead.advance(FRAME, now, limit, WINDOW);
    expect(position).toBeLessThanOrEqual(limit);
    if (previous !== null) steps.push(position - previous);
    previous = position;
  }
  return steps;
}

test('plays at an even speed although readings arrive unevenly', () => {
  const jitter = [20, 90, 5, 130, 40, 70];
  const arrivals = Array.from({ length: 30 }, (_, i) => ({
    at: i * INTERVAL_MS,
    arrives: i * INTERVAL_MS + (jitter[i % jitter.length] ?? 0),
  }));
  const steady = play(arrivals, 29_000).slice(180);
  expect(Math.min(...steady)).toBeGreaterThan(FRAME * 0.85);
  expect(Math.max(...steady)).toBeLessThan(FRAME * 1.15);
});

test('glides through an outage without jumping or going backwards', () => {
  const arrivals = Array.from({ length: 40 }, (_, i) => i * INTERVAL_MS)
    .filter((at) => at < 10_000 || at >= 16_000)
    .map((at) => ({ at, arrives: at + 20 }));
  const steps = play(arrivals, 39_000);
  expect(Math.min(...steps)).toBeGreaterThanOrEqual(0);
  // A minute is about 500 pixels wide, so this is at most 3 pixels in one frame.
  expect(Math.max(...steps)).toBeLessThan(360);
  expect(steps.at(-1)).toBeCloseTo(FRAME, 0);
});

test('starts again after a long sleep instead of racing through it', () => {
  const playhead = new Playhead();
  playhead.advance(FRAME, 5_000, 2_000, WINDOW);
  expect(playhead.advance(FRAME, 9_000_000, 8_998_000, WINDOW)).toBeGreaterThan(8_990_000);
});

const zigzag: Reading[] = [10, 80, 80, 20, 25, 90, 0, 0, 55].map((value, i) => ({
  at: i * INTERVAL_MS,
  value,
}));

test('passes through every reading and never beyond its neighbors', () => {
  const segments = curve(zigzag);
  for (const { at, value } of zigzag) expect(valueAt(segments, at)).toBeCloseTo(value);
  for (const { from, to } of segments) {
    for (let at = from.at; at <= to.at; at += 50) {
      const value = valueAt(segments, at) ?? NaN;
      expect(value).toBeGreaterThanOrEqual(Math.min(from.value, to.value) - 1e-9);
      expect(value).toBeLessThanOrEqual(Math.max(from.value, to.value) + 1e-9);
    }
  }
});

test('a new reading never changes the part already on screen', () => {
  for (let count = 3; count < zigzag.length; count += 1) {
    const before = curve(zigzag.slice(0, count));
    const after = curve(zigzag.slice(0, count + 1));
    // The playhead stops at the second newest reading.
    const limit = (count - 2) * INTERVAL_MS;
    for (let at = 0; at <= limit; at += 100) {
      expect(valueAt(after, at)).toBeCloseTo(valueAt(before, at) ?? NaN);
    }
  }
});

test('marks a stretch with missing readings as a bridge', () => {
  const readings = [0, 1_000, 2_000, 8_000, 9_000].map((at) => ({ at, value: 50 }));
  expect(curve(readings).map((s) => s.isBridge)).toEqual([false, false, true, false]);
});

test('has no value outside the readings', () => {
  const segments = curve(zigzag);
  expect(valueAt(segments, -1)).toBeUndefined();
  expect(valueAt(segments, 1e6)).toBeUndefined();
  expect(valueAt([], 0)).toBeUndefined();
});
