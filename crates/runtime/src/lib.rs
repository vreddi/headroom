//! Telemetry orchestration and the application services built on it.
//!
//! Knows nothing about windows, webviews or Tauri, so it can be tested directly and
//! reused by another shell.

mod collector;
mod engine;
mod monitor;
mod rollup;
#[cfg(test)]
mod scenarios;

pub use engine::Overview;
pub use monitor::{Monitor, SAMPLE_INTERVAL};
