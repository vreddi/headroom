use std::time::{Duration, Instant};

use headroom_telemetry::{ComponentId, ComponentKind, Gap, Metric};
use sysinfo::{CpuRefreshKind, DiskRefreshKind, Disks, MemoryRefreshKind, RefreshKind, System};

use crate::{Connector, ConnectorError, Sample};

/// Capacity changes slowly and enumerating volumes can wake sleeping drives.
const DISK_REFRESH_INTERVAL: Duration = Duration::from_secs(60);

/// Baseline telemetry available on every supported platform without elevated privileges.
///
/// Opens its sources on the first sample, and tries again on the next one if that fails.
#[derive(Default)]
pub struct SystemConnector {
    sources: Option<Sources>,
}

struct Sources {
    system: System,
    disks: Disks,
    disks_refreshed_at: Instant,
    #[cfg(not(windows))]
    sensors: sysinfo::Components,
}

impl Sources {
    /// Blocks briefly: CPU utilization is a difference between two readings, so a
    /// baseline is taken here to keep the first sample truthful.
    fn open() -> Result<Self, ConnectorError> {
        let mut system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_usage())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        )?;
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        system.refresh_cpu_usage();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        Ok(Self {
            system,
            disks: Disks::new_with_refreshed_list_specifics(disk_refresh())?,
            disks_refreshed_at: Instant::now(),
            #[cfg(not(windows))]
            sensors: sysinfo::Components::new_with_refreshed_list()?,
        })
    }

    fn sample(&mut self) -> Result<Sample, ConnectorError> {
        self.system.refresh_cpu_usage();
        self.system
            .refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        if self.disks_refreshed_at.elapsed() >= DISK_REFRESH_INTERVAL {
            self.disks.refresh_specifics(true, disk_refresh());
            self.disks_refreshed_at = Instant::now();
        }
        #[cfg(not(windows))]
        self.sensors.refresh(false);

        if self.system.cpus().is_empty() {
            return Err(ConnectorError(
                "the operating system reported no processors".to_owned(),
            ));
        }
        let mut sample = Sample::default();
        self.cpu(&mut sample);
        self.memory(&mut sample);
        self.storage(&mut sample);
        Ok(sample)
    }

    fn cpu(&self, sample: &mut Sample) {
        let name = self
            .system
            .cpus()
            .first()
            .map(|cpu| cpu.brand().trim())
            .filter(|brand| !brand.is_empty())
            .unwrap_or("Processor");
        let cpu = ComponentId::new("cpu");
        sample.push_component(&cpu, ComponentKind::Cpu, name);
        sample.push(
            &cpu,
            Metric::Utilization,
            self.system.global_cpu_usage().into(),
        );

        for (index, core) in self.system.cpus().iter().enumerate() {
            let id = ComponentId::new(format!("cpu:{index}"));
            sample.push_component(&id, ComponentKind::CpuCore, &format!("Thread {index}"));
            sample.push(&id, Metric::Utilization, core.usage().into());
        }

        match self.cpu_temperature() {
            Ok(celsius) => sample.push(&cpu, Metric::Temperature, celsius),
            Err(reason) => sample.gaps.push(Gap {
                kind: ComponentKind::Cpu,
                metric: Metric::Temperature,
                reason: reason.to_owned(),
            }),
        }
    }

    /// Windows has no unprivileged CPU temperature source. The ACPI thermal zone that
    /// sysinfo can read is a motherboard value, so reporting it as the CPU would mislead.
    #[cfg(windows)]
    fn cpu_temperature(&self) -> Result<f64, &'static str> {
        Err("Windows doesn't share processor temperature without a hardware sensor driver.")
    }

    #[cfg(not(windows))]
    fn cpu_temperature(&self) -> Result<f64, &'static str> {
        self.sensors
            .iter()
            .filter(|sensor| is_cpu_package_sensor(sensor.label()))
            .find_map(|sensor| sensor.temperature())
            .filter(|celsius| celsius.is_finite())
            .map(f64::from)
            .ok_or("This computer didn't report a processor temperature.")
    }

    fn memory(&self, sample: &mut Sample) {
        let total = self.system.total_memory();
        if total == 0 {
            sample.gaps.push(Gap {
                kind: ComponentKind::Memory,
                metric: Metric::Used,
                reason: "The operating system didn't report memory use.".to_owned(),
            });
            return;
        }
        // "Available" counts reclaimable cache as free, which is what a new workload can use.
        let used = total.saturating_sub(self.system.available_memory());
        let id = ComponentId::new("memory");
        sample.push_component(&id, ComponentKind::Memory, "Memory");
        sample.push(&id, Metric::Capacity, total as f64);
        sample.push(&id, Metric::Used, used as f64);
    }

    fn storage(&self, sample: &mut Sample) {
        for disk in &self.disks {
            let total = disk.total_space();
            let mount = disk.mount_point().to_string_lossy();
            let id = ComponentId::new(format!("storage:{mount}"));
            if total == 0 || sample.components.iter().any(|c| c.id == id) {
                continue;
            }
            sample.push_component(&id, ComponentKind::Storage, &mount);
            sample.push(&id, Metric::Capacity, total as f64);
            let used = total.saturating_sub(disk.available_space());
            sample.push(&id, Metric::Used, used as f64);
        }
    }
}

