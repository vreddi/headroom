import type { PointerEventHandler, ReactNode } from 'react';

interface Props {
  /** Label for the left end of the time axis. The right end is always now. */
  start: string;
  onPointerMove: PointerEventHandler<HTMLDivElement>;
  onPointerLeave: PointerEventHandler<HTMLDivElement>;
  children: ReactNode;
}

/** Axes shared by every chart of a percentage over time. */
export function Plot({ start, onPointerMove, onPointerLeave, children }: Props) {
  return (
    <div className="plot">
      <span className="axis-y" aria-hidden="true">
        <span>100%</span>
        <span>50%</span>
        <span>0%</span>
      </span>
      <div className="plot-area" onPointerMove={onPointerMove} onPointerLeave={onPointerLeave}>
        {children}
      </div>
      <span className="axis-x" aria-hidden="true">
        <span>{start}</span>
        <span>Now</span>
      </span>
    </div>
  );
}
