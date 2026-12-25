//! Local telemetry history in SQLite.
//!
//! Raw samples are never written. The runtime aggregates them into one-minute rollups,
//! which are compacted into hourly rollups and then expire, so the database reaches a
//! fixed size instead of growing forever. See `docs/adr/0004-telemetry-retention.md`.

use std::path::Path;

use headroom_telemetry::{ComponentId, Metric, TimestampMs};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use ts_rs::TS;

pub const MINUTE_MS: i64 = 60_000;
pub const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;

pub const MINUTE_RETENTION_MS: i64 = 7 * DAY_MS;
pub const HOUR_RETENTION_MS: i64 = 400 * DAY_MS;

/// Each entry upgrades the schema by one version. Append only.
const MIGRATIONS: &[&str] = &[include_str!("schema.sql")];

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("history database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("history was created by a newer version of Headroom (schema {found})")]
    NewerSchema { found: i64 },
}

/// Summary of one metric over one minute or hour.
#[derive(Debug, Clone, PartialEq)]
pub struct Rollup {
    pub component: ComponentId,
    pub metric: Metric,
    pub start: TimestampMs,
    pub min: f64,
    pub mean: f64,
    pub max: f64,
    pub samples: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryPoint {
    #[ts(type = "number")]
    pub start: TimestampMs,
    pub min: f64,
    pub mean: f64,
    pub max: f64,
}

/// Points exist only for periods that were observed. Consumers must show the holes.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct History {
    #[ts(type = "number")]
    pub from: TimestampMs,
    #[ts(type = "number")]
    pub to: TimestampMs,
    /// Width of each point's period in milliseconds.
    #[ts(type = "number")]
    pub resolution: i64,
    pub points: Vec<HistoryPoint>,
}

