//! Storage inventory. Volumes come from sysinfo; physical device models,
//! SMART health, and bus types come from native adapters where available.

use crate::models::{DiskKind, StorageInfo, VolumeInfo};
use crate::platform;
use crate::util::percent;
use sysinfo::Disks;

pub fn collect(include_serial_numbers: bool) -> StorageInfo {
    let platform_details = platform::physical_disks(include_serial_numbers);
    let mut notes = platform_details.notes;

    let mut volumes = Vec::new();
    if let Ok(disks) = Disks::new_with_refreshed_list() {
        for disk in &disks {
            let total = disk.total_space();
            if total == 0 {
                continue;
            }
            let available = disk.available_space().min(total);
            let used = total.saturating_sub(available);
            let kind = match disk.kind() {
                sysinfo::DiskKind::HDD => DiskKind::Hdd,
                sysinfo::DiskKind::SSD => DiskKind::Ssd,
                sysinfo::DiskKind::Unknown(_) => DiskKind::Unknown,
            };
            let mount = disk.mount_point().to_string_lossy().to_string();
            let name = disk.name().to_string_lossy().trim().to_string();
            let file_system = disk.file_system().to_string_lossy().trim().to_string();
            let id = format!("volume:{mount}");
            volumes.push(VolumeInfo {
                id,
                name: if name.is_empty() { mount.clone() } else { name },
                mount_point: mount,
                device: (!disk.name().is_empty())
                    .then(|| disk.name().to_string_lossy().to_string()),
                file_system: if file_system.is_empty() {
                    "Unknown".into()
                } else {
                    file_system
                },
                kind,
                total_bytes: total,
                used_bytes: used,
                available_bytes: available,
                usage_percent: percent(used, total),
                removable: disk.is_removable(),
                read_only: disk.is_read_only(),
                source: "sysinfo volume inventory".into(),
            });
        }
    } else {
        notes
            .limitations
            .push("The OS volume inventory could not be enumerated.".into());
    }

    volumes.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));
    let total_bytes = volumes.iter().map(|v| v.total_bytes).sum();
    let used_bytes = volumes.iter().map(|v| v.used_bytes).sum();
    let free_bytes = volumes.iter().map(|v| v.available_bytes).sum();

    if platform_details.disks.is_empty() {
        notes.limitations.push(
            "Physical disk models were not exposed by this platform adapter; volume capacity is still measured from the OS."
                .into(),
        );
    }

    StorageInfo {
        disks: platform_details.disks,
        volumes,
        total_bytes,
        used_bytes,
        free_bytes,
        source: "sysinfo volumes · native storage adapter".into(),
        notes,
    }
}
