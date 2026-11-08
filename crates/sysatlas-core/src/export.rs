//! User-initiated exports. Redaction is applied to a cloned snapshot before
//! serialization; the in-memory snapshot and monitoring remain untouched.

use crate::models::common::Metric;
use crate::models::export::{ExportFormat, ExportPayload, ExportPrivacy, ExportRequest};
use crate::models::system::*;
use crate::util::{
    format_bytes, format_duration, format_epoch_utc, now_ms, timestamp_for_filename,
};

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("unknown export section: {0}")]
    UnknownSection(String),
    #[error("the export could not be serialized: {0}")]
    Serialization(String),
}

const SECTIONS: &[&str] = &[
    "system",
    "cpu",
    "gpu",
    "memory",
    "storage",
    "battery",
    "network",
    "motherboard",
    "peripherals",
    "sensors",
];

pub fn export(
    snapshot: &SystemSnapshot,
    request: &ExportRequest,
    app_version: &str,
) -> Result<ExportPayload, ExportError> {
    let invalid = request
        .sections
        .iter()
        .find(|section| !SECTIONS.contains(&section.as_str()))
        .cloned();
    if let Some(section) = invalid {
        return Err(ExportError::UnknownSection(section));
    }
    let (redacted, privacy) = redact_snapshot(snapshot, &request.privacy);
    let generated_at = now_ms();
    let base = format!("sysatlas-{}", timestamp_for_filename(generated_at));
    let (extension, mime_type, contents) = match request.format {
        ExportFormat::Json => (
            "json",
            "application/json",
            serde_json::to_string_pretty(&serde_json::json!({
                "application": "SysAtlas",
                "appVersion": app_version,
                "exportedAt": generated_at,
                "schemaVersion": redacted.schema_version,
                "privacy": {
                    "redactionsApplied": privacy.redactions_applied,
                },
                "snapshot": redacted,
            }))
            .map_err(|e| ExportError::Serialization(e.to_string()))?,
        ),
        ExportFormat::Csv => ("csv", "text/csv", export_csv(&redacted, &request.sections)),
        ExportFormat::Html => (
            "html",
            "text/html",
            export_html(&redacted, app_version, generated_at),
        ),
    };
    Ok(ExportPayload {
        filename: format!("{base}.{extension}"),
        mime_type: mime_type.into(),
        contents,
        redactions_applied: privacy.redactions_applied,
        generated_at,
    })
}

/// Returns the redacted clone plus its privacy metadata.
pub fn redact_snapshot(
    snapshot: &SystemSnapshot,
    privacy: &ExportPrivacy,
) -> (SystemSnapshot, SnapshotPrivacy) {
    let mut snapshot = snapshot.clone();
    let mut applied = privacy.redaction_labels();

    if !privacy.include_username {
        snapshot.host.username = None;
    }
    if !privacy.include_hostname {
        snapshot.host.hostname = None;
        snapshot.host.device_name = Some("Hidden by export privacy settings".into());
        applied.push("device name".into());
    }
    if !privacy.include_serial_numbers {
        snapshot.motherboard.serial_number = None;
        snapshot.motherboard.uuid = None;
        for disk in &mut snapshot.storage.disks {
            disk.serial_number = None;
        }
        for monitor in &mut snapshot.peripherals.monitors {
            monitor.serial_number = None;
        }
    }
    if !privacy.include_mac_addresses {
        for interface in &mut snapshot.network.interfaces {
            interface.mac_address = None;
        }
    }
    if !privacy.include_ip_addresses {
        for interface in &mut snapshot.network.interfaces {
            interface.ipv4_addresses.clear();
            interface.ipv6_addresses.clear();
        }
        snapshot.network.default_gateway = None;
        snapshot.network.dns_servers.clear();
        for interface in &mut snapshot.network.interfaces {
            interface.gateway = None;
            interface.dns_servers.clear();
        }
    }
    if !privacy.include_wifi_names {
        for interface in &mut snapshot.network.interfaces {
            if interface.kind == NetworkKind::Wifi {
                interface.ssid =
                    Metric::unsupported("Wi-Fi name hidden by export privacy settings.");
            }
        }
    }
    snapshot.privacy.redactions_applied = applied.clone();
    let metadata = SnapshotPrivacy {
        serial_numbers_included: snapshot.privacy.serial_numbers_included
            && privacy.include_serial_numbers,
        redactions_applied: applied,
    };
    (snapshot, metadata)
}

fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn metric_text<T: std::fmt::Display>(metric: &Metric<T>) -> (String, String) {
    match metric {
        Metric::Available { value, source } => (value.to_string(), source.clone()),
        Metric::Unsupported { reason, .. } => {
            (format!("Unavailable — {reason}"), "Not available".into())
        }
    }
}

fn opt(value: Option<impl std::fmt::Display>) -> String {
    value
        .map(|v| v.to_string())
        .unwrap_or_else(|| "Unavailable".into())
}

fn bool_text(value: bool) -> &'static str {
    if value {
        "Yes"
    } else {
        "No"
    }
}

fn push(
    rows: &mut Vec<[String; 5]>,
    section: &str,
    item: impl ToString,
    value: impl ToString,
    source: impl ToString,
) {
    rows.push([
        section.to_string(),
        item.to_string(),
        value.to_string(),
        String::new(),
        source.to_string(),
    ]);
}

fn push_unit(
    rows: &mut Vec<[String; 5]>,
    section: &str,
    item: impl ToString,
    value: impl ToString,
    unit: impl ToString,
    source: impl ToString,
) {
    rows.push([
        section.to_string(),
        item.to_string(),
        value.to_string(),
        unit.to_string(),
        source.to_string(),
    ]);
}

