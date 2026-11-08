//! macOS adapter: `sysctl`, `sw_vers`, `system_profiler -json`, `ioreg`/`pmset`/
//! `diskutil` (via `plutil`), `networksetup`, `route`, `scutil`, plus sysinfo for
//! interface counters. Everything is read-only and runs without elevation; when a
//! value needs root (SMC sensors, some serials) it is reported as unsupported
//! instead of being requested or estimated.

use crate::models::common::DataNotes;
use crate::models::system::{CacheInfo, MemoryModule, SystemUpdate};
use crate::models::{
    BatteryInfo, BatteryState, BiosInfo, DeviceType, DiskInfo, DiskKind, GpuInfo, GpuKind, GpuLive,
    HealthStatus, LinkStatus, Metric, MonitorInfo, MotherboardInfo, NetworkInfo, NetworkInterface,
    NetworkKind, PeripheralDevice, PeripheralsInfo, PowerSource, SensorReading, SmartHealth,
    TpmInfo,
};
use crate::platform::{
    CpuPlatformDetails, MemoryPlatformDetails, OsPlatformDetails, StoragePlatformDetails,
};
use crate::util::{self, run_command};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

// ---------------------------------------------------------------------------
// Command / JSON helpers
// ---------------------------------------------------------------------------

fn run(program: &str, args: &[&str], secs: u64) -> Option<String> {
    run_command(program, args, Duration::from_secs(secs))
        .ok()
        .filter(|o| o.success)
        .map(|o| o.stdout)
}

fn run_json(program: &str, args: &[&str], secs: u64) -> Option<Value> {
    serde_json::from_str(&run(program, args, secs)?).ok()
}

/// Convert an Apple plist (binary or XML) to JSON via plutil, using a temp file
/// because `run_command` does not pipe stdin.
fn plist_to_json(plist_output: &str) -> Option<Value> {
    let path = std::env::temp_dir().join(format!("sysatlas-plist-{}.plist", std::process::id()));
    std::fs::write(&path, plist_output).ok()?;
    let result = run_json(
        "plutil",
        &["-convert", "json", "-o", "-", path.to_str()?],
        5,
    );
    let _ = std::fs::remove_file(&path);
    result
}

fn sysctl(name: &str) -> Option<String> {
    run("sysctl", &["-n", name], 3)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn sysctl_u64(name: &str) -> Option<u64> {
    sysctl(name).and_then(|v| v.parse::<u64>().ok())
}

fn sw_vers() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(out) = run("sw_vers", &[], 5) {
        for line in out.lines() {
            if let Some((key, value)) = line.split_once(':') {
                let value = value.trim();
                if !value.is_empty() {
                    map.insert(key.trim().to_string(), value.to_string());
                }
            }
        }
    }
    map
}

// Small defensive JSON accessors: system_profiler key names vary across macOS
// versions, so every field is optional and missing keys become `None`.
fn jstr(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn ju64(v: &Value, key: &str) -> Option<u64> {
    v.get(key).and_then(|x| {
        x.as_u64()
            .or_else(|| x.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
    })
}

fn jbool(v: &Value, key: &str) -> Option<bool> {
    v.get(key).and_then(|x| x.as_bool())
}

fn jarr<'a>(v: &'a Value, key: &str) -> Option<&'a [Value]> {
    v.get(key).and_then(|x| x.as_array()).map(|a| a.as_slice())
}

/// Recursively collect references to every object in the tree that has a
/// string `_name` (system_profiler's list-item convention).
fn collect_named<'a>(v: &'a Value, out: &mut Vec<&'a Value>, depth: usize) {
    if depth > 12 {
        return;
    }
    match v {
        Value::Object(map) => {
            if map.contains_key("_name") {
                out.push(v);
            }
            for (_, child) in map {
                collect_named(child, out, depth + 1);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_named(item, out, depth + 1);
            }
        }
        _ => {}
    }
}

