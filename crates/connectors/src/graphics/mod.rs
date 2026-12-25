//! Graphics processors: load, dedicated memory and temperature.

use headroom_telemetry::{ComponentId, ComponentKind, Gap, Metric};

use crate::{Connector, ConnectorError, Sample};

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;
#[cfg(windows)]
use windows::Sources;

/// Below this, dedicated memory is a small area set aside by an integrated processor that
/// really works from main memory. Calling it "graphics memory" would look alarmingly full.
const MIN_DEDICATED_BYTES: u64 = 1 << 30;

const METRICS: [Metric; 3] = [Metric::Utilization, Metric::Used, Metric::Temperature];

/// One graphics processor at one moment. `None` means the system didn't report it.
#[derive(Debug, Clone, PartialEq)]
struct Adapter {
    id: ComponentId,
    name: String,
    /// Load of the busiest engine, 0-100.
    utilization: Option<f64>,
    dedicated_used: Option<f64>,
    dedicated_capacity: u64,
    temperature: Option<f64>,
}

#[derive(Default)]
pub struct GraphicsConnector {
    sources: Option<Sources>,
}

impl Connector for GraphicsConnector {
    fn name(&self) -> &'static str {
        "graphics"
    }

    fn provides(&self) -> &'static [(ComponentKind, Metric)] {
        &[
            (ComponentKind::Gpu, Metric::Utilization),
            (ComponentKind::Gpu, Metric::Used),
            (ComponentKind::Gpu, Metric::Temperature),
        ]
    }

    fn sample(&mut self) -> Result<Sample, ConnectorError> {
        let sources = match &mut self.sources {
            Some(sources) => sources,
            closed => closed.insert(Sources::open()?),
        };
        Ok(to_sample(sources.read()?))
    }
}

/// Lists the adapter with the most memory of its own first.
fn to_sample(mut adapters: Vec<Adapter>) -> Sample {
    adapters.sort_by_key(|adapter| std::cmp::Reverse(adapter.dedicated_capacity));
    let mut sample = Sample::default();
    let found = !adapters.is_empty();
    for adapter in adapters {
        sample.push_component(&adapter.id, ComponentKind::Gpu, &adapter.name);
        if let Some(value) = adapter.utilization {
            sample.push(&adapter.id, Metric::Utilization, value);
        }
        if let Some(value) = adapter.temperature {
            sample.push(&adapter.id, Metric::Temperature, value);
        }
        if let Some(used) = adapter.dedicated_used
            && adapter.dedicated_capacity >= MIN_DEDICATED_BYTES
        {
            let capacity = adapter.dedicated_capacity as f64;
            sample.push(&adapter.id, Metric::Capacity, capacity);
            sample.push(&adapter.id, Metric::Used, used);
        }
    }
    for metric in METRICS {
        if !sample.measurements.iter().any(|m| m.metric == metric) {
            sample.gaps.push(Gap {
                kind: ComponentKind::Gpu,
                metric,
                reason: reason(found, metric).to_owned(),
            });
        }
    }
    sample
}

fn reason(found: bool, metric: Metric) -> &'static str {
    match metric {
        _ if !found => "No graphics processor was found.",
        Metric::Used => "This graphics processor shares the computer's main memory.",
        _ => "The graphics driver didn't report it.",
    }
}

/// Other systems have no source yet, which is reported as a failed one.
#[cfg(not(windows))]
struct Sources;

#[cfg(not(windows))]
impl Sources {
    fn open() -> Result<Self, ConnectorError> {
        Err(ConnectorError(
            "Headroom can only read graphics processors on Windows so far".to_owned(),
        ))
    }

    fn read(&mut self) -> Result<Vec<Adapter>, ConnectorError> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(dedicated_capacity: u64) -> Adapter {
        Adapter {
            id: ComponentId::new("gpu:test"),
            name: "Test".to_owned(),
            utilization: Some(12.0),
            dedicated_used: Some(400e6),
            dedicated_capacity,
            temperature: None,
        }
    }

    fn has(sample: &Sample, metric: Metric) -> bool {
        sample.measurements.iter().any(|m| m.metric == metric)
    }

    #[test]
    fn a_missing_temperature_is_a_gap_and_not_a_zero() {
        let sample = to_sample(vec![adapter(16 << 30)]);
        assert!(has(&sample, Metric::Used) && !has(&sample, Metric::Temperature));
        assert_eq!(sample.gaps.len(), 1);
        assert_eq!(sample.gaps[0].metric, Metric::Temperature);
    }

    #[test]
    fn an_integrated_processor_does_not_claim_its_own_memory() {
        let sample = to_sample(vec![adapter(512 << 20)]);
        assert!(!has(&sample, Metric::Used) && !has(&sample, Metric::Capacity));
        assert!(sample.gaps.iter().any(|g| g.reason.contains("shares")));

        // A second card with its own memory means nothing is missing.
        let sample = to_sample(vec![adapter(512 << 20), adapter(16 << 30)]);
        assert_eq!(sample.measurements[1].value, 16.0 * 1_073_741_824.0);
        assert!(sample.gaps.iter().all(|g| g.metric != Metric::Used));
    }

    #[test]
    fn a_computer_without_graphics_explains_every_reading() {
        assert_eq!(to_sample(Vec::new()).gaps.len(), METRICS.len());
    }
}
