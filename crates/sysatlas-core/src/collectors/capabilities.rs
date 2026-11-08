//! Capability matrix derived from real collected data. The UI uses this to
//! explain missing information instead of showing blank panels or fake values.

use crate::models::system::SystemSnapshot;
use crate::models::{Capability, CapabilityStatus, Metric, SnapshotPrivacy};

pub fn derive(snapshot: &SystemSnapshot, privacy: &SnapshotPrivacy) -> Vec<Capability> {
    let mut capabilities = Vec::new();

    capabilities.push(capability_from_metric(
        "cpu.temperature",
        "CPU temperature",
        &snapshot.cpu.temperature,
        "No CPU temperature sensor was exposed by the OS or its drivers.",
        "CPU thermal sensors are exposed through the platform/OS sensor APIs.",
    ));

    capabilities.push(match snapshot.cpu.caches.is_empty() {
        false => Capability::new(
            "cpu.caches",
            "CPU cache topology",
            CapabilityStatus::Supported,
            format!(
                "{} cache level entries collected.",
                snapshot.cpu.caches.len()
            ),
            "Native platform adapter",
        ),
        true => Capability::new(
            "cpu.caches",
            "CPU cache topology",
            CapabilityStatus::Unsupported,
            "Cache sizes are not exposed by this platform without vendor-specific APIs.",
            "Native platform adapter",
        ),
    });

    capabilities.push(match snapshot.gpus.len() {
        0 => Capability::new(
            "gpu.inventory",
            "Graphics device inventory",
            CapabilityStatus::Unsupported,
            "No graphics device was detected through the platform APIs.",
            "Native graphics adapter",
        ),
        count => Capability::new(
            "gpu.inventory",
            "Graphics device inventory",
            CapabilityStatus::Supported,
            format!("{count} graphics device(s) detected."),
            "Native graphics adapter",
        ),
    });

    let gpu_metric_available = snapshot
        .gpus
        .iter()
        .filter(|gpu| gpu.utilization.is_available())
        .count();
    let gpu_metric_denied = snapshot.gpus.iter().any(|gpu| {
        matches!(
            &gpu.utilization,
            Metric::Unsupported {
                requires_permission: true,
                ..
            }
        )
    });
    capabilities.push(if gpu_metric_available > 0 && gpu_metric_available == snapshot.gpus.len() {
        Capability::new(
            "gpu.metrics",
            "GPU live metrics",
            CapabilityStatus::Supported,
            "Utilization and memory metrics are available from a vendor driver interface."
                .to_string(),
            "NVML / native GPU driver",
        )
    } else if gpu_metric_available > 0 {
        Capability::new(
            "gpu.metrics",
            "GPU live metrics",
            CapabilityStatus::Partial,
            "Live metrics are available for some graphics devices only; the rest are marked unavailable."
                .to_string(),
            "NVML / native GPU driver",
        )
    } else {
        Capability::new(
            "gpu.metrics",
            "GPU live metrics",
            if gpu_metric_denied {
                CapabilityStatus::PermissionRestricted
            } else {
                CapabilityStatus::Unsupported
            },
            "GPU utilization is only collected through supported vendor interfaces (NVML or native driver telemetry). It is not available for these devices."
                .to_string(),
            "NVML / native GPU driver",
        )
    });

    let known_health = snapshot
        .storage
        .disks
        .iter()
        .filter(|disk| disk.smart.status != crate::models::HealthStatus::Unknown)
        .count();
    let denied_health = snapshot
        .storage
        .disks
        .iter()
        .any(|disk| disk.smart.requires_permission);
    capabilities.push(if known_health > 0 {
        Capability::new(
            "storage.health",
            "Disk health (SMART/NVMe)",
            if known_health == snapshot.storage.disks.len() {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Partial
            },
            format!(
                "Health data is available for {known_health} of {} physical disk(s).",
                snapshot.storage.disks.len()
            ),
            "SMART / NVMe health log",
        )
    } else if denied_health {
        Capability::new(
            "storage.health",
            "Disk health (SMART/NVMe)",
            CapabilityStatus::PermissionRestricted,
            "SMART health data is protected by the OS. SysAtlas never requests elevation automatically; run the advanced check with an administrator account if you need it."
                .to_string(),
            "SMART / NVMe health log",
        )
    } else {
        Capability::new(
            "storage.health",
            "Disk health (SMART/NVMe)",
            CapabilityStatus::Unsupported,
            "This system does not expose SMART or NVMe health data through a supported local interface. This does not indicate a disk failure."
                .to_string(),
            "SMART / NVMe health log",
        )
    });

    let storage_temps = snapshot
        .storage
        .disks
        .iter()
        .filter(|disk| disk.smart.temperature.is_available())
        .count();
    capabilities.push(if storage_temps > 0 {
        Capability::new(
            "storage.temperature",
            "Disk temperature",
            CapabilityStatus::Partial,
            format!("Temperature is available for {storage_temps} disk(s)."),
            "NVMe / SMART",
        )
    } else {
        Capability::new(
            "storage.temperature",
            "Disk temperature",
            CapabilityStatus::Unsupported,
            "Disk temperature is not exposed by the available storage interface.".to_string(),
            "NVMe / SMART",
        )
    });

    let battery_health = if !snapshot.battery.present {
        Capability::new(
            "battery.health",
            "Battery health",
            CapabilityStatus::Unsupported,
            "No battery is present on this system.".to_string(),
            snapshot.battery.source.clone(),
        )
    } else {
        capability_from_metric(
            "battery.health",
            "Battery health",
            &snapshot.battery.health_percent,
            "Battery design/full-charge capacity is not exposed by this device.",
            "Native power management adapter",
        )
    };
    capabilities.push(battery_health);

    let wifi_interfaces: Vec<_> = snapshot
        .network
        .interfaces
        .iter()
        .filter(|interface| interface.kind == crate::models::NetworkKind::Wifi)
        .collect();
    capabilities.push(if wifi_interfaces.is_empty() {
        Capability::new(
            "network.wifi",
            "Wi-Fi details",
            CapabilityStatus::Unsupported,
            "No Wi-Fi interface was detected.".to_string(),
            "Native network adapter",
        )
    } else if wifi_interfaces.iter().any(|i| i.ssid.is_available()) {
        Capability::new(
            "network.wifi",
            "Wi-Fi details",
            CapabilityStatus::Supported,
            "SSID and signal data are available for the active wireless interface."
                .to_string(),
            "Native wireless adapter",
        )
    } else {
        Capability::new(
            "network.wifi",
            "Wi-Fi details",
            CapabilityStatus::Partial,
            "A Wi-Fi interface is present, but the OS did not expose SSID/signal data to this process. Location and privacy permissions may be required on some platforms."
                .to_string(),
            "Native wireless adapter",
        )
    });

    capabilities.push(capability_from_metric(
        "sensors",
        "Hardware sensors",
        &snapshot.sensors.cpu_temperature,
        "No temperature or fan sensors were exposed to this application.",
        "sysinfo components + native sensor adapters",
    ));

    capabilities.push(capability_from_metric(
        "motherboard.secureBoot",
        "Secure Boot",
        &snapshot.motherboard.bios.secure_boot,
        "Secure Boot status is not exposed by this platform.",
        "Firmware / OS security interface",
    ));

    capabilities.push(match &snapshot.motherboard.tpm.present {
        Metric::Available { value: true, .. } => Capability::new(
            "motherboard.tpm",
            "TPM",
            CapabilityStatus::Supported,
            "A TPM or platform security module was detected.".to_string(),
            snapshot.motherboard.tpm.source.clone(),
        ),
        Metric::Available { value: false, .. } => Capability::new(
            "motherboard.tpm",
            "TPM",
            CapabilityStatus::Unsupported,
            "No discrete TPM was reported. This is normal on many systems, including Apple Silicon Macs."
                .to_string(),
            snapshot.motherboard.tpm.source.clone(),
        ),
        Metric::Unsupported {
            requires_permission, ..
        } => Capability::new(
            "motherboard.tpm",
            "TPM",
            if *requires_permission {
                CapabilityStatus::PermissionRestricted
            } else {
                CapabilityStatus::Unsupported
            },
            "TPM information is not exposed to unprivileged applications on this platform."
                .to_string(),
            snapshot.motherboard.tpm.source.clone(),
        ),
    });

    capabilities.push(match &snapshot.host.system_updates {
        Metric::Available { value, .. } => Capability::new(
            "system.updates",
            "Update history",
            CapabilityStatus::Supported,
            format!("{} local update record(s) were found.", value.len()),
            "Native update history",
        ),
        Metric::Unsupported {
            requires_permission,
            ..
        } => Capability::new(
            "system.updates",
            "Update history",
            if *requires_permission {
                CapabilityStatus::PermissionRestricted
            } else {
                CapabilityStatus::Unsupported
            },
            "Installed system update history is not available from a supported local source."
                .to_string(),
            "Native update history",
        ),
    });

    if !privacy.serial_numbers_included {
        capabilities.push(Capability::new(
            "privacy.serials",
            "Serial numbers",
            CapabilityStatus::Unsupported,
            "Serial numbers are hidden by default. Enable them in Settings → Privacy before collecting a snapshot."
                .to_string(),
            "User privacy setting",
        ));
    }

    let total_peripherals = snapshot.peripherals.monitors.len()
        + snapshot.peripherals.keyboards.len()
        + snapshot.peripherals.pointing_devices.len()
        + snapshot.peripherals.audio_devices.len()
        + snapshot.peripherals.cameras.len()
        + snapshot.peripherals.usb_devices.len()
        + snapshot.peripherals.bluetooth_adapters.len()
        + snapshot.peripherals.printers.len();
    capabilities.push(Capability::new(
        "peripherals.inventory",
        "Peripheral inventory",
        if total_peripherals > 0 {
            CapabilityStatus::Supported
        } else {
            CapabilityStatus::Unsupported
        },
        if total_peripherals > 0 {
            format!("{total_peripherals} peripheral record(s) detected.")
        } else {
            "No peripherals were reported by the platform APIs. Device enumeration may be limited by the OS or the current session."
                .to_string()
        },
        "Native device enumeration",
    ));

    capabilities
}

fn capability_from_metric<T>(
    id: &str,
    label: &str,
    metric: &Metric<T>,
    unsupported_detail: &str,
    source: &str,
) -> Capability {
    match metric {
        Metric::Available {
            source: metric_source,
            ..
        } => Capability::new(
            id,
            label,
            CapabilityStatus::Supported,
            format!("Reading available from {metric_source}."),
            source,
        ),
        Metric::Unsupported {
            reason,
            requires_permission,
        } => Capability::new(
            id,
            label,
            if *requires_permission {
                CapabilityStatus::PermissionRestricted
            } else {
                CapabilityStatus::Unsupported
            },
            if reason.trim().is_empty() {
                unsupported_detail.to_string()
            } else {
                reason.clone()
            },
            source,
        ),
    }
}
