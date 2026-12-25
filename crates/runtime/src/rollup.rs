use std::collections::BTreeMap;

use headroom_storage::{MINUTE_MS, Rollup, floor_to};
use headroom_telemetry::{ComponentId, ComponentKind, Metric, Snapshot, TimestampMs};

/// Aggregates samples in memory so that each metric costs one database row per minute.
#[derive(Default)]
pub(crate) struct MinuteAggregator {
    start: TimestampMs,
    pending: BTreeMap<(ComponentId, Metric), Accumulator>,
}

struct Accumulator {
    min: f64,
    max: f64,
    sum: f64,
    samples: u32,
}

impl MinuteAggregator {
    /// Add a snapshot. Returns the previous minute's rollups when a new minute begins.
    pub fn add(&mut self, snapshot: &Snapshot) -> Vec<Rollup> {
        let start = floor_to(snapshot.captured_at, MINUTE_MS);
        let completed = if start == self.start {
            Vec::new()
        } else {
            self.flush()
        };
        self.start = start;

        for measurement in &snapshot.measurements {
            let is_core = snapshot
                .components_of(ComponentKind::CpuCore)
                .any(|core| core.id == measurement.component);
            // Per-core history would dominate the database without informing any assessment.
            if is_core {
                continue;
            }
            let value = measurement.value;
            self.pending
                .entry((measurement.component.clone(), measurement.metric))
                .and_modify(|a| {
                    a.min = a.min.min(value);
                    a.max = a.max.max(value);
                    a.sum += value;
                    a.samples += 1;
                })
                .or_insert(Accumulator {
                    min: value,
                    max: value,
                    sum: value,
                    samples: 1,
                });
        }
        completed
    }

    pub fn flush(&mut self) -> Vec<Rollup> {
        std::mem::take(&mut self.pending)
            .into_iter()
            .map(|((component, metric), a)| Rollup {
                component,
                metric,
                start: self.start,
                min: a.min,
                mean: a.sum / f64::from(a.samples),
                max: a.max,
                samples: a.samples,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use headroom_telemetry::{Component, Measurement};

    use super::*;

    fn snapshot(at: TimestampMs, value: f64) -> Snapshot {
        let measurement = |id: &str| Measurement {
            component: ComponentId::new(id),
            metric: Metric::Utilization,
            value,
        };
        Snapshot {
            captured_at: at,
            components: vec![Component {
                id: ComponentId::new("cpu:0"),
                kind: ComponentKind::CpuCore,
                name: String::new(),
            }],
            measurements: vec![measurement("cpu"), measurement("cpu:0")],
            gaps: Vec::new(),
        }
    }

    #[test]
    fn emits_one_rollup_per_metric_when_the_minute_ends() {
        let mut aggregator = MinuteAggregator::default();
        assert!(aggregator.add(&snapshot(MINUTE_MS, 10.0)).is_empty());
        assert!(
            aggregator
                .add(&snapshot(MINUTE_MS + 2_000, 30.0))
                .is_empty()
        );

        let completed = aggregator.add(&snapshot(2 * MINUTE_MS, 99.0));
        assert_eq!(completed.len(), 1, "cores are not persisted");
        let rollup = &completed[0];
        assert_eq!(rollup.start, MINUTE_MS);
        assert_eq!((rollup.min, rollup.mean, rollup.max), (10.0, 20.0, 30.0));
        assert_eq!(rollup.samples, 2);
    }
}
