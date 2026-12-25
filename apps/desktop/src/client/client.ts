import type {
  ComponentId,
  History,
  Metric,
  Overview,
  WorkloadId,
  WorkloadProfile,
} from '../contracts';

/** Everything the interface can ask of the core. */
export interface HeadroomClient {
  /** True when readings are invented for development. The interface must say so. */
  readonly simulated: boolean;
  /** Null until the first reading arrives. */
  getOverview(): Promise<Overview | null>;
  /** Null when history isn't being saved. */
  getHistory(component: ComponentId, metric: Metric, spanMs: number): Promise<History | null>;
  listWorkloadProfiles(): Promise<WorkloadProfile[]>;
  setActiveWorkloads(workloads: WorkloadId[]): Promise<Overview | null>;
  /** Calls `listener` after each reading. Resolves to a function that stops it. */
  onOverview(listener: (overview: Overview) => void): Promise<() => void>;
}
