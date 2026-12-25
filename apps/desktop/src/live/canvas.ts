import type { LiveFeed } from './feed';

export interface Surface {
  context: CanvasRenderingContext2D;
  /** Size in CSS pixels. */
  width: number;
  height: number;
  /** The canvas element's CSS `color`, so that drawings follow the theme. */
  color: string;
}

/**
 * Draws on `canvas` every frame while it is visible, handling its size, sharpness and theme.
 * Returns a function that stops it.
 */
export function animateCanvas(
  canvas: HTMLCanvasElement,
  feed: LiveFeed,
  draw: (surface: Surface, position: number) => void,
): () => void {
  const context = canvas.getContext('2d');
  if (!context) return () => undefined;
  const surface: Surface = { context, width: 0, height: 0, color: '' };

  const resize = new ResizeObserver(() => {
    const ratio = window.devicePixelRatio;
    surface.width = canvas.clientWidth;
    surface.height = canvas.clientHeight;
    canvas.width = Math.round(surface.width * ratio);
    canvas.height = Math.round(surface.height * ratio);
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
  });
  resize.observe(canvas);

  const scheme = window.matchMedia('(prefers-color-scheme: dark)');
  const readColor = () => {
    surface.color = getComputedStyle(canvas).color;
  };
  readColor();
  scheme.addEventListener('change', readColor);

  // Drawing what can't be seen would only add to the load being measured.
  let stop: (() => void) | undefined;
  const visibility = new IntersectionObserver(([entry]) => {
    stop?.();
    stop = entry?.isIntersecting
      ? feed.onFrame((position) => {
          if (surface.width > 0) draw(surface, position);
        })
      : undefined;
  });
  visibility.observe(canvas);

  return () => {
    stop?.();
    visibility.disconnect();
    resize.disconnect();
    scheme.removeEventListener('change', readColor);
  };
}
