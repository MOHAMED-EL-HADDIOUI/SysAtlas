//! RAM and swap collection.

use crate::models::{MemoryInfo, Metric};
use crate::platform;
use crate::util::percent;
use sysinfo::{MemoryRefreshKind, RefreshKind, System};

pub fn collect() -> MemoryInfo {
    let platform_details = platform::memory_details();
    let mut notes = platform_details.notes.clone();
    let mut system = match System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::everything()),
    ) {
        Ok(system) => system,
        Err(error) => {
            notes.limitations.push(format!(
                "The portable memory sampler could not start ({error}); only native platform details are shown."
            ));
            return MemoryInfo {
                total_bytes: 0,
                used_bytes: 0,
                available_bytes: 0,
                free_bytes: 0,
                usage_percent: 0.0,
                swap_total_bytes: 0,
                swap_used_bytes: 0,
                swap_free_bytes: 0,
                modules: platform_details.modules,
                speed_mhz: None,
                memory_type: None,
                source: format!("Unavailable · {}", platform_details.source),
                notes,
            };
        }
    };
    system.refresh_memory_specifics(MemoryRefreshKind::everything());

    let total = system.total_memory();
    let used = system.used_memory();
    let available = system.available_memory();
    let free = system.free_memory();
    let swap_total = system.total_swap();
    let swap_used = system.used_swap();
    let swap_free = system.free_swap();

    let (speed, kind) = match &platform_details.modules {
        Metric::Available { value, .. } => {
            let speed = value.iter().find_map(|module| module.speed_mhz);
            let kind = value.iter().find_map(|module| module.memory_type.clone());
            (speed, kind)
        }
        Metric::Unsupported { .. } => (None, None),
    };

    if total == 0 {
        notes
            .limitations
            .push("Total physical memory was reported as zero by the OS sampler.".into());
    }

    MemoryInfo {
        total_bytes: total,
        used_bytes: used,
        available_bytes: available,
        free_bytes: free,
        usage_percent: percent(used, total),
        swap_total_bytes: swap_total,
        swap_used_bytes: swap_used,
        swap_free_bytes: swap_free,
        modules: platform_details.modules,
        speed_mhz: speed,
        memory_type: kind,
        source: format!("sysinfo memory sampler · {}", platform_details.source),
        notes,
    }
}
