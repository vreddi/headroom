import { useEffect, useRef } from 'react';

import type { ComponentId } from '../contracts';
import { animateCanvas } from '../live/canvas';
import type { LiveFeed } from '../live/feed';
import { curve, valueAt, type Reading, type Segment } from '../live/playback';

const GAP = 2;
const MAX_BAR_WIDTH = 16;

interface Props {
  feed: LiveFeed;
  threads: ComponentId[];
}

/**
 * One bar per processor thread. They share a canvas because animating each as an element costs
 * several times more than every chart on the page together.
 */
export function ThreadBars({ feed, threads }: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  // The list is rebuilt with every reading, but only its content matters here.
  const key = JSON.stringify(threads);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ids = JSON.parse(key) as ComponentId[];
    const cache = new Map<ComponentId, { readings: readonly Reading[]; segments: Segment[] }>();

    return animateCanvas(canvas, feed, ({ context, width, height, color }, position) => {
      const barWidth = Math.min(MAX_BAR_WIDTH, (width + GAP) / ids.length - GAP);
      context.clearRect(0, 0, width, height);
      context.fillStyle = color;
      ids.forEach((id, index) => {
        const readings = feed.readings(id, 'utilization');
        let entry = cache.get(id);
        if (entry?.readings !== readings) {
          entry = { readings, segments: curve(readings) };
          cache.set(id, entry);
        }
        const x = index * (barWidth + GAP);
        context.globalAlpha = 0.12;
        context.fillRect(x, 0, barWidth, height);
        const value = valueAt(entry.segments, position);
        if (value === undefined) return;
        // An idle thread stays visible as a thin base line.
        const filled = Math.max(1, (value / 100) * height);
        context.globalAlpha = 1;
        context.fillRect(x, height - filled, barWidth, filled);
      });
    });
  }, [feed, key]);

  return <canvas ref={canvasRef} className="threads" aria-hidden="true" />;
}
