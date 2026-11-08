//! Host and operating system collection.

use crate::models::{DeviceType, HostInfo, Metric, OsInfo, PlatformFamily, SnapshotPrivacy};
use crate::platform;
use crate::util::normalize_arch;
use sysinfo::System;

pub fn collect() -> (HostInfo, PlatformFamily) {
    let details = platform::os_details();
    let hostname = System::host_name().ok().filter(|s| !s.trim().is_empty());
    let uptime_seconds = System::uptime().unwrap_or(0);
    let boot_time = System::boot_time().ok().map(|s| s * 1000);
    let kernel_version = System::kernel_version().ok();
    let architecture = normalize_arch(&System::cpu_arch());
    let platform = PlatformFamily::current();

    let name = if details.name.trim().is_empty() {
        platform.label().to_string()
    } else {
        details.name.clone()
    };

    let mut device_name = details.device_name.clone();
    if device_name.as_deref().unwrap_or("").trim().is_empty() {
        device_name = hostname.clone();
    }

    let mut username = details.username.clone();
    if username.as_deref().unwrap_or("").trim().is_empty() {
        username = whoami::username().ok();
    }

    let mut notes = details.notes.clone();
    if details.edition.is_none() {
        notes.limitations.push(
            "This platform does not expose a separate edition field; the OS name and version are shown instead."
                .into(),
        );
    }
    if details.install_date.is_none() {
        notes.limitations.push(
            "The installation date could not be determined from a reliable local source.".into(),
        );
    }

    let os = OsInfo {
        name,
        edition: details.edition,
        version: details.version,
        build: details.build,
        kernel_version,
        architecture,
        family: platform,
        source: details.source,
    };

    let host = HostInfo {
        hostname,
        device_name,
        username,
        platform,
        os,
        uptime_seconds,
        boot_time,
        timezone: details.timezone,
        default_shell: details.default_shell,
        manufacturer: details.manufacturer,
        model: details.model,
        device_type: details.device_type,
        is_virtual_machine: details.is_virtual_machine,
        install_date: details.install_date,
        install_date_note: details.install_date_note,
        system_updates: details.system_updates,
        notes,
    };
    (host, platform)
}

/// Refine an unknown chassis classification using battery presence. This is
/// descriptive only; it never asserts a specific device model.
pub fn infer_device_type(current: DeviceType, battery_present: bool) -> DeviceType {
    match current {
        DeviceType::Unknown => {
            if battery_present {
                DeviceType::Laptop
            } else {
                DeviceType::Desktop
            }
        }
        other => other,
    }
}

/// Collect the operating system's update history capability. Linux adapters
/// read package-manager logs, Windows queries QFE through WMI, and macOS uses
/// the local softwareupdate history.
pub fn updates_metric() -> Metric<Vec<crate::models::SystemUpdate>> {
    platform::os_details().system_updates
}

pub fn privacy(include_serial_numbers: bool) -> SnapshotPrivacy {
    SnapshotPrivacy {
        serial_numbers_included: include_serial_numbers,
        redactions_applied: if include_serial_numbers {
            Vec::new()
        } else {
            vec!["serial numbers (not collected)".into()]
        },
    }
}