/// Recursively collect objects that look like attached displays (they carry a
/// pixel-resolution key).
fn collect_displays<'a>(v: &'a Value, out: &mut Vec<&'a Value>, depth: usize) {
    if depth > 12 {
        return;
    }
    match v {
        Value::Object(map) => {
            if map.contains_key("spdisplays_pixels") {
                out.push(v);
            }
            for (_, child) in map {
                collect_displays(child, out, depth + 1);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_displays(item, out, depth + 1);
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// OS / host
// ---------------------------------------------------------------------------

fn parse_device_type(model: Option<&str>) -> DeviceType {
    let model = model.unwrap_or("").to_ascii_lowercase();
    if model.starts_with("virtualmac") {
        DeviceType::VirtualMachine
    } else if model.starts_with("macbook") {
        DeviceType::Laptop
    } else if model.starts_with("xserve") {
        DeviceType::Server
    } else if model.starts_with("macmini")
        || model.starts_with("imac")
        || model.starts_with("macpro")
        || model.starts_with("mac")
    {
        DeviceType::Desktop
    } else {
        DeviceType::Unknown
    }
}

fn install_date() -> (Option<u64>, Option<String>) {
    // Honest approximation: the OS system-version plist is rewritten on OS
    // updates; the note says exactly that.
    let path = "/System/Library/CoreServices/SystemVersion.plist";
    (
        util::file_created_or_modified(path),
        Some(
            "Approximate: timestamp of the OS SystemVersion.plist (rewritten on OS updates)."
                .into(),
        ),
    )
}

fn recent_updates() -> Metric<Vec<SystemUpdate>> {
    // Local, free source: the install-history plist (readable without root).
    let candidates = [
        "/var/db/receipts/InstallHistory.plist",
        "/Library/Receipts/InstallHistory.plist",
    ];
    for path in candidates {
        if let Some(plist) = run("cat", &[path], 5) {
            if let Some(Value::Object(root)) = plist_to_json(&plist) {
                let empty = Vec::new();
                let entries = root
                    .get("installHistory")
                    .and_then(|v| v.as_array())
                    .unwrap_or(&empty);
                let mut updates = Vec::new();
                for entry in entries.iter().rev() {
                    let name = jstr(entry, "displayName")
                        .or_else(|| jstr(entry, "processName"))
                        .unwrap_or_else(|| "update".to_string());
                    let version = jstr(entry, "displayVersion");
                    let date = jstr(entry, "installDate");
                    updates.push(SystemUpdate {
                        id: format!("{name} {}", version.clone().unwrap_or_default())
                            .trim()
                            .to_string(),
                        description: version.map(|v| format!("Installed {v}")),
                        installed_at: date,
                    });
                    if updates.len() >= 20 {
                        break;
                    }
                }
                if !updates.is_empty() {
                    updates.reverse();
                    return Metric::available(
                        updates,
                        "InstallHistory.plist via plutil (local OS install history)",
                    );
                }
            }
        }
    }
    Metric::unsupported(
        "No readable local install-history plist was found (InstallHistory.plist). No package-manager queries or elevation are run automatically.",
    )
}

pub fn os_details() -> OsPlatformDetails {
    let sw = sw_vers();
    let name = sw
        .get("ProductName")
        .cloned()
        .unwrap_or_else(|| "macOS".to_string());
    let version = sw.get("ProductVersion").cloned();
    let build = sw.get("BuildVersion").cloned();
    let model = sysctl("hw.model");
    let (install_date, install_date_note) = install_date();
    let username = whoami::username().ok();
    let timezone = iana_time_zone::get_timezone().ok();
    let shell = std::env::var("SHELL").ok().filter(|s| !s.trim().is_empty());

    let notes = DataNotes::new()
        .source("sw_vers")
        .source("sysctl hw.model")
        .limitation("macOS does not expose a Windows-style build number; the Darwin build string is reported instead.");

    OsPlatformDetails {
        name,
        edition: Some("macOS".into()),
        version,
        build,
        manufacturer: Some("Apple".into()),
        model: model.clone(),
        device_name: model.clone(),
        username,
        timezone,
        default_shell: shell,
        device_type: parse_device_type(model.as_deref()),
        is_virtual_machine: model
            .as_deref()
            .map(|m| m.to_ascii_lowercase().starts_with("virtualmac"))
            .unwrap_or(false),
        install_date,
        install_date_note,
        system_updates: recent_updates(),
        source: "sw_vers, sysctl, InstallHistory.plist".into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// CPU
// ---------------------------------------------------------------------------

const INTERESTING_CPU_FLAGS: &[&str] = &[
    "sse", "sse2", "sse3", "ssse3", "sse4.1", "sse4.2", "avx", "avx2", "avx512f", "aes", "fma",
    "bmi1", "bmi2", "popcnt", "vmx", "neon", "asimd", "fp16", "sve",
];

fn cpu_features() -> Vec<String> {
    let mut flags = Vec::new();
    for key in [
        "machdep.cpu.features",
        "machdep.cpu.leaf7_features",
        "machdep.cpu.extfeatures",
    ] {
        if let Some(value) = sysctl(key) {
            flags.extend(value.split_whitespace().map(|f| f.to_ascii_lowercase()));
        }
    }
    flags
}

fn instruction_sets(flags: &[String]) -> Vec<String> {
    INTERESTING_CPU_FLAGS
        .iter()
        .filter(|flag| flags.iter().any(|f| f == *flag))
        .map(|flag| flag.to_ascii_uppercase().replace('.', "_"))
        .collect()
}

pub fn cpu_details() -> CpuPlatformDetails {
    let brand = sysctl("machdep.cpu.brand_string");
    let manufacturer = match brand.as_deref() {
        Some(b) if b.starts_with("Apple") => "Apple".to_string(),
        Some(_) => "Intel".to_string(),
        None => "Unknown".to_string(),
    };
    // Core counts come from sysinfo in the CPU collector; here we only add
    // frequency/cache/virtualization details sysinfo does not expose.
    let base_mhz = sysctl_u64("hw.cpufrequency").map(|hz| hz / 1_000_000);
    let max_mhz = sysctl_u64("hw.cpufrequency_max").map(|hz| hz / 1_000_000);
    let flags = cpu_features();

    let mut caches = Vec::new();
    let cache_sources = [
        (1u8, "instruction", "hw.l1icachesize"),
        (1, "data", "hw.l1dcachesize"),
        (2, "unified", "hw.l2cachesize"),
        (3, "unified", "hw.l3cachesize"),
    ];
    for (level, kind, key) in cache_sources {
        if let Some(size) = sysctl_u64(key) {
            if size > 0 {
                caches.push(CacheInfo {
                    level,
                    kind: kind.to_string(),
                    size_bytes: size,
                    shared_by: None,
                    source: format!("sysctl {key}"),
                });
            }
        }
    }

    let is_apple_silicon = brand
        .as_deref()
        .map(|b| b.starts_with("Apple"))
        .unwrap_or(false);
    let virtualization_supported = if is_apple_silicon {
        Metric::available(true, "Virtualization.framework (Apple Silicon)")
    } else if flags.iter().any(|f| f == "vmx") {
        Metric::available(true, "sysctl machdep.cpu.features VMX (Intel VT-x)")
    } else {
        Metric::unsupported("The CPU virtualization capability flag is not exposed by sysctl.")
    };
    let virtualization_enabled = Metric::unsupported(
        "macOS does not expose whether virtualization is enabled in firmware to unprivileged processes.",
    );
    let hypervisor_present = sysctl("kern.hv_support").as_deref() == Some("1");

    let mut notes = DataNotes::new()
        .source("sysctl machdep.cpu / hw.*")
        .limitation("Current per-core frequencies are sampled by the monitor engine; the static base/max frequencies come from sysctl.");
    if is_apple_silicon {
        notes.limitations.push(
            "Apple Silicon reports a single SoC package; per-cluster frequencies are not exposed by sysctl.".into(),
        );
    }

    CpuPlatformDetails {
        manufacturer,
        brand,
        base_frequency_mhz: base_mhz,
        current_frequency_mhz: None,
        max_frequency_mhz: max_mhz,
        caches,
        virtualization_supported,
        virtualization_enabled,
        hypervisor_present,
        instruction_sets: instruction_sets(&flags),
        socket_count: Some(1),
        source: "sysctl machdep.cpu, hw.*".into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// Memory
// ---------------------------------------------------------------------------

fn parse_speed_mhz(raw: Option<String>) -> Option<u32> {
    let raw = raw?;
    let number: String = raw
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    number.parse::<f64>().ok().map(|v| v.round() as u32)
}

pub fn memory_details() -> MemoryPlatformDetails {
    let mut modules = Vec::new();
    if let Some(root) = run_json("system_profiler", &["SPMemoryDataType", "-json"], 15) {
        let mut named = Vec::new();
        collect_named(&root, &mut named, 0);
        for item in named {
            // Skip the top-level "Memory" container: it has _name but no size.
            let size = jstr(item, "spmemory_size")
                .and_then(|s| util::parse_size_string(&s))
                .or_else(|| ju64(item, "spmemory_size_in_bytes"));
            let Some(size_bytes) = size else {
                continue;
            };
            modules.push(MemoryModule {
                locator: jstr(item, "_name").or_else(|| jstr(item, "spmemory_bank")),
                manufacturer: jstr(item, "spmemory_manufacturer"),
                part_number: jstr(item, "spmemory_part_number"),
                size_bytes,
                speed_mhz: parse_speed_mhz(jstr(item, "spmemory_speed")),
                memory_type: jstr(item, "spmemory_type"),
                form_factor: jstr(item, "spmemory_form_factor")
                    .or_else(|| jstr(item, "spmemory_type")),
                source: "system_profiler SPMemoryDataType".into(),
            });
        }
    }
    let modules_metric = if modules.is_empty() {
        Metric::unsupported(
            "system_profiler did not report memory modules (soldered memory on Apple Silicon is not exposed as DIMMs).",
        )
    } else {
        Metric::available(modules.clone(), "system_profiler SPMemoryDataType")
    };
    let speed_mhz = modules.first().and_then(|m| m.speed_mhz);
    let memory_type = modules
        .first()
        .and_then(|m| m.memory_type.clone())
        .filter(|t| !t.eq_ignore_ascii_case("unknown"));
    let mut notes = DataNotes::new().source("system_profiler SPMemoryDataType -json");
    if modules.is_empty() {
        notes.limitations.push(
            "Apple Silicon memory is soldered and unified; module-level details are not exposed by the OS.".into(),
        );
    }
    MemoryPlatformDetails {
        modules: modules_metric,
        speed_mhz,
        memory_type,
        source: "system_profiler SPMemoryDataType".into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// Sensors
// ---------------------------------------------------------------------------

pub fn extra_sensors() -> Vec<SensorReading> {
    // SMC temperature/fan/power readings require root (powermetrics/ioreg SMC
    // keys are restricted). SysAtlas never elevates, so no extra sensors are
    // reported here; sysinfo components (when present) are merged by the
    // sensors collector.
    Vec::new()
}

pub fn sensor_limitation() -> &'static str {
    "macOS SMC temperature/fan/power readings require root (powermetrics); SysAtlas never elevates, so per-sensor readings are only reported when the OS exposes them unprivileged."
}

// ---------------------------------------------------------------------------
// GPU
// ---------------------------------------------------------------------------

fn gpu_vendor(item: &Value) -> String {
    let raw = jstr(item, "sppci_vendor")
        .or_else(|| jstr(item, "spdisplays_vendor"))
        .or_else(|| jstr(item, "_name"))
        .unwrap_or_default();
    let lower = raw.to_ascii_lowercase();
    if lower.contains("apple") {
        "Apple".into()
    } else if lower.contains("nvidia") {
        "NVIDIA".into()
    } else if lower.contains("amd") || lower.contains("ati") {
        "AMD".into()
    } else if lower.contains("intel") {
        "Intel".into()
    } else {
        "Unknown".into()
    }
}

fn gpu_vram_bytes(item: &Value) -> Option<u64> {
    if let Some(text) = jstr(item, "spdisplays_vram").or_else(|| jstr(item, "sppci_vram")) {
        if let Some(bytes) = util::parse_size_string(&text) {
            return Some(bytes);
        }
        // sppci_vram is sometimes a bare number of megabytes.
        if let Ok(mb) = text.trim().trim_end_matches("MB").trim().parse::<u64>() {
            return Some(mb * 1024 * 1024);
        }
    }
    ju64(item, "sppci_vram").map(|mb| mb * 1024 * 1024)
}

fn metal_support(item: &Value) -> Vec<String> {
    let mut support = Vec::new();
    if let Some(map) = item.as_object() {
        for (key, value) in map {
            if key.to_ascii_lowercase().contains("metal")
                && (value == &Value::Bool(true)
                    || value.as_str().map(|s| s.contains("metal")).unwrap_or(false))
            {
                if key.contains("metal3")
                    || value.as_str().map(|s| s.contains("3")).unwrap_or(false)
                {
                    support.push("Metal 3".into());
                } else if !support.iter().any(|s| s == "Metal 3") {
                    support.push("Metal".into());
                }
            }
        }
    }
    if support.is_empty() {
        support.push("Metal".into());
    }
    support
}

pub fn gpu_details(_include_serial_numbers: bool) -> Vec<GpuInfo> {
    let mut gpus = Vec::new();
    if let Some(root) = run_json("system_profiler", &["SPDisplaysDataType", "-json"], 15) {
        let mut named = Vec::new();
        collect_named(&root, &mut named, 0);
        for (index, item) in named.into_iter().enumerate() {
            // GPU entries carry a chipset/vendor key; the root display entry
            // does not.
            let name = jstr(item, "_name").unwrap_or_else(|| "Graphics".into());
            if jstr(item, "sppci_vendor").is_none()
                && jstr(item, "spdisplays_vendor").is_none()
                && jstr(item, "sppci_model").is_none()
                && jstr(item, "spdisplays_chipset").is_none()
            {
                continue;
            }
            let vendor = gpu_vendor(item);
            let kind = match vendor.as_str() {
                "Apple" | "Intel" => GpuKind::Integrated,
                "AMD" | "NVIDIA" => GpuKind::Dedicated,
                _ => GpuKind::Unknown,
            };
            let no_live = "macOS does not expose per-GPU utilization, temperature, fan, clocks, or power to unprivileged processes (powermetrics requires root and is never run automatically).";
            let mut notes = DataNotes::new()
                .source("system_profiler SPDisplaysDataType -json")
                .limitation("Graphics API support is inferred from system_profiler Metal flags only; driver presence is not used to infer performance.");
            if kind == GpuKind::Dedicated {
                notes.limitations.push(
                    "On Intel Macs AMD/NVIDIA GPUs are discrete; on Apple Silicon all GPUs are integrated into the SoC.".into(),
                );
            }
            gpus.push(GpuInfo {
                id: format!("gpu:{index}"),
                name,
                manufacturer: Some(vendor.clone()),
                vendor,
                kind,
                vram_bytes: gpu_vram_bytes(item),
                shared_memory_bytes: None,
                utilization: Metric::unsupported(no_live),
                memory_utilization: Metric::unsupported(no_live),
                temperature: Metric::unsupported(no_live),
                fan_speed: Metric::unsupported(no_live),
                core_clock_mhz: Metric::unsupported(no_live),
                memory_clock_mhz: Metric::unsupported(no_live),
                power_watts: Metric::unsupported(no_live),
                driver_version: None,
                api_support: metal_support(item),
                source: "system_profiler SPDisplaysDataType".into(),
                notes,
            });
        }
    }
    // Do not invent a GPU when system_profiler reports none.
    gpus
}

pub fn live_gpus(static_gpus: &[GpuInfo]) -> Vec<GpuLive> {
    let reason = "macOS does not expose per-GPU live telemetry to unprivileged processes; powermetrics requires root and is never run automatically.";
    static_gpus
        .iter()
        .map(|gpu| GpuLive {
            id: gpu.id.clone(),
            name: gpu.name.clone(),
            utilization: Metric::unsupported(reason),
            memory_utilization: Metric::unsupported(reason),
            temperature: Metric::unsupported(reason),
            fan_speed: Metric::unsupported(reason),
            core_clock_mhz: Metric::unsupported(reason),
            memory_clock_mhz: Metric::unsupported(reason),
            power_watts: Metric::unsupported(reason),
            vram_used_bytes: None,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Storage (physical disks)
// ---------------------------------------------------------------------------

fn disk_kind(bus: Option<&str>, solid_state: Option<bool>, media: Option<&str>) -> DiskKind {
    if bus
        .map(|b| b.to_ascii_lowercase().contains("nvme"))
        .unwrap_or(false)
        || media
            .map(|m| m.to_ascii_lowercase().contains("nvme"))
            .unwrap_or(false)
    {
        return DiskKind::Nvme;
    }
    if solid_state == Some(true) {
        return DiskKind::Ssd;
    }
    if let Some(media) = media {
        let lower = media.to_ascii_lowercase();
        if lower.contains("ssd") {
            return DiskKind::Ssd;
        }
        if lower.contains("hdd") || lower.contains("rotational") {
            return DiskKind::Hdd;
        }
    }
    DiskKind::Unknown
}

fn smart_from_status(status: Option<String>) -> SmartHealth {
    match status.as_deref().map(|s| s.to_ascii_lowercase()) {
        Some(s) if s.contains("verified") => SmartHealth {
            status: HealthStatus::Good,
            status_reason: "SMART status: Verified".into(),
            temperature: Metric::unsupported("Drive temperature is not exposed by diskutil."),
            power_on_hours: None,
            percentage_used: None,
            available_spare_percent: None,
            data_source: "diskutil info SMARTStatus".into(),
            requires_permission: false,
            note: None,
        },
        Some(s) if s.contains("failing") => SmartHealth {
            status: HealthStatus::Critical,
            status_reason: "SMART status: Failing".into(),
            temperature: Metric::unsupported("Drive temperature is not exposed by diskutil."),
            power_on_hours: None,
            percentage_used: None,
            available_spare_percent: None,
            data_source: "diskutil info SMARTStatus".into(),
            requires_permission: false,
            note: Some("The drive reports failing SMART status; back up data immediately.".into()),
        },
        Some(s) if s.contains("not supported") => SmartHealth::unavailable(
            "The drive does not support SMART (common for some USB bridges and SD cards).",
            false,
        ),
        _ => SmartHealth::unavailable(
            "SMART status was not exposed for this drive (some USB/NVMe enclosures restrict it).",
            false,
        ),
    }
}

pub fn physical_disks(include_serial_numbers: bool) -> StoragePlatformDetails {
    let mut disks = Vec::new();
    let mut notes = DataNotes::new()
        .source("diskutil list/info -plist via plutil")
        .limitation("Volumes/partitions are enumerated by the storage collector via sysinfo; this adapter reports whole physical disks.");
    let Some(list) = run("diskutil", &["list", "-plist"], 10) else {
        notes
            .limitations
            .push("diskutil is not available; no physical disks were enumerated.".into());
        return StoragePlatformDetails { disks, notes };
    };
    let Some(list_json) = plist_to_json(&list) else {
        notes
            .limitations
            .push("diskutil list output could not be parsed.".into());
        return StoragePlatformDetails { disks, notes };
    };
    let empty = Vec::new();
    let disk_ids = jarr(&list_json, "AllDisks").unwrap_or(&empty);
    for id in disk_ids {
        let Some(id) = id.as_str() else { continue };
        let dev = format!("/dev/{id}");
        let Some(info) = run("diskutil", &["info", "-plist", &dev], 10) else {
            continue;
        };
        let Some(info) = plist_to_json(&info) else {
            continue;
        };
        let name = jstr(&info, "MediaName")
            .or_else(|| jstr(&info, "DeviceModel"))
            .or_else(|| jstr(&info, "VirtualInterfaceLocation"))
            .unwrap_or_else(|| format!("Disk {id}"));
        let model = jstr(&info, "DeviceModel").or_else(|| jstr(&info, "MediaName"));
        let bus = jstr(&info, "BusProtocol").or_else(|| jstr(&info, "Protocol"));
        let kind = disk_kind(
            bus.as_deref(),
            jbool(&info, "SolidState"),
            jstr(&info, "MediaType").as_deref(),
        );
        let removable = jbool(&info, "Removable")
            .or_else(|| jbool(&info, "Ejectable"))
            .unwrap_or(false)
            || bus
                .as_deref()
                .map(|b| b.eq_ignore_ascii_case("USB"))
                .unwrap_or(false);
        let serial_number = if include_serial_numbers {
            jstr(&info, "SerialNumber")
        } else {
            None
        };
        disks.push(DiskInfo {
            id: id.to_string(),
            name,
            model,
            manufacturer: None,
            kind,
            size_bytes: ju64(&info, "TotalSize").unwrap_or(0),
            removable,
            bus,
            serial_number,
            smart: smart_from_status(jstr(&info, "SMARTStatus")),
            source: "diskutil info -plist".into(),
        });
    }
    StoragePlatformDetails { disks, notes }
}

// ---------------------------------------------------------------------------
// Battery & power
// ---------------------------------------------------------------------------

fn parse_battery_state(is_charging: bool, fully_charged: bool, on_ac: bool) -> BatteryState {
    if is_charging {
        BatteryState::Charging
    } else if fully_charged {
        BatteryState::Full
    } else if on_ac {
        BatteryState::NotCharging
    } else {
        BatteryState::Discharging
    }
}

pub fn battery() -> BatteryInfo {
    let source = "ioreg AppleSmartBattery via plutil, pmset -g";
    // ioreg -a emits a binary plist; convert through a temp file.
    let Some(raw) = run("ioreg", &["-r", "-c", "AppleSmartBattery", "-a"], 5) else {
        return BatteryInfo::absent(source);
    };
    let Some(root) = plist_to_json(&raw) else {
        return BatteryInfo::absent(source);
    };
    // The entry may be the root object or nested under a children array.
    let entry = if root.get("AppleSmartBattery").is_some() || root.get("MaxCapacity").is_some() {
        root.clone()
    } else {
        jarr(&root, "IORegistryEntryChildren")
            .and_then(|c| c.first().cloned())
            .unwrap_or(root)
    };
    if ju64(&entry, "MaxCapacity").is_none() && jbool(&entry, "IsCharging").is_none() {
        return BatteryInfo::absent(source);
    }

    let raw_max = ju64(&entry, "AppleRawMaxCapacity");
    let raw_current = ju64(&entry, "AppleRawCurrentCapacity");
    let design = ju64(&entry, "DesignCapacity");
    let percentage = match (ju64(&entry, "CurrentCapacity"), ju64(&entry, "MaxCapacity")) {
        (Some(cur), Some(max)) if max > 0 => Some(cur as f32 * 100.0 / max as f32),
        _ => raw_current.and_then(|c| raw_max.map(|m| c as f32 * 100.0 / m as f32)),
    };
    let health_percent = match (raw_max, design) {
        (Some(max), Some(d)) if d > 0 => Metric::available(
            max as f32 * 100.0 / d as f32,
            "ioreg AppleSmartBattery raw capacities",
        ),
        _ => Metric::unsupported(
            "Design or full-charge capacity is not exposed by the battery controller.",
        ),
    };
    let is_charging = jbool(&entry, "IsCharging").unwrap_or(false);
    let fully_charged = jbool(&entry, "FullyCharged").unwrap_or(false);
    let on_ac = jbool(&entry, "ExternalConnected").unwrap_or(true);
    let time_remaining = ju64(&entry, "TimeRemaining")
        .filter(|&m| m != 65535)
        .map(|m| m * 60);
    let temperature = ju64(&entry, "Temperature")
        .map(|t| (t as f32 / 100.0) - 273.15)
        .map(|c| {
            Metric::available(
                util::round1(c),
                "ioreg AppleSmartBattery Temperature (0.01K)",
            )
        })
        .unwrap_or_else(|| {
            Metric::unsupported("Battery temperature is not exposed by the controller.")
        });

    let mut power_profile = None;
    if let Some(out) = run("pmset", &["-g"], 5) {
        for line in out.lines() {
            if let Some((_, rest)) = line.split_once("Now drawing from") {
                power_profile = Some(rest.trim().trim_matches('\'').trim().to_string())
                    .filter(|s| !s.is_empty());
            }
        }
    }

    let mut notes = DataNotes::new()
        .source("ioreg AppleSmartBattery")
        .source("pmset -g");
    if percentage.is_none() {
        notes
            .limitations
            .push("Charge percentage was not exposed by the battery controller.".into());
    }

    BatteryInfo {
        present: true,
        state: parse_battery_state(is_charging, fully_charged, on_ac),
        percentage,
        health_percent,
        design_capacity_mwh: design.map(|v| v as u32),
        full_charge_capacity_mwh: raw_max.map(|v| v as u32),
        current_capacity_mwh: raw_current.map(|v| v as u32),
        cycle_count: ju64(&entry, "CycleCount").map(|v| v as u32),
        time_remaining_seconds: time_remaining,
        power_source: if on_ac {
            PowerSource::Ac
        } else {
            PowerSource::Battery
        },
        power_profile,
        temperature,
        source: source.into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// Network
// ---------------------------------------------------------------------------

pub(crate) fn parse_hardware_ports(text: &str) -> BTreeMap<String, (String, String)> {
    // blocks: "Hardware Port: Wi-Fi\nDevice: en0\nEthernet Address: aa:bb.."
    let mut map = BTreeMap::new();
    let mut port = String::new();
    let mut device = String::new();
    let mut mac = String::new();
    for line in text.lines().chain(std::iter::once("")) {
        let line = line.trim();
        if line.is_empty() {
            if !device.is_empty() {
                map.insert(device.clone(), (port.clone(), mac.clone()));
            }
            port.clear();
            device.clear();
            mac.clear();
            continue;
        }
        if let Some(v) = line.strip_prefix("Hardware Port:") {
            port = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("Device:") {
            device = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("Ethernet Address:") {
            mac = v.trim().to_ascii_lowercase();
        }
    }
    map
}

pub(crate) fn parse_route_default(text: &str) -> (Option<String>, Option<String>) {
    let mut interface = None;
    let mut gateway = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("interface:") {
            interface = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("gateway:") {
            gateway = Some(v.trim().to_string());
        }
    }
    (interface, gateway)
}

pub(crate) fn parse_scutil_dns(text: &str) -> Vec<String> {
    let mut servers = Vec::new();
    for line in text.lines() {
        if let Some((key, value)) = line.split_once(':') {
            if key.trim().starts_with("nameserver") {
                let ip = value.trim();
                if ip.parse::<std::net::IpAddr>().is_ok() {
                    servers.push(ip.to_string());
                }
            }
        }
    }
    servers
}

fn wifi_details() -> (Metric<String>, Metric<f32>) {
    let unsupported_pair = || {
        (
            Metric::unsupported("Not connected to a wireless network, or the SSID is not exposed to this process."),
            Metric::unsupported("Wireless signal strength is not exposed by system_profiler for the current network."),
        )
    };
    let Some(root) = run_json("system_profiler", &["SPAirPortDataType", "-json"], 15) else {
        return unsupported_pair();
    };
    let current = jarr(&root, "SPAirPortDataType")
        .and_then(|a| a.first())
        .and_then(|sp| sp.get("spairport_currentnetworkinformation"))
        .cloned();
    let Some(current) = current else {
        return unsupported_pair();
    };
    let ssid = jstr(&current, "_name").map(|ssid| {
        Metric::available(
            ssid,
            "system_profiler SPAirPortDataType (current network only)",
        )
    });
    let signal = current
        .as_object()
        .and_then(|map| {
            map.iter().find_map(|(key, value)| {
                if key.to_ascii_lowercase().contains("signal") {
                    value
                        .as_i64()
                        .or_else(|| value.as_str().and_then(|s| s.parse::<i64>().ok()))
                } else {
                    None
                }
            })
        })
        .map(|raw| {
            // Negative values are dBm; convert with the common 2%/dB-above--100 rule.
            let percent = if raw < 0 {
                ((raw as f32 + 100.0) * 2.0).clamp(0.0, 100.0)
            } else {
                raw as f32
            };
            Metric::available(
                util::round1(percent),
                "system_profiler SPAirPortDataType signal",
            )
        });
    (
        ssid.unwrap_or_else(|| unsupported_pair().0),
        signal.unwrap_or_else(|| unsupported_pair().1),
    )
}

fn kind_for(device: &str, port: Option<&str>) -> NetworkKind {
    if device == "lo0" || device.starts_with("bridge") {
        return if device == "lo0" {
            NetworkKind::Loopback
        } else {
            NetworkKind::Virtual
        };
    }
    let port = port.unwrap_or("").to_ascii_lowercase();
    if port.contains("wi-fi") || port.contains("airport") {
        NetworkKind::Wifi
    } else if port.contains("bluetooth") {
        NetworkKind::Bluetooth
    } else if port.contains("vpn")
        || port.contains("pptp")
        || port.contains("l2tp")
        || port.contains("ipsec")
    {
        NetworkKind::Vpn
    } else if port.contains("ethernet") || port.contains("thunderbolt") {
        NetworkKind::Ethernet
    } else if port.contains("usb") {
        NetworkKind::Other
    } else {
        NetworkKind::Unknown
    }
}

fn status_for(state: sysinfo::InterfaceOperationalState) -> LinkStatus {
    use sysinfo::InterfaceOperationalState as S;
    match state {
        S::Up => LinkStatus::Up,
        S::Down => LinkStatus::Down,
        _ => LinkStatus::Unknown,
    }
}

pub fn network() -> NetworkInfo {
    let mut notes = DataNotes::new()
        .source("sysinfo network counters")
        .source("networksetup -listallhardwareports")
        .source("route -n get default, scutil --dns");

    let ports = run("networksetup", &["-listallhardwareports"], 10)
        .map(|out| parse_hardware_ports(&out))
        .unwrap_or_default();
    let (default_if, default_gw) = run("route", &["-n", "get", "default"], 5)
        .map(|out| parse_route_default(&out))
        .unwrap_or((None, None));
    let dns = run("scutil", &["--dns"], 5)
        .map(|out| parse_scutil_dns(&out))
        .unwrap_or_default();
    let (wifi_ssid, wifi_signal) = wifi_details();

    let mut interfaces = Vec::new();
    let mut total_rx = 0u64;
    let mut total_tx = 0u64;
    if let Ok(networks) = sysinfo::Networks::new_with_refreshed_list() {
        for (name, data) in &networks {
            let name = name.to_string_lossy().to_string();
            let (port, port_mac) = ports.get(&name).cloned().unwrap_or_default();
            let kind = kind_for(&name, (!port.is_empty()).then_some(port.as_str()));
            let is_default = default_if.as_deref() == Some(name.as_str());
            let mut ipv4 = Vec::new();
            let mut ipv6 = Vec::new();
            for network in data.ip_networks() {
                match network.addr {
                    std::net::IpAddr::V4(_) => ipv4.push(network.to_string()),
                    std::net::IpAddr::V6(addr) => {
                        if !addr.is_unspecified() {
                            ipv6.push(network.to_string());
                        }
                    }
                }
            }
            ipv4.sort();
            ipv6.sort();
            let mac = data.mac_address().to_string();
            let mac =
                if mac.is_empty() || mac == "00:00:00:00:00:00" || mac == "00:00:00:00:00:00:00:00"
                {
                    if port_mac.is_empty() {
                        None
                    } else {
                        Some(port_mac.clone())
                    }
                } else {
                    Some(mac)
                };
            let speed = data
                .transmit_link_speed()
                .or(data.receive_link_speed())
                .map(|bits| bits / 1_000_000)
                .filter(|mbps| *mbps > 0);
            let (ssid, signal) = if kind == NetworkKind::Wifi {
                (wifi_ssid.clone(), wifi_signal.clone())
            } else {
                (
                    Metric::unsupported("Not a wireless interface."),
                    Metric::unsupported("Not a wireless interface."),
                )
            };
            let rx = data.total_received();
            let tx = data.total_transmitted();
            total_rx += rx;
            total_tx += tx;
            interfaces.push(NetworkInterface {
                name: name.clone(),
                display_name: if port.is_empty() {
                    Some(name.clone())
                } else {
                    Some(port.clone())
                },
                kind,
                status: status_for(data.operational_state()),
                is_default,
                mac_address: mac,
                ipv4_addresses: ipv4,
                ipv6_addresses: ipv6,
                speed_mbps: speed,
                mtu: Some(data.mtu()),
                received_bytes_total: rx,
                transmitted_bytes_total: tx,
                ssid,
                signal_strength_percent: signal,
                gateway: if is_default { default_gw.clone() } else { None },
                dns_servers: if is_default { dns.clone() } else { Vec::new() },
                source: "sysinfo + networksetup + route + scutil".into(),
            });
        }
    } else {
        notes
            .limitations
            .push("The OS network interface list could not be enumerated.".into());
    }
    if !interfaces.iter().any(|i| i.kind == NetworkKind::Loopback) {
        interfaces.push(NetworkInterface {
            name: "lo0".into(),
            display_name: Some("Loopback".into()),
            kind: NetworkKind::Loopback,
            status: LinkStatus::Up,
            is_default: false,
            mac_address: None,
            ipv4_addresses: vec!["127.0.0.1/8".into()],
            ipv6_addresses: vec!["::1/128".into()],
            speed_mbps: None,
            mtu: None,
            received_bytes_total: 0,
            transmitted_bytes_total: 0,
            ssid: Metric::unsupported("Not a wireless interface."),
            signal_strength_percent: Metric::unsupported("Not a wireless interface."),
            gateway: None,
            dns_servers: Vec::new(),
            source: "sysinfo loopback".into(),
        });
    }

    NetworkInfo {
        interfaces,
        received_bytes_total: total_rx,
        transmitted_bytes_total: total_tx,
        default_gateway: default_gw,
        dns_servers: dns,
        source: "sysinfo, networksetup, route, scutil, system_profiler SPAirPortDataType".into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// Motherboard / firmware / TPM
// ---------------------------------------------------------------------------

pub fn motherboard(include_serial_numbers: bool) -> MotherboardInfo {
    let mut notes = DataNotes::new().source("system_profiler SPHardwareDataType -json, ioreg");
    let hw = run_json("system_profiler", &["SPHardwareDataType", "-json"], 15);
    let hw = jarr(&hw.unwrap_or(Value::Null), "SPHardwareDataType")
        .and_then(|a| a.first())
        .cloned()
        .unwrap_or(Value::Null);

    let serial_number = if include_serial_numbers {
        jstr(&hw, "serial_number").or_else(|| jstr(&hw, "Serial Number (system)"))
    } else {
        None
    };
    if include_serial_numbers && serial_number.is_none() {
        notes.limitations.push(
            "The system serial number is restricted by macOS and requires authentication; it was left out.".into(),
        );
    }
    let uuid = jstr(&hw, "platform_UUID").or_else(|| jstr(&hw, "PlatformUUID"));
    let model = jstr(&hw, "machine_model")
        .or_else(|| jstr(&hw, "ModelIdentifier"))
        .or_else(|| sysctl("hw.model"));

    // Board ID from the IOPlatformExpertDevice registry entry (best effort).
    let board = run("ioreg", &["-rd1", "-c", "IOPlatformExpertDevice", "-a"], 5)
        .and_then(|raw| plist_to_json(&raw))
        .and_then(|v| jstr(&v, "IOPlatformBoardID").or_else(|| jstr(&v, "board-id")));

    let bios = BiosInfo {
        vendor: Some("Apple".into()),
        version: jstr(&hw, "boot_rom_version"),
        release_date: jstr(&hw, "boot_rom_date"),
        secure_boot: Metric::unsupported(
            "macOS does not expose a UEFI Secure Boot state to unprivileged processes; Apple Silicon uses the Secure Enclave and T2 Macs have their own boot policy.",
        ),
        source: "system_profiler SPHardwareDataType".into(),
    };
    let tpm = TpmInfo {
        present: Metric::unsupported(
            "Apple platforms use the Secure Enclave (Apple Silicon) or the T2 chip (Intel); a standard TPM 2.0 device is not exposed to this process.",
        ),
        version: None,
        enabled: None,
        source: "system_profiler SPHardwareDataType".into(),
        note: Some("Secure Enclave presence is not reported as TPM.".into()),
    };

    MotherboardInfo {
        manufacturer: Some("Apple".into()),
        product_name: model.clone(),
        board_name: board.clone(),
        board_manufacturer: Some("Apple".into()),
        chipset: sysctl("machdep.cpu.brand_string"),
        bios,
        tpm,
        serial_number,
        uuid,
        source: "system_profiler SPHardwareDataType, ioreg IOPlatformExpertDevice".into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// Peripherals
// ---------------------------------------------------------------------------

fn device_entry(
    id: &str,
    name: String,
    manufacturer: Option<String>,
    connection: Option<String>,
    source: &str,
) -> PeripheralDevice {
    PeripheralDevice {
        id: id.to_string(),
        name,
        manufacturer,
        connection,
        capabilities: Vec::new(),
        source: source.into(),
    }
}

fn usb_connection(item: &Value) -> Option<String> {
    jstr(item, "spusb_port_speed")
        .map(|s| format!("USB ({s})"))
        .or_else(|| Some("USB".into()))
}

pub fn peripherals(include_serial_numbers: bool) -> PeripheralsInfo {
    let _ = include_serial_numbers; // USB/plist device entries do not expose serials here.
    let mut info =
        PeripheralsInfo::empty("system_profiler (USB/Bluetooth/Audio/Camera/Displays), lpstat");
    let mut notes = DataNotes::new();

    // USB devices (top-level and hub children).
    if let Some(root) = run_json("system_profiler", &["SPUSBDataType", "-json"], 15) {
        let mut named = Vec::new();
        collect_named(&root, &mut named, 0);
        let mut index = 0usize;
        for item in named {
            let name = match jstr(item, "_name") {
                Some(n) if !n.eq_ignore_ascii_case("USB") => n,
                _ => continue,
            };
            let manufacturer = jstr(item, "manufacturer");
            let id = format!("usb:{index}");
            index += 1;
            let lower = name.to_ascii_lowercase();
            let connection = usb_connection(item);
            let dev = device_entry(
                &id,
                name.clone(),
                manufacturer.clone(),
                connection.clone(),
                "system_profiler SPUSBDataType",
            );
            if lower.contains("keyboard") {
                info.keyboards.push(dev.clone());
            } else if lower.contains("mouse") || lower.contains("trackpad") {
                info.pointing_devices.push(dev.clone());
            }
            info.usb_devices.push(dev);
        }
    }

    // Cameras.
    if let Some(root) = run_json("system_profiler", &["SPCameraDataType", "-json"], 15) {
        let mut named = Vec::new();
        collect_named(&root, &mut named, 0);
        for (i, item) in named.into_iter().enumerate() {
            if let Some(name) = jstr(item, "_name") {
                if name.eq_ignore_ascii_case("Camera") {
                    continue;
                }
                info.cameras.push(device_entry(
                    &format!("camera:{i}"),
                    name,
                    jstr(item, "spcamera_manufacturer"),
                    Some("Built-in/USB".into()),
                    "system_profiler SPCameraDataType",
                ));
            }
        }
    }

    // Audio devices.
    if let Some(root) = run_json("system_profiler", &["SPAudioDataType", "-json"], 15) {
        let mut named = Vec::new();
        collect_named(&root, &mut named, 0);
        for (i, item) in named.into_iter().enumerate() {
            let Some(name) = jstr(item, "_name") else {
                continue;
            };
            if name.eq_ignore_ascii_case("Audio") {
                continue;
            }
            let connection = jstr(item, "spaudio_device_type").or_else(|| Some("Audio".into()));
            info.audio_devices.push(device_entry(
                &format!("audio:{i}"),
                name,
                jstr(item, "spaudio_device_manufacturer"),
                connection,
                "system_profiler SPAudioDataType",
            ));
        }
    }

    // Bluetooth: controller as adapter, paired devices as devices.
    if let Some(root) = run_json("system_profiler", &["SPBluetoothDataType", "-json"], 15) {
        if let Some(bt) = jarr(&root, "SPBluetoothDataType").and_then(|a| a.first()) {
            if let Some(name) = jstr(bt, "controller_name") {
                info.bluetooth_adapters.push(device_entry(
                    "bluetooth:controller",
                    name,
                    Some("Apple".into()),
                    Some("Bluetooth".into()),
                    "system_profiler SPBluetoothDataType",
                ));
            }
            let mut named = Vec::new();
            collect_named(bt, &mut named, 0);
            for (i, item) in named.into_iter().enumerate() {
                let Some(name) = jstr(item, "_name") else {
                    continue;
                };
                if name.eq_ignore_ascii_case("Bluetooth") {
                    continue;
                }
                info.bluetooth_adapters.push(device_entry(
                    &format!("bluetooth:{i}"),
                    name,
                    jstr(item, "manufacturer"),
                    Some("Bluetooth".into()),
                    "system_profiler SPBluetoothDataType",
                ));
            }
        }
    }

    // Displays / monitors.
    if let Some(root) = run_json("system_profiler", &["SPDisplaysDataType", "-json"], 15) {
        let mut displays = Vec::new();
        collect_displays(&root, &mut displays, 0);
        for (i, d) in displays.into_iter().enumerate() {
            let resolution = jstr(d, "spdisplays_pixels");
            let refresh = jstr(d, "spdisplays_refresh")
                .and_then(|s| s.trim_end_matches("Hz").trim().parse::<f64>().ok());
            info.monitors.push(MonitorInfo {
                id: format!("display:{i}"),
                name: jstr(d, "_name"),
                manufacturer: jstr(d, "spdisplays_vendor").or_else(|| jstr(d, "sppci_vendor")),
                model: jstr(d, "spdisplays_model"),
                serial_number: None,
                resolution,
                refresh_rate_hz: refresh,
                size_inches: None,
                connection: jstr(d, "spdisplays_connection"),
                is_primary: None,
                source: "system_profiler SPDisplaysDataType".into(),
            });
        }
    }
    notes
        .limitations
        .push("Monitor EDID details (exact physical size, serial) are not exposed by system_profiler and are left out rather than estimated.".into());

    // Printers via lpstat.
    if let Some(out) = run("lpstat", &["-v"], 10) {
        for line in out.lines() {
            if let Some(rest) = line.strip_prefix("device for ") {
                if let Some((name, _)) = rest.split_once(':') {
                    let name = name.trim().to_string();
                    if !name.is_empty() && !info.printers.iter().any(|p| p.name == name) {
                        info.printers.push(device_entry(
                            &format!("printer:{}", info.printers.len()),
                            name,
                            None,
                            Some("Printer".into()),
                            "lpstat -v",
                        ));
                    }
                }
            }
        }
    }

    info.source = "system_profiler (USB/Bluetooth/Audio/Camera/Displays), lpstat -v".into();
    info.notes = notes;
    info
}

// ---------------------------------------------------------------------------
// Tests (run on macOS only)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hardware_ports() {
        let text = "Hardware Port: Wi-Fi\nDevice: en0\nEthernet Address: AA:BB:CC:DD:EE:FF\n\nHardware Port: Ethernet\nDevice: en1\nEthernet Address: 11:22:33:44:55:66\n\n";
        let map = parse_hardware_ports(text);
        assert_eq!(map["en0"].0, "Wi-Fi");
        assert_eq!(map["en0"].1, "aa:bb:cc:dd:ee:ff");
        assert_eq!(map["en1"].0, "Ethernet");
    }

    #[test]
    fn parses_route_default() {
        let text = "   route to: default\ndestination: default\n       mask: default\n    gateway: 192.168.1.1\n  interface: en0\n";
        let (iface, gw) = parse_route_default(text);
        assert_eq!(iface.as_deref(), Some("en0"));
        assert_eq!(gw.as_deref(), Some("192.168.1.1"));
    }

    #[test]
    fn parses_scutil_dns() {
        let text = "nameserver[0] : 1.1.1.1\nnameserver[1] : 8.8.8.8\nsearch domain[0] : lan\n";
        assert_eq!(parse_scutil_dns(text), vec!["1.1.1.1", "8.8.8.8"]);
    }

    #[test]
    fn maps_device_types() {
        assert_eq!(
            parse_device_type(Some("MacBookPro18,3")),
            DeviceType::Laptop
        );
        assert_eq!(
            parse_device_type(Some("VirtualMac2,1")),
            DeviceType::VirtualMachine
        );
        assert_eq!(parse_device_type(Some("Macmini9,1")), DeviceType::Desktop);
        assert_eq!(parse_device_type(Some("Xserve3,1")), DeviceType::Server);
        assert_eq!(parse_device_type(None), DeviceType::Unknown);
    }

    #[test]
    fn maps_battery_states() {
        assert_eq!(
            parse_battery_state(true, false, true),
            BatteryState::Charging
        );
        assert_eq!(parse_battery_state(false, true, true), BatteryState::Full);
        assert_eq!(
            parse_battery_state(false, false, true),
            BatteryState::NotCharging
        );
        assert_eq!(
            parse_battery_state(false, false, false),
            BatteryState::Discharging
        );
    }

    #[test]
    fn parses_speeds() {
        assert_eq!(parse_speed_mhz(Some("2667 MHz".into())), Some(2667));
        assert_eq!(parse_speed_mhz(Some("3200MHz".into())), Some(3200));
        assert_eq!(parse_speed_mhz(None), None);
    }
}
