import type { HeadroomClient, WindowFrame } from '../client/client';
import type {
  History,
  HistoryPoint,
  Overview,
  Snapshot,
  WorkloadId,
  WorkloadProfile,
} from '../contracts';
import contended from './scenarios/contended.json';
import light from './scenarios/light.json';
import profiles from './scenarios/profiles.json';
import starting from './scenarios/starting.json';
import unmeasured from './scenarios/unmeasured.json';

// The files are written by the Rust core from the same types, but JSON imports widen string
// unions to `string`, so the shape has to be asserted here.
export const scenarios = { light, starting, contended, unmeasured } as unknown as Record<
  'light' | 'starting' | 'contended' | 'unmeasured',
  Overview
>;
export type ScenarioName = keyof typeof scenarios;

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

export function isScenarioName(name: string | null): name is ScenarioName {
  return name !== null && Object.hasOwn(scenarios, name);
}

/**
 * Replays one scenario. Assessments come from the core and are not recalculated when the
 * selection changes: the rules live in Rust only.
 */
export function createSimulatedClient(
  scenario: ScenarioName,
  { intervalMs = 1_000, isPatchy = false, hasFrame = false } = {},
): HeadroomClient {
  let current = scenarios[scenario];
  const observe = () => ({ ...current, snapshot: vary(current.snapshot, Date.now()) });
  return {
    simulated: true,
    frame: hasFrame ? simulateFrame() : null,
    getOverview: () => Promise.resolve(observe()),
    getHistory: (component, metric, spanMs) => {
      const latest = current.snapshot.measurements.find(
        (m) => m.component === component && m.metric === metric,
      );
      return Promise.resolve(simulateHistory(latest?.value ?? 0, spanMs));
    },
    listWorkloadProfiles: () => Promise.resolve(profiles as unknown as WorkloadProfile[]),
    setActiveWorkloads: (workloads: WorkloadId[]) => {
      current = { ...current, activeWorkloads: workloads };
      return Promise.resolve(observe());
    },
    onOverview: (listener) => {
      const timer = setInterval(() => {
        // Six seconds of silence in every twenty.
        if (isPatchy && Date.now() % 20_000 < 6_000) return;
        listener(observe());
      }, intervalMs);
      return Promise.resolve(() => {
        clearInterval(timer);
      });
    },
  };
}

/** Shows the Windows title bar in a browser, where only its maximize button has an effect. */
function simulateFrame(): WindowFrame {
  let isMaximized = false;
  const listeners = new Set<(isMaximized: boolean) => void>();
  return {
    minimize: () => Promise.resolve(),
    toggleMaximize: () => {
      isMaximized = !isMaximized;
      for (const listener of listeners) listener(isMaximized);
      return Promise.resolve();
    },
    close: () => Promise.resolve(),
    onMaximized: (listener) => {
      listeners.add(listener);
      listener(isMaximized);
      return Promise.resolve(() => {
        listeners.delete(listener);
      });
    },
  };
}

/** Moves the scenario's readings around their level so that live charts have something to show. */
function vary(snapshot: Snapshot, now: number): Snapshot {
  return {
    ...snapshot,
    capturedAt: now,
    measurements: snapshot.measurements.map((measurement, index) => {
      const { metric, value } = measurement;
      const seconds = now / 1_000;
      const wave =
        0.6 * Math.sin(seconds / 5 + index * 2.1) + 0.4 * Math.sin(seconds / 1.3 + index);
      if (metric === 'utilization') {
        return { ...measurement, value: Math.min(100, Math.max(0, value + 9 * wave)) };
      }
      const isMemory = metric === 'used' && !measurement.component.startsWith('storage');
      return isMemory ? { ...measurement, value: value * (1 + 0.03 * wave) } : measurement;
    }),
  };
}

function simulateHistory(level: number, span: number): History {
  const resolution = span <= 24 * HOUR ? MINUTE : HOUR;
  const to = Math.floor(Date.now() / resolution) * resolution;
  const count = Math.floor(span / resolution);
  const points: HistoryPoint[] = [];
  for (let index = 0; index < count; index += 1) {
    const progress = index / count;
    // Leave a hole, as when the computer was asleep.
    if (progress > 0.35 && progress < 0.45) continue;
    const mean = level * (0.85 + 0.15 * Math.sin(progress * 19) * Math.cos(progress * 7));
    points.push({
      start: to - (count - index) * resolution,
      min: mean * 0.8,
      mean,
      max: mean * 1.1,
    });
  }
  return { from: to - span, to, resolution, points };
}
