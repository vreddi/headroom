use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use headroom_assessment::{WorkloadId, WorkloadProfile};
use headroom_runtime::{Monitor, Overview};
use headroom_storage::History;
use headroom_telemetry::{ComponentId, Metric};
use tauri::State;

pub struct MonitorState(Mutex<Option<Monitor>>);

impl MonitorState {
    pub fn new(monitor: Monitor) -> Self {
        Self(Mutex::new(Some(monitor)))
    }

    pub fn stop(&self) {
        drop(self.lock().take());
    }

    fn lock(&self) -> MutexGuard<'_, Option<Monitor>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

// Commands that touch the database are `async` so they run off the window's main thread.

#[tauri::command]
pub async fn get_overview(state: State<'_, MonitorState>) -> Result<Option<Overview>, String> {
    Ok(state.lock().as_ref().and_then(Monitor::overview))
}

#[tauri::command]
pub async fn get_history(
    state: State<'_, MonitorState>,
    component: ComponentId,
    metric: Metric,
    span_ms: u64,
) -> Result<Option<History>, String> {
    let monitor = state.lock();
    let Some(monitor) = monitor.as_ref() else {
        return Ok(None);
    };
    monitor
        .history(&component, metric, Duration::from_millis(span_ms))
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn list_workload_profiles() -> Vec<WorkloadProfile> {
    headroom_assessment::profiles()
}

#[tauri::command]
pub async fn set_active_workloads(
    state: State<'_, MonitorState>,
    workloads: Vec<WorkloadId>,
) -> Result<Option<Overview>, String> {
    Ok(state
        .lock()
        .as_ref()
        .and_then(|monitor| monitor.set_active_workloads(workloads)))
}
