//! Linux adapter: `/proc`, `/sys` (sysfs), udev-style device enumeration,
//! fixed read-only utilities, and NVML for NVIDIA GPUs.

mod battery;
mod gpu;
mod motherboard;
mod network;
mod peripherals;
mod storage;

use crate::models::common::DataNotes;
use crate::models::system::{CacheInfo, MemoryModule, SystemUpdate};
use crate::models::{
    BatteryInfo, DeviceType, GpuInfo, GpuLive, Metric, MotherboardInfo, NetworkInfo,
    PeripheralsInfo, SensorReading,
};
use crate::platform::{
    CpuPlatformDetails, MemoryPlatformDetails, OsPlatformDetails, StoragePlatformDetails,
};
use crate::util::{self, run_command};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) const SYS: &str = "/sys";
pub(crate) const PROC: &str = "/proc";

pub(crate) fn read(path: impl AsRef<Path>) -> Option<String> {
    util::read_trimmed(path)
}

pub(crate) fn sys(path: &str) -> PathBuf {
    Path::new(SYS).join(path)
}

pub(crate) fn proc(path: &str) -> PathBuf {
    Path::new(PROC).join(path)
}

pub(crate) fn clean_dmi(value: Option<String>) -> Option<String> {
    let value = value?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    const PLACEHOLDERS: [&str; 8] = [
        "to be filled by o.e.m.",
        "to be filled by o.e.m",
        "system manufacturer",
        "system product name",
        "default string",
        "not specified",
        "not applicable",
        "unknown",
    ];
    if PLACEHOLDERS.iter().any(|p| lower == *p) || lower.starts_with("o.e.m") {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn dmi_file(name: &str) -> Option<String> {
    clean_dmi(read(format!("/sys/class/dmi/id/{name}")))
}

pub(crate) fn parse_os_release(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();
        map.insert(key.trim().to_string(), value);
    }
    map
}

fn parse_chassis_type(raw: Option<String>) -> DeviceType {
    match raw.as_deref().and_then(|v| v.parse::<u32>().ok()) {
        Some(8 | 9 | 10 | 14) => DeviceType::Laptop,
        Some(30..=32) => DeviceType::Tablet,
        Some(17 | 23 | 28) => DeviceType::Server,
        Some(3..=7 | 15 | 16) => DeviceType::Desktop,
        _ => DeviceType::Unknown,
    }
}

fn is_virtual_machine() -> bool {
    let markers = [
        dmi_file("sys_vendor"),
        dmi_file("product_name"),
        dmi_file("board_vendor"),
        dmi_file("bios_vendor"),
    ];
    let text = markers
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    [
        "qemu",
        "kvm",
        "vmware",
        "virtualbox",
        "xen",
        "amazon ec2",
        "google compute",
        "hyper-v",
        "bochs",
        "parallels",
    ]
    .iter()
    .any(|marker| text.contains(marker))
        || cpu_flags().iter().any(|flag| flag == "hypervisor")
}

fn install_date() -> (Option<u64>, Option<String>) {
    // Debian/Ubuntu keep the installer log. It is an honest approximation,
    // not an authoritative install record.
    let candidates = [
        "/var/log/installer/syslog",
        "/var/log/installer/media-info",
        "/var/log/installer",
    ];
    for path in candidates {
        if let Some(timestamp) = util::file_created_or_modified(path) {
            return (
                Some(timestamp),
                Some("Approximate: timestamp of the distribution installer log.".into()),
            );
        }
    }
    (None, None)
}

fn recent_updates() -> Metric<Vec<SystemUpdate>> {
    let os_release = read("/etc/os-release").unwrap_or_default();
    let id = parse_os_release(&os_release)
        .get("ID")
        .cloned()
        .unwrap_or_default();
    let id_like = parse_os_release(&os_release)
        .get("ID_LIKE")
        .cloned()
        .unwrap_or_default();
    if id == "arch" || id_like.contains("arch") {
        return parse_pacman_log();
    }
    if ["debian", "ubuntu", "linuxmint", "pop", "raspbian", "kali"]
        .iter()
        .any(|distro| id == *distro || id_like.contains(distro))
    {
        return parse_dpkg_log();
    }
    Metric::unsupported(
        "Installed update history is not exposed by this distribution through a free, local log format that SysAtlas supports. Package manager queries and elevation are not run automatically.",
    )
}

fn tail_of_file(path: &str, max_bytes: usize) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(max_bytes as u64);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut buffer = String::new();
    let mut raw = Vec::new();
    file.take((max_bytes + 1) as u64)
        .read_to_end(&mut raw)
        .ok()?;
    buffer.push_str(&String::from_utf8_lossy(&raw));
    Some(buffer)
}

