use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use headroom_assessment::WorkloadId;
use headroom_connectors::Connector;
use headroom_storage::{HOUR_MS, History, Rollup, Store, StoreError, floor_to};
use headroom_telemetry::{ComponentId, Metric, TimestampMs};

use crate::collector::collect;
use crate::engine::{Engine, Overview};
use crate::rollup::MinuteAggregator;

/// Frequent enough to feel live, slow enough that monitoring doesn't load the computer.
pub const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

const ACTIVE_WORKLOADS: &str = "active_workloads";

/// The running application service. Dropping it stops collection and saves the minute in
/// progress.
pub struct Monitor {
    shared: Arc<Shared>,
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

struct Shared {
    engine: Mutex<Engine>,
    /// `None` when history couldn't be opened. Lock after `engine`, never before.
    store: Mutex<Option<Store>>,
}

impl Monitor {
    /// Start collecting on a background thread. Failing to open `store` disables history
    /// but not live monitoring.
    pub fn start(
        mut connectors: Vec<Box<dyn Connector>>,
        store: Result<Store, StoreError>,
        interval: Duration,
        on_update: impl Fn(&Overview) + Send + 'static,
    ) -> std::io::Result<Self> {
        let mut engine = Engine::default();
        let store = match store {
            Ok(store) => {
                engine.set_active(load_workloads(&store));
                Some(store)
            }
            Err(error) => {
                record_failure(&mut engine, &error);
                None
            }
        };
        let shared = Arc::new(Shared {
            engine: Mutex::new(engine),
            store: Mutex::new(store),
        });

        let (stop, stopped) = mpsc::channel();
        let worker = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("telemetry".to_owned())
            .spawn(move || {
                let mut minutes = MinuteAggregator::default();
                let mut compacted_hour = 0;
                while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(interval) {
                    let snapshot = collect(&mut connectors, now());
                    let hour = floor_to(snapshot.captured_at, HOUR_MS);
                    worker.save(
                        &minutes.add(&snapshot),
                        (hour != compacted_hour).then_some(hour),
                    );
                    compacted_hour = hour;

                    let overview = {
                        let mut engine = lock(&worker.engine);
                        engine.ingest(snapshot);
                        engine.overview()
                    };
                    if let Some(overview) = overview {
                        on_update(&overview);
                    }
                }
                worker.save(&minutes.flush(), None);
            })?;

        Ok(Self {
            shared,
            stop: Some(stop),
            thread: Some(thread),
        })
    }

    pub fn overview(&self) -> Option<Overview> {
        lock(&self.shared.engine).overview()
    }

    /// Change the selection, remember it, and reassess immediately.
    pub fn set_active_workloads(&self, workloads: Vec<WorkloadId>) -> Option<Overview> {
        let mut engine = lock(&self.shared.engine);
        engine.set_active(workloads);
        if let Some(store) = lock(&self.shared.store).as_ref()
            && let Ok(value) = serde_json::to_string(engine.active())
            && let Err(error) = store.set_setting(ACTIVE_WORKLOADS, &value)
        {
            record_failure(&mut engine, &error);
        }
        engine.overview()
    }

    /// History for the period of length `span` that ends now. `None` when history is
    /// unavailable.
    pub fn history(
        &self,
        component: &ComponentId,
        metric: Metric,
        span: Duration,
    ) -> Result<Option<History>, StoreError> {
        let to = now();
        let span = i64::try_from(span.as_millis()).unwrap_or(i64::MAX);
        lock(&self.shared.store)
            .as_ref()
            .map(|store| store.history(component, metric, to.saturating_sub(span), to))
            .transpose()
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("the telemetry thread panicked");
        }
    }
}

impl Shared {
    fn save(&self, rollups: &[Rollup], compact_at: Option<TimestampMs>) {
        if rollups.is_empty() && compact_at.is_none() {
            return;
        }
        let result = {
            let mut store = lock(&self.store);
            let Some(store) = store.as_mut() else { return };
            store
                .record_minutes(rollups)
                .and_then(|()| compact_at.map_or(Ok(()), |at| store.compact(at)))
        };
        let mut engine = lock(&self.engine);
        match result {
            Ok(()) => engine.history_error = None,
            Err(error) => record_failure(&mut engine, &error),
        }
    }
}

fn record_failure(engine: &mut Engine, error: &StoreError) {
    tracing::error!(%error, "history is not being saved");
    engine.history_error = Some(error.to_string());
}

fn load_workloads(store: &Store) -> Vec<WorkloadId> {
    let saved = store.setting(ACTIVE_WORKLOADS).unwrap_or_else(|error| {
        tracing::warn!(%error, "could not read the saved workloads");
        None
    });
    saved
        .and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_default()
}

/// Every critical section leaves its data valid, so a poisoned lock is safe to reuse.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now() -> TimestampMs {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use headroom_connectors::SystemConnector;

    use super::*;

    const FAST: Duration = Duration::from_millis(250);

    fn start(store: Result<Store, StoreError>) -> (Monitor, mpsc::Receiver<Overview>) {
        let (sender, receiver) = mpsc::channel();
        let monitor = Monitor::start(
            vec![Box::new(SystemConnector::default())],
            store,
            FAST,
            move |overview| drop(sender.send(overview.clone())),
        )
        .unwrap();
        (monitor, receiver)
    }

    #[test]
    fn real_telemetry_reaches_history_and_the_selection_is_remembered() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.sqlite3");
        let (monitor, updates) = start(Store::open(&path));
        let first = updates.recv_timeout(Duration::from_secs(20)).unwrap();
        assert_eq!(first.history_error, None);
        let updated = monitor
            .set_active_workloads(vec![WorkloadId::AgenticCoding])
            .unwrap();
        assert_eq!(updated.active_workloads, [WorkloadId::AgenticCoding]);
        drop(monitor);

        let (monitor, _updates) = start(Store::open(&path));
        let history = monitor
            .history(
                &ComponentId::new("memory"),
                Metric::Used,
                Duration::from_secs(3_600),
            )
            .unwrap()
            .unwrap();
        assert!(
            !history.points.is_empty(),
            "the minute in progress was saved"
        );
        assert_eq!(
            lock(&monitor.shared.engine).active(),
            [WorkloadId::AgenticCoding]
        );
    }

    #[test]
    fn live_monitoring_continues_without_history() {
        let (monitor, updates) = start(Err(StoreError::NewerSchema { found: 9 }));
        let overview = updates.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(overview.history_error.is_some());
        assert!(!overview.snapshot.measurements.is_empty());
        let history = monitor.history(&ComponentId::new("cpu"), Metric::Utilization, FAST);
        assert!(history.unwrap().is_none());
    }
}
