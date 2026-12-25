import type { Surface } from './canvas';
import { WINDOW_MS } from './feed';
import { valueAt, type Segment } from './playback';

/** Space above, below and to the right of the plot for the marker that leads the line. */
export const HEAD_ROOM = 10;
const LINE_WIDTH = 2;

export function xOf(at: number, position: number, plotWidth: number): number {
  return (1 + (at - position) / WINDOW_MS) * plotWidth;
}

/** Draws one minute of a percentage ending at `position`. */
export function paintCurve(
  { context, width, height, color }: Surface,
  segments: readonly Segment[],
  position: number,
  scale: number,
): void {
  const plotWidth = width - HEAD_ROOM;
  const bottom = height - HEAD_ROOM;
  const plotHeight = bottom - HEAD_ROOM;
  const x = (at: number) => xOf(at, position, plotWidth);
  const y = (value: number) => {
    const share = Math.min(1, Math.max(0, (value * scale) / 100));
    return bottom - share * plotHeight;
  };

  context.clearRect(0, 0, width, height);
  const visible = segments.filter((s) => s.to.at > position - WINDOW_MS && s.from.at < position);
  const first = visible[0];
  if (!first) return;

  context.save();
  context.beginPath();
  context.rect(0, 0, plotWidth, height);
  context.clip();

  const measured = new Path2D();
  const bridged = new Path2D();
  const area = new Path2D();
  area.moveTo(x(first.from.at), bottom);
  area.lineTo(x(first.from.at), y(first.from.value));
  let previous: Path2D | null = null;
  for (const segment of visible) {
    const { from, to } = segment;
    const third = (to.at - from.at) / 3;
    const bezier = [
      x(from.at + third),
      y(from.value + segment.fromSlope * third),
      x(to.at - third),
      y(to.value - segment.toSlope * third),
      x(to.at),
      y(to.value),
    ] as const;
    const path = segment.isBridge ? bridged : measured;
    if (path !== previous) path.moveTo(x(from.at), y(from.value));
    path.bezierCurveTo(...bezier);
    area.bezierCurveTo(...bezier);
    previous = path;
  }
  area.lineTo(x(visible.at(-1)?.to.at ?? position), bottom);

  const wash = context.createLinearGradient(0, HEAD_ROOM, 0, bottom);
  wash.addColorStop(0, color);
  // Fading to `transparent` passes through gray, because that is transparent black.
  wash.addColorStop(1, color.replace(/^rgb\((.*)\)$/, 'rgba($1, 0)'));
  context.fillStyle = wash;
  context.globalAlpha = 0.22;
  context.fill(area);

  context.strokeStyle = color;
  context.lineWidth = LINE_WIDTH;
  context.lineCap = 'round';
  context.lineJoin = 'round';
  context.globalAlpha = 1;
  context.stroke(measured);
  context.globalAlpha = 0.5;
  context.setLineDash([2, 6]);
  context.stroke(bridged);
  context.setLineDash([]);

  // Fade out at the old end. A CSS mask looks the same but costs another pass on every frame.
  const fadeWidth = plotWidth * 0.08;
  const fade = context.createLinearGradient(0, 0, fadeWidth, 0);
  fade.addColorStop(0, '#000');
  fade.addColorStop(1, 'transparent');
  context.globalAlpha = 1;
  context.globalCompositeOperation = 'destination-out';
  context.fillStyle = fade;
  context.fillRect(0, 0, fadeWidth, height);
  context.restore();

  const value = valueAt(segments, position);
  if (value === undefined) return;
  context.fillStyle = color;
  context.globalAlpha = 0.2;
  context.beginPath();
  context.arc(plotWidth, y(value), 8, 0, 2 * Math.PI);
  context.fill();
  context.globalAlpha = 1;
  context.beginPath();
  context.arc(plotWidth, y(value), 4, 0, 2 * Math.PI);
  context.fill();
}