fn parse_dpkg_log() -> Metric<Vec<SystemUpdate>> {
    let Some(text) = tail_of_file("/var/log/dpkg.log", 256 * 1024) else {
        return Metric::unsupported("No /var/log/dpkg.log is available on this system.");
    };
    let mut updates = Vec::new();
    for line in text.lines().rev() {
        // 2024-01-15 10:20:30 upgrade package:amd64 1.2 -> 1.3
        let mut parts = line.split_whitespace();
        let date = parts.next().unwrap_or_default();
        let time = parts.next().unwrap_or_default();
        let action = parts.next().unwrap_or_default();
        if action != "upgrade" && action != "install" {
            continue;
        }
        let package = parts.next().unwrap_or_default().trim_end_matches(":amd64");
        if package.is_empty() {
            continue;
        }
        if updates.iter().any(|u: &SystemUpdate| u.id == package) {
            continue;
        }
        let version = parts.next().unwrap_or_default().to_string();
        updates.push(SystemUpdate {
            id: package.to_string(),
            description: Some(format!("Package {action}: {version}")),
            installed_at: Some(format!("{date} {time}")),
        });
        if updates.len() >= 20 {
            break;
        }
    }
    updates.reverse();
    if updates.is_empty() {
        Metric::unsupported("No recent package transactions were recorded in /var/log/dpkg.log.")
    } else {
        Metric::available(updates, "dpkg log (/var/log/dpkg.log)")
    }
}

fn parse_pacman_log() -> Metric<Vec<SystemUpdate>> {
    let Some(text) = tail_of_file("/var/log/pacman.log", 256 * 1024) else {
        return Metric::unsupported("No /var/log/pacman.log is available on this system.");
    };
    let mut updates = Vec::new();
    for line in text.lines().rev() {
        let Some(rest) = line.strip_prefix('[') else {
            continue;
        };
        let Some(timestamp_end) = rest.find(']') else {
            continue;
        };
        let timestamp = &rest[..timestamp_end];
        let rest = &rest[timestamp_end + 1..];
        for action in ["[ALPM] upgraded ", "[ALPM] installed "] {
            if let Some(package) = rest.strip_prefix(action) {
                let name = package.split_whitespace().next().unwrap_or_default();
                if name.is_empty() || updates.iter().any(|u: &SystemUpdate| u.id == name) {
                    break;
                }
                updates.push(SystemUpdate {
                    id: name.to_string(),
                    description: Some(package.to_string()),
                    installed_at: Some(timestamp.to_string()),
                });
                break;
            }
        }
        if updates.len() >= 20 {
            break;
        }
    }
    updates.reverse();
    if updates.is_empty() {
        Metric::unsupported("No recent package transactions were recorded in /var/log/pacman.log.")
    } else {
        Metric::available(updates, "pacman log (/var/log/pacman.log)")
    }
}

pub fn os_details() -> OsPlatformDetails {
    let release = read("/etc/os-release")
        .map(|text| parse_os_release(&text))
        .unwrap_or_default();
    let name = release
        .get("PRETTY_NAME")
        .or_else(|| release.get("NAME"))
        .cloned()
        .unwrap_or_else(|| "Linux".to_string());
    let edition = release.get("NAME").cloned();
    let version = release
        .get("VERSION_ID")
        .or_else(|| release.get("VERSION"))
        .cloned();
    let build = read("/proc/sys/kernel/version");
    let (install_date, install_date_note) = install_date();
    let timezone = iana_time_zone::get_timezone().ok();
    let shell = std::env::var("SHELL").ok().filter(|s| !s.trim().is_empty());
    let username = whoami::username().ok();

    let mut notes = DataNotes::new();
    notes.sources.push("/etc/os-release".into());
    notes.sources.push("Linux DMI sysfs".into());
    notes
        .limitations
        .push("Linux distributions do not share Windows-style build numbers; the kernel build string is reported instead.".into());

    OsPlatformDetails {
        name,
        edition,
        version,
        build,
        manufacturer: dmi_file("sys_vendor"),
        model: dmi_file("product_name"),
        device_name: dmi_file("product_name"),
        username,
        timezone,
        default_shell: shell,
        device_type: parse_chassis_type(read("/sys/class/dmi/id/chassis_type")),
        is_virtual_machine: is_virtual_machine(),
        install_date,
        install_date_note,
        system_updates: recent_updates(),
        source: "Linux /etc/os-release, DMI sysfs, /proc".into(),
        notes,
    }
}

