use std::collections::VecDeque;

use headroom_assessment::{Assessment, Contention, WINDOW_MS, WorkloadId, assess};
use headroom_telemetry::Snapshot;
use serde::Serialize;
use ts_rs::TS;

/// Everything the main view needs, produced after each sample.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Overview {
    pub snapshot: Snapshot,
    pub assessments: Vec<Assessment>,
    pub contention: Vec<Contention>,
    pub active_workloads: Vec<WorkloadId>,
    /// Set when history isn't being saved. Live readings are unaffected.
    pub history_error: Option<String>,
}

/// Holds the recent window and the user's selection. Has no clock, threads or I/O.
#[derive(Default)]
pub(crate) struct Engine {
    window: VecDeque<Snapshot>,
    active: Vec<WorkloadId>,
    pub history_error: Option<String>,
}

impl Engine {
    pub fn ingest(&mut self, snapshot: Snapshot) {
        let now = snapshot.captured_at;
        // The second condition discards readings from the future after a clock change.
        self.window
            .retain(|s| s.captured_at > now - WINDOW_MS && s.captured_at <= now);
        self.window.push_back(snapshot);
    }

    pub fn set_active(&mut self, mut workloads: Vec<WorkloadId>) {
        workloads.sort_unstable();
        workloads.dedup();
        self.active = workloads;
    }

    pub fn active(&self) -> &[WorkloadId] {
        &self.active
    }

    /// `None` until the first sample arrives.
    pub fn overview(&mut self) -> Option<Overview> {
        let window = self.window.make_contiguous();
        let snapshot = window.last()?.clone();
        let report = assess(window, &self.active);
        Some(Overview {
            snapshot,
            assessments: report.assessments,
            contention: report.contention,
            active_workloads: self.active.clone(),
            history_error: self.history_error.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(captured_at: i64) -> Snapshot {
        Snapshot {
            captured_at,
            ..Snapshot::default()
        }
    }

    #[test]
    fn readings_from_before_sleep_or_a_clock_change_are_dropped() {
        let mut engine = Engine::default();
        assert!(engine.overview().is_none());
        engine.ingest(at(0));
        engine.ingest(at(2_000));
        assert_eq!(engine.window.len(), 2);
        engine.ingest(at(WINDOW_MS + 1_000));
        assert_eq!(engine.window.len(), 2);
        engine.ingest(at(500));
        assert_eq!(engine.window.len(), 1);
    }

    #[test]
    fn selection_is_ordered_and_unique() {
        let mut engine = Engine::default();
        engine.set_active(vec![
            WorkloadId::Rendering,
            WorkloadId::Gaming,
            WorkloadId::Rendering,
        ]);
        assert_eq!(engine.active(), [WorkloadId::Gaming, WorkloadId::Rendering]);
    }
}
