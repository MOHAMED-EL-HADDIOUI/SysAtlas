//! Linux physical disks and SMART/NVMe health. SMART access is optional,
//! read-only, and never elevates privileges.

use super::{clean_dmi, read};
use crate::models::common::DataNotes;
use crate::models::system::{DiskInfo, DiskKind, HealthStatus, SmartHealth};
use crate::models::Metric;
use crate::platform::StoragePlatformDetails;
use crate::util::{self, run_command};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn skip_block(name: &str) -> bool {
    ["loop", "ram", "zram", "dm-", "md", "nbd", "fd"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

fn block_size_bytes(name: &str) -> u64 {
    read(Path::new("/sys/block").join(name).join("size"))
        .and_then(|v| v.parse::<u64>().ok())
        .map(|sectors| sectors.saturating_mul(512))
        .unwrap_or(0)
}

fn device_path(name: &str) -> PathBuf {
    Path::new("/sys/block").join(name).join("device")
}

fn find_model(name: &str) -> Option<String> {
    let device = device_path(name);
    clean_dmi(read(device.join("model")))
        .or_else(|| {
            if let Some(controller) = nvme_controller(name) {
                clean_dmi(read(
                    Path::new("/sys/class/nvme").join(controller).join("model"),
                ))
            } else {
                None
            }
        })
        .or_else(|| clean_dmi(read(device.join("product"))))
}

fn nvme_controller(name: &str) -> Option<String> {
    if !name.starts_with("nvme") {
        return None;
    }
    let digits: String = name
        .chars()
        .skip(4)
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        Some(format!("nvme{digits}"))
    }
}

fn find_vendor(name: &str) -> Option<String> {
    let vendor = clean_dmi(read(device_path(name).join("vendor")))?;
    let vendor = vendor.trim();
    if vendor.eq_ignore_ascii_case("ata") || vendor.eq_ignore_ascii_case("nvme") {
        // These are transport labels, not manufacturers.
        None
    } else {
        Some(vendor.to_string())
    }
}

fn find_serial(name: &str) -> Option<String> {
    let serial = read(device_path(name).join("serial")).or_else(|| {
        nvme_controller(name).and_then(|controller| {
            read(Path::new("/sys/class/nvme").join(controller).join("serial"))
        })
    })?;
    let serial = serial.trim().to_string();
    if serial.is_empty() || serial == "0" || serial.chars().all(|c| c == '0') {
        None
    } else {
        Some(serial)
    }
}

fn bus_type(name: &str) -> Option<String> {
    if name.starts_with("nvme") {
        return Some("NVMe".into());
    }
    let link = std::fs::read_link(device_path(name).join("subsystem")).ok()?;
    let subsystem = link.file_name()?.to_string_lossy().to_string();
    let device = std::fs::canonicalize(device_path(name)).ok()?;
    if device.to_string_lossy().contains("/usb") {
        Some("USB".into())
    } else {
        match subsystem.as_str() {
            "scsi" => Some("SATA/SAS".into()),
            "virtio" => Some("Virtio".into()),
            "mmc" => Some("MMC".into()),
            "block" => Some("Block".into()),
            other => Some(other.to_string()),
        }
    }
}

fn fallback_temperature(name: &str) -> Metric<f32> {
    let device = device_path(name);
    let mut dirs = Vec::new();
    if let Ok(entries) = std::fs::read_dir(device.join("hwmon")) {
        for entry in entries.flatten() {
            dirs.push(entry.path());
        }
    }
    if let Some(nvme) = nvme_controller(name) {
        if let Ok(entries) =
            std::fs::read_dir(Path::new("/sys/class/nvme").join(nvme).join("hwmon"))
        {
            for entry in entries.flatten() {
                dirs.push(entry.path());
            }
        }
    }
    for dir in dirs {
        if let Some(value) = read(dir.join("temp1_input"))
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite() && (-20.0..=150.0).contains(&(v / 1000.0)))
        {
            return Metric::available((value / 1000.0 * 10.0).round() / 10.0, "Linux NVMe hwmon");
        }
    }
    Metric::unsupported("The kernel did not expose a disk temperature through hwmon.")
}