pub(crate) fn cpu_flags() -> Vec<String> {
    read(proc("cpuinfo").to_string_lossy().as_ref())
        .or_else(|| read("/proc/cpuinfo"))
        .map(|text| {
            text.lines()
                .find_map(|line| {
                    line.strip_prefix("flags")
                        .or_else(|| line.strip_prefix("Features"))
                })
                .and_then(|rest| rest.split_once(':'))
                .map(|(_, flags)| {
                    flags
                        .split_whitespace()
                        .map(|flag| flag.to_ascii_lowercase())
                        .collect()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

fn parse_cpuinfo(text: &str) -> (Option<String>, Option<String>, usize, Option<u32>) {
    let mut vendor = None;
    let mut brand = None;
    let mut processors = 0usize;
    let mut physical_sockets = BTreeSet::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "processor" => processors += 1,
            "physical id" => {
                physical_sockets.insert(value.to_string());
            }
            "vendor_id" if vendor.is_none() => vendor = Some(value.to_string()),
            "model name" if brand.is_none() => brand = Some(value.to_string()),
            _ => {}
        }
    }
    let sockets = if physical_sockets.is_empty() {
        None
    } else {
        Some(physical_sockets.len() as u32)
    };
    (vendor, brand, processors.max(1), sockets)
}

fn frequency_from(path: &str) -> Option<u64> {
    util::parse_number::<u64>(&read(path)?).map(|khz| khz / 1000)
}

fn sysfs_caches() -> Vec<CacheInfo> {
    let base = sys("devices/system/cpu/cpu0/cache");
    let mut caches = Vec::new();
    for index in 0..12 {
        let dir = base.join(format!("index{index}"));
        if !dir.exists() {
            break;
        }
        let level = read(dir.join("level")).and_then(|v| v.parse::<u8>().ok());
        let kind = read(dir.join("type"));
        let size = read(dir.join("size")).and_then(|v| parse_cache_size(&v));
        let shared = read(dir.join("shared_cpu_list")).and_then(|v| {
            let count = count_cpu_list(&v);
            (count > 0).then_some(count)
        });
        if let (Some(level), Some(kind), Some(size)) = (level, kind, size) {
            caches.push(CacheInfo {
                level,
                kind: kind.to_ascii_lowercase(),
                size_bytes: size,
                shared_by: shared,
                source: "Linux sysfs CPU cache".into(),
            });
        }
    }
    caches
}

pub(crate) fn parse_cache_size(raw: &str) -> Option<u64> {
    let raw = raw.trim();
    let (number, unit) = raw.split_at(raw.find(|c: char| !c.is_ascii_digit()).unwrap_or(raw.len()));
    let value: u64 = number.parse().ok()?;
    let multiplier = match unit.trim().to_ascii_uppercase().as_str() {
        "K" | "KB" | "KIB" => 1024,
        "M" | "MB" | "MIB" => 1024 * 1024,
        "G" | "GB" | "GIB" => 1024 * 1024 * 1024,
        _ => 1,
    };
    Some(value * multiplier)
}

fn count_cpu_list(list: &str) -> u32 {
    let mut total = 0;
    for part in list.split(',') {
        let part = part.trim();
        if let Some((start, end)) = part.split_once('-') {
            if let (Ok(start), Ok(end)) = (start.parse::<u32>(), end.parse::<u32>()) {
                total += end.saturating_sub(start) + 1;
            }
        } else if part.parse::<u32>().is_ok() {
            total += 1;
        }
    }
    total
}

const INTERESTING_FLAGS: &[&str] = &[
    "sse",
    "sse2",
    "sse3",
    "ssse3",
    "sse4_1",
    "sse4_2",
    "avx",
    "avx2",
    "avx512f",
    "aes",
    "sha_ni",
    "fma",
    "bmi1",
    "bmi2",
    "popcnt",
    "vmx",
    "svm",
    "hypervisor",
    "neon",
    "asimd",
    "sve",
    "fpu",
];

fn instruction_sets(flags: &[String]) -> Vec<String> {
    INTERESTING_FLAGS
        .iter()
        .filter(|flag| flags.iter().any(|f| f == *flag))
        .map(|flag| flag.to_ascii_uppercase())
        .collect()
}

pub fn cpu_details() -> CpuPlatformDetails {
    let text = read("/proc/cpuinfo").unwrap_or_default();
    let (vendor, brand, _count, socket_count) = parse_cpuinfo(&text);
    let flags = cpu_flags();
    let manufacturer = match vendor.as_deref() {
        Some("GenuineIntel") => "Intel".to_string(),
        Some("AuthenticAMD") => "AMD".to_string(),
        Some("ARM") => "ARM".to_string(),
        Some(other) if !other.is_empty() => other.to_string(),
        _ => "Unknown".to_string(),
    };
    let supported = flags.iter().any(|f| f == "vmx" || f == "svm");
    let enabled = Path::new("/dev/kvm").exists();
    let hypervisor = flags.iter().any(|f| f == "hypervisor");
    let current = flags
        .iter()
        .any(|_| true)
        .then(|| {
            let cpus = sys("devices/system/cpu");
            let mut freqs = Vec::new();
            if let Ok(entries) = std::fs::read_dir(&cpus) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("cpu") && name[3..].chars().all(|c| c.is_ascii_digit()) {
                        if let Some(freq) = frequency_from(
                            entry
                                .path()
                                .join("cpufreq/scaling_cur_freq")
                                .to_string_lossy()
                                .as_ref(),
                        ) {
                            freqs.push(freq);
                        }
                    }
                }
            }
            if freqs.is_empty() {
                parse_cpu_mhz(&text)
            } else {
                Some(freqs.iter().sum::<u64>() / freqs.len() as u64)
            }
        })
        .flatten();
    let max = frequency_from("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
        .or_else(|| frequency_from("/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq"));
    let base = frequency_from("/sys/devices/system/cpu/cpu0/cpufreq/base_frequency");

    let mut notes = DataNotes::new()
        .source("Linux /proc/cpuinfo")
        .source("Linux cpufreq sysfs");
    if base.is_none() {
        notes.limitations.push(
            "The CPU base frequency is not reported by this kernel/driver; current and maximum are shown when available."
                .into(),
        );
    }
    if !enabled {
        notes.limitations.push(
            "Hardware virtualization support was detected from CPU flags, but /dev/kvm is not present; firmware enablement cannot be confirmed unprivileged."
                .into(),
        );
    }

    CpuPlatformDetails {
        manufacturer,
        brand,
        base_frequency_mhz: base,
        current_frequency_mhz: current,
        max_frequency_mhz: max,
        caches: sysfs_caches(),
        virtualization_supported: if supported {
            Metric::available(true, "Linux /proc/cpuinfo CPU flags")
        } else {
            Metric::available(false, "Linux /proc/cpuinfo CPU flags")
        },
        virtualization_enabled: if enabled {
            Metric::available(true, "Linux /dev/kvm")
        } else {
            Metric::unsupported(
                "Cannot confirm that virtualization is enabled in firmware without privileged access.",
            )
        },
        hypervisor_present: hypervisor,
        instruction_sets: instruction_sets(&flags),
        socket_count,
        source: "Linux /proc/cpuinfo, sysfs cpufreq/cache".into(),
        notes,
    }
}

fn parse_cpu_mhz(cpuinfo: &str) -> Option<u64> {
    let mut values = Vec::new();
    for line in cpuinfo.lines() {
        if let Some((key, value)) = line.split_once(':') {
            if key.trim() == "cpu MHz" {
                if let Ok(mhz) = value.trim().parse::<f64>() {
                    values.push(mhz);
                }
            }
        }
    }
    if values.is_empty() {
        None
    } else {
        Some((values.iter().sum::<f64>() / values.len() as f64).round() as u64)
    }
}

fn parse_dmidecode_memory(text: &str) -> Vec<MemoryModule> {
    let mut modules = Vec::new();
    let mut current: BTreeMap<String, String> = BTreeMap::new();
    let mut flush = |map: &mut BTreeMap<String, String>| {
        let size = map.get("Size").and_then(|value| {
            if value.to_ascii_lowercase().contains("no module") {
                None
            } else {
                util::parse_size_string(value)
            }
        });
        if let Some(size) = size {
            modules.push(MemoryModule {
                locator: map.get("Locator").cloned(),
                manufacturer: clean_dmi(map.get("Manufacturer").cloned()),
                part_number: clean_dmi(map.get("Part Number").cloned()),
                size_bytes: size,
                speed_mhz: map
                    .get("Speed")
                    .and_then(|value| value.split_whitespace().next())
                    .and_then(util::parse_number),
                memory_type: clean_dmi(map.get("Type").cloned()),
                form_factor: clean_dmi(map.get("Form Factor").cloned()),
                source: "dmidecode SMBIOS type 17".into(),
            });
        }
        map.clear();
    };
    for line in text.lines() {
        if line.starts_with("Memory Device") {
            if !current.is_empty() {
                flush(&mut current);
            }
            continue;
        }
        if line
            .trim_start()
            .starts_with("Memory Device Mapped Address")
            || line.starts_with("Physical Memory Array")
        {
            if !current.is_empty() {
                flush(&mut current);
            }
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim();
            if [
                "Size",
                "Locator",
                "Speed",
                "Manufacturer",
                "Part Number",
                "Type",
                "Form Factor",
            ]
            .contains(&key)
            {
                current.insert(key.to_string(), value.trim().to_string());
            }
        }
    }
    if !current.is_empty() {
        flush(&mut current);
    }
    modules
}

pub fn memory_details() -> MemoryPlatformDetails {
    if !util::command_exists("dmidecode") {
        return MemoryPlatformDetails {
            modules: Metric::unsupported(
                "Memory module details require `dmidecode` (SMBIOS) on Linux; it is not installed. Total and used memory are still measured.",
            ),
            speed_mhz: None,
            memory_type: None,
            source: "Linux sysinfo memory".into(),
            notes: DataNotes::new().source("Linux sysinfo memory"),
        };
    }
    match run_command("dmidecode", &["-t", "17"], Duration::from_secs(4)) {
        Ok(output) if output.success => {
            let modules = parse_dmidecode_memory(&output.stdout);
            if modules.is_empty() {
                MemoryPlatformDetails {
                    modules: Metric::unsupported(
                        "SMBIOS did not report any installed memory modules.",
                    ),
                    speed_mhz: None,
                    memory_type: None,
                    source: "dmidecode SMBIOS type 17".into(),
                    notes: DataNotes::new().source("dmidecode SMBIOS type 17"),
                }
            } else {
                let speed = modules.iter().find_map(|m| m.speed_mhz);
                let kind = modules.iter().find_map(|m| m.memory_type.clone());
                MemoryPlatformDetails {
                    modules: Metric::available(modules, "dmidecode SMBIOS type 17"),
                    speed_mhz: speed,
                    memory_type: kind,
                    source: "dmidecode SMBIOS type 17".into(),
                    notes: DataNotes::new().source("dmidecode SMBIOS type 17"),
                }
            }
        }
        Ok(output) => {
            let stderr = output.stderr.to_ascii_lowercase();
            let restricted = stderr.contains("permission")
                || stderr.contains("root")
                || stderr.contains("operation not permitted")
                || output.code == Some(1);
            MemoryPlatformDetails {
                modules: if restricted {
                    Metric::permission_required(
                        "Memory module details require read access to SMBIOS. SysAtlas does not request elevation automatically.",
                    )
                } else {
                    Metric::unsupported(
                        "The system firmware did not provide readable SMBIOS memory module records.",
                    )
                },
                speed_mhz: None,
                memory_type: None,
                source: "dmidecode SMBIOS type 17".into(),
                notes: DataNotes::new().source("dmidecode SMBIOS type 17"),
            }
        }
        Err(_) => MemoryPlatformDetails {
            modules: Metric::unsupported(
                "`dmidecode` could not be executed to read SMBIOS memory records.",
            ),
            speed_mhz: None,
            memory_type: None,
            source: "Linux sysinfo memory".into(),
            notes: DataNotes::new(),
        },
    }
}

fn parse_hwmon_value(raw: &str, divisor: f32) -> Option<f32> {
    let value: f32 = raw.trim().parse().ok()?;
    if value.is_finite() {
        Some(value / divisor)
    } else {
        None
    }
}

fn sensor_temp_limit_ok(value: f32) -> bool {
    (-40.0..=200.0).contains(&value)
}

fn sensor_fan_limit_ok(value: f32) -> bool {
    (0.0..=100_000.0).contains(&value)
}

pub fn extra_sensors() -> Vec<SensorReading> {
    let mut readings = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/class/hwmon") else {
        return readings;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let chip = read(dir.join("name")).unwrap_or_else(|| "hwmon".into());
        for index in 1..=8 {
            let temp_input = dir.join(format!("temp{index}_input"));
            if let Some(value) = read(&temp_input).and_then(|v| parse_hwmon_value(&v, 1000.0)) {
                if sensor_temp_limit_ok(value) {
                    let label = read(dir.join(format!("temp{index}_label")))
                        .unwrap_or_else(|| format!("{chip} temp {index}"));
                    readings.push(SensorReading {
                        id: format!(
                            "hwmon:{}:{}:{}",
                            dir.file_name().unwrap_or_default().to_string_lossy(),
                            chip,
                            index
                        ),
                        label: format!("{chip} · {label}"),
                        kind: crate::models::SensorKind::Temperature,
                        value: (value * 10.0).round() / 10.0,
                        unit: "°C".into(),
                        source: "Linux hwmon (sysfs)".into(),
                    });
                }
            }
        }
        for index in 1..=8 {
            let fan_input = dir.join(format!("fan{index}_input"));
            if let Some(value) = read(&fan_input).and_then(|v| parse_hwmon_value(&v, 1.0)) {
                if sensor_fan_limit_ok(value) {
                    let label = read(dir.join(format!("fan{index}_label")))
                        .unwrap_or_else(|| format!("Fan {index}"));
                    readings.push(SensorReading {
                        id: format!(
                            "hwmon-fan:{}:{}:{}",
                            dir.file_name().unwrap_or_default().to_string_lossy(),
                            chip,
                            index
                        ),
                        label: format!("{chip} · {label}"),
                        kind: crate::models::SensorKind::Fan,
                        value: value.round(),
                        unit: "RPM".into(),
                        source: "Linux hwmon (sysfs)".into(),
                    });
                }
            }
        }
        for index in 1..=2 {
            let power_input = dir.join(format!("power{index}_average"));
            if let Some(value) = read(&power_input).and_then(|v| parse_hwmon_value(&v, 1_000_000.0))
            {
                if value.is_finite() && (0.0..=20_000.0).contains(&value) {
                    let label = read(dir.join(format!("power{index}_label")))
                        .unwrap_or_else(|| format!("Power {index}"));
                    readings.push(SensorReading {
                        id: format!(
                            "hwmon-power:{}:{}:{}",
                            dir.file_name().unwrap_or_default().to_string_lossy(),
                            chip,
                            index
                        ),
                        label: format!("{chip} · {label}"),
                        kind: crate::models::SensorKind::Power,
                        value: (value * 10.0).round() / 10.0,
                        unit: "W".into(),
                        source: "Linux hwmon (sysfs)".into(),
                    });
                }
            }
        }
        if readings.len() > 256 {
            break;
        }
    }
    readings
}

pub fn sensor_limitation() -> &'static str {
    "Linux exposes sensors through hwmon kernel drivers. If no readings are listed, the relevant driver is not loaded or the sensor is not supported by this machine. SysAtlas does not request elevation to read restricted sensors."
}