pub struct Store {
    connection: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.busy_timeout(std::time::Duration::from_secs(2))?;
        Self::initialize(connection)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::initialize(Connection::open_in_memory()?)
    }

    fn initialize(mut connection: Connection) -> Result<Self, StoreError> {
        connection.pragma_update(None, "foreign_keys", true)?;
        let transaction =
            connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let version: i64 =
            transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let pending = usize::try_from(version)
            .ok()
            .and_then(|applied| MIGRATIONS.get(applied..))
            .ok_or(StoreError::NewerSchema { found: version })?;
        for migration in pending {
            transaction.execute_batch(migration)?;
        }
        transaction.pragma_update(None, "user_version", MIGRATIONS.len() as i64)?;
        transaction.commit()?;
        Ok(Self { connection })
    }

    pub fn record_minutes(&mut self, rollups: &[Rollup]) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        {
            let mut series = transaction.prepare_cached(
                "INSERT INTO series (component, metric) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
            )?;
            let mut minute = transaction.prepare_cached(
                "INSERT OR REPLACE INTO rollup_minute (series_id, start_ms, min, mean, max, samples)
                 SELECT id, ?3, ?4, ?5, ?6, ?7 FROM series WHERE component = ?1 AND metric = ?2",
            )?;
            for r in rollups {
                let (component, metric) = (r.component.as_str(), r.metric.key());
                series.execute(params![component, metric])?;
                minute.execute(params![
                    component, metric, r.start, r.min, r.mean, r.max, r.samples
                ])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Fold completed hours into hourly rollups, then drop data past its retention.
    ///
    /// Safe to repeat. Expiry works on whole hours, so an hour is never re-aggregated
    /// from only part of its minutes.
    pub fn compact(&mut self, now: TimestampMs) -> Result<(), StoreError> {
        let current_hour = floor_to(now, HOUR_MS);
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT OR REPLACE INTO rollup_hour (series_id, start_ms, min, mean, max, samples)
             SELECT series_id, start_ms - start_ms % ?2 AS hour,
                    MIN(min), SUM(mean * samples) / SUM(samples), MAX(max), SUM(samples)
             FROM rollup_minute
             WHERE start_ms < ?1
               AND start_ms >= (SELECT COALESCE(MAX(start_ms), 0) FROM rollup_hour)
             GROUP BY series_id, hour",
            params![current_hour, HOUR_MS],
        )?;
        transaction.execute(
            "DELETE FROM rollup_minute WHERE start_ms < ?1",
            [current_hour - MINUTE_RETENTION_MS],
        )?;
        transaction.execute(
            "DELETE FROM rollup_hour WHERE start_ms < ?1",
            [current_hour - HOUR_RETENTION_MS],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Spans up to a day use minutes; longer spans use completed hours.
    pub fn history(
        &self,
        component: &ComponentId,
        metric: Metric,
        from: TimestampMs,
        to: TimestampMs,
    ) -> Result<History, StoreError> {
        let (table, resolution) = if to - from <= DAY_MS {
            ("rollup_minute", MINUTE_MS)
        } else {
            ("rollup_hour", HOUR_MS)
        };
        let mut statement = self.connection.prepare_cached(&format!(
            "SELECT r.start_ms, r.min, r.mean, r.max
             FROM {table} r JOIN series s ON s.id = r.series_id
             WHERE s.component = ?1 AND s.metric = ?2 AND r.start_ms >= ?3 AND r.start_ms < ?4
             ORDER BY r.start_ms"
        ))?;
        let points = statement
            .query_map(params![component.as_str(), metric.key(), from, to], |row| {
                Ok(HistoryPoint {
                    start: row.get(0)?,
                    min: row.get(1)?,
                    mean: row.get(2)?,
                    max: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(History {
            from,
            to,
            resolution,
            points,
        })
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .connection
            .query_row("SELECT value FROM setting WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT OR REPLACE INTO setting (key, value) VALUES (?1, ?2)",
            [key, value],
        )?;
        Ok(())
    }
}

/// Start of the period of length `period` that contains `at`.
pub const fn floor_to(at: TimestampMs, period: i64) -> TimestampMs {
    at - at.rem_euclid(period)
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: i64 = 500_000 * HOUR_MS;

    fn cpu() -> ComponentId {
        ComponentId::new("cpu")
    }

    fn minute(start: i64, value: f64, samples: u32) -> Rollup {
        Rollup {
            component: cpu(),
            metric: Metric::Utilization,
            start,
            min: value - 1.0,
            mean: value,
            max: value + 1.0,
            samples,
        }
    }

    fn count(store: &Store, table: &str) -> i64 {
        store
            .connection
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn history_survives_reopening() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.sqlite3");
        Store::open(&path)
            .unwrap()
            .record_minutes(&[minute(START, 40.0, 30)])
            .unwrap();

        let history = Store::open(&path)
            .unwrap()
            .history(&cpu(), Metric::Utilization, START, START + HOUR_MS)
            .unwrap();
        assert_eq!(history.resolution, MINUTE_MS);
        assert_eq!(history.points.len(), 1);
        assert_eq!(history.points[0].mean, 40.0);
    }

    #[test]
    fn refuses_a_database_from_a_newer_version() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.sqlite3");
        let store = Store::open(&path).unwrap();
        store
            .connection
            .pragma_update(None, "user_version", 99)
            .unwrap();
        drop(store);
        assert!(matches!(
            Store::open(&path),
            Err(StoreError::NewerSchema { found: 99 })
        ));
    }

    #[test]
    fn hours_weight_minutes_by_sample_count_and_wait_for_completion() {
        let mut store = Store::open_in_memory().unwrap();
        store
            .record_minutes(&[
                minute(START, 10.0, 30),
                minute(START + MINUTE_MS, 70.0, 10),
                minute(START + HOUR_MS, 99.0, 30),
            ])
            .unwrap();
        store.compact(START + HOUR_MS + 5 * MINUTE_MS).unwrap();

        let history = store
            .history(&cpu(), Metric::Utilization, START, START + 2 * DAY_MS)
            .unwrap();
        assert_eq!(history.resolution, HOUR_MS);
        assert_eq!(history.points.len(), 1, "the hour in progress is excluded");
        assert_eq!(history.points[0].mean, 25.0);
        assert_eq!(history.points[0].min, 9.0);
        assert_eq!(history.points[0].max, 71.0);
    }

    #[test]
    fn expired_minutes_leave_their_hour_intact() {
        let mut store = Store::open_in_memory().unwrap();
        store
            .record_minutes(&[
                minute(START, 10.0, 30),
                minute(START + 59 * MINUTE_MS, 30.0, 30),
            ])
            .unwrap();
        // First compaction happens only after the minutes have already expired.
        let later = START + MINUTE_RETENTION_MS + 2 * HOUR_MS + 30 * MINUTE_MS;
        store.compact(later).unwrap();
        store.compact(later).unwrap();

        assert_eq!(count(&store, "rollup_minute"), 0);
        let history = store
            .history(&cpu(), Metric::Utilization, START, later)
            .unwrap();
        assert_eq!(history.points.len(), 1);
        assert_eq!(history.points[0].mean, 20.0);
    }

    #[test]
    fn hours_expire() {
        let mut store = Store::open_in_memory().unwrap();
        store.record_minutes(&[minute(START, 10.0, 30)]).unwrap();
        store.compact(START + HOUR_MS).unwrap();
        assert_eq!(count(&store, "rollup_hour"), 1);
        store
            .compact(START + HOUR_RETENTION_MS + 2 * HOUR_MS)
            .unwrap();
        assert_eq!(count(&store, "rollup_hour"), 0);
    }

    #[test]
    fn settings_round_trip() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.setting("k").unwrap(), None);
        store.set_setting("k", "a").unwrap();
        store.set_setting("k", "b").unwrap();
        assert_eq!(store.setting("k").unwrap().as_deref(), Some("b"));
    }
}