fn parse_smart_json(raw: &str, fallback_temp: Metric<f32>) -> Option<SmartHealth> {
    let root: Value = serde_json::from_str(raw).ok()?;
    let passed = root
        .get("smart_status")
        .and_then(|v| v.get("passed"))
        .and_then(Value::as_bool);
    let status = match passed {
        Some(true) => HealthStatus::Good,
        Some(false) => HealthStatus::Warning,
        None => HealthStatus::Unknown,
    };
    let reason = match passed {
        Some(true) => "SMART self-assessment reports PASSED.".to_string(),
        Some(false) => "SMART self-assessment reports a failure. Back up important data and seek professional diagnosis; this report is not a definitive hardware diagnosis.".to_string(),
        None => "SMART data was read, but no overall health assessment was reported.".to_string(),
    };
    let temperature = root
        .get("temperature")
        .and_then(|v| v.get("current"))
        .and_then(Value::as_f64)
        .map(|v| Metric::available(v as f32, "smartctl SMART/NVMe data"))
        .unwrap_or(fallback_temp);
    let power_on_hours = root
        .get("power_on_time")
        .and_then(|v| v.get("hours"))
        .and_then(Value::as_u64);
    let nvme = root.get("nvme");
    let percentage_used = nvme
        .and_then(|v| v.get("percentage_used"))
        .and_then(Value::as_f64)
        .map(|v| v as f32);
    let spare = nvme
        .and_then(|v| v.get("avail_spare"))
        .and_then(Value::as_f64)
        .map(|v| v as f32);
    Some(SmartHealth {
        status,
        status_reason: reason,
        temperature,
        power_on_hours,
        percentage_used,
        available_spare_percent: spare,
        data_source: "smartctl (read-only SMART/NVMe query)".into(),
        requires_permission: false,
        note: Some(
            "SMART values are vendor-defined. SysAtlas reports raw health indicators and does not diagnose a defective drive."
                .into(),
        ),
    })
}

fn smart_health(name: &str) -> SmartHealth {
    let fallback = fallback_temperature(name);
    let dev = Path::new("/dev").join(name);
    if !dev.exists() {
        return SmartHealth {
            status: HealthStatus::Unknown,
            status_reason: "No block device node is available for SMART access.".into(),
            temperature: fallback,
            power_on_hours: None,
            percentage_used: None,
            available_spare_percent: None,
            data_source: "SMART / NVMe health log".into(),
            requires_permission: false,
            note: None,
        };
    }
    if !util::command_exists("smartctl") {
        let mut health = SmartHealth::unavailable(
            "SMART health requires the optional `smartmontools` package. Basic disk information is available without it.",
            false,
        );
        health.temperature = fallback;
        health.note =
            Some("SysAtlas never installs packages or requests elevation automatically.".into());
        return health;
    }
    let dev_str = dev.to_string_lossy().to_string();
    match run_command("smartctl", &["-a", "-j", &dev_str], Duration::from_secs(5)) {
        Ok(output) => {
            if !output.stdout.trim().is_empty() {
                let mut parsed = parse_smart_json(&output.stdout, fallback.clone());
                if let Some(health) = parsed.as_mut() {
                    // smartctl uses bitmask exit codes; data can still be valid.
                    return health.clone();
                }
            }
            let stderr = output.stderr.to_ascii_lowercase();
            let restricted = stderr.contains("permission denied")
                || stderr.contains("operation not permitted")
                || stderr.contains("must be root")
                || stderr.contains("requires root");
            let reason = if restricted {
                "SMART data is restricted to administrators on this system. SysAtlas does not request elevation; basic capacity remains available."
            } else if stderr.contains("unknown usb bridge") || stderr.contains("unsupported") {
                "This storage controller does not expose SMART data through smartctl."
            } else {
                "SMART data could not be read from this device; this does not indicate a failure."
            };
            let mut health = SmartHealth::unavailable(reason, restricted);
            health.temperature = fallback;
            if restricted {
                health.note = Some(
                    "Optional advanced check: run `smartctl -a` with administrator rights outside SysAtlas if you need SMART details. SysAtlas itself stays unprivileged.".into(),
                );
            }
            health
        }
        Err(_) => {
            let mut health =
                SmartHealth::unavailable("The SMART query could not be executed.", false);
            health.temperature = fallback;
            health
        }
    }
}

