//! Normalized telemetry contracts.
//!
//! Connectors translate platform-specific readings into these types; every other layer
//! depends only on them. Nothing here interprets a value.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Milliseconds since the Unix epoch, UTC.
pub type TimestampMs = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ComponentKind {
    Cpu,
    CpuCore,
    Gpu,
    Memory,
    Storage,
}

/// What was measured. The unit is part of the definition, so a value never travels
/// without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Metric {
    /// Percent of capacity busy, 0-100.
    Utilization,
    /// Bytes in use.
    Used,
    /// Total bytes.
    Capacity,
    /// Degrees Celsius.
    Temperature,
    /// Percent of rated endurance consumed. May exceed 100.
    Wear,
}

impl Metric {
    /// Stable identifier used in persisted history. Never change an existing value.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Utilization => "utilization",
            Self::Used => "used",
            Self::Capacity => "capacity",
            Self::Temperature => "temperature",
            Self::Wear => "wear",
        }
    }
}

/// Identifies a component within one computer, for example `cpu` or `storage:C:\`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ComponentId(pub String);

impl ComponentId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Component {
    pub id: ComponentId,
    pub kind: ComponentKind,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Measurement {
    pub component: ComponentId,
    pub metric: Metric,
    pub value: f64,
}

/// A reading Headroom tried to take and could not. A gap is never replaced by a zero or
/// an estimate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Gap {
    pub kind: ComponentKind,
    pub metric: Metric,
    /// Plain-language reason, suitable for showing to a user.
    pub reason: String,
}

/// Everything observed at one instant, merged across connectors.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Snapshot {
    #[ts(type = "number")]
    pub captured_at: TimestampMs,
    pub components: Vec<Component>,
    pub measurements: Vec<Measurement>,
    pub gaps: Vec<Gap>,
}

impl Snapshot {
    pub fn components_of(&self, kind: ComponentKind) -> impl Iterator<Item = &Component> {
        self.components.iter().filter(move |c| c.kind == kind)
    }

    pub fn value(&self, component: &ComponentId, metric: Metric) -> Option<f64> {
        self.measurements
            .iter()
            .find(|m| m.metric == metric && m.component == *component)
            .map(|m| m.value)
    }

    pub fn gap(&self, kind: ComponentKind, metric: Metric) -> Option<&Gap> {
        self.gaps
            .iter()
            .find(|g| g.kind == kind && g.metric == metric)
    }
}
