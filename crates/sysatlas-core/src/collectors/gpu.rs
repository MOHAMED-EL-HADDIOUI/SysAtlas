//! Graphics device inventory. Static inventory is merged from vendor drivers
//! and platform APIs; live metrics are provided by NVML or native sysfs.

use crate::models::GpuInfo;

pub fn collect(include_serial_numbers: bool) -> Vec<GpuInfo> {
    let mut gpus = crate::platform::gpu_details(include_serial_numbers);
    // Stable ordering: dedicated devices first, then by name.
    gpus.sort_by(|a, b| {
        let rank = |g: &GpuInfo| match g.kind {
            crate::models::GpuKind::Dedicated => 0,
            crate::models::GpuKind::Integrated => 1,
            crate::models::GpuKind::Unknown => 2,
        };
        rank(a).cmp(&rank(b)).then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        })
    });
    gpus
}
