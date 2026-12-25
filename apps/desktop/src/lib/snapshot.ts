import type {
  Component,
  ComponentId,
  ComponentKind,
  Metric,
  Resource,
  Snapshot,
} from '../contracts';

export const RESOURCE_LABELS: Record<Resource, string> = {
  cpu: 'Processor',
  memory: 'Memory',
  gpu: 'Graphics',
  gpuMemory: 'Graphics memory',
  storage: 'Drive speed',
};

export function componentsOf(snapshot: Snapshot, kind: ComponentKind): Component[] {
  return snapshot.components.filter((component) => component.kind === kind);
}

/** Undefined when the reading wasn't taken. Callers must show that, never a zero. */
export function valueOf(
  snapshot: Snapshot,
  component: ComponentId,
  metric: Metric,
): number | undefined {
  return snapshot.measurements.find((m) => m.component === component && m.metric === metric)?.value;
}
