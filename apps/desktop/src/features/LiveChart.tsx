import { useEffect, useRef } from 'react';

import type { ComponentId, Metric } from '../contracts';
import { formatPercent } from '../lib/format';
import { animateCanvas, type Surface } from '../live/canvas';
import { WINDOW_MS, type LiveFeed } from '../live/feed';
import { HEAD_ROOM, paintCurve, xOf } from '../live/paint';
import { curve, valueAt, type Reading, type Segment } from '../live/playback';
import { Plot } from './Plot';

interface Props {
  feed: LiveFeed;
  title: string;
  component: ComponentId;
  metric: Metric;
  /** Converts a reading to a percentage. */
  scale: number;
}

/** The last minute, drawn at the display's own refresh rate. See docs/adr/0006-live-motion.md. */
export function LiveChart({ feed, title, component, metric, scale }: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const valueRef = useRef<HTMLSpanElement>(null);
  const noteRef = useRef<HTMLSpanElement>(null);
  const crosshairRef = useRef<HTMLSpanElement>(null);
  const tooltipRef = useRef<HTMLSpanElement>(null);
  const pointerX = useRef<number | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    let readings: readonly Reading[] = [];
    let segments: Segment[] = [];

    function draw(surface: Surface, position: number) {
      const latest = feed.readings(component, metric);
      if (latest !== readings) {
        readings = latest;
        segments = curve(readings);
      }
      paintCurve(surface, segments, position, scale);

      const value = valueAt(segments, position);
      setText(valueRef.current, value === undefined ? '' : formatPercent(value * scale));
      const start = position - WINDOW_MS;
      const isBridged = segments.some((s) => s.isBridge && s.to.at > start && s.from.at < position);
      if (noteRef.current) noteRef.current.hidden = !isBridged;
      showPointer(position, surface.width - HEAD_ROOM);
    }

    function showPointer(position: number, plotWidth: number) {
      const crosshair = crosshairRef.current;
      const tooltip = tooltipRef.current;
      if (!crosshair || !tooltip) return;
      const pointer = pointerX.current;
      const nearest =
        pointer === null
          ? undefined
          : nearestReading(readings, position + (pointer / plotWidth - 1) * WINDOW_MS, position);
      crosshair.hidden = tooltip.hidden = nearest === undefined;
      if (!nearest) return;
      const x = Math.max(0, xOf(nearest.at, position, plotWidth));
      crosshair.style.transform = `translateX(${x}px)`;
      tooltip.style.transform = `translateX(${x}px) translateX(${(-100 * x) / plotWidth}%)`;
      const ago = Math.round((position - nearest.at) / 1000);
      setText(tooltip, `${formatPercent(nearest.value * scale)} · ${ago} s ago`);
    }

    return animateCanvas(canvas, feed, draw);
  }, [feed, component, metric, scale]);

  return (
    <>
      <p className="quiet chart-summary">
        <span ref={valueRef} className="live-value" />
        <span ref={noteRef} hidden>
          Dashed where no readings arrived
        </span>
      </p>
      <Plot
        start="1 minute ago"
        onPointerMove={(event) => {
          pointerX.current = event.clientX - event.currentTarget.getBoundingClientRect().left;
        }}
        onPointerLeave={() => {
          pointerX.current = null;
        }}
      >
        <canvas ref={canvasRef} role="img" aria-label={`${title}, last minute`} />
        <span ref={crosshairRef} className="crosshair" hidden />
        <span ref={tooltipRef} className="tooltip" hidden />
      </Plot>
    </>
  );
}

function nearestReading(
  readings: readonly Reading[],
  at: number,
  position: number,
): Reading | undefined {
  let best: Reading | undefined;
  for (const reading of readings) {
    if (reading.at > position || reading.at < position - WINDOW_MS) continue;
    if (!best || Math.abs(reading.at - at) < Math.abs(best.at - at)) best = reading;
  }
  return best;
}

/** Skips the write when nothing changed, which would otherwise cost a layout on every frame. */
function setText(element: HTMLElement | null, text: string) {
  if (element && element.textContent !== text) element.textContent = text;
}
