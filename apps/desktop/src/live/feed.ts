import type { ComponentId, Metric, Snapshot } from '../contracts';
import { Playhead, type Reading } from './playback';

export const WINDOW_MS = 60_000;
/** Kept beyond the left edge so that the curve entering it doesn't change shape. */
const MARGIN_MS = 10_000;
/** A reading this much older than the last means the computer's clock was changed. */
const CLOCK_CHANGE_MS = 5_000;

/**
 * Draws on every frame up to 80 Hz and on every second or third one above that. Charts move about
 * eight pixels a second, so the difference can't be seen, but it halves the cost.
 */
const MIN_FRAME_MS = 12;

type Draw = (position: number) => void;

/**
 * Holds the last minute of readings and drives every live chart from one clock, so they move
 * together. Drawing happens outside React, and stops when nothing is visible.
 */
export class LiveFeed {
  readonly #series = new Map<string, Reading[]>();
  readonly #draws = new Set<Draw>();
  readonly #playhead = new Playhead();
  readonly #stillness = window.matchMedia('(prefers-reduced-motion: reduce)');
  #times: number[] = [];
  #frame = 0;
  #lastFrame = 0;

  push(snapshot: Snapshot): void {
    const at = snapshot.capturedAt;
    const last = this.#times.at(-1);
    if (last !== undefined && at <= last) {
      if (last - at < CLOCK_CHANGE_MS) return;
      this.#series.clear();
      this.#times = [];
      this.#playhead.position = null;
    }
    const oldest = at - WINDOW_MS - MARGIN_MS;
    this.#times = [...this.#times.filter((time) => time >= oldest), at];
    for (const { component, metric, value } of snapshot.measurements) {
      const key = keyOf(component, metric);
      const readings = this.#series.get(key) ?? [];
      this.#series.set(key, [...readings.filter((r) => r.at >= oldest), { at, value }]);
    }
    if (this.#stillness.matches) this.#drawOnce();
  }

  readings(component: ComponentId, metric: Metric): readonly Reading[] {
    return this.#series.get(keyOf(component, metric)) ?? [];
  }

  /** Calls `draw` on every frame with the moment to show. Returns a function that stops it. */
  onFrame(draw: Draw): () => void {
    this.#draws.add(draw);
    if (this.#stillness.matches) this.#drawOnce();
    else if (this.#frame === 0) this.#frame = requestAnimationFrame(this.#tick);
    return () => {
      this.#draws.delete(draw);
    };
  }

  readonly #tick = (time: number) => {
    if (this.#draws.size === 0 || this.#stillness.matches) {
      this.#frame = 0;
      return;
    }
    this.#frame = requestAnimationFrame(this.#tick);
    const elapsed = Math.max(0, time - this.#lastFrame);
    if (elapsed < MIN_FRAME_MS) return;
    this.#lastFrame = time;
    const limit = this.#times.at(-2);
    if (limit === undefined) return;
    const position = this.#playhead.advance(elapsed, Date.now(), limit, WINDOW_MS);
    for (const draw of this.#draws) draw(position);
  };

  /** Without motion, step to the newest reading. */
  #drawOnce(): void {
    const newest = this.#times.at(-1);
    if (newest === undefined) return;
    this.#playhead.position = newest;
    for (const draw of this.#draws) draw(newest);
  }
}

function keyOf(component: ComponentId, metric: Metric): string {
  return `${metric} ${component}`;
}