impl From<sysinfo::Error> for ConnectorError {
    fn from(error: sysinfo::Error) -> Self {
        Self(error.to_string())
    }
}

impl Connector for SystemConnector {
    fn name(&self) -> &'static str {
        "system"
    }

    fn provides(&self) -> &'static [(ComponentKind, Metric)] {
        &[
            (ComponentKind::Cpu, Metric::Utilization),
            (ComponentKind::Cpu, Metric::Temperature),
            (ComponentKind::Memory, Metric::Used),
            (ComponentKind::Storage, Metric::Used),
        ]
    }

    fn sample(&mut self) -> Result<Sample, ConnectorError> {
        let sources = match &mut self.sources {
            Some(sources) => sources,
            closed => closed.insert(Sources::open()?),
        };
        sources.sample()
    }
}

fn disk_refresh() -> DiskRefreshKind {
    DiskRefreshKind::nothing().with_storage()
}

/// Matches whole-package sensors only. Per-core, chipset and drive sensors are ignored
/// because a wrong label is worse than an honest gap.
#[cfg(any(not(windows), test))]
fn is_cpu_package_sensor(label: &str) -> bool {
    let label = label.to_ascii_lowercase();
    label.contains("tctl") || label.contains("package id") || label == "cpu proximity"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(sample: &Sample, id: &str, metric: Metric) -> Option<f64> {
        sample
            .measurements
            .iter()
            .find(|m| m.component.as_str() == id && m.metric == metric)
            .map(|m| m.value)
    }

    #[test]
    fn reads_plausible_values_from_this_computer() {
        let mut connector = SystemConnector::default();
        let sample = connector.sample().unwrap();

        let cpu = value(&sample, "cpu", Metric::Utilization).unwrap();
        assert!((0.0..=100.0).contains(&cpu), "cpu utilization {cpu}");

        let used = value(&sample, "memory", Metric::Used).unwrap();
        let capacity = value(&sample, "memory", Metric::Capacity).unwrap();
        assert!(used > 0.0 && used < capacity, "{used} of {capacity}");
    }

    #[test]
    fn cpu_temperature_is_either_measured_or_explained() {
        let sample = SystemConnector::default().sample().unwrap();
        let measured = value(&sample, "cpu", Metric::Temperature).is_some();
        let explained = sample
            .gaps
            .iter()
            .any(|g| g.kind == ComponentKind::Cpu && g.metric == Metric::Temperature);
        assert!(measured != explained);
    }

    #[test]
    fn only_package_sensors_count_as_cpu_temperature() {
        for label in ["k10temp Tctl", "coretemp Package id 0"] {
            assert!(is_cpu_package_sensor(label), "{label}");
        }
        for label in [
            "nvme Composite",
            "coretemp Core 3",
            "acpitz temp1",
            "amdgpu edge",
        ] {
            assert!(!is_cpu_package_sensor(label), "{label}");
        }
    }
}