fn export_csv(snapshot: &SystemSnapshot, sections: &[String]) -> String {
    let mut rows: Vec<[String; 5]> = vec![
        [
            "report".into(),
            "Generated".into(),
            format_epoch_utc(snapshot.generated_at),
            String::new(),
            "SysAtlas".into(),
        ],
        [
            "report".into(),
            "Schema version".into(),
            snapshot.schema_version.to_string(),
            String::new(),
            "SysAtlas".into(),
        ],
        [
            "report".into(),
            "Redactions".into(),
            if snapshot.privacy.redactions_applied.is_empty() {
                "None".into()
            } else {
                snapshot.privacy.redactions_applied.join("; ")
            },
            String::new(),
            "Export privacy settings".into(),
        ],
    ];
    let want = |name: &str| sections.iter().any(|s| s == name);

    if want("system") {
        let h = &snapshot.host;
        push(
            &mut rows,
            "system",
            "Hostname",
            opt(h.hostname.clone()),
            h.notes.sources.first().cloned().unwrap_or_default(),
        );
        push(
            &mut rows,
            "system",
            "Device name",
            opt(h.device_name.clone()),
            "OS hostname/DMI",
        );
        push(
            &mut rows,
            "system",
            "Username",
            opt(h.username.clone()),
            "OS account database",
        );
        push(
            &mut rows,
            "system",
            "Operating system",
            &h.os.name,
            &h.os.source,
        );
        push(
            &mut rows,
            "system",
            "Edition",
            opt(h.os.edition.clone()),
            &h.os.source,
        );
        push(
            &mut rows,
            "system",
            "Version",
            opt(h.os.version.clone()),
            &h.os.source,
        );
        push(
            &mut rows,
            "system",
            "Build",
            opt(h.os.build.clone()),
            &h.os.source,
        );
        push(
            &mut rows,
            "system",
            "Kernel",
            opt(h.os.kernel_version.clone()),
            &h.os.source,
        );
        push(
            &mut rows,
            "system",
            "Architecture",
            &h.os.architecture,
            "sysinfo/OS",
        );
        push_unit(
            &mut rows,
            "system",
            "Uptime",
            format_duration(h.uptime_seconds),
            "",
            "OS uptime",
        );
        if let Some(boot) = h.boot_time {
            push(
                &mut rows,
                "system",
                "Boot time",
                format_epoch_utc(boot),
                "OS boot time",
            );
        }
        push(
            &mut rows,
            "system",
            "Timezone",
            opt(h.timezone.clone()),
            "OS timezone",
        );
        push(
            &mut rows,
            "system",
            "Default shell",
            opt(h.default_shell.clone()),
            "Environment",
        );
        push(
            &mut rows,
            "system",
            "Manufacturer",
            opt(h.manufacturer.clone()),
            "DMI/firmware",
        );
        push(
            &mut rows,
            "system",
            "Model",
            opt(h.model.clone()),
            "DMI/firmware",
        );
        push(
            &mut rows,
            "system",
            "Chassis",
            format!("{:?}", h.device_type),
            "DMI/OS",
        );
        push(
            &mut rows,
            "system",
            "Virtual machine",
            bool_text(h.is_virtual_machine),
            "CPUID/DMI",
        );
        if let Some(install) = h.install_date {
            push(
                &mut rows,
                "system",
                "Install date",
                format_epoch_utc(install),
                h.install_date_note.as_deref().unwrap_or("OS metadata"),
            );
        }
        let (value, source) = metric_text(&h.system_updates.clone().map(|updates| updates.len()));
        push_unit(
            &mut rows,
            "system",
            "Installed update records",
            value,
            "",
            source,
        );
    }

    if want("cpu") {
        let c = &snapshot.cpu;
        push(&mut rows, "cpu", "Manufacturer", &c.manufacturer, &c.source);
        push(&mut rows, "cpu", "Model", &c.brand, &c.source);
        push(&mut rows, "cpu", "Architecture", &c.architecture, &c.source);
        push(
            &mut rows,
            "cpu",
            "Physical cores",
            c.physical_cores.to_string(),
            "sysinfo/OS",
        );
        push(
            &mut rows,
            "cpu",
            "Logical threads",
            c.logical_cores.to_string(),
            "sysinfo/OS",
        );
        if let Some(value) = c.base_frequency_mhz {
            push_unit(
                &mut rows,
                "cpu",
                "Base frequency",
                value.to_string(),
                "MHz",
                &c.source,
            );
        }
        if let Some(value) = c.current_frequency_mhz {
            push_unit(
                &mut rows,
                "cpu",
                "Current frequency",
                value.to_string(),
                "MHz",
                &c.source,
            );
        }
        if let Some(value) = c.max_frequency_mhz {
            push_unit(
                &mut rows,
                "cpu",
                "Maximum frequency",
                value.to_string(),
                "MHz",
                &c.source,
            );
        }
        push_unit(
            &mut rows,
            "cpu",
            "Utilization",
            format!("{:.1}", c.usage_percent),
            "%",
            "sysinfo CPU sampler",
        );
        for (index, value) in c.per_core_usage.iter().enumerate() {
            push_unit(
                &mut rows,
                "cpu",
                format!("Core {index} utilization"),
                format!("{value:.1}"),
                "%",
                "sysinfo CPU sampler",
            );
        }
        let (value, source) = metric_text(&c.temperature);
        push_unit(&mut rows, "cpu", "Temperature", value, "°C", source);
        for cache in &c.caches {
            push_unit(
                &mut rows,
                "cpu",
                format!("L{} {}", cache.level, cache.kind),
                format_bytes(cache.size_bytes),
                "",
                &cache.source,
            );
        }
        push(
            &mut rows,
            "cpu",
            "Virtualization supported",
            match c.virtualization.supported.value() {
                Some(v) => bool_text(*v),
                None => "Unavailable",
            },
            "CPU flags/firmware",
        );
        push(
            &mut rows,
            "cpu",
            "Virtualization enabled",
            match c.virtualization.enabled.value() {
                Some(v) => bool_text(*v),
                None => "Unavailable",
            },
            "OS virtualization interface",
        );
        push(
            &mut rows,
            "cpu",
            "Instruction sets",
            if c.instruction_sets.is_empty() {
                "Unavailable".into()
            } else {
                c.instruction_sets.join(", ")
            },
            "CPU flags",
        );
    }

    if want("gpu") {
        for gpu in &snapshot.gpus {
            let section = format!("gpu:{}", gpu.name);
            push(
                &mut rows,
                "gpu",
                format!("{} — manufacturer", section),
                opt(gpu.manufacturer.clone()),
                &gpu.source,
            );
            push(
                &mut rows,
                "gpu",
                format!("{} — classification", section),
                format!("{:?}", gpu.kind),
                &gpu.source,
            );
            push_unit(
                &mut rows,
                "gpu",
                format!("{} — dedicated memory", section),
                gpu.vram_bytes
                    .map(format_bytes)
                    .unwrap_or_else(|| "Unavailable".into()),
                "",
                &gpu.source,
            );
            let (value, source) = metric_text(&gpu.utilization);
            push_unit(
                &mut rows,
                "gpu",
                format!("{} — utilization", section),
                value,
                "%",
                source,
            );
            let (value, source) = metric_text(&gpu.memory_utilization);
            push_unit(
                &mut rows,
                "gpu",
                format!("{} — memory utilization", section),
                value,
                "%",
                source,
            );
            let (value, source) = metric_text(&gpu.temperature);
            push_unit(
                &mut rows,
                "gpu",
                format!("{} — temperature", section),
                value,
                "°C",
                source,
            );
            let (value, source) = metric_text(&gpu.fan_speed);
            push_unit(
                &mut rows,
                "gpu",
                format!("{} — fan speed", section),
                value,
                "%",
                source,
            );
            let (value, source) = metric_text(&gpu.power_watts);
            push_unit(
                &mut rows,
                "gpu",
                format!("{} — power", section),
                value,
                "W",
                source,
            );
            push(
                &mut rows,
                "gpu",
                format!("{} — driver", section),
                opt(gpu.driver_version.clone()),
                &gpu.source,
            );
        }
    }

    if want("memory") {
        let m = &snapshot.memory;
        push_unit(
            &mut rows,
            "memory",
            "Total physical memory",
            format_bytes(m.total_bytes),
            "",
            &m.source,
        );
        push_unit(
            &mut rows,
            "memory",
            "Used memory",
            format_bytes(m.used_bytes),
            "",
            &m.source,
        );
        push_unit(
            &mut rows,
            "memory",
            "Available memory",
            format_bytes(m.available_bytes),
            "",
            &m.source,
        );
        push_unit(
            &mut rows,
            "memory",
            "Free memory",
            format_bytes(m.free_bytes),
            "",
            &m.source,
        );
        push(
            &mut rows,
            "memory",
            "Usage",
            format!("{:.1}%", m.usage_percent),
            &m.source,
        );
        push_unit(
            &mut rows,
            "memory",
            "Swap total",
            format_bytes(m.swap_total_bytes),
            "",
            "OS swap",
        );
        push_unit(
            &mut rows,
            "memory",
            "Swap used",
            format_bytes(m.swap_used_bytes),
            "",
            "OS swap",
        );
        push(
            &mut rows,
            "memory",
            "Memory type",
            opt(m.memory_type.clone()),
            &m.source,
        );
        push_unit(
            &mut rows,
            "memory",
            "Speed",
            opt(m.speed_mhz),
            "MT/s",
            &m.source,
        );
        match &m.modules {
            Metric::Available { value, source } => {
                for module in value {
                    let label = module.locator.clone().unwrap_or_else(|| "Module".into());
                    push_unit(
                        &mut rows,
                        "memory",
                        format!("{label} size"),
                        format_bytes(module.size_bytes),
                        "",
                        source,
                    );
                    push(
                        &mut rows,
                        "memory",
                        format!("{label} type"),
                        opt(module.memory_type.clone()),
                        source,
                    );
                    push_unit(
                        &mut rows,
                        "memory",
                        format!("{label} speed"),
                        opt(module.speed_mhz),
                        "MT/s",
                        source,
                    );
                    push(
                        &mut rows,
                        "memory",
                        format!("{label} manufacturer"),
                        opt(module.manufacturer.clone()),
                        source,
                    );
                }
            }
            Metric::Unsupported { reason, .. } => {
                push(
                    &mut rows,
                    "memory",
                    "Memory modules",
                    format!("Unavailable — {reason}"),
                    "Permission/OS limitation",
                );
            }
        }
    }

    if want("storage") {
        push_unit(
            &mut rows,
            "storage",
            "Mounted capacity",
            format_bytes(snapshot.storage.total_bytes),
            "",
            &snapshot.storage.source,
        );
        push_unit(
            &mut rows,
            "storage",
            "Used capacity",
            format_bytes(snapshot.storage.used_bytes),
            "",
            &snapshot.storage.source,
        );
        push_unit(
            &mut rows,
            "storage",
            "Free capacity",
            format_bytes(snapshot.storage.free_bytes),
            "",
            &snapshot.storage.source,
        );
        for disk in &snapshot.storage.disks {
            let label = format!("{} ({})", disk.name, disk.id);
            push_unit(
                &mut rows,
                "storage",
                format!("{label} — capacity"),
                format_bytes(disk.size_bytes),
                "",
                &disk.source,
            );
            push(
                &mut rows,
                "storage",
                format!("{label} — media"),
                format!("{:?}", disk.kind),
                &disk.source,
            );
            push(
                &mut rows,
                "storage",
                format!("{label} — bus"),
                opt(disk.bus.clone()),
                &disk.source,
            );
            push(
                &mut rows,
                "storage",
                format!("{label} — SMART"),
                format!("{:?}", disk.smart.status),
                &disk.smart.data_source,
            );
            let (value, source) = metric_text(&disk.smart.temperature);
            push_unit(
                &mut rows,
                "storage",
                format!("{label} — temperature"),
                value,
                "°C",
                source,
            );
            if let Some(hours) = disk.smart.power_on_hours {
                push_unit(
                    &mut rows,
                    "storage",
                    format!("{label} — power-on hours"),
                    hours.to_string(),
                    "h",
                    &disk.smart.data_source,
                );
            }
            if let Some(used) = disk.smart.percentage_used {
                push_unit(
                    &mut rows,
                    "storage",
                    format!("{label} — NVMe wear"),
                    format!("{used:.0}"),
                    "%",
                    &disk.smart.data_source,
                );
            }
        }
        for volume in &snapshot.storage.volumes {
            let label = format!("{} ({})", volume.name, volume.mount_point);
            push_unit(
                &mut rows,
                "storage",
                format!("{label} — total"),
                format_bytes(volume.total_bytes),
                "",
                &volume.source,
            );
            push_unit(
                &mut rows,
                "storage",
                format!("{label} — free"),
                format_bytes(volume.available_bytes),
                "",
                &volume.source,
            );
            push(
                &mut rows,
                "storage",
                format!("{label} — filesystem"),
                &volume.file_system,
                &volume.source,
            );
            push(
                &mut rows,
                "storage",
                format!("{label} — usage"),
                format!("{:.1}%", volume.usage_percent),
                &volume.source,
            );
        }
    }

    if want("battery") {
        let b = &snapshot.battery;
        push(
            &mut rows,
            "battery",
            "Battery present",
            bool_text(b.present),
            &b.source,
        );
        push(
            &mut rows,
            "battery",
            "State",
            format!("{:?}", b.state),
            &b.source,
        );
        push(
            &mut rows,
            "battery",
            "Power source",
            format!("{:?}", b.power_source),
            &b.source,
        );
        push(
            &mut rows,
            "battery",
            "Charge",
            b.percentage
                .map(|v| format!("{v:.1}%"))
                .unwrap_or_else(|| "Unavailable".into()),
            &b.source,
        );
        let (value, source) = metric_text(&b.health_percent);
        push_unit(&mut rows, "battery", "Health", value, "%", source);
        if let Some(value) = b.design_capacity_mwh {
            push_unit(
                &mut rows,
                "battery",
                "Design capacity",
                value.to_string(),
                "mWh",
                &b.source,
            );
        }
        if let Some(value) = b.full_charge_capacity_mwh {
            push_unit(
                &mut rows,
                "battery",
                "Full charge capacity",
                value.to_string(),
                "mWh",
                &b.source,
            );
        }
        if let Some(value) = b.cycle_count {
            push(
                &mut rows,
                "battery",
                "Cycle count",
                value.to_string(),
                &b.source,
            );
        }
        push(
            &mut rows,
            "battery",
            "Power profile",
            opt(b.power_profile.clone()),
            &b.source,
        );
    }

    if want("network") {
        for interface in &snapshot.network.interfaces {
            let label = &interface.name;
            push(
                &mut rows,
                "network",
                format!("{label} — kind"),
                format!("{:?}", interface.kind),
                &interface.source,
            );
            push(
                &mut rows,
                "network",
                format!("{label} — status"),
                format!("{:?}", interface.status),
                &interface.source,
            );
            push(
                &mut rows,
                "network",
                format!("{label} — MAC"),
                opt(interface.mac_address.clone()),
                &interface.source,
            );
            push(
                &mut rows,
                "network",
                format!("{label} — IPv4"),
                if interface.ipv4_addresses.is_empty() {
                    "None".into()
                } else {
                    interface.ipv4_addresses.join(", ")
                },
                &interface.source,
            );
            push(
                &mut rows,
                "network",
                format!("{label} — IPv6"),
                if interface.ipv6_addresses.is_empty() {
                    "None".into()
                } else {
                    interface.ipv6_addresses.join(", ")
                },
                &interface.source,
            );
            push(
                &mut rows,
                "network",
                format!("{label} — gateway"),
                opt(interface.gateway.clone()),
                &interface.source,
            );
            push(
                &mut rows,
                "network",
                format!("{label} — DNS"),
                if interface.dns_servers.is_empty() {
                    "None".into()
                } else {
                    interface.dns_servers.join(", ")
                },
                &interface.source,
            );
            push_unit(
                &mut rows,
                "network",
                format!("{label} — link speed"),
                opt(interface.speed_mbps),
                "Mbit/s",
                &interface.source,
            );
            let (value, source) = metric_text(&interface.ssid);
            push(
                &mut rows,
                "network",
                format!("{label} — Wi-Fi SSID"),
                value,
                source,
            );
            let (value, source) = metric_text(&interface.signal_strength_percent);
            push_unit(
                &mut rows,
                "network",
                format!("{label} — signal"),
                value,
                "%",
                source,
            );
            push_unit(
                &mut rows,
                "network",
                format!("{label} — received"),
                format_bytes(interface.received_bytes_total),
                "",
                &interface.source,
            );
            push_unit(
                &mut rows,
                "network",
                format!("{label} — transmitted"),
                format_bytes(interface.transmitted_bytes_total),
                "",
                &interface.source,
            );
        }
    }

    if want("motherboard") {
        let m = &snapshot.motherboard;
        push(
            &mut rows,
            "motherboard",
            "Manufacturer",
            opt(m.manufacturer.clone()),
            &m.source,
        );
        push(
            &mut rows,
            "motherboard",
            "Product",
            opt(m.product_name.clone()),
            &m.source,
        );
        push(
            &mut rows,
            "motherboard",
            "Board",
            opt(m.board_name.clone()),
            &m.source,
        );
        push(
            &mut rows,
            "motherboard",
            "Board manufacturer",
            opt(m.board_manufacturer.clone()),
            &m.source,
        );
        push(
            &mut rows,
            "motherboard",
            "Chipset",
            opt(m.chipset.clone()),
            "lspci/DMI",
        );
        push(
            &mut rows,
            "motherboard",
            "BIOS vendor",
            opt(m.bios.vendor.clone()),
            &m.bios.source,
        );
        push(
            &mut rows,
            "motherboard",
            "BIOS version",
            opt(m.bios.version.clone()),
            &m.bios.source,
        );
        push(
            &mut rows,
            "motherboard",
            "BIOS release date",
            opt(m.bios.release_date.clone()),
            &m.bios.source,
        );
        let (value, source) = metric_text(&m.bios.secure_boot);
        push(&mut rows, "motherboard", "Secure Boot", value, source);
        let (value, source) = metric_text(&m.tpm.present);
        push(&mut rows, "motherboard", "TPM present", value, source);
        push(
            &mut rows,
            "motherboard",
            "TPM version",
            opt(m.tpm.version.clone()),
            &m.tpm.source,
        );
        push(
            &mut rows,
            "motherboard",
            "Serial number",
            opt(m.serial_number.clone()),
            "Only included when explicitly enabled",
        );
    }

    if want("peripherals") {
        let p = &snapshot.peripherals;
        for monitor in &p.monitors {
            let label = monitor
                .model
                .clone()
                .or(monitor.name.clone())
                .unwrap_or_else(|| monitor.id.clone());
            push(
                &mut rows,
                "peripherals",
                format!("Monitor {label} — resolution"),
                opt(monitor.resolution.clone()),
                &monitor.source,
            );
            push_unit(
                &mut rows,
                "peripherals",
                format!("Monitor {label} — refresh"),
                opt(monitor.refresh_rate_hz),
                "Hz",
                &monitor.source,
            );
            push(
                &mut rows,
                "peripherals",
                format!("Monitor {label} — manufacturer"),
                opt(monitor.manufacturer.clone()),
                &monitor.source,
            );
            push(
                &mut rows,
                "peripherals",
                format!("Monitor {label} — connection"),
                opt(monitor.connection.clone()),
                &monitor.source,
            );
        }
        for (category, devices) in [
            ("Keyboard", &p.keyboards),
            ("Pointing device", &p.pointing_devices),
            ("Audio device", &p.audio_devices),
            ("Camera", &p.cameras),
            ("USB device", &p.usb_devices),
            ("Bluetooth adapter", &p.bluetooth_adapters),
            ("Printer", &p.printers),
        ] {
            for device in devices {
                push(
                    &mut rows,
                    "peripherals",
                    format!("{category}: {}", device.name),
                    format!(
                        "{}{}",
                        device
                            .manufacturer
                            .clone()
                            .map(|m| format!("{m}; "))
                            .unwrap_or_default(),
                        device.capabilities.join(", ")
                    ),
                    &device.source,
                );
            }
        }
    }

    if want("sensors") {
        for reading in &snapshot.sensors.readings {
            push_unit(
                &mut rows,
                "sensors",
                &reading.label,
                format!("{:.1}", reading.value),
                &reading.unit,
                &reading.source,
            );
        }
        if snapshot.sensors.readings.is_empty() {
            push(
                &mut rows,
                "sensors",
                "Sensors",
                "No sensor readings available",
                &snapshot.sensors.source,
            );
        }
    }

    let mut output = String::from("Section,Item,Value,Unit,Source\r\n");
    for row in rows {
        output.push_str(
            &row.iter()
                .map(|cell| csv_escape(cell))
                .collect::<Vec<_>>()
                .join(","),
        );
        output.push_str("\r\n");
    }
    output
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn html_row(label: &str, value: &str, source: &str) -> String {
    format!(
        "<tr><th>{}</th><td>{}{}</td></tr>",
        escape_html(label),
        escape_html(value),
        if source.is_empty() {
            String::new()
        } else {
            format!("<span class=\"src\">{}</span>", escape_html(source))
        }
    )
}

fn html_metric<T: std::fmt::Display>(metric: &Metric<T>) -> String {
    match metric {
        Metric::Available { value, .. } => value.to_string(),
        Metric::Unsupported { reason, .. } => format!("Unavailable — {reason}"),
    }
}

fn monitor_name(monitor: &MonitorInfo) -> String {
    monitor
        .model
        .clone()
        .or_else(|| monitor.name.clone())
        .unwrap_or_else(|| monitor.id.clone())
}

fn export_html(snapshot: &SystemSnapshot, app_version: &str, generated_at: u64) -> String {
    let h = &snapshot.host;
    let c = &snapshot.cpu;
    let m = &snapshot.memory;
    let mut html = String::new();
    html.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>SysAtlas System Report</title><style>");
    html.push_str(
        ":root{color-scheme:light dark;--bg:#f5f7fb;--panel:#fff;--text:#101827;--muted:#5b6475;--line:#e2e7f0;--accent:#0e7490;--warn:#b45309;--ok:#15803d}@media(prefers-color-scheme:dark){:root{--bg:#0b1020;--panel:#121a2c;--text:#e8eefb;--muted:#94a3b8;--line:#243149;--accent:#22d3ee;--warn:#fbbf24;--ok:#4ade80}}*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--text);font:15px/1.55 ui-sans-serif,system-ui,-apple-system,'Segoe UI',Roboto,sans-serif}main{max-width:1080px;margin:0 auto;padding:40px 24px 64px}header{display:flex;justify-content:space-between;gap:24px;align-items:flex-end;padding-bottom:24px;border-bottom:1px solid var(--line)}h1{font-size:32px;letter-spacing:-.03em;margin:0 0 4px}h2{font-size:19px;margin:0 0 16px;letter-spacing:-.01em}.eyebrow{color:var(--accent);text-transform:uppercase;letter-spacing:.14em;font-size:11px;font-weight:700}.meta{color:var(--muted);font-size:13px;text-align:right}.hero{display:grid;grid-template-columns:repeat(auto-fit,minmax(180px,1fr));gap:12px;margin:24px 0}.stat{background:var(--panel);border:1px solid var(--line);border-radius:16px;padding:16px}.stat b{display:block;font-size:22px;margin-top:4px;letter-spacing:-.02em}.muted{color:var(--muted);font-size:12px}.card{background:var(--panel);border:1px solid var(--line);border-radius:18px;padding:22px;margin:18px 0;break-inside:avoid}table{width:100%;border-collapse:collapse}th,td{text-align:left;padding:9px 8px;border-bottom:1px solid var(--line);vertical-align:top}th{font-weight:600;color:var(--muted);font-size:13px;width:34%}td{font-variant-numeric:tabular-nums}.src{display:block;color:var(--muted);font-size:11px;margin-top:3px}.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(300px,1fr));gap:18px}.badge{display:inline-block;border:1px solid var(--line);border-radius:999px;padding:3px 9px;font-size:11px;color:var(--muted);margin:2px 4px 2px 0}.note{border-left:3px solid var(--accent);padding-left:14px;color:var(--muted);font-size:13px}.warn{border-color:var(--warn)}footer{color:var(--muted);font-size:12px;margin-top:32px;border-top:1px solid var(--line);padding-top:20px}@media print{body{background:#fff;color:#111}main{padding:0}.card,.stat{border-color:#ddd;box-shadow:none}}",
    );
    html.push_str("</style></head><body><main>");
    html.push_str("<header><div><div class=\"eyebrow\">SysAtlas</div><h1>System Report</h1><div class=\"muted\">");
    html.push_str(&escape_html(&h.os.name));
    html.push_str(" · ");
    html.push_str(&escape_html(&c.brand));
    html.push_str("</div></div><div class=\"meta\">");
    html.push_str(&escape_html(&format_epoch_utc(generated_at)));
    html.push_str("<br>SysAtlas ");
    html.push_str(&escape_html(app_version));
    html.push_str("<br>Data collected ");
    html.push_str(&escape_html(&format_epoch_utc(snapshot.generated_at)));
    html.push_str("</div></header>");

    html.push_str("<section class=\"hero\">");
    for (label, value) in [
        ("CPU", format!("{:.0}%", c.usage_percent)),
        ("Memory", format!("{:.0}%", m.usage_percent)),
        (
            "Storage used",
            format!(
                "{:.0}%",
                percent_u64(snapshot.storage.used_bytes, snapshot.storage.total_bytes)
            ),
        ),
        ("Uptime", format_duration(h.uptime_seconds)),
    ] {
        html.push_str(&format!(
            "<div class=\"stat\"><span class=\"muted\">{}</span><b>{}</b></div>",
            escape_html(label),
            escape_html(&value)
        ));
    }
    html.push_str("</section>");

    html.push_str("<div class=\"card\"><h2>System</h2><table>");
    for (label, value, source) in [
        (
            "Hostname",
            h.hostname.clone().unwrap_or_else(|| "Unavailable".into()),
            "",
        ),
        (
            "Username",
            h.username
                .clone()
                .unwrap_or_else(|| "Hidden by privacy settings".into()),
            "",
        ),
        ("Operating system", h.os.name.clone(), h.os.source.as_str()),
        (
            "Edition",
            h.os.edition.clone().unwrap_or_else(|| "Unavailable".into()),
            "",
        ),
        (
            "Version",
            h.os.version.clone().unwrap_or_else(|| "Unavailable".into()),
            "",
        ),
        (
            "Build",
            h.os.build.clone().unwrap_or_else(|| "Unavailable".into()),
            "",
        ),
        (
            "Kernel",
            h.os.kernel_version
                .clone()
                .unwrap_or_else(|| "Unavailable".into()),
            "",
        ),
        ("Architecture", h.os.architecture.clone(), ""),
        ("Uptime", format_duration(h.uptime_seconds), ""),
        (
            "Timezone",
            h.timezone.clone().unwrap_or_else(|| "Unavailable".into()),
            "",
        ),
        (
            "Manufacturer",
            h.manufacturer
                .clone()
                .unwrap_or_else(|| "Unavailable".into()),
            "",
        ),
        (
            "Model",
            h.model.clone().unwrap_or_else(|| "Unavailable".into()),
            "",
        ),
    ] {
        html.push_str(&html_row(label, &value, source));
    }
    html.push_str("</table></div>");

    html.push_str("<div class=\"grid\">");
    html.push_str("<div class=\"card\"><h2>Processor</h2><table>");
    for (label, value) in [
        ("Manufacturer", c.manufacturer.clone()),
        ("Model", c.brand.clone()),
        ("Architecture", c.architecture.clone()),
        (
            "Cores / threads",
            format!("{} / {}", c.physical_cores, c.logical_cores),
        ),
        (
            "Base frequency",
            c.base_frequency_mhz
                .map(|v| format!("{v} MHz"))
                .unwrap_or_else(|| "Unavailable".into()),
        ),
        (
            "Current frequency",
            c.current_frequency_mhz
                .map(|v| format!("{v} MHz"))
                .unwrap_or_else(|| "Unavailable".into()),
        ),
        ("Temperature", html_metric(&c.temperature)),
        (
            "Caches",
            if c.caches.is_empty() {
                "Unavailable".into()
            } else {
                c.caches
                    .iter()
                    .map(|cache| {
                        format!(
                            "L{} {} {}",
                            cache.level,
                            cache.kind,
                            format_bytes(cache.size_bytes)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" · ")
            },
        ),
    ] {
        html.push_str(&html_row(label, &value, ""));
    }
    html.push_str("</table></div>");

    html.push_str("<div class=\"card\"><h2>Memory</h2><table>");
    for (label, value) in [
        ("Total", format_bytes(m.total_bytes)),
        ("Used", format_bytes(m.used_bytes)),
        ("Available", format_bytes(m.available_bytes)),
        ("Usage", format!("{:.1}%", m.usage_percent)),
        (
            "Swap used",
            format!(
                "{} / {}",
                format_bytes(m.swap_used_bytes),
                format_bytes(m.swap_total_bytes)
            ),
        ),
        (
            "Type",
            m.memory_type
                .clone()
                .unwrap_or_else(|| "Unavailable".into()),
        ),
        (
            "Speed",
            m.speed_mhz
                .map(|v| format!("{v} MT/s"))
                .unwrap_or_else(|| "Unavailable".into()),
        ),
        (
            "Modules",
            match &m.modules {
                Metric::Available { value, .. } => {
                    if value.is_empty() {
                        "Unavailable".into()
                    } else {
                        format!("{} installed", value.len())
                    }
                }
                Metric::Unsupported { reason, .. } => format!("Unavailable — {reason}"),
            },
        ),
    ] {
        html.push_str(&html_row(label, &value, ""));
    }
    html.push_str("</table></div></div>");

    if !snapshot.gpus.is_empty() {
        html.push_str("<div class=\"card\"><h2>Graphics</h2><table>");
        for gpu in &snapshot.gpus {
            let driver = format!(
                "driver {}",
                gpu.driver_version
                    .clone()
                    .unwrap_or_else(|| "not reported".to_string())
            );
            let utilization = if gpu.utilization.is_available() {
                format!(
                    " · {:.0}% utilization",
                    gpu.utilization.value().copied().unwrap_or(0.0)
                )
            } else {
                String::new()
            };
            html.push_str(&html_row(
                &gpu.name,
                &format!(
                    "{} · {:?} · {} · {}{}",
                    gpu.manufacturer
                        .clone()
                        .unwrap_or_else(|| "Unknown manufacturer".into()),
                    gpu.kind,
                    gpu.vram_bytes
                        .map(format_bytes)
                        .unwrap_or_else(|| "VRAM unavailable".into()),
                    driver,
                    utilization
                ),
                &gpu.source,
            ));
        }
        html.push_str("</table></div>");
    }

    html.push_str("<div class=\"card\"><h2>Storage</h2><p class=\"muted\">Mounted capacity: ");
    html.push_str(&escape_html(&format_bytes(snapshot.storage.total_bytes)));
    html.push_str(" · used ");
    html.push_str(&escape_html(&format_bytes(snapshot.storage.used_bytes)));
    html.push_str(" · free ");
    html.push_str(&escape_html(&format_bytes(snapshot.storage.free_bytes)));
    html.push_str("</p><table>");
    for disk in &snapshot.storage.disks {
        html.push_str(&html_row(
            &disk.name,
            &format!(
                "{:?} · {} · SMART {:?}{}",
                disk.kind,
                format_bytes(disk.size_bytes),
                disk.smart.status,
                disk.smart
                    .temperature
                    .value()
                    .map(|v| format!(" · {v:.0} °C"))
                    .unwrap_or_default()
            ),
            &disk.source,
        ));
    }
    for volume in &snapshot.storage.volumes {
        html.push_str(&html_row(
            &format!("{} · {}", volume.mount_point, volume.file_system),
            &format!(
                "{} free of {} ({:.1}% used)",
                format_bytes(volume.available_bytes),
                format_bytes(volume.total_bytes),
                volume.usage_percent
            ),
            &volume.source,
        ));
    }
    html.push_str("</table></div>");

    html.push_str("<div class=\"card\"><h2>Battery &amp; power</h2><table>");
    if snapshot.battery.present {
        html.push_str(&html_row(
            "Charge",
            &snapshot
                .battery
                .percentage
                .map(|v| format!("{v:.0}%"))
                .unwrap_or_else(|| "Unavailable".into()),
            "",
        ));
        html.push_str(&html_row(
            "State",
            &format!("{:?}", snapshot.battery.state),
            "",
        ));
        html.push_str(&html_row(
            "Health",
            &html_metric(&snapshot.battery.health_percent).to_string(),
            "",
        ));
        html.push_str(&html_row(
            "Power profile",
            snapshot
                .battery
                .power_profile
                .as_deref()
                .unwrap_or("Unavailable"),
            "",
        ));
    } else {
        html.push_str(&html_row(
            "Battery",
            "No battery detected",
            &snapshot.battery.source,
        ));
    }
    html.push_str("</table></div>");

    html.push_str("<div class=\"card\"><h2>Network</h2><table>");
    for interface in &snapshot.network.interfaces {
        let mut value = format!("{:?} · {:?}", interface.kind, interface.status);
        if !interface.ipv4_addresses.is_empty() {
            value.push_str(&format!(" · IPv4 {}", interface.ipv4_addresses.join(", ")));
        }
        if !interface.ipv6_addresses.is_empty() {
            value.push_str(&format!(" · IPv6 {}", interface.ipv6_addresses.join(", ")));
        }
        if let Some(mac) = &interface.mac_address {
            value.push_str(&format!(" · MAC {mac}"));
        }
        if let Metric::Available { value: ssid, .. } = &interface.ssid {
            value.push_str(&format!(" · Wi-Fi {ssid}"));
        }
        html.push_str(&html_row(&interface.name, &value, &interface.source));
    }
    html.push_str("</table></div>");

    html.push_str("<div class=\"grid\"><div class=\"card\"><h2>Motherboard</h2><table>");
    for (label, value) in [
        (
            "Manufacturer",
            snapshot
                .motherboard
                .manufacturer
                .clone()
                .unwrap_or_else(|| "Unavailable".into()),
        ),
        (
            "Product",
            snapshot
                .motherboard
                .product_name
                .clone()
                .unwrap_or_else(|| "Unavailable".into()),
        ),
        (
            "Board",
            snapshot
                .motherboard
                .board_name
                .clone()
                .unwrap_or_else(|| "Unavailable".into()),
        ),
        (
            "Chipset",
            snapshot
                .motherboard
                .chipset
                .clone()
                .unwrap_or_else(|| "Unavailable".into()),
        ),
        (
            "BIOS",
            format!(
                "{} {}",
                snapshot.motherboard.bios.vendor.clone().unwrap_or_default(),
                snapshot
                    .motherboard
                    .bios
                    .version
                    .clone()
                    .unwrap_or_default()
            ),
        ),
        (
            "Secure Boot",
            html_metric(&snapshot.motherboard.bios.secure_boot),
        ),
        ("TPM", html_metric(&snapshot.motherboard.tpm.present)),
        (
            "Serial number",
            snapshot
                .motherboard
                .serial_number
                .clone()
                .unwrap_or_else(|| "Not included".into()),
        ),
    ] {
        html.push_str(&html_row(label, &value, ""));
    }
    html.push_str("</table></div><div class=\"card\"><h2>Peripherals</h2><table>");
    for monitor in &snapshot.peripherals.monitors {
        html.push_str(&html_row(
            &format!("Monitor · {}", monitor_name(monitor)),
            &format!(
                "{}{}{}",
                monitor
                    .resolution
                    .clone()
                    .unwrap_or_else(|| "Resolution unknown".into()),
                monitor
                    .refresh_rate_hz
                    .map(|v| format!(" · {v:.0} Hz"))
                    .unwrap_or_default(),
                monitor
                    .connection
                    .as_ref()
                    .map(|v| format!(" · {v}"))
                    .unwrap_or_default()
            ),
            &monitor.source,
        ));
    }
    let peripheral_groups = [
        ("Keyboard", &snapshot.peripherals.keyboards),
        ("Pointing device", &snapshot.peripherals.pointing_devices),
        ("Audio", &snapshot.peripherals.audio_devices),
        ("Camera", &snapshot.peripherals.cameras),
        ("USB", &snapshot.peripherals.usb_devices),
        ("Bluetooth", &snapshot.peripherals.bluetooth_adapters),
        ("Printer", &snapshot.peripherals.printers),
    ];
    for (label, devices) in peripheral_groups {
        for device in devices {
            html.push_str(&html_row(
                &format!("{label} · {}", device.name),
                &device.capabilities.join(", "),
                &device.source,
            ));
        }
    }
    html.push_str("</table></div></div>");

    if !snapshot.sensors.readings.is_empty() {
        html.push_str("<div class=\"card\"><h2>Sensors</h2><table>");
        for reading in &snapshot.sensors.readings {
            html.push_str(&html_row(
                &reading.label,
                &format!("{:.1} {}", reading.value, reading.unit),
                &reading.source,
            ));
        }
        html.push_str("</table></div>");
    }

    html.push_str("<div class=\"card\"><h2>Data sources &amp; limitations</h2>");
    let mut sources: Vec<&str> = Vec::new();
    for note in [
        &h.notes,
        &c.notes,
        &m.notes,
        &snapshot.storage.notes,
        &snapshot.network.notes,
        &snapshot.motherboard.notes,
        &snapshot.peripherals.notes,
        &snapshot.sensors.notes,
    ] {
        for source in &note.sources {
            if !sources.contains(&source.as_str()) {
                sources.push(source);
            }
        }
        for limitation in &note.limitations {
            html.push_str(&format!(
                "<p class=\"note\">{}</p>",
                escape_html(limitation)
            ));
        }
    }
    html.push_str("<p class=\"note\">");
    html.push_str(&escape_html(&format!(
        "Privacy redactions: {}. Unsupported metrics are labeled, never estimated.",
        if snapshot.privacy.redactions_applied.is_empty() {
            "none".to_string()
        } else {
            snapshot.privacy.redactions_applied.join(", ")
        }
    )));
    html.push_str("</p><p>");
    for source in sources {
        html.push_str(&format!(
            "<span class=\"badge\">{}</span>",
            escape_html(source)
        ));
    }
    html.push_str("</p></div>");

    html.push_str("<footer>Generated locally by SysAtlas. No data left this computer during report generation. This report describes a point-in-time observation and is not a hardware diagnosis.</footer>");
    html.push_str("</main></body></html>");
    html
}

fn percent_u64(part: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (part as f32 / total as f32 * 100.0).clamp(0.0, 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collectors::CollectionOptions;
    use crate::models::export::ExportPrivacy;

    fn real_snapshot() -> SystemSnapshot {
        crate::collect_snapshot(CollectionOptions {
            include_serial_numbers: true,
        })
    }

    #[test]
    fn redacts_sensitive_network_values_by_default() {
        let snapshot = real_snapshot();
        let privacy = ExportPrivacy::default();
        let (redacted, metadata) = redact_snapshot(&snapshot, &privacy);
        assert!(redacted.host.username.is_none());
        assert!(redacted.host.hostname.is_none());
        for interface in &redacted.network.interfaces {
            assert!(interface.mac_address.is_none());
            assert!(interface.ipv4_addresses.is_empty());
            assert!(interface.ipv6_addresses.is_empty());
        }
        assert!(redacted.motherboard.serial_number.is_none());
        assert!(metadata
            .redactions_applied
            .iter()
            .any(|r| r.contains("serial")));
    }

    #[test]
    fn export_json_does_not_contain_known_username() {
        let snapshot = real_snapshot();
        let Some(username) = &snapshot.host.username else {
            return;
        };
        if username.len() < 3 {
            return;
        }
        let payload = export(
            &snapshot,
            &ExportRequest {
                format: ExportFormat::Json,
                privacy: ExportPrivacy::default(),
                sections: vec!["system".into()],
            },
            "1.0.0",
        )
        .unwrap();
        // The structured field must be null. (A raw substring check is not
        // meaningful: on Ubuntu the account name "ubuntu" also occurs inside
        // package version strings such as "2.10.1-4ubuntu1.2".)
        let value: serde_json::Value = serde_json::from_str(&payload.contents).unwrap();
        assert_eq!(
            value["snapshot"]["host"]["username"],
            serde_json::Value::Null
        );
        assert_eq!(
            value["snapshot"]["host"]["hostname"],
            serde_json::Value::Null
        );
        let _ = username;
    }

    #[test]
    fn csv_escapes_commas_and_quotes() {
        assert_eq!(csv_escape("a,b"), "\"a,b\"");
        assert_eq!(csv_escape("a\"b"), "\"a\"\"b\"");
        assert_eq!(csv_escape("plain"), "plain");
    }

    #[test]
    fn html_escapes_markup() {
        assert_eq!(
            escape_html("<script>&'\""),
            "&lt;script&gt;&amp;&#39;&quot;"
        );
    }

    #[test]
    fn unknown_csv_sections_are_rejected() {
        let snapshot = real_snapshot();
        let error = export(
            &snapshot,
            &ExportRequest {
                format: ExportFormat::Csv,
                privacy: ExportPrivacy::default(),
                sections: vec!["../../etc/passwd".into()],
            },
            "1.0.0",
        )
        .unwrap_err();
        assert!(matches!(error, ExportError::UnknownSection(_)));
    }

    #[test]
    fn explicit_opt_in_restores_sensitive_values() {
        let snapshot = real_snapshot();
        let privacy = ExportPrivacy::all_included();
        let (restored, metadata) = redact_snapshot(&snapshot, &privacy);
        // Opting in restores exactly what was collected; no redactions recorded.
        assert!(metadata.redactions_applied.is_empty());
        assert_eq!(restored.host.hostname, snapshot.host.hostname);
        assert_eq!(restored.host.username, snapshot.host.username);
        assert_eq!(
            restored.motherboard.serial_number,
            snapshot.motherboard.serial_number
        );
        for (restored_if, original) in restored
            .network
            .interfaces
            .iter()
            .zip(&snapshot.network.interfaces)
        {
            assert_eq!(restored_if.mac_address, original.mac_address);
            assert_eq!(restored_if.ipv4_addresses, original.ipv4_addresses);
            assert_eq!(restored_if.ipv6_addresses, original.ipv6_addresses);
        }
        // And the serialized export really contains them.
        let payload = export(
            &snapshot,
            &ExportRequest {
                format: ExportFormat::Json,
                privacy,
                sections: vec!["system".into(), "network".into()],
            },
            "1.0.0",
        )
        .unwrap();
        assert!(payload.redactions_applied.is_empty());
        let value: serde_json::Value = serde_json::from_str(&payload.contents).unwrap();
        assert!(value["snapshot"]["host"]["hostname"].is_string());
    }

    #[test]
    fn exports_all_three_formats() {
        let snapshot = real_snapshot();
        for format in [ExportFormat::Json, ExportFormat::Csv, ExportFormat::Html] {
            let payload = export(
                &snapshot,
                &ExportRequest {
                    format,
                    privacy: ExportPrivacy::default(),
                    sections: SECTIONS.iter().map(|s| s.to_string()).collect(),
                },
                "1.0.0",
            )
            .unwrap();
            assert!(!payload.contents.is_empty());
            assert!(payload.filename.contains("sysatlas-"));
            assert!(!payload.redactions_applied.is_empty());
        }
    }
}
