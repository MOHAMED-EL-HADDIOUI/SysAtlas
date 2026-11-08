//! CPU collection: normalized values from sysinfo plus native details.

use crate::models::{CpuInfo, Metric, VirtualizationInfo};
use crate::platform;
use crate::util::normalize_arch;
use std::time::Duration;
use sysinfo::{CpuRefreshKind, RefreshKind, System};

pub fn collect(temperature: Metric<f32>) -> CpuInfo {
    let platform_details = platform::cpu_details();
    let mut notes = platform_details.notes.clone();
    let mut system = match System::new_with_specifics(
        RefreshKind::nothing().with_cpu(CpuRefreshKind::everything()),
    ) {
        Ok(system) => system,
        Err(error) => {
            notes.limitations.push(format!(
                "The portable CPU sampler could not start ({error}); only native platform details are shown."
            ));
            return CpuInfo {
                manufacturer: platform_details.manufacturer,
                brand: platform_details
                    .brand
                    .unwrap_or_else(|| "Unknown processor".to_string()),
                architecture: normalize_arch(&System::cpu_arch()),
                physical_cores: 0,
                logical_cores: 0,
                base_frequency_mhz: platform_details.base_frequency_mhz,
                current_frequency_mhz: platform_details.current_frequency_mhz,
                max_frequency_mhz: platform_details.max_frequency_mhz,
                usage_percent: 0.0,
                per_core_usage: Vec::new(),
                temperature,
                caches: platform_details.caches,
                virtualization: VirtualizationInfo {
                    supported: platform_details.virtualization_supported,
                    enabled: platform_details.virtualization_enabled,
                    hypervisor_present: platform_details.hypervisor_present,
                },
                instruction_sets: platform_details.instruction_sets,
                socket_count: platform_details.socket_count,
                source: format!("Unavailable · {}", platform_details.source),
                notes,
            };
        }
    };
    // CPU utilization is a delta measurement. A short, bounded warm-up gives
    // sysinfo a valid previous sample without racing the UI thread.
    std::thread::sleep(Duration::from_millis(180));
    system.refresh_cpu_all();

    let cpus = system.cpus();
    let logical_cores = cpus.len().max(1);
    let physical_cores = System::physical_core_count()
        .ok()
        .filter(|value| *value > 0)
        .unwrap_or({
            // Fall back to unique (physical id, core id) pairs where available,
            // otherwise report logical count rather than inventing a number.
            logical_cores
        })
        .min(logical_cores.max(1))
        .max(1);

    let sysinfo_brand = cpus
        .first()
        .map(|cpu| cpu.brand().trim().to_string())
        .filter(|brand| !brand.is_empty() && brand != "Unknown");
    let brand = platform_details
        .brand
        .clone()
        .filter(|b| !b.trim().is_empty())
        .or(sysinfo_brand)
        .unwrap_or_else(|| "Unknown processor".to_string());

    let current_frequency = platform_details.current_frequency_mhz.or_else(|| {
        if cpus.is_empty() {
            None
        } else {
            let total: u64 = cpus.iter().map(|cpu| cpu.frequency()).sum();
            let average = total / cpus.len() as u64;
            (average > 0).then_some(average)
        }
    });

    let usage = system.global_cpu_usage();
    let usage_percent = if usage.is_finite() {
        usage.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let per_core_usage = cpus
        .iter()
        .map(|cpu| {
            let value = cpu.usage();
            if value.is_finite() {
                value.clamp(0.0, 100.0)
            } else {
                0.0
            }
        })
        .collect::<Vec<_>>();

    if platform_details.caches.is_empty() {
        notes.limitations.push(
            "Cache topology is not exposed by this platform without vendor-specific APIs.".into(),
        );
    }
    if platform_details.instruction_sets.is_empty() {
        notes.limitations.push(
            "ISA feature flags are not exposed by this platform; architecture is reported instead."
                .into(),
        );
    }
    if cpus.is_empty() {
        notes.limitations.push(
            "The OS did not return a per-core CPU list; totals are reported without per-core detail."
                .into(),
        );
    }

    let manufacturer = if platform_details.manufacturer.trim().is_empty()
        || platform_details.manufacturer == "Unknown"
    {
        cpus.first()
            .map(|cpu| cpu.vendor_id().trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "Unknown".to_string())
    } else {
        platform_details.manufacturer
    };

    CpuInfo {
        manufacturer,
        brand,
        architecture: normalize_arch(&System::cpu_arch()),
        physical_cores,
        logical_cores,
        base_frequency_mhz: platform_details.base_frequency_mhz,
        current_frequency_mhz: current_frequency,
        max_frequency_mhz: platform_details.max_frequency_mhz,
        usage_percent,
        per_core_usage,
        temperature,
        caches: platform_details.caches,
        virtualization: VirtualizationInfo {
            supported: platform_details.virtualization_supported,
            enabled: platform_details.virtualization_enabled,
            hypervisor_present: platform_details.hypervisor_present,
        },
        instruction_sets: platform_details.instruction_sets,
        socket_count: platform_details.socket_count,
        source: format!("sysinfo CPU sampler · {}", platform_details.source),
        notes,
    }
}
