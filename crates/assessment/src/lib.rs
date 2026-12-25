//! Turns telemetry into explained assessments.
//!
//! Pure functions: the same window of snapshots and the same workloads always give the
//! same result. The rules are documented in `docs/methodology.md`; change both together
//! and bump the methodology version.

mod contention;
mod evidence;
mod workload;

use headroom_telemetry::{ComponentKind, Metric, Snapshot};
use serde::Serialize;
use ts_rs::TS;

pub use contention::{Contention, Pressure};
pub use evidence::{Evidence, MIN_SAMPLES, MissingEvidence, WINDOW_MS};
pub use workload::{Demand, Resource, ResourceDemand, WorkloadId, WorkloadProfile, profiles};

use evidence::{missing_metric, missing_resource, observe};

pub const HEADROOM_METHODOLOGY: &str = "headroom/0.2";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Dimension {
    Capability,
    Health,
    Headroom,
    Stability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Confidence {
    /// A resource that matters here could not be measured.
    Low,
    /// Everything that matters was measured, over a short window.
    Medium,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "status", rename_all = "camelCase")]
#[ts(export)]
pub enum Outcome {
    Scored {
        /// 0-100.
        score: u8,
        confidence: Confidence,
        limiting: Resource,
    },
    /// Enough sources exist, but not enough readings yet.
    Measuring,
    InsufficientEvidence,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Assessment {
    pub dimension: Dimension,
    /// Name and version of the rules that produced a score. Absent when no scoring
    /// methodology exists for this dimension yet.
    pub methodology: Option<&'static str>,
    pub outcome: Outcome,
    /// Plain-language conclusion.
    pub summary: String,
    pub evidence: Vec<Evidence>,
    pub missing: Vec<MissingEvidence>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Report {
    pub assessments: Vec<Assessment>,
    pub contention: Vec<Contention>,
}

/// Assess a window of snapshots ordered oldest to newest.
pub fn assess(window: &[Snapshot], active: &[WorkloadId]) -> Report {
    let profiles: Vec<_> = profiles()
        .into_iter()
        .filter(|p| active.contains(&p.id))
        .collect();
    let evidence = observe(window);
    Report {
        assessments: vec![
            headroom(window, &profiles, &evidence),
            health(window),
            capability(),
            stability(),
        ],
        contention: contention::find(&profiles, &evidence),
    }
}

fn headroom(
    window: &[Snapshot],
    profiles: &[WorkloadProfile],
    evidence: &[Evidence],
) -> Assessment {
    let relevant = relevant_resources(profiles);
    let considered: Vec<Evidence> = evidence
        .iter()
        .filter(|e| relevant.iter().any(|(resource, _)| *resource == e.resource))
        .cloned()
        .collect();
    let unmeasured: Vec<(Resource, Demand)> = relevant
        .iter()
        .copied()
        .filter(|(resource, _)| !considered.iter().any(|e| e.resource == *resource))
        .collect();

    let blocking: Vec<Resource> = unmeasured
        .iter()
        .filter(|(_, demand)| *demand == Demand::Critical)
        .map(|(resource, _)| *resource)
        .collect();
    let tightest = considered
        .iter()
        .min_by(|a, b| a.free_percent.total_cmp(&b.free_percent));

    let (outcome, summary) = match tightest {
        _ if blocking.iter().any(|r| evidence::is_warming_up(window, *r)) => measuring(),
        None if window.len() < MIN_SAMPLES => measuring(),
        None => (
            Outcome::InsufficientEvidence,
            "Headroom isn't getting readings from this computer.".to_owned(),
        ),
        Some(_) if !blocking.is_empty() => {
            let blocking: Vec<_> = blocking.iter().map(|r| r.label()).collect();
            let blocking = join(&blocking);
            let summary = if profiles.is_empty() {
                format!("Headroom can't read your {blocking} right now.")
            } else {
                format!(
                    "The work you selected depends on your {blocking}, which Headroom can't measure yet."
                )
            };
            (Outcome::InsufficientEvidence, summary)
        }
        Some(tightest) => {
            let score = tightest.free_percent.round().clamp(0.0, 100.0) as u8;
            let pressure = tightest.pressure;
            let outcome = Outcome::Scored {
                score,
                confidence: if unmeasured.is_empty() {
                    Confidence::Medium
                } else {
                    Confidence::Low
                },
                limiting: tightest.resource,
            };
            let opening = match pressure {
                Pressure::Clear => "You have plenty of room for more.",
                Pressure::Building => "You have some room left.",
                Pressure::Tight => "You're close to the limit.",
            };
            let summary = format!(
                "{opening} Your {} is the tightest resource, with {score}% free.",
                tightest.resource.label()
            );
            (outcome, summary)
        }
    };

    Assessment {
        dimension: Dimension::Headroom,
        methodology: Some(HEADROOM_METHODOLOGY),
        outcome,
        summary,
        evidence: considered,
        missing: unmeasured
            .iter()
            .map(|(resource, _)| missing_resource(window, *resource))
            .collect(),
    }
}

fn measuring() -> (Outcome, String) {
    let summary = "Taking the first readings. This needs about 30 seconds.".to_owned();
    (Outcome::Measuring, summary)
}

/// The strongest demand on each resource across the selected workloads. Without a
/// selection, processor and memory are required and the graphics processor is expected.
fn relevant_resources(profiles: &[WorkloadProfile]) -> Vec<(Resource, Demand)> {
    if profiles.is_empty() {
        return vec![
            (Resource::Cpu, Demand::Critical),
            (Resource::Memory, Demand::Critical),
            (Resource::Gpu, Demand::Significant),
        ];
    }
    Resource::ALL
        .into_iter()
        .filter_map(|resource| {
            let demand = profiles
                .iter()
                .filter_map(|p| p.demand_for(resource))
                .max()?;
            Some((resource, demand))
        })
        .collect()
}

fn health(window: &[Snapshot]) -> Assessment {
    let required = [
        (
            ComponentKind::Cpu,
            Metric::Temperature,
            "Processor temperature",
        ),
        (
            ComponentKind::Gpu,
            Metric::Temperature,
            "Graphics temperature",
        ),
        (ComponentKind::Storage, Metric::Wear, "Drive wear"),
    ];
    let missing = required
        .into_iter()
        .filter_map(|(kind, metric, what)| missing_metric(window.last(), kind, metric, what))
        .collect();
    unscored(
        Dimension::Health,
        "Judging your hardware needs temperature and drive wear readings.",
        missing,
    )
}

fn capability() -> Assessment {
    unscored(
        Dimension::Capability,
        "Rating how powerful this computer is needs a benchmark.",
        vec![MissingEvidence::new(
            "Benchmark results",
            "Headroom doesn't run benchmarks yet.",
        )],
    )
}

fn stability() -> Assessment {
    unscored(
        Dimension::Stability,
        "Rating reliability needs a long run under heavy load.",
        vec![MissingEvidence::new(
            "Sustained load results",
            "Headroom doesn't run stress tests yet.",
        )],
    )
}

fn unscored(dimension: Dimension, summary: &str, missing: Vec<MissingEvidence>) -> Assessment {
    Assessment {
        dimension,
        methodology: None,
        outcome: Outcome::InsufficientEvidence,
        summary: summary.to_owned(),
        evidence: Vec::new(),
        missing,
    }
}

/// "a", "a and b", "a, b and c".
fn join(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

#[cfg(test)]
mod tests;
