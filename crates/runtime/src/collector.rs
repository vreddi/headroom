use headroom_connectors::Connector;
use headroom_telemetry::{Gap, Snapshot, TimestampMs};

/// Merges every connector into one snapshot. One failing connector never prevents the
/// others from reporting.
pub(crate) fn collect(connectors: &mut [Box<dyn Connector>], now: TimestampMs) -> Snapshot {
    let mut snapshot = Snapshot {
        captured_at: now,
        ..Snapshot::default()
    };
    for connector in connectors {
        match connector.sample() {
            Ok(sample) => {
                snapshot.components.extend(sample.components);
                // A non-finite reading can't be serialized, stored or compared.
                snapshot.measurements.extend(
                    sample
                        .measurements
                        .into_iter()
                        .filter(|m| m.value.is_finite()),
                );
                snapshot.gaps.extend(sample.gaps);
            }
            Err(error) => {
                tracing::warn!(connector = connector.name(), %error, "connector failed");
                snapshot
                    .gaps
                    .extend(connector.provides().iter().map(|&(kind, metric)| Gap {
                        kind,
                        metric,
                        reason: format!("The source for this reading failed: {error}."),
                    }));
            }
        }
    }
    snapshot
}

#[cfg(test)]
mod tests {
    use headroom_connectors::{ConnectorError, Sample};
    use headroom_telemetry::{ComponentId, ComponentKind, Measurement, Metric};

    use super::*;

    struct Fake(Result<f64, &'static str>);

    impl Connector for Fake {
        fn name(&self) -> &'static str {
            "fake"
        }

        fn provides(&self) -> &'static [(ComponentKind, Metric)] {
            &[(ComponentKind::Gpu, Metric::Utilization)]
        }

        fn sample(&mut self) -> Result<Sample, ConnectorError> {
            let value = self.0.map_err(|e| ConnectorError(e.to_owned()))?;
            Ok(Sample {
                measurements: vec![Measurement {
                    component: ComponentId::new("gpu"),
                    metric: Metric::Utilization,
                    value,
                }],
                ..Sample::default()
            })
        }
    }

    #[test]
    fn a_failing_connector_becomes_a_gap_and_the_rest_still_report() {
        let mut connectors: Vec<Box<dyn Connector>> = vec![
            Box::new(Fake(Err("driver missing"))),
            Box::new(Fake(Ok(12.0))),
        ];
        let snapshot = collect(&mut connectors, 5);
        assert_eq!(snapshot.captured_at, 5);
        assert_eq!(snapshot.measurements.len(), 1);
        assert_eq!(
            snapshot.gaps[0].reason,
            "The source for this reading failed: driver missing."
        );
    }

    #[test]
    fn non_finite_readings_are_dropped() {
        let mut connectors: Vec<Box<dyn Connector>> = vec![Box::new(Fake(Ok(f64::NAN)))];
        assert!(collect(&mut connectors, 0).measurements.is_empty());
    }
}
