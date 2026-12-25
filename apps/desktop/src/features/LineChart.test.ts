import { expect, test } from 'vitest';

import { splitAtGaps } from './LineChart';

const point = (start: number) => ({ start, min: 1, mean: 1, max: 1 });
const starts = (lines: { start: number }[][]) => lines.map((line) => line.map((p) => p.start));

test('bridges missing periods separately from what was measured', () => {
  const { measured, bridges } = splitAtGaps([0, 60, 120, 300, 360].map(point), 60);
  expect(starts(measured)).toEqual([
    [0, 60, 120],
    [300, 360],
  ]);
  expect(starts(bridges)).toEqual([[120, 300]]);
});

test('has nothing to draw without points', () => {
  expect(splitAtGaps([], 60)).toEqual({ measured: [], bridges: [] });
});
