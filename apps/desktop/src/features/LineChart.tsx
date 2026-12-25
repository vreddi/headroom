import { useState, type PointerEvent } from 'react';

import type { History, HistoryPoint } from '../contracts';
import { formatPercent } from '../lib/format';
import { Plot } from './Plot';

const WIDTH = 1000;
const HEIGHT = 100;
const DAY = 86_400_000;

interface Props {
  title: string;
  history: History;
  /** Converts a stored value to a percentage. */
  scale: number;
}

/** One percentage over time. A dashed line crosses periods without readings. */
export function LineChart({ title, history, scale }: Props) {
  const [hovered, setHovered] = useState<HistoryPoint | null>(null);
  const { from, to, points, resolution } = history;
  const x = (at: number) => ((at + resolution / 2 - from) / (to - from)) * WIDTH;
  const y = (value: number) => HEIGHT - Math.min(100, value * scale);
  const path = (line: HistoryPoint[]) =>
    // The final zero-length step makes a lone point visible as a dot.
    `M${line.map((p) => `${x(p.start).toFixed(1)} ${y(p.mean).toFixed(1)}`).join('L')}h0`;

  const { measured, bridges } = splitAtGaps(points, resolution);
  const average = points.reduce((sum, point) => sum + point.mean, 0) / points.length;
  const peak = Math.max(...points.map((point) => point.max));
  const summary = `Average ${formatPercent(average * scale)}, peak ${formatPercent(peak * scale)}`;

  function handleMove(event: PointerEvent<HTMLDivElement>) {
    const box = event.currentTarget.getBoundingClientRect();
    const at = from + ((event.clientX - box.left) / box.width) * (to - from) - resolution / 2;
    setHovered(
      points.reduce((best, point) =>
        Math.abs(point.start - at) < Math.abs(best.start - at) ? point : best,
      ),
    );
  }

  return (
    <>
      <p className="quiet chart-summary">
        <span>{summary}</span>
        {bridges.length > 0 && <span>Dashed where no readings were taken</span>}
      </p>
      <Plot
        start={formatTime(from, to - from)}
        onPointerMove={handleMove}
        onPointerLeave={() => {
          setHovered(null);
        }}
      >
        <svg
          className="reveal"
          viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
          preserveAspectRatio="none"
          role="img"
          aria-label={`${title}. ${summary}.`}
        >
          {bridges.map((line) => (
            <path key={line[0]?.start} className="line bridge" d={path(line)} />
          ))}
          {measured.map((line) => (
            <path key={line[0]?.start} className="line" d={path(line)} />
          ))}
        </svg>
        {hovered && (
          <>
            <span className="crosshair" style={{ left: `${x(hovered.start) / 10}%` }} />
            <span
              className="tooltip"
              style={{
                left: `${x(hovered.start) / 10}%`,
                transform: `translateX(-${x(hovered.start) / 10}%)`,
              }}
            >
              {formatPercent(hovered.mean * scale)} · {formatTime(hovered.start, to - from)}
            </span>
          </>
        )}
      </Plot>
    </>
  );
}

/** Lines through consecutive periods, and the bridges that connect them across missing ones. */
export function splitAtGaps(points: HistoryPoint[], resolution: number) {
  const measured: HistoryPoint[][] = [];
  const bridges: HistoryPoint[][] = [];
  let previous: HistoryPoint | undefined;
  for (const point of points) {
    const current = measured.at(-1);
    if (current && previous && point.start - previous.start <= resolution) {
      current.push(point);
    } else {
      if (previous) bridges.push([previous, point]);
      measured.push([point]);
    }
    previous = point;
  }
  return { measured, bridges };
}

function formatTime(at: number, span: number): string {
  const time: Intl.DateTimeFormatOptions = { hour: 'numeric', minute: '2-digit' };
  return new Date(at).toLocaleString(undefined, span > DAY ? { weekday: 'short', ...time } : time);
}
