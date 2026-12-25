# 0007: Window frame

Accepted, 2026-12-24

## Context

The standard Windows title bar is a separate gray strip above the interface. People expect a modern
desktop app to use the whole window, as Spotify and many others do. Removing the system frame also
removes what comes with it: dragging, resizing, the window buttons and Windows' own shortcuts.

## Decision

- **Windows only.** `tauri.windows.conf.json` turns off the system title bar and keeps the shadow, which
  also keeps the resize edges and the rounded corners on Windows 11. macOS and Linux keep their own
  frames.
- **The window's configuration is the only switch.** The interface asks whether the window is
  decorated and draws the buttons when it isn't. It doesn't guess from the platform.
- **Windows handles dragging.** The title bar is marked with the CSS property `app-region: drag`, which
  WebView2 turns into a real title bar area. That needs no script and no permission to move the
  window.
- **Four extra permissions, on Windows only**: minimize, maximize or restore, read whether the window
  is maximized, and close. They are in `capabilities/window-frame.json`.
- **The page scrolls inside the window**, below the title bar, so the buttons are always in reach.

## Consequences

- Pointing at the maximize button doesn't open the Windows 11 snap layouts. WebView2 has no way to mark
  an element as that button, and the workaround is an extra native window placed over it, which
  needs `unsafe` code or a new dependency. Win+Z and dragging to the top of the screen don't depend
  on the button.
- Tauri replaces lists when it merges configuration, so `tauri.windows.conf.json` repeats the window's
  title and size. Change both files together.
- If the interface fails to load, there are no window buttons. Alt+F4 and the taskbar still close the
  app.
