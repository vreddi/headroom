use serde::Serialize;
use ts_rs::TS;

use crate::{Demand, Evidence, Resource, WorkloadId, WorkloadProfile, join};

/// How close a resource is to running out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Pressure {
    /// At least 40% free.
    Clear,
    /// 15% to 40% free.
    Building,
    /// Less than 15% free.
    Tight,
}

impl Pressure {
    pub fn from_free(percent: f64) -> Self {
        if percent < 15.0 {
            Self::Tight
        } else if percent < 40.0 {
            Self::Building
        } else {
            Self::Clear
        }
    }
}

/// Selected workloads that compete for the same resource.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Contention {
    pub resource: Resource,
    pub workloads: Vec<WorkloadId>,
    /// Current pressure, or `None` when the resource isn't measured.
    pub pressure: Option<Pressure>,
    pub explanation: String,
}

/// A resource is contended when at least two workloads demand it and it is critical to
/// one of them. Workloads are never averaged: sharing makes each one worse off.
pub(crate) fn find(profiles: &[WorkloadProfile], evidence: &[Evidence]) -> Vec<Contention> {
    Resource::ALL
        .into_iter()
        .filter_map(|resource| {
            let sharing: Vec<_> = profiles
                .iter()
                .filter(|p| p.demand_for(resource).is_some())
                .collect();
            let critical = sharing
                .iter()
                .any(|p| p.demand_for(resource) == Some(Demand::Critical));
            if sharing.len() < 2 || !critical {
                return None;
            }
            let observed = evidence.iter().find(|e| e.resource == resource);
            let pressure = observed.map(|e| e.pressure);
            let names: Vec<_> = sharing.iter().map(|p| p.name).collect();
            Some(Contention {
                resource,
                workloads: sharing.iter().map(|p| p.id).collect(),
                pressure,
                explanation: explain(resource, &names, observed, pressure),
            })
        })
        .collect()
}

fn explain(
    resource: Resource,
    names: &[&str],
    observed: Option<&Evidence>,
    pressure: Option<Pressure>,
) -> String {
    let shared = format!("{} compete for {}.", join(names), resource.phrase());
    let (Some(observed), Some(pressure)) = (observed, pressure) else {
        return format!("{shared} Headroom can't measure how much is free yet.");
    };
    let free = observed.free_percent.round();
    let outlook = match pressure {
        Pressure::Clear => format!("There's no shortage now, with {free}% free."),
        Pressure::Building => {
            format!("With {free}% free, starting more of this work may slow everything down.")
        }
        Pressure::Tight => {
            format!(
                "Only {free}% is free, so starting more of this work is likely to cause slowdowns."
            )
        }
    };
    format!("{shared} {outlook}")
}
