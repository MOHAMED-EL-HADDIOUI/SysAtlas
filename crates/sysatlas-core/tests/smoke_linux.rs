//! Integration smoke test that runs the real collectors against the actual
//! Linux host and asserts the normalized snapshot contains real, sane values.
//! Never fabricated: every assertion checks plausibility of OS-provided data.

#![cfg(target_os = "linux")]

use sysatlas_core::{collect_snapshot, diagnostics, CollectionOptions};

#[test]
fn collects_a_real_snapshot_on_this_host() {
    let snapshot = collect_snapshot(CollectionOptions::default());

    // Host identity comes from the OS.
    assert!(snapshot
        .host
        .hostname
        .as_deref()
        .is_some_and(|h| !h.is_empty()));
    assert!(snapshot.host.uptime_seconds > 0);
    assert_eq!(
        snapshot.host.platform,
        sysatlas_core::models::PlatformFamily::Linux
    );

    // CPU: this host must expose at least one logical core and a brand.
    assert!(snapshot.cpu.logical_cores > 0);
    assert!(snapshot.cpu.physical_cores > 0);
    assert!(snapshot.cpu.physical_cores <= snapshot.cpu.logical_cores);
    assert!(!snapshot.cpu.brand.trim().is_empty());

    // Memory: the host has RAM; totals must be consistent.
    assert!(snapshot.memory.total_bytes > 0);
    assert!(
        snapshot.memory.used_bytes + snapshot.memory.available_bytes
            <= snapshot.memory.total_bytes + 1
    );
    assert!(snapshot.memory.usage_percent >= 0.0 && snapshot.memory.usage_percent <= 100.0);

    // Storage: at least the root volume must exist on a real machine.
    assert!(!snapshot.storage.volumes.is_empty());
    assert!(snapshot.storage.total_bytes > 0);

    // Network: loopback always exists on Linux.
    assert!(snapshot
        .network
        .interfaces
        .iter()
        .any(|i| i.kind == sysatlas_core::models::NetworkKind::Loopback));

    // Serial numbers must be withheld by default.
    assert!(!snapshot.privacy.serial_numbers_included);
    for disk in &snapshot.storage.disks {
        assert!(disk.serial_number.is_none());
    }

    // Capabilities and diagnostics derive without panicking.
    assert!(!snapshot.capabilities.is_empty());
    let report = diagnostics::run(&snapshot);
    assert!(!report.checks.is_empty());
    for check in &report.checks {
        assert!(!check.data_source.is_empty());
    }

    println!(
        "smoke: host={} cpu={} ({}C/{}T) mem={:.1}GiB storage={:.1}GiB gpus={} ifaces={}",
        snapshot.host.hostname.as_deref().unwrap_or("?"),
        snapshot.cpu.brand,
        snapshot.cpu.physical_cores,
        snapshot.cpu.logical_cores,
        snapshot.memory.total_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
        snapshot.storage.total_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
        snapshot.gpus.len(),
        snapshot.network.interfaces.len(),
    );
}

#[test]
fn serial_numbers_appear_only_when_explicitly_requested() {
    let with_serials = collect_snapshot(CollectionOptions {
        include_serial_numbers: true,
    });
    assert!(with_serials.privacy.serial_numbers_included);
}
