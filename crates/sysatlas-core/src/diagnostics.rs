//! Safe, read-only diagnostics. Checks never mutate the system, never run
//! stress tests, and never state that hardware is defective based on partial
//! data. Each check names its source and timestamp.

use crate::models::common::{CapabilityStatus, Metric, TimestampMs};
use crate::models::system::*;
use crate::models::{Capability, DiagnosticCheck, DiagnosticReport, DiagnosticStatus};
use crate::util::{format_bytes, format_duration, format_epoch_utc, now_ms, percent};

pub fn run(snapshot: &SystemSnapshot) -> DiagnosticReport {
    let timestamp = now_ms();
    let mut checks = Vec::new();

    // Hardware detection status
    let cpu_known = !snapshot.cpu.brand.eq_ignore_ascii_case("unknown processor")
        && !snapshot.cpu.brand.trim().is_empty();
    checks.push(check(
        "platform.cpu",
        "CPU detection",
        if cpu_known && snapshot.cpu.logical_cores > 0 {
            DiagnosticStatus::Ok
        } else {
            DiagnosticStatus::Warning
        },
        if cpu_known {
            format!(
                "{} · {} physical / {} logical cores",
                snapshot.cpu.brand, snapshot.cpu.physical_cores, snapshot.cpu.logical_cores
            )
        } else {
            "The processor brand could not be identified from OS APIs.".into()
        },
        "The CPU model and core counts are read from firmware/OS interfaces. A VM or restricted environment may expose only generic values.",
        &snapshot.cpu.source,
        timestamp,
        None,
    ));

    checks.push(check(
        "platform.gpu",
        "Graphics detection",
        if snapshot.gpus.is_empty() {
            DiagnosticStatus::Unavailable
        } else {
            DiagnosticStatus::Ok
        },
        if snapshot.gpus.is_empty() {
            "No graphics device was detected.".into()
        } else {
            format!("{} graphics device(s) detected.", snapshot.gpus.len())
        },
        "GPU inventory is read from vendor drivers and platform device APIs. Live metrics availability may differ from inventory availability.",
        "Native graphics adapter",
        timestamp,
        None,
    ));

    // Memory
    let available_pct = percent(snapshot.memory.available_bytes, snapshot.memory.total_bytes);
    checks.push(check(
        "memory.availability",
        "Available memory",
        if snapshot.memory.total_bytes == 0 || available_pct < 5.0 {
            DiagnosticStatus::Warning
        } else if available_pct < 12.0 {
            DiagnosticStatus::Info
        } else {
            DiagnosticStatus::Ok
        },
        if snapshot.memory.total_bytes == 0 {
            "Total memory could not be read.".into()
        } else {
            format!(
                "{} available of {} ({available_pct:.1}%). Used: {}.",
                format_bytes(snapshot.memory.available_bytes),
                format_bytes(snapshot.memory.total_bytes),
                format_bytes(snapshot.memory.used_bytes)
            )
        },
        "Low available memory can reduce responsiveness. This is a snapshot of current usage, not a memory test or a hardware diagnosis.",
        "OS memory counters",
        timestamp,
        Some("Close unused applications or add RAM if low availability is persistent.".into()),
    ));

    // Storage capacity
    let fullest = snapshot
        .storage
        .volumes
        .iter()
        .max_by(|a, b| a.usage_percent.total_cmp(&b.usage_percent));
    let (storage_status, storage_summary) = match fullest {
        None => (
            DiagnosticStatus::Unavailable,
            "No mounted volume was reported.".to_string(),
        ),
        Some(volume) if volume.usage_percent >= 95.0 => (
            DiagnosticStatus::Warning,
            format!(
                "{} ({}) is {:.1}% full — {} free.",
                volume.mount_point,
                volume.file_system,
                volume.usage_percent,
                format_bytes(volume.available_bytes)
            ),
        ),
        Some(volume) if volume.usage_percent >= 85.0 => (
            DiagnosticStatus::Info,
            format!(
                "{} ({}) is {:.1}% full — {} free.",
                volume.mount_point,
                volume.file_system,
                volume.usage_percent,
                format_bytes(volume.available_bytes)
            ),
        ),
        Some(volume) => (
            DiagnosticStatus::Ok,
            format!(
                "Lowest free space is {} on {} ({:.1}% used).",
                format_bytes(volume.available_bytes),
                volume.mount_point,
                volume.usage_percent
            ),
        ),
    };
    checks.push(check(
        "storage.capacity",
        "Disk capacity",
        storage_status,
        storage_summary,
        "Capacity is measured from mounted filesystems. Snapshots, reserved space, and filesystem overhead can affect usable space.",
        &snapshot.storage.source,
        timestamp,
        (snapshot.storage.total_bytes > 0).then(|| {
            format!(
                "Total mounted capacity: {} · used: {} · free: {}.",
                format_bytes(snapshot.storage.total_bytes),
                format_bytes(snapshot.storage.used_bytes),
                format_bytes(snapshot.storage.free_bytes)
            )
        }),
    ));

    // SMART health
    let warning_disks: Vec<_> = snapshot
        .storage
        .disks
        .iter()
        .filter(|disk| {
            matches!(
                disk.smart.status,
                HealthStatus::Warning | HealthStatus::Critical
            )
        })
        .collect();
    let good_disks = snapshot
        .storage
        .disks
        .iter()
        .filter(|disk| disk.smart.status == HealthStatus::Good)
        .count();
    let denied_smart = snapshot
        .storage
        .disks
        .iter()
        .any(|disk| disk.smart.requires_permission);
    let (smart_status, smart_summary) = if !warning_disks.is_empty() {
        (
            DiagnosticStatus::Warning,
            format!(
                "{} drive(s) reported a SMART warning. Back up important data and seek professional diagnosis.",
                warning_disks.len()
            ),
        )
    } else if good_disks > 0 {
        (
            DiagnosticStatus::Ok,
            format!("SMART reports healthy status for {good_disks} drive(s)."),
        )
    } else if denied_smart {
        (
            DiagnosticStatus::Unavailable,
            "SMART health is permission-restricted. Basic disk capacity is unaffected.".to_string(),
        )
    } else {
        (
            DiagnosticStatus::Unavailable,
            "SMART health data is not exposed by the available storage interface. This is not evidence of a failing drive.".to_string(),
        )
    };
    checks.push(check(
        "storage.health",
        "Disk health",
        smart_status,
        smart_summary,
        "SMART self-assessment is one indicator among several. Missing SMART data does not mean a disk is failing, and a warning is not a definitive diagnosis.",
        "SMART / NVMe health log",
        timestamp,
        denied_smart.then(|| {
            "If you choose to read SMART health, use the platform's administrator tools outside SysAtlas. SysAtlas never elevates itself."
                .into()
        }),
    ));

    // Battery
    if !snapshot.battery.present {
        checks.push(check(
            "battery.health",
            "Battery",
            DiagnosticStatus::Info,
            "No battery detected. This is normal for desktops, servers, and virtual machines.",
            "Battery health diagnostics only apply to portable systems with a battery exposed to the OS.",
            &snapshot.battery.source,
            timestamp,
            None,
        ));
    } else {
        let health = snapshot.battery.health_percent.value().copied();
        let (status, summary) = match health {
            Some(value) if value < 60.0 => (
                DiagnosticStatus::Warning,
                format!("Battery full-charge capacity is {value:.0}% of design capacity."),
            ),
            Some(value) if value < 80.0 => (
                DiagnosticStatus::Info,
                format!("Battery full-charge capacity is {value:.0}% of design capacity; gradual wear is normal."),
            ),
            Some(value) => (
                DiagnosticStatus::Ok,
                format!("Battery reports {value:.0}% of design capacity at full charge."),
            ),
            None => (
                DiagnosticStatus::Unavailable,
                "The battery did not expose design/full-charge capacity.".into(),
            ),
        };
        checks.push(check(
            "battery.health",
            "Battery health",
            status,
            summary,
            "Battery capacity estimates are firmware-reported and vary with temperature, calibration, and recent usage. Cycle count and runtime experience matter more than a single reading.",
            &snapshot.battery.source,
            timestamp,
            snapshot
                .battery
                .cycle_count
                .map(|cycles| format!("Reported cycle count: {cycles}.")),
        ));
    }

    // Network
    let physical_up = snapshot.network.interfaces.iter().filter(|interface| {
        interface.status == LinkStatus::Up
            && !matches!(
                interface.kind,
                NetworkKind::Loopback | NetworkKind::Virtual | NetworkKind::Vpn
            )
    });
    let up_count = physical_up.count();
    let gateway = snapshot.network.default_gateway.clone();
    let (network_status, network_summary) = if up_count == 0 {
        (
            DiagnosticStatus::Unavailable,
            "No active physical network interface was detected.".to_string(),
        )
    } else if gateway.is_none() {
        (
            DiagnosticStatus::Info,
            format!(
                "{up_count} active interface(s), but no default IPv4 gateway was found. Wi-Fi, VPN, or IPv6-only routing may still work."
            ),
        )
    } else {
        (
            DiagnosticStatus::Ok,
            format!("{up_count} active interface(s); a default local gateway is configured."),
        )
    };
    checks.push(check(
        "network.connectivity",
        "Network interfaces",
        network_status,
        network_summary,
        "This check only reads local interface state and routing. SysAtlas does not perform internet probes and sends no data.",
        "OS network counters + local routing table",
        timestamp,
        None,
    ));

    // Drivers
    let missing_drivers = snapshot
        .gpus
        .iter()
        .filter(|gpu| gpu.driver_version.is_none())
        .count();
    let driver_status = if snapshot.gpus.is_empty() {
        DiagnosticStatus::Unavailable
    } else if missing_drivers > 0 {
        DiagnosticStatus::Info
    } else {
        DiagnosticStatus::Ok
    };
    checks.push(check(
        "drivers.gpu",
        "Graphics drivers",
        driver_status,
        if snapshot.gpus.is_empty() {
            "No graphics device is available to inspect.".into()
        } else if missing_drivers == 0 {
            "A driver version was reported for every graphics device.".into()
        } else {
            format!("Driver version was unavailable for {missing_drivers} of {} graphics device(s).", snapshot.gpus.len())
        },
        "Driver versions come from vendor driver interfaces. A missing version is a reporting limitation, not proof that a driver is missing or faulty.",
        "Vendor driver / OS device APIs",
        timestamp,
        None,
    ));

    // Sensors
    let sensor_count = snapshot.sensors.readings.len();
    let cpu_temp_ok = snapshot.cpu.temperature.is_available();
    checks.push(check(
        "sensors.coverage",
        "Sensor coverage",
        if sensor_count == 0 {
            DiagnosticStatus::Unavailable
        } else if !cpu_temp_ok {
            DiagnosticStatus::Info
        } else {
            DiagnosticStatus::Ok
        },
        if sensor_count == 0 {
            "No temperature, fan, or power sensors were exposed.".into()
        } else if !cpu_temp_ok {
            format!("{sensor_count} sensor reading(s) found, but no CPU temperature was exposed.")
        } else {
            format!("{sensor_count} sensor reading(s) available, including CPU temperature.")
        },
        "Sensor availability depends on kernel drivers and firmware. SysAtlas does not estimate or interpolate missing sensor values.",
        &snapshot.sensors.source,
        timestamp,
        Some("Install or load the appropriate sensor driver for your platform if readings are expected.".into()),
    ));

    // Secure Boot / TPM
    let secure = &snapshot.motherboard.bios.secure_boot;
    let (secure_status, secure_summary) = match secure {
        Metric::Available { value: true, .. } => (
            DiagnosticStatus::Ok,
            "Secure Boot is enabled according to firmware.".to_string(),
        ),
        Metric::Available { value: false, .. } => (
            DiagnosticStatus::Info,
            "Secure Boot is disabled. This is a configuration choice; it is not a hardware fault."
                .to_string(),
        ),
        Metric::Unsupported { .. } => (
            DiagnosticStatus::Unavailable,
            "Secure Boot status is not exposed to this application.".to_string(),
        ),
    };
    checks.push(check(
        "security.secureboot",
        "Secure Boot",
        secure_status,
        secure_summary,
        "Secure Boot state is read from firmware security interfaces. Legacy BIOS, virtual machines, and some firmware do not expose it.",
        "EFI / firmware security interface",
        timestamp,
        None,
    ));

    // TPM
    let tpm = &snapshot.motherboard.tpm;
    let tpm_status = match &tpm.present {
        Metric::Available { .. } => DiagnosticStatus::Ok,
        Metric::Unsupported { .. } => DiagnosticStatus::Unavailable,
    };
    checks.push(check(
        "security.tpm",
        "Platform security module",
        tpm_status,
        match &tpm.present {
            Metric::Available { value: true, .. } => format!(
                "Security module detected{}.",
                tpm.version
                    .as_ref()
                    .map(|v| format!(" (version {v})"))
                    .unwrap_or_default()
            ),
            Metric::Available { value: false, .. } => "No platform security module was reported.".into(),
            Metric::Unsupported { reason, .. } => reason.clone(),
        },
        "Absence of a TPM report is not proof that no security hardware exists. Apple Silicon, for example, uses the Secure Enclave rather than a discrete TPM.",
        &tpm.source,
        timestamp,
        None,
    ));

    // Capability summary and permission notice.
    let permission_restricted: Vec<&Capability> = snapshot
        .capabilities
        .iter()
        .filter(|cap| cap.status == CapabilityStatus::PermissionRestricted)
        .collect();
    checks.push(check(
        "permissions.optional",
        "Optional privileged data",
        if permission_restricted.is_empty() {
            DiagnosticStatus::Ok
        } else {
            DiagnosticStatus::Info
        },
        if permission_restricted.is_empty() {
            "All data available to an unprivileged application was collected.".into()
        } else {
            format!(
                "{} capability(ies) require administrator access: {}.",
                permission_restricted.len(),
                permission_restricted
                    .iter()
                    .map(|cap| cap.label.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        },
        "SysAtlas runs without elevation. Permission-restricted metrics are labeled instead of being guessed.",
        "Capability matrix",
        timestamp,
        Some("Run vendor/OS diagnostic tools separately only if you understand the risk. SysAtlas will not prompt for privilege escalation.".into()),
    ));

    // Uptime / configuration info (not a problem).
    checks.push(check(
        "system.uptime",
        "System uptime",
        DiagnosticStatus::Info,
        format!(
            "Up {} · booted {}.",
            format_duration(snapshot.host.uptime_seconds),
            snapshot
                .host
                .boot_time
                .map(format_epoch_utc)
                .unwrap_or_else(|| "at an unknown time".into())
        ),
        "Uptime is informational. Long uptime can delay some updates, but it does not indicate a hardware fault.",
        "Kernel uptime / boot time",
        timestamp,
        None,
    ));

    // Capability limitations summary
    let unsupported: Vec<&Capability> = snapshot
        .capabilities
        .iter()
        .filter(|cap| cap.status == CapabilityStatus::Unsupported)
        .collect();
    if !unsupported.is_empty() {
        checks.push(check(
            "capability.limitations",
            "Unsupported metrics",
            DiagnosticStatus::Info,
            format!(
                "{} metric group(s) are unavailable on this system.",
                unsupported.len()
            ),
            unsupported
                .iter()
                .map(|capability| format!("{}: {}", capability.label, capability.detail))
                .collect::<Vec<_>>()
                .join(" · "),
            "Capability matrix",
            timestamp,
            None,
        ));
    }

    let count =
        |status: DiagnosticStatus| checks.iter().filter(|check| check.status == status).count();
    let outcome = if checks.iter().any(|c| c.status == DiagnosticStatus::Error) {
        DiagnosticStatus::Error
    } else if checks.iter().any(|c| c.status == DiagnosticStatus::Warning) {
        DiagnosticStatus::Warning
    } else if checks.iter().any(|c| c.status == DiagnosticStatus::Ok) {
        DiagnosticStatus::Ok
    } else {
        DiagnosticStatus::Info
    };
    let summary = format!(
        "{} checks · {} OK · {} informational · {} warning · {} unavailable",
        checks.len(),
        count(DiagnosticStatus::Ok),
        count(DiagnosticStatus::Info),
        count(DiagnosticStatus::Warning),
        count(DiagnosticStatus::Unavailable),
    );

    DiagnosticReport {
        generated_at: timestamp,
        snapshot_generated_at: snapshot.generated_at,
        status: outcome,
        checks,
        summary,
        disclaimer: "SysAtlas performs only safe, read-only checks. It does not perform stress tests, firmware updates, or driver installation. Unavailable data is never treated as evidence of a hardware defect.".into(),
    }
}

#[allow(clippy::too_many_arguments)]
fn check(
    id: &str,
    title: &str,
    status: DiagnosticStatus,
    summary: impl Into<String>,
    explanation: impl Into<String>,
    data_source: impl Into<String>,
    timestamp: TimestampMs,
    remediation: Option<String>,
) -> DiagnosticCheck {
    DiagnosticCheck {
        id: id.into(),
        title: title.into(),
        status,
        summary: summary.into(),
        explanation: explanation.into(),
        data_source: data_source.into(),
        timestamp,
        remediation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collectors::CollectionOptions;

    #[test]
    fn diagnostics_are_read_only_and_real() {
        let snapshot = crate::collect_snapshot(CollectionOptions::default());
        let report = run(&snapshot);
        assert!(!report.checks.is_empty());
        assert!(report.generated_at >= snapshot.generated_at);
        assert_eq!(report.snapshot_generated_at, snapshot.generated_at);
        assert!(!report.disclaimer.is_empty());
        for check in &report.checks {
            assert!(!check.title.is_empty());
            assert!(!check.data_source.is_empty());
            assert_eq!(check.timestamp, report.generated_at);
        }
    }
}
