//! Generates the simulated telemetry used by browser development and Playwright.
//!
//! Synthetic snapshots go through the real engine, so the frontend never carries a second
//! copy of the assessment rules. Running the tests rewrites the files; CI fails if the
//! committed versions are out of date.

use std::path::PathBuf;

use headroom_assessment::{WorkloadId, profiles};
use headroom_telemetry::{
    Component, ComponentId, ComponentKind, Gap, Measurement, Metric, Snapshot,
};
use serde::Serialize;

use crate::engine::Engine;

/// 2026-01-01T12:00:00Z
const NOW: i64 = 1_767_268_800_000;
const GIB: f64 = 1_073_741_824.0;
const THREADS: usize = 16;

struct Machine {
    cpu: f64,
    memory_used: f64,
    /// Load, and gigabytes of graphics memory in use. `None` when there is no card.
    graphics: Option<(f64, f64)>,
}

fn snapshot(at: i64, step: usize, machine: &Machine) -> Snapshot {
    // A small deterministic wobble so that threads are not identical.
    let wobble = |seed: usize| ((seed * 37 + step * 11) % 17) as f64 - 8.0;
    let mut snapshot = Snapshot {
        captured_at: at,
        gaps: vec![Gap {
            kind: ComponentKind::Cpu,
            metric: Metric::Temperature,
            reason: "Windows doesn't share processor temperature without a hardware sensor driver."
                .to_owned(),
        }],
        ..Snapshot::default()
    };
    let mut add = |id: &str, kind, name: &str, values: &[(Metric, f64)]| {
        snapshot.components.push(Component {
            id: ComponentId::new(id),
            kind,
            name: name.to_owned(),
        });
        for &(metric, value) in values {
            snapshot.measurements.push(Measurement {
                component: ComponentId::new(id),
                metric,
                value,
            });
        }
    };
    add(
        "cpu",
        ComponentKind::Cpu,
        "Simulated 8-core processor",
        &[(
            Metric::Utilization,
            (machine.cpu + wobble(0) / 4.0).clamp(0.0, 100.0),
        )],
    );
    for thread in 0..THREADS {
        add(
            &format!("cpu:{thread}"),
            ComponentKind::CpuCore,
            &format!("Thread {thread}"),
            &[(
                Metric::Utilization,
                (machine.cpu + wobble(thread + 1)).clamp(0.0, 100.0),
            )],
        );
    }
    add(
        "memory",
        ComponentKind::Memory,
        "Memory",
        &[
            (Metric::Capacity, 32.0 * GIB),
            (Metric::Used, machine.memory_used * GIB),
        ],
    );
    add(
        "storage:C:\\",
        ComponentKind::Storage,
        "C:\\",
        &[
            (Metric::Capacity, 1000.0 * GIB),
            (Metric::Used, 412.0 * GIB),
        ],
    );
    if let Some((load, used)) = machine.graphics {
        add(
            "gpu:simulated",
            ComponentKind::Gpu,
            "Simulated graphics card",
            &[
                (
                    Metric::Utilization,
                    (load + wobble(3) / 4.0).clamp(0.0, 100.0),
                ),
                (Metric::Capacity, 16.0 * GIB),
                (Metric::Used, used * GIB),
                (Metric::Temperature, 48.0),
            ],
        );
    } else {
        for metric in [Metric::Utilization, Metric::Used, Metric::Temperature] {
            snapshot.gaps.push(Gap {
                kind: ComponentKind::Gpu,
                metric,
                reason: "No graphics processor was found.".to_owned(),
            });
        }
    }
    snapshot
}

fn write(name: &str, value: &impl Serialize) {
    let directory =
        PathBuf::from(std::env::var("HEADROOM_SCENARIO_DIR").expect("set by .cargo/config.toml"));
    std::fs::create_dir_all(&directory).unwrap();
    let json = serde_json::to_string_pretty(value).unwrap();
    std::fs::write(directory.join(format!("{name}.json")), json + "\n").unwrap();
}

fn export(name: &str, samples: usize, machine: &Machine, active: Vec<WorkloadId>) {
    let mut engine = Engine::default();
    engine.set_active(active);
    for step in 0..samples {
        let at = NOW - ((samples - 1 - step) as i64) * 1_000;
        engine.ingest(snapshot(at, step, machine));
    }
    write(name, &engine.overview().unwrap());
}

#[test]
fn export_scenarios() {
    use WorkloadId::*;
    export(
        "light",
        60,
        &Machine {
            cpu: 14.0,
            memory_used: 11.5,
            graphics: Some((9.0, 3.1)),
        },
        vec![],
    );
    export(
        "starting",
        4,
        &Machine {
            cpu: 14.0,
            memory_used: 11.5,
            graphics: Some((9.0, 3.1)),
        },
        vec![],
    );
    export(
        "contended",
        60,
        &Machine {
            cpu: 71.0,
            memory_used: 28.4,
            graphics: Some((38.0, 9.4)),
        },
        vec![GameDevelopment, AgenticCoding],
    );
    export(
        "unmeasured",
        60,
        &Machine {
            cpu: 22.0,
            memory_used: 14.0,
            graphics: None,
        },
        vec![Gaming],
    );
    write("profiles", &profiles());
}
