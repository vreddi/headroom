# 0006: Live motion

Accepted, 2026-12-24

## Context

Readings arrive about once a second, and sometimes late. Redrawing on arrival makes the interface
look like it runs at one frame a second. Motion should be continuous even when the signal isn't, and
the product must still never present an invented reading as a measurement.

## Decision

- **Draw on the display's clock, not the data's.** Fast displays draw every second or third frame, for at
  least 50 a second. Live charts play readings back 2.5 seconds behind
  live. Everything on screen lies between two readings that have already arrived, so it is
  interpolated and never predicted.
- **An elastic playhead.** When readings are late, playback glides to a stop at the last final one,
  then catches up smoothly. It never jumps, runs backwards or passes the data.
- **A monotone curve.** It passes through every reading and never goes above or below the two it
  connects, so a peak on screen is a peak that was measured. What has been drawn never changes shape.
- **Bridges for real gaps.** Where readings are missing, a faint dashed line keeps the picture
  continuous, with a note saying what it means. The pointer only ever reports real readings.
- **One canvas for each group of moving marks.** The bars for 24 processor threads were first built as
  CSS transitions and used about 40% of a processor thread. On one canvas they cost a small fraction
  of that. The gauges keep a CSS transition, because their values rarely change.
- **Sample every second instead of every two.** This halves the playback delay.
- Charts that aren't visible don't draw. When the system asks for reduced motion, charts step once
  per reading.

## Consequences

- Live values are 2.5 seconds old. Assessments and warnings don't wait for playback.
- `INTERVAL_MS` in `src/live/playback.ts` must match `SAMPLE_INTERVAL` in `crates/runtime`. If they
  drift apart, motion becomes uneven but the data stays correct.
- Measured on a Ryzen 9 9900X with a 120 Hz display: about 15% of one processor thread while visible
  (under 1% of the processor) and 1% when minimized. Measure again when adding live elements.
- Windows doesn't tell the webview that its window is minimized, so the shell hides it. Otherwise it
  would keep drawing.
