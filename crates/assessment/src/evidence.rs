use std::cmp::Ordering;

use headroom_telemetry::{ComponentId, ComponentKind, Metric, Snapshot};
use serde::Serialize;
use ts_rs::TS;

use crate::{Pressure, Resource};

/// How far back an assessment looks.
pub const WINDOW_MS: i64 = 60_000;
/// Readings required before drawing a conclusion: 30 seconds at the default cadence.
pub const MIN_SAMPLES: usize = 30;

/// How a resource was used over the window.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Evidence {
    pub resource: Resource,
    /// The device this describes, when a computer has several.
    pub component: ComponentId,
    /// 90th percentile of use, so a sustained load counts and a single spike does not.
    pub used_percent: f64,
    pub free_percent: f64,
    pub pressure: Pressure,
    pub samples: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MissingEvidence {
    pub what: String,
    pub why: String,
}

impl MissingEvidence {
    pub(crate) fn new(what: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            why: why.into(),
        }
    }
}

pub(crate) fn observe(window: &[Snapshot]) -> Vec<Evidence> {
    Resource::ALL
        .into_iter()
        .filter_map(|resource| {
            let mut used = readings(window, resource);
            if used.len() < MIN_SAMPLES {
                return None;
            }
            let (component, _) = window.iter().rev().find_map(|s| constraint(s, resource))?;
            used.sort_by(f64::total_cmp);
            let used_percent = percentile(&used, 90);
            let free_percent = 100.0 - used_percent;
            Some(Evidence {
                resource,
                component: component.clone(),
                used_percent,
                free_percent,
                pressure: Pressure::from_free(free_percent),
                samples: used.len(),
            })
        })
        .collect()
}

/// Some readings exist, but too few to conclude anything.
pub(crate) fn is_warming_up(window: &[Snapshot], resource: Resource) -> bool {
    (1..MIN_SAMPLES).contains(&readings(window, resource).len())
}

pub(crate) fn missing_resource(window: &[Snapshot], resource: Resource) -> MissingEvidence {
    let what = match resource {
        Resource::Cpu => "Processor use",
        Resource::Memory => "Memory use",
        Resource::Gpu => "Graphics processor use",
        Resource::GpuMemory => "Graphics memory use",
        Resource::Storage => "Drive speed",
    };
    let collected = readings(window, resource).len();
    if collected > 0 {
        let why = format!("{collected} of {MIN_SAMPLES} readings taken.");
        return MissingEvidence::new(what, why);
    }
    let why = metric_for(resource)
        .and_then(|(kind, metric)| window.last()?.gap(kind, metric))
        .map_or("Headroom doesn't collect this yet.", |gap| {
            gap.reason.as_str()
        });
    MissingEvidence::new(what, why)
}

pub(crate) fn missing_metric(
    latest: Option<&Snapshot>,
    kind: ComponentKind,
    metric: Metric,
    what: &str,
) -> Option<MissingEvidence> {
    let measured = latest.is_some_and(|snapshot| {
        snapshot
            .components_of(kind)
            .any(|c| snapshot.value(&c.id, metric).is_some())
    });
    if measured {
        return None;
    }
    let why = latest
        .and_then(|snapshot| snapshot.gap(kind, metric))
        .map_or("Headroom doesn't collect this yet.", |gap| {
            gap.reason.as_str()
        });
    Some(MissingEvidence::new(what, why))
}

fn metric_for(resource: Resource) -> Option<(ComponentKind, Metric)> {
    match resource {
        Resource::Cpu => Some((ComponentKind::Cpu, Metric::Utilization)),
        Resource::Memory => Some((ComponentKind::Memory, Metric::Used)),
        Resource::Gpu => Some((ComponentKind::Gpu, Metric::Utilization)),
        Resource::GpuMemory => Some((ComponentKind::Gpu, Metric::Used)),
        // No normalized metric exists for throughput yet.
        Resource::Storage => None,
    }
}

fn readings(window: &[Snapshot], resource: Resource) -> Vec<f64> {
    window
        .iter()
        .filter_map(|snapshot| Some(constraint(snapshot, resource)?.1))
        .collect()
}

/// The device that limits new work, and the percent of it in use.
fn constraint(snapshot: &Snapshot, resource: Resource) -> Option<(&ComponentId, f64)> {
    let (kind, metric) = metric_for(resource)?;
    let capacity = |id| snapshot.value(id, Metric::Capacity).unwrap_or(0.0);
    snapshot
        .components_of(kind)
        .filter_map(|component| {
            let id = &component.id;
            let value = snapshot.value(id, metric)?;
            let percent = match metric {
                Metric::Used if capacity(id) > 0.0 => value / capacity(id) * 100.0,
                Metric::Used => return None,
                _ => value,
            };
            percent.is_finite().then(|| (id, percent.clamp(0.0, 100.0)))
        })
        .max_by(|(a, a_percent), (b, b_percent)| {
            // Demanding graphics work runs on the card with the most memory of its own, however
            // busy an integrated processor is drawing the desktop.
            let by_size = match kind {
                ComponentKind::Gpu => capacity(a).total_cmp(&capacity(b)),
                _ => Ordering::Equal,
            };
            by_size.then(a_percent.total_cmp(b_percent))
        })
}

/// Nearest-rank percentile of sorted, non-empty values.
fn percentile(sorted: &[f64], percent: usize) -> f64 {
    let rank = (sorted.len() * percent).div_ceil(100).max(1);
    sorted[rank - 1]
}

#[cfg(test)]
mod tests {
    use super::percentile;

    #[test]
    fn percentile_uses_nearest_rank() {
        let values: Vec<f64> = (1..=10).map(f64::from).collect();
        assert_eq!(percentile(&values, 90), 9.0);
        assert_eq!(percentile(&values, 100), 10.0);
        assert_eq!(percentile(&[4.0], 90), 4.0);
    }
}