pub fn gpu_details(include_serial_numbers: bool) -> Vec<GpuInfo> {
    gpu::details(include_serial_numbers)
}

pub fn live_gpus(static_gpus: &[GpuInfo]) -> Vec<GpuLive> {
    gpu::live(static_gpus)
}

pub fn physical_disks(include_serial_numbers: bool) -> StoragePlatformDetails {
    storage::details(include_serial_numbers)
}

pub fn battery() -> BatteryInfo {
    battery::details()
}

pub fn network() -> NetworkInfo {
    network::details()
}

pub fn motherboard(include_serial_numbers: bool) -> MotherboardInfo {
    motherboard::details(include_serial_numbers)
}

pub fn peripherals(include_serial_numbers: bool) -> PeripheralsInfo {
    peripherals::details(include_serial_numbers)
}

// Keep imports used by submodules visible to rustc's dead-code analysis.
#[allow(unused_imports)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_os_release_quotes_and_comments() {
        let map = parse_os_release(
            r#"
# comment
NAME="Ubuntu"
VERSION_ID="24.04"
ID=ubuntu
PRETTY_NAME="Ubuntu 24.04 LTS"
"#,
        );
        assert_eq!(map.get("NAME").unwrap(), "Ubuntu");
        assert_eq!(map.get("VERSION_ID").unwrap(), "24.04");
        assert_eq!(map.get("PRETTY_NAME").unwrap(), "Ubuntu 24.04 LTS");
    }

    #[test]
    fn parses_cpuinfo() {
        let text = "processor\t: 0\nvendor_id\t: GenuineIntel\nmodel name\t: Intel(R) Core(TM) i7\nphysical id\t: 0\ncore id\t: 0\ncpu MHz\t\t: 2800.000\n\nprocessor\t: 1\nphysical id\t: 0\ncore id\t: 0\ncpu MHz\t\t: 3000.000\n";
        let (vendor, brand, count, sockets) = parse_cpuinfo(text);
        assert_eq!(vendor.as_deref(), Some("GenuineIntel"));
        assert_eq!(brand.as_deref(), Some("Intel(R) Core(TM) i7"));
        assert_eq!(count, 2);
        assert_eq!(sockets, Some(1));
        assert_eq!(parse_cpu_mhz(text), Some(2900));
    }

    #[test]
    fn parses_cache_sizes() {
        assert_eq!(parse_cache_size("32K"), Some(32 * 1024));
        assert_eq!(parse_cache_size("1M"), Some(1024 * 1024));
        assert_eq!(parse_cache_size("6144K"), Some(6144 * 1024));
        assert_eq!(parse_cache_size("n/a"), None);
    }

    #[test]
    fn counts_cpu_lists() {
        assert_eq!(count_cpu_list("0-3"), 4);
        assert_eq!(count_cpu_list("0,2,4-5"), 4);
    }

    #[test]
    fn parses_dmidecode_modules() {
        let text = "\
Memory Device
\tSize: 16 GB
\tLocator: DIMM 0
\tType: DDR5
\tSpeed: 5600 MT/s
\tManufacturer: Example Corp
\tPart Number: ABC-123
\tForm Factor: DIMM
\tSerial Number: SECRET

Memory Device
\tSize: No Module Installed
\tLocator: DIMM 1

Memory Device
\tSize: 8 GB
\tLocator: DIMM 2
\tType: DDR4
\tSpeed: 3200 MT/s
\tManufacturer: Example Corp
\tPart Number: XYZ-456
\tForm Factor: DIMM
";
        let modules = parse_dmidecode_memory(text);
        assert_eq!(modules.len(), 2);
        assert_eq!(modules[0].size_bytes, 16 * 1024 * 1024 * 1024);
        assert_eq!(modules[0].speed_mhz, Some(5600));
        assert_eq!(modules[0].memory_type.as_deref(), Some("DDR5"));
        assert_eq!(modules[1].locator.as_deref(), Some("DIMM 2"));
    }

    #[test]
    fn cleans_placeholder_dmi_strings() {
        assert_eq!(clean_dmi(Some("To Be Filled By O.E.M.".into())), None);
        assert_eq!(clean_dmi(Some("Default string".into())), None);
        assert_eq!(
            clean_dmi(Some("ASUSTeK COMPUTER INC.".into())).as_deref(),
            Some("ASUSTeK COMPUTER INC.")
        );
    }

    #[test]
    fn maps_chassis_types() {
        assert_eq!(parse_chassis_type(Some("10".into())), DeviceType::Laptop);
        assert_eq!(parse_chassis_type(Some("3".into())), DeviceType::Desktop);
        assert_eq!(parse_chassis_type(Some("17".into())), DeviceType::Server);
        assert_eq!(parse_chassis_type(None), DeviceType::Unknown);
    }
}