fn disk_kind(name: &str, rotational: Option<u64>) -> DiskKind {
    if name.starts_with("nvme") {
        DiskKind::Nvme
    } else {
        match rotational {
            Some(0) => DiskKind::Ssd,
            Some(1) => DiskKind::Hdd,
            _ => DiskKind::Unknown,
        }
    }
}

fn enumerate(include_serial_numbers: bool) -> (Vec<DiskInfo>, DataNotes) {
    let mut notes = DataNotes::new()
        .source("Linux /sys/block and device sysfs")
        .source("smartctl (optional, read-only)");
    let mut disks = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/block") else {
        notes
            .limitations
            .push("The /sys/block inventory could not be read.".into());
        return (disks, notes);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if skip_block(&name) {
            continue;
        }
        let size = block_size_bytes(&name);
        if size == 0 {
            continue;
        }
        let model = find_model(&name);
        let removable = read(Path::new("/sys/block").join(&name).join("removable"))
            .and_then(|v| v.parse::<u64>().ok())
            .map(|v| v == 1)
            .unwrap_or(false);
        let rotational = read(Path::new("/sys/block").join(&name).join("queue/rotational"))
            .and_then(|v| v.parse::<u64>().ok());
        let kind = disk_kind(&name, rotational);
        let smart = smart_health(&name);
        if smart.requires_permission {
            notes.limitations.push(format!(
                "SMART health for {name} requires administrator access; no elevation was attempted."
            ));
        }
        disks.push(DiskInfo {
            id: format!("disk:{name}"),
            name: model
                .clone()
                .unwrap_or_else(|| format!("Storage device {name}")),
            model,
            manufacturer: find_vendor(&name),
            kind,
            size_bytes: size,
            removable,
            bus: bus_type(&name),
            serial_number: include_serial_numbers.then(|| find_serial(&name)).flatten(),
            smart,
            source: "Linux sysfs + smartctl (optional)".into(),
        });
    }
    disks.sort_by_key(|d| std::cmp::Reverse(d.size_bytes));
    if disks.is_empty() {
        notes
            .limitations
            .push("No physical block devices were detected.".into());
    }
    (disks, notes)
}

pub fn details(include_serial_numbers: bool) -> StoragePlatformDetails {
    let (disks, notes) = enumerate(include_serial_numbers);
    StoragePlatformDetails { disks, notes }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvme_smart_json() {
        let raw = r#"{
            "smart_status": {"passed": true},
            "temperature": {"current": 41},
            "power_on_time": {"hours": 12055},
            "nvme": {"percentage_used": 3, "avail_spare": 100}
        }"#;
        let health = parse_smart_json(raw, Metric::unsupported("none")).unwrap();
        assert_eq!(health.status, HealthStatus::Good);
        assert_eq!(health.temperature.value(), Some(&41.0));
        assert_eq!(health.power_on_hours, Some(12055));
        assert_eq!(health.percentage_used, Some(3.0));
        assert_eq!(health.available_spare_percent, Some(100.0));
        assert!(!health.requires_permission);
    }

    #[test]
    fn parses_failed_smart_assessment_conservatively() {
        let health = parse_smart_json(
            r#"{"smart_status":{"passed":false}}"#,
            Metric::unsupported("none"),
        )
        .unwrap();
        assert_eq!(health.status, HealthStatus::Warning);
        assert!(health
            .status_reason
            .contains("not a definitive hardware diagnosis"));
    }

    #[test]
    fn recognizes_nvme_and_rotational_kinds() {
        assert_eq!(disk_kind("nvme0n1", Some(0)), DiskKind::Nvme);
        assert_eq!(disk_kind("sda", Some(0)), DiskKind::Ssd);
        assert_eq!(disk_kind("sdb", Some(1)), DiskKind::Hdd);
        assert_eq!(disk_kind("vda", None), DiskKind::Unknown);
    }

    #[test]
    fn skips_virtual_block_devices() {
        assert!(skip_block("loop0"));
        assert!(skip_block("dm-0"));
        assert!(!skip_block("sda"));
        assert!(!skip_block("nvme0n1"));
    }
}
