/** One real measurement. */
export interface Reading {
  at: number;
  value: number;
}

/** A stretch of curve between two neighboring readings. */
export interface Segment {
  from: Reading;
  to: Reading;
  /** Slopes at each end, in value per millisecond. */
  fromSlope: number;
  toSlope: number;
  /** Readings are missing in between, so the shape here isn't known. */
  isBridge: boolean;
}

/** How often the core takes a reading: SAMPLE_INTERVAL in crates/runtime. */
export const INTERVAL_MS = 1_000;
/**
 * How far behind live the charts play. The curve at a reading depends on the one after it, so
 * two intervals must have arrived before a stretch is final. The rest absorbs late arrivals.
 */
export const DELAY_MS = 2 * INTERVAL_MS + 500;
const CATCH_UP_MS = 600;
const BRAKE_MS = 250;

/**
 * Decides which moment the charts show. Normally it moves at the speed of time. When readings
 * are late it glides to a stop at the last one that is final, and speeds up again once they
 * arrive. It never runs past the data and never moves backwards.
 */
export class Playhead {
  position: number | null = null;

  advance(elapsed: number, now: number, limit: number, window: number): number {
    const target = now - DELAY_MS;
    if (this.position === null || limit - this.position > window || this.position > limit) {
      this.position = Math.min(target, limit);
      return this.position;
    }
    const behind = target - this.position;
    const step = elapsed + behind * (1 - Math.exp(-elapsed / CATCH_UP_MS));
    const room = (limit - this.position) * (1 - Math.exp(-elapsed / BRAKE_MS));
    this.position += Math.max(0, Math.min(step, room));
    return this.position;
  }
}

/**
 * A smooth curve through every reading. It is monotone between neighbors (Fritsch-Butland), so
 * it never rises above or dips below the two values it connects.
 */
export function curve(readings: readonly Reading[]): Segment[] {
  const segments: Segment[] = [];
  for (let index = 1; index < readings.length; index += 1) {
    const from = readings[index - 1];
    const to = readings[index];
    if (!from || !to) continue;
    segments.push({
      from,
      to,
      fromSlope: slope(readings[index - 2], from, to),
      toSlope: slope(from, to, readings[index + 1]),
      isBridge: to.at - from.at > 2.5 * INTERVAL_MS,
    });
  }
  return segments;
}

function slope(before: Reading | undefined, at: Reading, after: Reading | undefined): number {
  const left = before && (at.value - before.value) / (at.at - before.at);
  const right = after && (after.value - at.value) / (after.at - at.at);
  if (left === undefined || right === undefined) return left ?? right ?? 0;
  if (!before || !after || left * right <= 0) return 0;
  const a = at.at - before.at;
  const b = after.at - at.at;
  return (3 * (a + b)) / ((2 * b + a) / left + (b + 2 * a) / right);
}

/** The curve's value at a moment, or undefined outside the readings. */
export function valueAt(segments: readonly Segment[], at: number): number | undefined {
  const segment = segments.findLast((s) => s.from.at <= at);
  if (!segment || at > segment.to.at) return undefined;
  const width = segment.to.at - segment.from.at;
  const t = (at - segment.from.at) / width;
  const u = 1 - t;
  return (
    u * u * (1 + 2 * t) * segment.from.value +
    t * t * (3 - 2 * t) * segment.to.value +
    t * u * u * width * segment.fromSlope -
    t * t * u * width * segment.toSlope
  );
}
