use headroom_telemetry::{
    Component, ComponentId, ComponentKind, Gap, Measurement, Metric, Snapshot,
};

use crate::*;

fn snapshot(cpu: f64, memory: f64) -> Snapshot {
    let component = |id: &str, kind| Component {
        id: ComponentId::new(id),
        kind,
        name: id.to_owned(),
    };
    let measurement = |id: &str, metric, value| Measurement {
        component: ComponentId::new(id),
        metric,
        value,
    };
    Snapshot {
        captured_at: 0,
        components: vec![
            component("cpu", ComponentKind::Cpu),
            component("memory", ComponentKind::Memory),
        ],
        measurements: vec![
            measurement("cpu", Metric::Utilization, cpu),
            measurement("memory", Metric::Used, memory),
            measurement("memory", Metric::Capacity, 100.0),
        ],
        gaps: vec![Gap {
            kind: ComponentKind::Cpu,
            metric: Metric::Temperature,
            reason: "No sensor.".to_owned(),
        }],
    }
}

fn steady(cpu: f64, memory: f64) -> Vec<Snapshot> {
    vec![snapshot(cpu, memory); 60]
}

fn dimension(report: &Report, dimension: Dimension) -> &Assessment {
    report
        .assessments
        .iter()
        .find(|a| a.dimension == dimension)
        .unwrap()
}

#[test]
fn headroom_is_set_by_the_tightest_resource_not_the_average() {
    let report = assess(&steady(10.0, 70.0), &[]);
    let headroom = dimension(&report, Dimension::Headroom);
    assert_eq!(
        headroom.outcome,
        Outcome::Scored {
            score: 30,
            confidence: Confidence::Low,
            limiting: Resource::Memory,
        }
    );
    assert_eq!(headroom.missing[0].what, "Graphics processor use");
}

#[test]
fn confidence_rises_when_everything_relevant_is_measured() {
    let report = assess(&steady(10.0, 20.0), &[WorkloadId::MusicProduction]);
    assert!(matches!(
        dimension(&report, Dimension::Headroom).outcome,
        Outcome::Scored {
            score: 80,
            confidence: Confidence::Medium,
            ..
        }
    ));
}

#[test]
fn a_single_spike_does_not_change_the_score() {
    let mut window = steady(10.0, 20.0);
    window[12] = snapshot(100.0, 20.0);
    let report = assess(&window, &[]);
    assert!(matches!(
        dimension(&report, Dimension::Headroom).outcome,
        Outcome::Scored { score: 80, .. }
    ));
}

#[test]
fn does_not_score_until_enough_readings_exist() {
    let window = vec![snapshot(10.0, 20.0); MIN_SAMPLES - 1];
    let report = assess(&window, &[]);
    let headroom = dimension(&report, Dimension::Headroom);
    assert_eq!(headroom.outcome, Outcome::Measuring);
    assert!(headroom.evidence.is_empty());
    assert_eq!(headroom.missing[0].why, "29 of 30 readings taken.");
}

#[test]
fn does_not_score_a_workload_whose_critical_resource_is_unmeasured() {
    let report = assess(&steady(10.0, 20.0), &[WorkloadId::Gaming]);
    let headroom = dimension(&report, Dimension::Headroom);
    assert_eq!(headroom.outcome, Outcome::InsufficientEvidence);
    assert_eq!(
        headroom.summary,
        "The work you selected depends on your graphics processor, which Headroom can't measure yet."
    );
    assert_eq!(
        headroom.evidence.len(),
        2,
        "what was measured is still shown"
    );
}

#[test]
fn hardware_health_ignores_selected_workloads() {
    let window = steady(95.0, 95.0);
    let idle = assess(&window, &[]);
    let busy = assess(&window, &[WorkloadId::GameDevelopment, WorkloadId::Gaming]);
    assert_eq!(
        dimension(&idle, Dimension::Health),
        dimension(&busy, Dimension::Health)
    );
}

