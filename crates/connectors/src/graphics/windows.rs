//! The sources Task Manager uses, so the numbers agree with it for every vendor:
//!
//! - DXGI lists adapters and their dedicated memory.
//! - Performance counters give engine load and memory use across all processes.
//! - The display kernel interface (D3DKMT) gives location and temperature.
//!
//! None of them needs administrator rights or a vendor library.

use std::collections::HashMap;
use std::ffi::c_void;
use std::time::Duration;

use headroom_telemetry::ComponentId;
use windows::Wdk::Graphics::Direct3D::{
    D3DKMT_ADAPTER_PERFDATA, D3DKMT_ADAPTERADDRESS, D3DKMT_CLOSEADAPTER,
    D3DKMT_OPENADAPTERFROMLUID, D3DKMT_QUERYADAPTERINFO, D3DKMTCloseAdapter,
    D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo, KMTQAITYPE_ADAPTERADDRESS,
    KMTQAITYPE_ADAPTERPERFDATA, KMTQUERYADAPTERINFOTYPE,
};
use windows::Win32::Foundation::{ERROR_SUCCESS, LUID};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
};
use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery,
    PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::core::{PCWSTR, w};

use super::Adapter;
use crate::ConnectorError;

/// Load is a rate, so it needs two collections some time apart.
const BASELINE: Duration = Duration::from_millis(250);

/// Identifies an adapter until the computer restarts.
type Luid = (u32, u32);

pub(super) struct Sources {
    factory: IDXGIFactory1,
    adapters: Vec<Known>,
    counters: Counters,
}

/// What doesn't change while an adapter is present.
struct Known {
    luid: Luid,
    id: ComponentId,
    name: String,
    dedicated_capacity: u64,
}

// SAFETY: DXGI factories are free-threaded and PDH handles aren't tied to a thread.
// `Sources` is moved to the telemetry thread and used only there, never shared.
unsafe impl Send for Sources {}

impl Sources {
    pub fn open() -> Result<Self, ConnectorError> {
        let factory = create_factory()?;
        let counters = Counters::open()?;
        std::thread::sleep(BASELINE);
        Ok(Self {
            adapters: list_adapters(&factory),
            factory,
            counters,
        })
    }

    pub fn read(&mut self) -> Result<Vec<Adapter>, ConnectorError> {
        // SAFETY: `factory` is a live COM object.
        let is_current = unsafe { self.factory.IsCurrent() }.as_bool();
        if !is_current {
            // An adapter was added, removed or had its driver updated.
            self.factory = create_factory()?;
            self.adapters = list_adapters(&self.factory);
        }

        self.counters.collect()?;
        let load = self.counters.read(self.counters.load).map(busiest_engine);
        let memory = self.counters.read(self.counters.memory).map(memory_use);
        Ok(self
            .adapters
            .iter()
            .map(|known| Adapter {
                id: known.id.clone(),
                name: known.name.clone(),
                // The counter lists every process using an adapter. When the list was read
                // and an adapter isn't in it, nothing is running there.
                utilization: load
                    .as_ref()
                    .map(|load| load.get(&known.luid).copied().unwrap_or(0.0)),
                dedicated_used: memory
                    .as_ref()
                    .and_then(|memory| memory.get(&known.luid).copied()),
                dedicated_capacity: known.dedicated_capacity,
                temperature: KernelAdapter::open(known.luid).and_then(|a| a.temperature()),
            })
            .collect())
    }
}

fn create_factory() -> Result<IDXGIFactory1, ConnectorError> {
    // SAFETY: no preconditions; the result owns its reference.
    unsafe { CreateDXGIFactory1() }.map_err(|error| ConnectorError(error.message()))
}

fn list_adapters(factory: &IDXGIFactory1) -> Vec<Known> {
    let mut adapters: Vec<Known> = Vec::new();
    // SAFETY: `factory` is live. Enumeration ends with an error past the last adapter.
    for adapter in (0..).map_while(|index| unsafe { factory.EnumAdapters1(index) }.ok()) {
        // SAFETY: `adapter` is live.
        let Ok(description) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if description.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let LUID { LowPart, HighPart } = description.AdapterLuid;
        let luid = (HighPart as u32, LowPart);
        // Virtual displays list a card a second time, at the same place on the bus.
        let location = KernelAdapter::open(luid)
            .and_then(|a| a.location())
            .unwrap_or_else(|| format!("{}", adapters.len()));
        let id = ComponentId::new(format!(
            "gpu:{:04x}-{:04x}-{location}",
            description.VendorId, description.DeviceId
        ));
        if adapters.iter().any(|known| known.id == id) {
            continue;
        }
        let name = description.Description;
        let length = name.iter().position(|&c| c == 0).unwrap_or(name.len());
        adapters.push(Known {
            luid,
            id,
            name: String::from_utf16_lossy(&name[..length]).trim().to_owned(),
            dedicated_capacity: description.DedicatedVideoMemory as u64,
        });
    }
    adapters
}

