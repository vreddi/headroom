//! Platform and hardware connectors.
//!
//! This is the only crate allowed to know which operating system or vendor library a
//! reading came from.

mod graphics;
mod system;

use headroom_telemetry::{Component, ComponentId, ComponentKind, Gap, Measurement, Metric};

pub use graphics::GraphicsConnector;
pub use system::SystemConnector;

/// One connector's contribution to a snapshot.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sample {
    pub components: Vec<Component>,
    pub measurements: Vec<Measurement>,
    pub gaps: Vec<Gap>,
}

impl Sample {
    fn push_component(&mut self, id: &ComponentId, kind: ComponentKind, name: &str) {
        self.components.push(Component {
            id: id.clone(),
            kind,
            name: name.to_owned(),
        });
    }

    fn push(&mut self, component: &ComponentId, metric: Metric, value: f64) {
        self.measurements.push(Measurement {
            component: component.clone(),
            metric,
            value,
        });
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ConnectorError(pub String);

/// A source of telemetry. Connectors run on the collection thread, so `sample` should
/// return promptly and cache anything expensive.
pub trait Connector: Send {
    fn name(&self) -> &'static str;

    /// Readings this source is responsible for. If the source fails, each of these is
    /// reported as a gap so the interface can say what went missing.
    fn provides(&self) -> &'static [(ComponentKind, Metric)];

    /// Report what can be read now. Return a [`Gap`] for an individual reading that is
    /// unavailable, and an error only when the whole source failed.
    fn sample(&mut self) -> Result<Sample, ConnectorError>;
}