#[test]
fn health_explains_each_missing_reading() {
    let report = assess(&steady(10.0, 20.0), &[]);
    let health = dimension(&report, Dimension::Health);
    assert_eq!(health.outcome, Outcome::InsufficientEvidence);
    assert_eq!(
        health.missing[0],
        MissingEvidence::new("Processor temperature", "No sensor.")
    );
    assert_eq!(health.missing.len(), 3);
}

#[test]
fn contention_needs_two_workloads_and_a_critical_demand() {
    let window = steady(10.0, 70.0);
    assert!(
        assess(&window, &[WorkloadId::AgenticCoding])
            .contention
            .is_empty()
    );

    // Both use memory, but it is critical to neither.
    let report = assess(
        &window,
        &[WorkloadId::Productivity, WorkloadId::VideoEditing],
    );
    assert!(report.contention.is_empty());

    let report = assess(
        &window,
        &[WorkloadId::AgenticCoding, WorkloadId::GameDevelopment],
    );
    let memory = report
        .contention
        .iter()
        .find(|c| c.resource == Resource::Memory)
        .unwrap();
    assert_eq!(memory.pressure, Some(Pressure::Building));
    assert_eq!(
        memory.explanation,
        "Game development and Agentic AI coding compete for memory. \
         With 30% free, starting more of this work may slow everything down."
    );
    let storage = report
        .contention
        .iter()
        .find(|c| c.resource == Resource::Storage);
    assert!(storage.is_none(), "drive speed is critical to neither");
}

#[test]
fn a_failed_source_is_not_reported_as_still_measuring() {
    let silent = vec![Snapshot::default(); 30];
    let report = assess(&silent, &[]);
    assert_eq!(
        dimension(&report, Dimension::Headroom).outcome,
        Outcome::InsufficientEvidence
    );
}

#[test]
fn an_empty_window_is_safe() {
    let report = assess(&[], &[WorkloadId::Gaming]);
    assert_eq!(report.assessments.len(), 4);
}

/// Adds a graphics processor. Integrated ones have no memory of their own.
fn with_gpu(mut snapshot: Snapshot, id: &str, load: f64, memory: Option<(f64, f64)>) -> Snapshot {
    let component = ComponentId::new(id);
    let mut push = |metric, value| {
        snapshot.measurements.push(Measurement {
            component: component.clone(),
            metric,
            value,
        });
    };
    push(Metric::Utilization, load);
    if let Some((used, capacity)) = memory {
        push(Metric::Used, used);
        push(Metric::Capacity, capacity);
    }
    snapshot.components.push(Component {
        id: component,
        kind: ComponentKind::Gpu,
        name: id.to_owned(),
    });
    snapshot
}

#[test]
fn graphics_work_is_judged_on_the_dedicated_card_not_the_busiest_one() {
    let one = with_gpu(snapshot(10.0, 20.0), "integrated", 95.0, None);
    let window = vec![with_gpu(one, "card", 40.0, Some((12.0, 16.0))); 60];
    let report = assess(&window, &[WorkloadId::LocalInference]);
    let headroom = dimension(&report, Dimension::Headroom);

    assert_eq!(
        headroom.outcome,
        Outcome::Scored {
            score: 25,
            confidence: Confidence::Medium,
            limiting: Resource::GpuMemory,
        }
    );
    let load = headroom
        .evidence
        .iter()
        .find(|e| e.resource == Resource::Gpu)
        .unwrap();
    assert_eq!((load.component.as_str(), load.used_percent), ("card", 40.0));
}

#[test]
fn an_integrated_processor_is_used_when_it_is_the_only_one() {
    let window = vec![with_gpu(snapshot(10.0, 20.0), "integrated", 70.0, None); 60];
    let report = assess(&window, &[WorkloadId::Gaming]);
    // Its missing graphics memory lowers confidence instead of blocking the score.
    assert!(matches!(
        dimension(&report, Dimension::Headroom).outcome,
        Outcome::Scored {
            score: 30,
            confidence: Confidence::Low,
            ..
        }
    ));
}