struct Counters {
    query: PDH_HQUERY,
    load: PDH_HCOUNTER,
    memory: PDH_HCOUNTER,
}

impl Counters {
    fn open() -> Result<Self, ConnectorError> {
        let mut counters = Self {
            query: PDH_HQUERY::default(),
            load: PDH_HCOUNTER::default(),
            memory: PDH_HCOUNTER::default(),
        };
        // SAFETY: the out-pointer is valid for the call.
        check(unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut counters.query) })?;
        for (path, counter) in [
            (
                w!(r"\GPU Engine(*)\Utilization Percentage"),
                &mut counters.load,
            ),
            (
                w!(r"\GPU Adapter Memory(*)\Dedicated Usage"),
                &mut counters.memory,
            ),
        ] {
            // SAFETY: the query is open, `path` is a static null-terminated string and the
            // out-pointer is valid for the call.
            check(unsafe { PdhAddEnglishCounterW(counters.query, path, 0, counter) })?;
        }
        counters.collect()?;
        Ok(counters)
    }

    fn collect(&self) -> Result<(), ConnectorError> {
        // SAFETY: the query stays open for the lifetime of `self`.
        check(unsafe { PdhCollectQueryData(self.query) })
    }

    /// Every instance of a counter with its value. `None` if it couldn't be read.
    fn read(&self, counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
        const ITEM: usize = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();

        let mut buffer: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::new();
        // The list can grow between asking for its size and reading it, so try again.
        for _ in 0..4 {
            let mut bytes = u32::try_from(buffer.len() * ITEM).ok()?;
            let mut count = 0;
            let target = (!buffer.is_empty()).then_some(buffer.as_mut_ptr());
            // SAFETY: `target` is null or points to `bytes` writable, aligned bytes. The
            // counter belongs to the open query.
            let status = unsafe {
                PdhGetFormattedCounterArrayW(
                    counter,
                    PDH_FMT_DOUBLE,
                    &mut bytes,
                    &mut count,
                    target,
                )
            };
            if status == PDH_MORE_DATA {
                // Names are written after the items, so the size isn't a multiple of one.
                let length = (bytes as usize).div_ceil(ITEM) + 16;
                buffer.resize(length, PDH_FMT_COUNTERVALUE_ITEM_W::default());
                continue;
            }
            if status != ERROR_SUCCESS.0 {
                return None;
            }
            let items = buffer.get(..count as usize)?;
            return Some(items.iter().filter_map(valid_item).collect());
        }
        None
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        // SAFETY: closing also frees the counters, and nothing uses them afterwards. A
        // query that never opened is null, which PDH rejects harmlessly.
        unsafe { PdhCloseQuery(self.query) };
    }
}

fn valid_item(item: &PDH_FMT_COUNTERVALUE_ITEM_W) -> Option<(String, f64)> {
    let status = item.FmtValue.CStatus;
    if status != PDH_CSTATUS_VALID_DATA && status != PDH_CSTATUS_NEW_DATA {
        return None;
    }
    // SAFETY: PDH wrote a null-terminated name into the buffer that `item` borrows from.
    let name = unsafe { item.szName.to_string() }.ok()?;
    // SAFETY: the values were requested as PDH_FMT_DOUBLE, which selects this field.
    let value = unsafe { item.FmtValue.Anonymous.doubleValue };
    Some((name, value))
}

fn check(status: u32) -> Result<(), ConnectorError> {
    if status == ERROR_SUCCESS.0 {
        Ok(())
    } else {
        Err(ConnectorError(format!(
            "Windows performance counters returned error {status:#x}"
        )))
    }
}

/// A short-lived handle to the kernel's view of an adapter.
struct KernelAdapter(u32);

impl KernelAdapter {
    fn open((high, low): Luid) -> Option<Self> {
        let mut request = D3DKMT_OPENADAPTERFROMLUID {
            AdapterLuid: LUID {
                LowPart: low,
                HighPart: high as i32,
            },
            hAdapter: 0,
        };
        // SAFETY: `request` is a valid, initialized structure for the call.
        unsafe { D3DKMTOpenAdapterFromLuid(&mut request) }
            .is_ok()
            .then_some(Self(request.hAdapter))
    }

    fn location(&self) -> Option<String> {
        let at: D3DKMT_ADAPTERADDRESS = self.query(KMTQAITYPE_ADAPTERADDRESS)?;
        Some(format!(
            "{}.{}.{}",
            at.BusNumber, at.DeviceNumber, at.FunctionNumber
        ))
    }

