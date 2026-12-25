//! Workload profiles: what each kind of work asks of a computer, and why.
//!
//! Demands are qualitative domain knowledge, not measurements. Adding numeric
//! expectations requires measured workload behavior; see `docs/methodology.md`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use Demand::{Critical, Significant};
use Resource::{Cpu, Gpu, GpuMemory, Memory, Storage};

/// Something workloads compete for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Resource {
    Cpu,
    Memory,
    Gpu,
    GpuMemory,
    /// Read and write throughput, not free space.
    Storage,
}

impl Resource {
    pub const ALL: [Self; 5] = [Cpu, Memory, Gpu, GpuMemory, Storage];

    pub const fn label(self) -> &'static str {
        match self {
            Cpu => "processor",
            Memory => "memory",
            Gpu => "graphics processor",
            GpuMemory => "graphics memory",
            Storage => "drive speed",
        }
    }

    /// The label with an article where English needs one.
    pub(crate) const fn phrase(self) -> &'static str {
        match self {
            Cpu => "the processor",
            Gpu => "the graphics processor",
            _ => self.label(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Demand {
    /// Shortage noticeably slows the workload.
    Significant,
    /// Shortage stops the workload from being usable.
    Critical,
}

/// Persisted in user settings. Never rename an existing variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WorkloadId {
    Gaming,
    GameDevelopment,
    SoftwareDevelopment,
    AgenticCoding,
    LocalInference,
    Rendering,
    VideoEditing,
    MusicProduction,
    Productivity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResourceDemand {
    pub resource: Resource,
    pub demand: Demand,
    /// How this resource becomes the bottleneck.
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WorkloadProfile {
    pub id: WorkloadId,
    pub name: &'static str,
    pub demands: Vec<ResourceDemand>,
}

impl WorkloadProfile {
    pub fn demand_for(&self, resource: Resource) -> Option<Demand> {
        self.demands
            .iter()
            .find(|d| d.resource == resource)
            .map(|d| d.demand)
    }
}

/// Every built-in profile, in display order.
pub fn profiles() -> Vec<WorkloadProfile> {
    use WorkloadId::*;
    vec![
        profile(
            Gaming,
            "Gaming",
            &[
                (
                    Gpu,
                    Critical,
                    "Frame rate usually follows the graphics processor.",
                ),
                (
                    GpuMemory,
                    Significant,
                    "High-resolution textures that don't fit cause stutter.",
                ),
                (
                    Cpu,
                    Significant,
                    "Simulation and draw calls limit high frame rates.",
                ),
                (
                    Memory,
                    Significant,
                    "Large worlds stream assets through memory.",
                ),
            ],
        ),
        profile(
            GameDevelopment,
            "Game development",
            &[
                (
                    Cpu,
                    Critical,
                    "Shader and code compilation use every available core.",
                ),
                (
                    Memory,
                    Critical,
                    "Editors and parallel compile jobs each hold large working sets.",
                ),
                (
                    Gpu,
                    Significant,
                    "The editor viewport renders in real time.",
                ),
                (
                    GpuMemory,
                    Significant,
                    "Uncompressed source assets stay resident.",
                ),
                (
                    Storage,
                    Significant,
                    "Builds and asset imports read and write constantly.",
                ),
            ],
        ),
        profile(
            SoftwareDevelopment,
            "Software development",
            &[
                (Cpu, Critical, "Builds and test suites run in parallel."),
                (
                    Memory,
                    Significant,
                    "Language servers, containers and browsers add up.",
                ),
                (
                    Storage,
                    Significant,
                    "Dependency trees contain many small files.",
                ),
            ],
        ),
        profile(
            AgenticCoding,
            "Agentic AI coding",
            &[
                (
                    Memory,
                    Critical,
                    "Each agent brings its own tools, servers and builds.",
                ),
                (
                    Cpu,
                    Critical,
                    "Agents build and test at the same time as each other.",
                ),
                (
                    Storage,
                    Significant,
                    "Parallel checkouts multiply file activity.",
                ),
            ],
        ),
        profile(
            LocalInference,
            "Local AI inference",
            &[
                (
                    GpuMemory,
                    Critical,
                    "A model that doesn't fit runs many times slower.",
                ),
                (
                    Gpu,
                    Critical,
                    "Token generation runs on the graphics processor.",
                ),
                (
                    Memory,
                    Significant,
                    "Layers that don't fit on the graphics card spill here.",
                ),
            ],
        ),
        profile(
            Rendering,
            "3D modeling and rendering",
            &[
                (
                    Gpu,
                    Critical,
                    "Most modern renderers run on the graphics processor.",
                ),
                (
                    GpuMemory,
                    Critical,
                    "A scene has to fit to render at full speed.",
                ),
                (
                    Cpu,
                    Significant,
                    "Simulation and some renderers use every core.",
                ),
                (Memory, Significant, "Dense scenes hold large geometry."),
            ],
        ),
        profile(
            VideoEditing,
            "Video editing",
            &[
                (Gpu, Significant, "Effects and encoding are accelerated."),
                (Cpu, Significant, "Some formats decode on the processor."),
                (Memory, Significant, "Previews are cached in memory."),
                (
                    Storage,
                    Critical,
                    "High-bitrate footage has to stream without pauses.",
                ),
            ],
        ),
        profile(
            MusicProduction,
            "Music production",
            &[
                (
                    Cpu,
                    Critical,
                    "Audio must be processed before each buffer deadline.",
                ),
                (Memory, Significant, "Sampled instruments load into memory."),
            ],
        ),
        profile(
            Productivity,
            "General productivity",
            &[
                (
                    Memory,
                    Significant,
                    "Browser tabs and office apps stay open together.",
                ),
                (
                    Cpu,
                    Significant,
                    "Video calls and busy pages need short bursts.",
                ),
            ],
        ),
    ]
}

fn profile(
    id: WorkloadId,
    name: &'static str,
    demands: &[(Resource, Demand, &'static str)],
) -> WorkloadProfile {
    WorkloadProfile {
        id,
        name,
        demands: demands
            .iter()
            .map(|&(resource, demand, reason)| ResourceDemand {
                resource,
                demand,
                reason,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_are_unique_and_each_resource_is_listed_once() {
        let profiles = profiles();
        for (index, profile) in profiles.iter().enumerate() {
            assert!(profiles[index + 1..].iter().all(|p| p.id != profile.id));
            assert!(!profile.demands.is_empty());
            for (at, demand) in profile.demands.iter().enumerate() {
                assert!(
                    profile.demands[at + 1..]
                        .iter()
                        .all(|d| d.resource != demand.resource),
                    "{} lists {:?} twice",
                    profile.name,
                    demand.resource
                );
            }
        }
    }
}
