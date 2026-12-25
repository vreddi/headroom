import { useEffect, useState } from 'react';

import type { WindowFrame } from '../client';

/** The top of the window. With a `frame`, it also replaces the title bar the system would draw. */
export function TitleBar({ frame }: { frame: WindowFrame | null }) {
  return (
    <header className="title-bar" data-framed={frame !== null}>
      <h1 className="wordmark">
        <img src="/icon.svg" alt="" width="20" height="20" />
        Headroom
      </h1>
      {frame && <WindowButtons frame={frame} />}
    </header>
  );
}

const GLYPHS = {
  minimize: 'M0 5.5h10',
  maximize:
    'M.5 2A1.5 1.5 0 0 1 2 .5h6A1.5 1.5 0 0 1 9.5 2v6A1.5 1.5 0 0 1 8 9.5H2A1.5 1.5 0 0 1 .5 8z',
  restore:
    'M.5 4A1.5 1.5 0 0 1 2 2.5h4A1.5 1.5 0 0 1 7.5 4v4A1.5 1.5 0 0 1 6 9.5H2A1.5 1.5 0 0 1 .5 8zM2.5.5H7A2.5 2.5 0 0 1 9.5 3v4.5',
  close: 'm.5.5 9 9m0-9-9 9',
};

/**
 * Like the system's own buttons, these are skipped by the Tab key. Windows shortcuts such as
 * Win+Up and Alt+F4 do the same jobs from the keyboard.
 */
function WindowButtons({ frame }: { frame: WindowFrame }) {
  const isMaximized = useIsMaximized(frame);
  const buttons = [
    { label: 'Minimize', glyph: GLYPHS.minimize, action: frame.minimize },
    isMaximized
      ? { label: 'Restore', glyph: GLYPHS.restore, action: frame.toggleMaximize }
      : { label: 'Maximize', glyph: GLYPHS.maximize, action: frame.toggleMaximize },
    { label: 'Close', glyph: GLYPHS.close, action: frame.close },
  ];

  return (
    <div className="window-buttons" role="group" aria-label="Window">
      {buttons.map(({ label, glyph, action }, index) => (
        <button
          key={index}
          type="button"
          tabIndex={-1}
          aria-label={label}
          onClick={() => void action()}
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d={glyph} fill="none" stroke="currentColor" />
          </svg>
        </button>
      ))}
    </div>
  );
}

function useIsMaximized(frame: WindowFrame): boolean {
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const subscription = frame.onMaximized((next) => {
      if (!cancelled) setIsMaximized(next);
    });
    return () => {
      cancelled = true;
      void subscription.then((stop) => {
        stop();
      });
    };
  }, [frame]);

  return isMaximized;
}