    fn temperature(&self) -> Option<f64> {
        let data: D3DKMT_ADAPTER_PERFDATA = self.query(KMTQAITYPE_ADAPTERPERFDATA)?;
        // Tenths of a degree. Drivers without a sensor leave it at zero.
        (data.Temperature > 0).then(|| f64::from(data.Temperature) / 10.0)
    }

    /// `T` must be the structure Windows documents for `kind`.
    fn query<T: Default>(&self, kind: KMTQUERYADAPTERINFOTYPE) -> Option<T> {
        let mut data = T::default();
        let mut request = D3DKMT_QUERYADAPTERINFO {
            hAdapter: self.0,
            Type: kind,
            pPrivateDriverData: (&raw mut data).cast::<c_void>(),
            PrivateDriverDataSize: size_of::<T>() as u32,
        };
        // SAFETY: the pointer and size describe `data`, which outlives the call. Both callers
        // pass the documented plain-data structure, for which any bit pattern is valid.
        unsafe { D3DKMTQueryAdapterInfo(&mut request) }
            .is_ok()
            .then_some(data)
    }
}

impl Drop for KernelAdapter {
    fn drop(&mut self) {
        let request = D3DKMT_CLOSEADAPTER { hAdapter: self.0 };
        // SAFETY: the handle came from a successful open and is closed once.
        let _ = unsafe { D3DKMTCloseAdapter(&request) };
    }
}

/// Load per adapter, from one value for each process and engine.
///
/// Work on one engine adds up across processes. Engines (3D, copy, video) run side by side,
/// so adding those too would overstate the load; the busiest one is what limits new work.
fn busiest_engine(instances: Vec<(String, f64)>) -> HashMap<Luid, f64> {
    let mut engines: HashMap<(Luid, String), f64> = HashMap::new();
    for (name, value) in instances {
        // pid_1234_luid_0x00000000_0x0000c2b5_phys_0_eng_3_engtype_copy
        if let Some(luid) = parse_luid(&name)
            && let Some((_, engine)) = name.split_once("_phys_")
        {
            *engines.entry((luid, engine.to_owned())).or_default() += value;
        }
    }
    let mut busiest = HashMap::new();
    for ((luid, _), value) in engines {
        let current = busiest.entry(luid).or_insert(0.0_f64);
        *current = current.max(value.clamp(0.0, 100.0));
    }
    busiest
}

fn memory_use(instances: Vec<(String, f64)>) -> HashMap<Luid, f64> {
    let mut used = HashMap::new();
    for (name, value) in instances {
        if let Some(luid) = parse_luid(&name) {
            *used.entry(luid).or_insert(0.0) += value;
        }
    }
    used
}

fn parse_luid(instance: &str) -> Option<Luid> {
    let (_, rest) = instance.split_once("luid_0x")?;
    let mut parts = rest.split('_');
    let high = u32::from_str_radix(parts.next()?, 16).ok()?;
    let low = u32::from_str_radix(parts.next()?.strip_prefix("0x")?, 16).ok()?;
    Some((high, low))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(pid: u32, luid: &str, engine: &str, value: f64) -> (String, f64) {
        (
            format!("pid_{pid}_luid_0x00000000_{luid}_phys_0_{engine}"),
            value,
        )
    }

    #[test]
    fn processes_add_up_within_an_engine_but_engines_do_not_add_up() {
        let load = busiest_engine(vec![
            engine(1, "0x000111da", "eng_0_engtype_3d", 30.0),
            engine(2, "0x000111da", "eng_0_engtype_3d", 25.0),
            engine(2, "0x000111da", "eng_5_engtype_videodecode", 40.0),
            engine(1, "0x000164de", "eng_0_engtype_3d", 2.0),
        ]);
        assert_eq!(load[&(0, 0x111da)], 55.0);
        assert_eq!(load[&(0, 0x164de)], 2.0);
    }

    #[test]
    fn unexpected_instance_names_are_ignored() {
        for name in ["", "_total", "luid_0x", "luid_0x0_0xzz_phys_0"] {
            assert_eq!(parse_luid(name), None, "{name}");
        }
    }

    /// Holds on any computer, including a CI machine without a graphics card.
    #[test]
    fn readings_from_this_computer_are_plausible() {
        let mut sources = Sources::open().unwrap();
        for adapter in sources.read().unwrap() {
            println!("{adapter:?}");
            let load = adapter.utilization.unwrap();
            assert!((0.0..=100.0).contains(&load));
            if let Some(celsius) = adapter.temperature {
                assert!((1.0..150.0).contains(&celsius));
            }
        }
    }
}
