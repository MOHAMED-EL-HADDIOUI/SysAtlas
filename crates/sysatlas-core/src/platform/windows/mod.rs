//! Windows adapter: WMI (Win32_* via the `wmi` crate), the registry (`winreg`),
//! and a few read-only command-line tools (`systeminfo`, `netsh`, `powercfg`,
//! `tzutil`, PowerShell cmdlets that do not require elevation). Everything is
//! read-only; values that need admin (SMART prediction, TPM details, Secure Boot
//! confirmation) are reported as permission-restricted instead of requested.

use crate::models::common::DataNotes;
use crate::models::system::{CacheInfo, MemoryModule, SystemUpdate};
use crate::models::{
    BatteryInfo, BatteryState, BiosInfo, DeviceType, DiskInfo, DiskKind, GpuInfo, GpuKind, GpuLive,
    HealthStatus, LinkStatus, Metric, MonitorInfo, MotherboardInfo, NetworkInfo, NetworkInterface,
    NetworkKind, PeripheralDevice, PeripheralsInfo, PowerSource, SensorKind, SensorReading,
    SmartHealth, TpmInfo,
};
use crate::platform::{
    CpuPlatformDetails, MemoryPlatformDetails, OsPlatformDetails, StoragePlatformDetails,
};
use crate::util::{self, run_command};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::time::Duration;
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

// ---------------------------------------------------------------------------
// Command / WMI / registry helpers
// ---------------------------------------------------------------------------

fn run(program: &str, args: &[&str], secs: u64) -> Option<String> {
    run_command(program, args, Duration::from_secs(secs))
        .ok()
        .filter(|o| o.success)
        .map(|o| o.stdout)
}

fn ps(script: &str, secs: u64) -> Option<String> {
    run(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", script],
        secs,
    )
}

fn wmi<T: serde::de::DeserializeOwned>(sql: &str) -> Option<Vec<T>> {
    let conn = wmi::WMIConnection::new().ok()?;
    conn.raw_query::<T>(sql).ok()
}

fn wmi_ns<T: serde::de::DeserializeOwned>(namespace: &str, sql: &str) -> Option<Vec<T>> {
    let conn = wmi::WMIConnection::with_namespace_path(namespace).ok()?;
    conn.raw_query::<T>(sql).ok()
}

fn reg_str(path: &str, value: &str) -> Option<String> {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(path)
        .ok()?
        .get_value::<String, _>(value)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn reg_u32(path: &str, value: &str) -> Option<u32> {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(path)
        .ok()?
        .get_value::<u32, _>(value)
        .ok()
}

fn wmi_datetime_ms(value: Option<wmi::WMIDateTime>) -> Option<u64> {
    value.map(|d| d.0.timestamp_millis().max(0) as u64)
}

// WMI row shapes. Property names are PascalCase via serde rename.
#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32OperatingSystem {
    caption: Option<String>,
    version: Option<String>,
    build_number: Option<String>,
    install_date: Option<wmi::WMIDateTime>,
    c_s_name: Option<String>,
    os_architecture: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32ComputerSystem {
    manufacturer: Option<String>,
    model: Option<String>,
    system_type: Option<String>,
    hypervisor_present: Option<bool>,
    name: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32SystemEnclosure {
    chassis_types: Option<Vec<u16>>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32QuickFixEngineering {
    hot_fix_id: Option<String>,
    description: Option<String>,
    installed_on: Option<wmi::WMIDateTime>,
    installed_by: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32Processor {
    manufacturer: Option<String>,
    name: Option<String>,
    max_clock_speed: Option<u32>,
    current_clock_speed: Option<u32>,
    number_of_cores: Option<u32>,
    number_of_logical_processors: Option<u32>,
    socket_designation: Option<String>,
    l2_cache_size: Option<u32>,
    l3_cache_size: Option<u32>,
    virtualization_firmware_enabled: Option<bool>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32PhysicalMemory {
    device_locator: Option<String>,
    manufacturer: Option<String>,
    part_number: Option<String>,
    capacity: Option<u64>,
    speed: Option<u32>,
    smbios_memory_type: Option<u16>,
    memory_type: Option<u16>,
    form_factor: Option<u16>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct MsAcpiThermalZone {
    instance_name: Option<String>,
    current_temperature: Option<u32>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32VideoController {
    name: Option<String>,
    adapter_ram: Option<u32>,
    driver_version: Option<String>,
    video_processor: Option<String>,
    pnp_device_id: Option<String>,
    video_architecture: Option<u16>,
    adapter_dac_type: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32DiskDrive {
    device_id: Option<String>,
    index: Option<u32>,
    model: Option<String>,
    size: Option<u64>,
    serial_number: Option<String>,
    interface_type: Option<String>,
    media_type: Option<String>,
    pnp_device_id: Option<String>,
    status: Option<String>,
    firmware_revision: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct FailurePredictStatus {
    instance_name: Option<String>,
    predict_failure: Option<bool>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32Battery {
    battery_status: Option<u16>,
    estimated_charge_remaining: Option<u16>,
    estimated_run_time: Option<u32>,
    design_capacity: Option<u32>,
    full_charge_capacity: Option<u32>,
    description: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct BatteryStatusWmi {
    charging: Option<bool>,
    discharging: Option<bool>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct BatteryCycleCount {
    instance_name: Option<String>,
    cycle_count: Option<u32>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32NetworkAdapter {
    index: Option<u32>,
    name: Option<String>,
    net_connection_id: Option<String>,
    net_connection_status: Option<u16>,
    mac_address: Option<String>,
    adapter_type: Option<String>,
    speed: Option<u64>,
    pnp_device_id: Option<String>,
    guid: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32NetworkAdapterConfiguration {
    index: Option<u32>,
    ip_address: Option<Vec<String>>,
    default_ip_gateway: Option<Vec<String>>,
    dns_server_search_order: Option<Vec<String>>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32BaseBoard {
    manufacturer: Option<String>,
    product: Option<String>,
    version: Option<String>,
    serial_number: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32Bios {
    manufacturer: Option<String>,
    smbios_bios_version: Option<String>,
    release_date: Option<wmi::WMIDateTime>,
    serial_number: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32ComputerSystemProduct {
    uuid: Option<String>,
    name: Option<String>,
    vendor: Option<String>,
    version: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32Tpm {
    spec_version: Option<String>,
    is_enabled_initial_value: Option<bool>,
    is_activated_initial_value: Option<bool>,
    is_owned_initial_value: Option<bool>,
    manufacturer_version: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct PnpEntity {
    name: Option<String>,
    manufacturer: Option<String>,
    pnp_device_id: Option<String>,
    pnp_class: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32Keyboard {
    name: Option<String>,
    description: Option<String>,
    pnp_device_id: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32PointingDevice {
    name: Option<String>,
    manufacturer: Option<String>,
    device_id: Option<String>,
    pnp_device_id: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32SoundDevice {
    name: Option<String>,
    product_name: Option<String>,
    manufacturer: Option<String>,
    pnp_device_id: Option<String>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, rename_all = "PascalCase")]
struct Win32Printer {
    name: Option<String>,
    driver_name: Option<String>,
    port_name: Option<String>,
    server_name: Option<String>,
}

// ---------------------------------------------------------------------------
// OS / host
// ---------------------------------------------------------------------------

pub(crate) fn parse_chassis_types(raw: &[u16]) -> DeviceType {
    // DMTF/SMBIOS chassis types, same mapping as the Linux adapter.
    for t in raw {
        match t {
            8 | 9 | 10 | 14 => return DeviceType::Laptop,
            30..=32 => return DeviceType::Tablet,
            17 | 23 | 28 => return DeviceType::Server,
            3..=7 | 15 | 16 => return DeviceType::Desktop,
            _ => {}
        }
    }
    DeviceType::Unknown
}

fn recent_updates() -> Metric<Vec<SystemUpdate>> {
    let rows: Vec<Win32QuickFixEngineering> = wmi(
        "SELECT HotFixID, Description, InstalledOn, InstalledBy FROM Win32_QuickFixEngineering",
    )
    .unwrap_or_default();
    let mut updates: Vec<SystemUpdate> = rows
        .into_iter()
        .filter_map(|r| {
            let id = r.hot_fix_id?;
            Some(SystemUpdate {
                id,
                description: r.description,
                installed_at: r
                    .installed_on
                    .map(|d| d.0.format("%Y-%m-%d %H:%M:%S UTC").to_string()),
            })
        })
        .collect();
    updates.sort_by(|a, b| b.installed_at.cmp(&a.installed_at));
    updates.truncate(20);
    if updates.is_empty() {
        Metric::unsupported(
            "No installed hotfixes were reported by Win32_QuickFixEngineering (WMI may be restricted).",
        )
    } else {
        Metric::available(
            updates,
            "WMI Win32_QuickFixEngineering (locally installed hotfixes)",
        )
    }
}

pub fn os_details() -> OsPlatformDetails {
    const NT_CURRENT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let os: Vec<Win32OperatingSystem> =
        wmi("SELECT Caption, Version, BuildNumber, InstallDate, CSName, OSArchitecture FROM Win32_OperatingSystem")
            .unwrap_or_default();
    let os = os.into_iter().next().unwrap_or_default();
    let cs: Vec<Win32ComputerSystem> = wmi(
        "SELECT Manufacturer, Model, SystemType, HypervisorPresent, Name FROM Win32_ComputerSystem",
    )
    .unwrap_or_default();
    let cs = cs.into_iter().next().unwrap_or_default();
    let enclosures: Vec<Win32SystemEnclosure> =
        wmi("SELECT ChassisTypes FROM Win32_SystemEnclosure").unwrap_or_default();

    let build_number = reg_str(NT_CURRENT, "CurrentBuild")
        .or(os.build_number.clone())
        .unwrap_or_default();
    let ubr = reg_u32(NT_CURRENT, "UBR");
    let build = match ubr {
        Some(ubr) if !build_number.is_empty() => Some(format!("{build_number}.{ubr}")),
        _ => {
            if build_number.is_empty() {
                None
            } else {
                Some(build_number)
            }
        }
    };
    let edition = reg_str(NT_CURRENT, "ProductName").or(os.caption.clone());
    let display_version = reg_str(NT_CURRENT, "DisplayVersion");
    let version = display_version.or(os.version.clone());
    let install_date = reg_u32(NT_CURRENT, "InstallDate")
        .map(|secs| secs as u64 * 1000)
        .or_else(|| wmi_datetime_ms(os.install_date));

    let chassis = enclosures
        .first()
        .and_then(|e| e.chassis_types.clone())
        .unwrap_or_default();
    let mut device_type = parse_chassis_types(&chassis);
    let is_vm = cs.hypervisor_present.unwrap_or(false)
        || cs
            .model
            .as_deref()
            .map(|m| {
                let l = m.to_ascii_lowercase();
                l.contains("virtual")
                    || l.contains("vmware")
                    || l.contains("kvm")
                    || l.contains("hyper-v")
            })
            .unwrap_or(false);
    if is_vm {
        device_type = DeviceType::VirtualMachine;
    }

    let timezone = run("tzutil", &["/g"], 5)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| iana_time_zone::get_timezone().ok());
    let username = whoami::username().ok();
    let shell = std::env::var("ComSpec").ok();

    let notes = DataNotes::new()
        .source("WMI Win32_OperatingSystem / Win32_ComputerSystem")
        .source(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .limitation(
            "Windows reports a UBR-qualified build number; the full 4-part version comes from WMI.",
        );

    OsPlatformDetails {
        name: edition.clone().unwrap_or_else(|| "Windows".to_string()),
        edition: reg_str(NT_CURRENT, "ProductName"),
        version,
        build,
        manufacturer: cs.manufacturer.clone(),
        model: cs.model.clone(),
        device_name: os.c_s_name.clone().or(cs.name.clone()),
        username,
        timezone,
        default_shell: shell,
        device_type,
        is_virtual_machine: is_vm,
        install_date,
        install_date_note: reg_u32(NT_CURRENT, "InstallDate")
            .map(|_| "From the registry InstallDate value.".to_string()),
        system_updates: recent_updates(),
        source: "WMI Win32_*, registry, tzutil".into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// CPU
// ---------------------------------------------------------------------------

pub(crate) fn parse_systeminfo_hyper_v(text: &str) -> (Option<bool>, Option<bool>) {
    // systeminfo (English output enforced via LC_ALL/LANG=C by run_command on
    // Windows too? systeminfo localizes; match both English and common keys).
    let mut monitor_ext = None;
    let mut firmware_enabled = None;
    for line in text.lines() {
        let line = line.trim();
        if line
            .to_ascii_lowercase()
            .contains("vm monitor mode extensions")
        {
            monitor_ext = Some(line.ends_with("Yes"));
        } else if line
            .to_ascii_lowercase()
            .contains("virtualization enabled in firmware")
        {
            firmware_enabled = Some(line.ends_with("Yes"));
        }
    }
    (monitor_ext, firmware_enabled)
}

pub fn cpu_details() -> CpuPlatformDetails {
    let rows: Vec<Win32Processor> = wmi(
        "SELECT Manufacturer, Name, MaxClockSpeed, CurrentClockSpeed, NumberOfCores, \
         NumberOfLogicalProcessors, SocketDesignation, L2CacheSize, L3CacheSize, \
         VirtualizationFirmwareEnabled FROM Win32_Processor",
    )
    .unwrap_or_default();
    let sockets = {
        let mut set = std::collections::BTreeSet::new();
        for row in &rows {
            if let Some(s) = &row.socket_designation {
                set.insert(s.clone());
            }
        }
        if set.is_empty() {
            None
        } else {
            Some(set.len() as u32)
        }
    };
    let cpu = rows.into_iter().next().unwrap_or_default();

    let mut caches = Vec::new();
    if let Some(kb) = cpu.l2_cache_size {
        if kb > 0 {
            caches.push(CacheInfo {
                level: 2,
                kind: "unified".into(),
                size_bytes: kb as u64 * 1024,
                shared_by: None,
                source: "WMI Win32_Processor L2CacheSize".into(),
            });
        }
    }
    if let Some(kb) = cpu.l3_cache_size {
        if kb > 0 {
            caches.push(CacheInfo {
                level: 3,
                kind: "unified".into(),
                size_bytes: kb as u64 * 1024,
                shared_by: None,
                source: "WMI Win32_Processor L3CacheSize".into(),
            });
        }
    }
    let (vt_supported, vt_firmware) = run("systeminfo", &[], 15)
        .map(|out| parse_systeminfo_hyper_v(&out))
        .unwrap_or((None, None));
    let virtualization_supported = match vt_supported {
        Some(true) => Metric::available(
            true,
            "systeminfo Hyper-V requirements (VM monitor mode extensions)",
        ),
        Some(false) => Metric::available(
            false,
            "systeminfo Hyper-V requirements (VM monitor mode extensions)",
        ),
        None => Metric::unsupported(
            "CPU virtualization support could not be determined without systeminfo.",
        ),
    };
    let virtualization_enabled = match vt_firmware {
        Some(v) => Metric::available(
            v,
            "systeminfo Hyper-V requirements (virtualization enabled in firmware)",
        ),
        None => cpu
            .virtualization_firmware_enabled
            .map(|v| Metric::available(v, "WMI Win32_Processor VirtualizationFirmwareEnabled"))
            .unwrap_or_else(|| {
                Metric::unsupported("Firmware virtualization state is not exposed by WMI.")
            }),
    };
    let cs: Vec<Win32ComputerSystem> =
        wmi("SELECT HypervisorPresent FROM Win32_ComputerSystem").unwrap_or_default();
    let hypervisor_present = cs
        .first()
        .and_then(|c| c.hypervisor_present)
        .unwrap_or(false);

    let notes = DataNotes::new()
        .source("WMI Win32_Processor")
        .source("systeminfo")
        .limitation("L1 cache size and CPU instruction-set flags are not exposed by WMI; the monitor engine samples current frequency.");

    CpuPlatformDetails {
        manufacturer: cpu.manufacturer.clone().unwrap_or_else(|| "Unknown".into()),
        brand: cpu.name.clone(),
        base_frequency_mhz: None,
        current_frequency_mhz: cpu.current_clock_speed.map(|v| v as u64),
        max_frequency_mhz: cpu.max_clock_speed.map(|v| v as u64),
        caches,
        virtualization_supported,
        virtualization_enabled,
        hypervisor_present,
        instruction_sets: Vec::new(),
        socket_count: sockets,
        source: "WMI Win32_Processor, systeminfo".into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// Memory
// ---------------------------------------------------------------------------

fn smbios_memory_type(t: Option<u16>) -> Option<String> {
    match t {
        Some(20) => Some("DDR".into()),
        Some(21) => Some("DDR2".into()),
        Some(24) => Some("DDR3".into()),
        Some(26) => Some("DDR4".into()),
        Some(34) => Some("DDR5".into()),
        Some(17) => Some("DDR".into()), // ROM
        Some(other) if other != 0 => Some(format!("SMBIOS type {other}")),
        _ => None,
    }
}

fn form_factor_name(t: Option<u16>) -> Option<String> {
    match t {
        Some(8) => Some("DIMM".into()),
        Some(12) => Some("SODIMM".into()),
        Some(13) => Some("Row of chips".into()),
        Some(other) if other != 0 => Some(format!("type {other}")),
        _ => None,
    }
}

pub fn memory_details() -> MemoryPlatformDetails {
    let rows: Vec<Win32PhysicalMemory> = wmi(
        "SELECT DeviceLocator, Manufacturer, PartNumber, Capacity, Speed, SMBIOSMemoryType, MemoryType, FormFactor FROM Win32_PhysicalMemory",
    )
    .unwrap_or_default();
    let mut modules = Vec::new();
    for row in rows {
        let Some(capacity) = row.capacity else {
            continue;
        };
        modules.push(MemoryModule {
            locator: row.device_locator.clone(),
            manufacturer: row.manufacturer.clone(),
            part_number: row.part_number.clone(),
            size_bytes: capacity,
            speed_mhz: row.speed,
            memory_type: smbios_memory_type(row.smbios_memory_type)
                .or_else(|| smbios_memory_type(row.memory_type)),
            form_factor: form_factor_name(row.form_factor),
            source: "WMI Win32_PhysicalMemory".into(),
        });
    }
    let modules_metric = if modules.is_empty() {
        Metric::unsupported("WMI did not report any physical memory modules (Win32_PhysicalMemory empty or restricted).")
    } else {
        Metric::available(modules.clone(), "WMI Win32_PhysicalMemory")
    };
    let speed_mhz = modules.iter().filter_map(|m| m.speed_mhz).max();
    let memory_type = modules.first().and_then(|m| m.memory_type.clone());
    let mut notes = DataNotes::new().source("WMI Win32_PhysicalMemory");
    if modules.is_empty() {
        notes.limitations.push("Memory totals still come from the OS memory counters; only module-level details are missing.".into());
    }
    MemoryPlatformDetails {
        modules: modules_metric,
        speed_mhz,
        memory_type,
        source: "WMI Win32_PhysicalMemory".into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// Sensors
// ---------------------------------------------------------------------------

pub fn extra_sensors() -> Vec<SensorReading> {
    // ACPI thermal zones (0.1 Kelvin units). Many OEMs restrict this namespace
    // to admin; when it fails we simply report nothing extra.
    let rows: Vec<MsAcpiThermalZone> = wmi_ns(
        "root\\wmi",
        "SELECT InstanceName, CurrentTemperature FROM MSAcpi_ThermalZoneTemperature",
    )
    .unwrap_or_default();
    rows.into_iter()
        .enumerate()
        .filter_map(|(i, row)| {
            let raw = row.current_temperature?;
            if raw == 0 {
                return None;
            }
            let celsius = raw as f32 / 10.0 - 273.15;
            if !(-40.0..=150.0).contains(&celsius) {
                return None;
            }
            Some(SensorReading {
                id: format!("thermal:{i}"),
                label: row
                    .instance_name
                    .clone()
                    .unwrap_or_else(|| format!("Thermal zone {i}")),
                kind: SensorKind::Temperature,
                value: util::round1(celsius),
                unit: "°C".into(),
                source: "WMI root\\wmi MSAcpi_ThermalZoneTemperature".into(),
            })
        })
        .collect()
}

pub fn sensor_limitation() -> &'static str {
    "Windows ACPI thermal zones (root\\wmi MSAcpi_ThermalZoneTemperature) are used when exposed; many OEMs restrict them to elevated processes, in which case only sysinfo component readings (if any) are reported."
}

// ---------------------------------------------------------------------------
// GPU
// ---------------------------------------------------------------------------

fn gpu_vendor_from(name: Option<&str>, pnp: Option<&str>) -> String {
    let text = format!("{} {}", name.unwrap_or(""), pnp.unwrap_or("")).to_ascii_lowercase();
    if text.contains("nvidia") || text.contains("ven_10de") {
        "NVIDIA".into()
    } else if text.contains("amd") || text.contains("radeon") || text.contains("ven_1002") {
        "AMD".into()
    } else if text.contains("intel") || text.contains("ven_8086") {
        "Intel".into()
    } else {
        "Unknown".into()
    }
}

fn gpu_kind(vendor: &str, name: Option<&str>) -> GpuKind {
    let name = name.unwrap_or("").to_ascii_lowercase();
    match vendor {
        "Intel" => GpuKind::Integrated,
        "AMD" if name.contains("graphics") && !name.contains("rx ") => GpuKind::Integrated,
        "AMD" | "NVIDIA" => GpuKind::Dedicated,
        _ => GpuKind::Unknown,
    }
}

pub fn gpu_details(include_serial_numbers: bool) -> Vec<GpuInfo> {
    let _ = include_serial_numbers; // Win32_VideoController does not expose a GPU serial.
    let rows: Vec<Win32VideoController> = wmi(
        "SELECT Name, AdapterRAM, DriverVersion, VideoProcessor, PNPDeviceID, VideoArchitecture, AdapterDACType FROM Win32_VideoController",
    )
    .unwrap_or_default();
    let nvml_available = !crate::platform::nvml::inventory().gpus.is_empty();
    let mut gpus = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        let name = row.name.clone().unwrap_or_else(|| "Display adapter".into());
        let vendor = gpu_vendor_from(row.name.as_deref(), row.pnp_device_id.as_deref());
        let is_nvidia = vendor == "NVIDIA";
        let id = if is_nvidia {
            // Match the NVML wrapper's id scheme so live metrics can join.
            format!("nvml:{index}")
        } else {
            format!(
                "pnp:{}",
                row.pnp_device_id
                    .clone()
                    .unwrap_or_else(|| index.to_string())
            )
        };
        let no_live = if is_nvidia && !nvml_available {
            "NVIDIA NVML is unavailable (driver not installed or not accessible); live metrics are not estimated."
        } else {
            "Windows does not expose per-GPU utilization/temperature/clocks to unprivileged WMI; live metrics are only available through NVML for NVIDIA GPUs."
        };
        let mut notes = DataNotes::new()
            .source("WMI Win32_VideoController")
            .limitation("AdapterRAM is a 32-bit WMI value and wraps at 4 GiB on larger cards; treat large VRAM values with care.");
        if is_nvidia {
            notes
                .limitations
                .push("Live NVIDIA metrics require a working NVML installation.".into());
        }
        gpus.push(GpuInfo {
            id,
            name,
            manufacturer: Some(vendor.clone()),
            vendor: vendor.clone(),
            kind: gpu_kind(&vendor, row.name.as_deref()),
            vram_bytes: row.adapter_ram.map(|v| v as u64),
            shared_memory_bytes: None,
            utilization: Metric::unsupported(no_live),
            memory_utilization: Metric::unsupported(no_live),
            temperature: Metric::unsupported(no_live),
            fan_speed: Metric::unsupported(no_live),
            core_clock_mhz: Metric::unsupported(no_live),
            memory_clock_mhz: Metric::unsupported(no_live),
            power_watts: Metric::unsupported(no_live),
            driver_version: row.driver_version.clone(),
            api_support: vec!["DirectX".into()],
            source: "WMI Win32_VideoController".into(),
            notes,
        });
    }
    gpus
}

pub fn live_gpus(static_gpus: &[GpuInfo]) -> Vec<GpuLive> {
    let nvml_samples = crate::platform::nvml::live().ok().unwrap_or_default();
    let nvml_by_id: BTreeMap<&str, &GpuLive> =
        nvml_samples.iter().map(|s| (s.id.as_str(), s)).collect();
    static_gpus
        .iter()
        .map(|gpu| {
            if let Some(sample) = nvml_by_id.get(gpu.id.as_str()) {
                return (*sample).clone();
            }
            let reason = "Windows does not expose per-GPU live telemetry to unprivileged processes; only NVIDIA GPUs via NVML are supported.";
            GpuLive {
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
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Storage (physical disks)
// ---------------------------------------------------------------------------

fn disk_kind_for(interface: Option<&str>, media: Option<&str>, pnp: Option<&str>) -> DiskKind {
    let hay = format!(
        "{} {} {}",
        interface.unwrap_or(""),
        media.unwrap_or(""),
        pnp.unwrap_or("")
    )
    .to_ascii_lowercase();
    if hay.contains("nvme") {
        DiskKind::Nvme
    } else if hay.contains("ssd") || hay.contains("solid state") {
        DiskKind::Ssd
    } else if hay.contains("hdd")
        || hay.contains("fixed")
        || hay.contains("scsi")
        || hay.contains("ide")
    {
        DiskKind::Hdd
    } else {
        DiskKind::Unknown
    }
}

fn smart_health(
    status: Option<String>,
    predict_rows: Option<Vec<FailurePredictStatus>>,
) -> SmartHealth {
    match predict_rows {
        None => SmartHealth::unavailable(
            "SMART failure prediction (WMI root\\wmi MSStorageDriver_FailurePredictStatus) requires elevated access and is not available to this process.",
            true,
        ),
        Some(rows) => {
            let any_failure = rows.iter().any(|r| r.predict_failure == Some(true));
            let base = match (status.as_deref(), any_failure) {
                (_, true) => SmartHealth {
                    status: HealthStatus::Critical,
                    status_reason: "WMI predicts imminent disk failure (PredictFailure=true)".into(),
                    ..SmartHealth::unavailable("", false)
                },
                (Some(s), false) if s.eq_ignore_ascii_case("ok") => SmartHealth {
                    status: HealthStatus::Good,
                    status_reason: "Drive status OK, no predicted SMART failure".into(),
                    data_source: "WMI Win32_DiskDrive.Status + MSStorageDriver_FailurePredictStatus".into(),
                    ..SmartHealth::unavailable("", false)
                },
                _ => SmartHealth::unavailable(
                    "SMART details are not exposed for this drive.",
                    false,
                ),
            };
            base
        }
    }
}

pub fn physical_disks(include_serial_numbers: bool) -> StoragePlatformDetails {
    let rows: Vec<Win32DiskDrive> = wmi(
        "SELECT DeviceID, Index, Model, Size, SerialNumber, InterfaceType, MediaType, PNPDeviceID, Status, FirmwareRevision FROM Win32_DiskDrive",
    )
    .unwrap_or_default();
    let predict = wmi_ns::<FailurePredictStatus>(
        "root\\wmi",
        "SELECT InstanceName, PredictFailure FROM MSStorageDriver_FailurePredictStatus",
    );
    let mut notes = DataNotes::new()
        .source("WMI Win32_DiskDrive")
        .limitation("Volumes/partitions are enumerated by the storage collector via sysinfo; this adapter reports whole physical disks.");
    if predict.is_none() {
        notes.limitations.push(
            "SMART failure prediction via root\\wmi requires elevation and was not available; status comes from Win32_DiskDrive.Status only.".into(),
        );
    }
    let disks = rows
        .into_iter()
        .map(|row| {
            let id = row
                .device_id
                .clone()
                .or_else(|| row.index.map(|i| format!("PHYSICALDRIVE{i}")))
                .unwrap_or_else(|| "disk".into());
            let bus = row.interface_type.clone().or_else(|| {
                row.pnp_device_id
                    .as_deref()
                    .map(|p| p.split('\\').next().unwrap_or("").to_string())
            });
            DiskInfo {
                id,
                name: row.model.clone().unwrap_or_else(|| "Physical disk".into()),
                model: row.model.clone(),
                manufacturer: None,
                kind: disk_kind_for(
                    row.interface_type.as_deref(),
                    row.media_type.as_deref(),
                    row.pnp_device_id.as_deref(),
                ),
                size_bytes: row.size.unwrap_or(0),
                removable: bus
                    .as_deref()
                    .map(|b| b.eq_ignore_ascii_case("USB"))
                    .unwrap_or(false),
                bus,
                serial_number: if include_serial_numbers {
                    row.serial_number.clone().filter(|s| !s.trim().is_empty())
                } else {
                    None
                },
                smart: smart_health(row.status.clone(), predict.clone()),
                source: "WMI Win32_DiskDrive".into(),
            }
        })
        .collect();
    StoragePlatformDetails { disks, notes }
}

// ---------------------------------------------------------------------------
// Battery & power
// ---------------------------------------------------------------------------

pub(crate) fn parse_battery_status(status: Option<u16>) -> BatteryState {
    match status {
        Some(6) | Some(7) | Some(8) => BatteryState::Charging,
        Some(3) => BatteryState::Full,
        Some(1) | Some(4) | Some(5) => BatteryState::Discharging,
        _ => BatteryState::Unknown,
    }
}

pub(crate) fn parse_power_scheme(text: &str) -> Option<String> {
    // "Power Scheme GUID: {guid}  (Balanced)"
    let start = text.find('(')?;
    let end = text.rfind(')')?;
    let name = text[start + 1..end].trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

pub fn battery() -> BatteryInfo {
    let source = "WMI Win32_Battery, root\\wmi BatteryStatus, powercfg";
    let rows: Vec<Win32Battery> = wmi(
        "SELECT BatteryStatus, EstimatedChargeRemaining, EstimatedRunTime, DesignCapacity, FullChargeCapacity, Description FROM Win32_Battery",
    )
    .unwrap_or_default();
    let Some(batt) = rows.into_iter().next() else {
        return BatteryInfo::absent(source);
    };
    let status_wmi: Vec<BatteryStatusWmi> = wmi_ns(
        "root\\wmi",
        "SELECT Charging, Discharging FROM BatteryStatus",
    )
    .unwrap_or_default();
    let status_wmi = status_wmi.into_iter().next();
    let charging = status_wmi
        .as_ref()
        .and_then(|s| s.charging)
        .unwrap_or(false);
    let discharging = status_wmi
        .as_ref()
        .and_then(|s| s.discharging)
        .unwrap_or(false);

    let state = if charging {
        BatteryState::Charging
    } else if discharging {
        BatteryState::Discharging
    } else {
        parse_battery_status(batt.battery_status)
    };
    let on_ac = charging
        || matches!(
            state,
            BatteryState::Full | BatteryState::NotCharging | BatteryState::Charging
        )
        || batt.battery_status == Some(3);
    let percentage = batt
        .estimated_charge_remaining
        .and_then(|p| (p <= 100).then_some(p as f32));
    let health_percent = match (batt.full_charge_capacity, batt.design_capacity) {
        (Some(full), Some(design)) if design > 0 => Metric::available(
            util::round1(full as f32 * 100.0 / design as f32),
            "WMI Win32_Battery capacities (mWh)",
        ),
        _ => Metric::unsupported("Design/full-charge capacities are not exposed by Win32_Battery."),
    };
    let time_remaining_seconds = batt
        .estimated_run_time
        .filter(|&m| m != 0 && m != u32::MAX)
        .map(|m| m as u64 * 60);
    let cycle_count = wmi_ns::<BatteryCycleCount>(
        "root\\wmi",
        "SELECT InstanceName, CycleCount FROM BatteryCycleCount",
    )
    .and_then(|rows| rows.into_iter().next())
    .and_then(|r| r.cycle_count);
    let power_profile = run("powercfg", &["/getactivescheme"], 5)
        .and_then(|out| parse_power_scheme(out.lines().next().unwrap_or("")));

    let mut notes = DataNotes::new()
        .source("WMI Win32_Battery")
        .source("WMI root\\wmi BatteryStatus / BatteryCycleCount")
        .source("powercfg /getactivescheme");
    if cycle_count.is_none() {
        notes
            .limitations
            .push("Cycle count is not exposed by the available WMI classes.".into());
    }

    BatteryInfo {
        present: true,
        state,
        percentage,
        health_percent,
        design_capacity_mwh: batt.design_capacity,
        full_charge_capacity_mwh: batt.full_charge_capacity,
        current_capacity_mwh: percentage.and_then(|p| {
            batt.full_charge_capacity
                .map(|full| (full as f32 * p / 100.0) as u32)
        }),
        cycle_count,
        time_remaining_seconds,
        power_source: if on_ac {
            PowerSource::Ac
        } else {
            PowerSource::Battery
        },
        power_profile,
        temperature: Metric::unsupported("Battery temperature is not exposed by Win32_Battery."),
        source: source.into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// Network
// ---------------------------------------------------------------------------

pub(crate) fn parse_netsh_wlan(text: &str) -> (Option<String>, Option<f32>) {
    let mut ssid = None;
    let mut signal = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim();
            if key == "ssid" && !value.is_empty() {
                ssid = Some(value.to_string());
            } else if key == "signal" {
                if let Ok(pct) = value.trim_end_matches('%').trim().parse::<f32>() {
                    signal = Some(pct.clamp(0.0, 100.0));
                }
            }
        }
    }
    (ssid, signal)
}

fn kind_for(adapter: &Win32NetworkAdapter) -> NetworkKind {
    let name = adapter
        .net_connection_id
        .clone()
        .or_else(|| adapter.name.clone())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let pnp = adapter
        .pnp_device_id
        .clone()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name.contains("loopback") || pnp.contains("loopback") {
        NetworkKind::Loopback
    } else if name.contains("wi-fi")
        || name.contains("wireless")
        || name.contains("802.11")
        || pnp.contains("wifi")
    {
        NetworkKind::Wifi
    } else if name.contains("bluetooth") || pnp.contains("bth") {
        NetworkKind::Bluetooth
    } else if name.contains("vpn") || pnp.contains("ndiswan") {
        NetworkKind::Vpn
    } else if pnp.contains("hyper-v")
        || pnp.contains("vms_mp")
        || name.contains("virtual")
        || name.contains("vethernet")
    {
        NetworkKind::Virtual
    } else if name.contains("ethernet")
        || adapter
            .adapter_type
            .as_deref()
            .map(|t| t.to_ascii_lowercase().contains("ethernet"))
            .unwrap_or(false)
    {
        NetworkKind::Ethernet
    } else {
        NetworkKind::Unknown
    }
}

fn status_for(status: Option<u16>) -> LinkStatus {
    match status {
        Some(2) => LinkStatus::Up,
        Some(0) | Some(3) | Some(7) => LinkStatus::Down,
        _ => LinkStatus::Unknown,
    }
}

pub fn network() -> NetworkInfo {
    let mut notes = DataNotes::new()
        .source("sysinfo network counters")
        .source("WMI Win32_NetworkAdapter / Win32_NetworkAdapterConfiguration")
        .source("netsh wlan show interfaces");

    let adapters: Vec<Win32NetworkAdapter> = wmi(
        "SELECT Index, Name, NetConnectionID, NetConnectionStatus, MACAddress, AdapterType, Speed, PNPDeviceID, GUID FROM Win32_NetworkAdapter WHERE PhysicalAdapter = true",
    )
    .unwrap_or_default();
    let configs: Vec<Win32NetworkAdapterConfiguration> = wmi(
        "SELECT Index, IPAddress, DefaultIPGateway, DNSServerSearchOrder FROM Win32_NetworkAdapterConfiguration WHERE IPEnabled = true",
    )
    .unwrap_or_default();
    let by_index: BTreeMap<u32, &Win32NetworkAdapterConfiguration> = configs
        .iter()
        .filter_map(|c| c.index.map(|i| (i, c)))
        .collect();
    // The default route belongs to the adapter that owns a default gateway.
    let default_index = configs
        .iter()
        .find(|c| {
            c.default_ip_gateway
                .as_ref()
                .map(|g| !g.is_empty())
                .unwrap_or(false)
        })
        .and_then(|c| c.index);
    let default_gateway = default_index
        .and_then(|i| by_index.get(&i))
        .and_then(|c| c.default_ip_gateway.clone())
        .and_then(|g| g.into_iter().next());
    let dns_servers = default_index
        .and_then(|i| by_index.get(&i))
        .and_then(|c| c.dns_server_search_order.clone())
        .unwrap_or_default();

    let (wifi_ssid, wifi_signal) = run("netsh", &["wlan", "show", "interfaces"], 5)
        .map(|out| parse_netsh_wlan(&out))
        .unwrap_or((None, None));

    let mut interfaces = Vec::new();
    let mut total_rx = 0u64;
    let mut total_tx = 0u64;
    if let Ok(networks) = sysinfo::Networks::new_with_refreshed_list() {
        for (name, data) in &networks {
            let name = name.to_string_lossy().to_string();
            let adapter = adapters.iter().find(|a| {
                a.name
                    .as_deref()
                    .map(|n| n.eq_ignore_ascii_case(&name))
                    .unwrap_or(false)
                    || a.net_connection_id.as_deref() == Some(name.as_str())
            });
            let kind = adapter.map(kind_for).unwrap_or(NetworkKind::Unknown);
            let is_default = adapter.and_then(|a| a.index) == default_index;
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
                    adapter
                        .and_then(|a| a.mac_address.clone())
                        .filter(|m| !m.is_empty())
                } else {
                    Some(mac)
                };
            let (ssid, signal) = if kind == NetworkKind::Wifi {
                (
                    wifi_ssid.clone().map(|s| Metric::available(s, "netsh wlan (current connection only)")).unwrap_or_else(|| {
                        Metric::unsupported("Not connected to a wireless network, or the SSID is hidden.")
                    }),
                    wifi_signal.map(|v| Metric::available(v, "netsh wlan signal")).unwrap_or_else(|| {
                        Metric::unsupported("Signal strength is not exposed by netsh for the current connection.")
                    }),
                )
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
                display_name: adapter
                    .and_then(|a| a.net_connection_id.clone())
                    .filter(|s| !s.is_empty()),
                kind,
                status: adapter
                    .map(|a| status_for(a.net_connection_status))
                    .unwrap_or_else(|| status_for(None)),
                is_default,
                mac_address: mac,
                ipv4_addresses: ipv4,
                ipv6_addresses: ipv6,
                speed_mbps: adapter
                    .and_then(|a| a.speed)
                    .filter(|s| *s > 0)
                    .map(|s| s / 1_000_000)
                    .or_else(|| {
                        data.transmit_link_speed()
                            .or(data.receive_link_speed())
                            .map(|bits| bits / 1_000_000)
                            .filter(|mbps| *mbps > 0)
                    }),
                mtu: Some(data.mtu()),
                received_bytes_total: rx,
                transmitted_bytes_total: tx,
                ssid,
                signal_strength_percent: signal,
                gateway: if is_default {
                    default_gateway.clone()
                } else {
                    None
                },
                dns_servers: if is_default {
                    dns_servers.clone()
                } else {
                    Vec::new()
                },
                source: "sysinfo + WMI Win32_NetworkAdapter + netsh".into(),
            });
        }
    } else {
        notes
            .limitations
            .push("The OS network interface list could not be enumerated.".into());
    }

    NetworkInfo {
        interfaces,
        received_bytes_total: total_rx,
        transmitted_bytes_total: total_tx,
        default_gateway,
        dns_servers,
        source: "sysinfo, WMI Win32_NetworkAdapter(Configuration), netsh wlan".into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// Motherboard / firmware / TPM
// ---------------------------------------------------------------------------

fn secure_boot() -> Metric<bool> {
    match ps("Confirm-SecureBootUEFI", 15) {
        Some(out) => match out.trim() {
            "True" => Metric::available(true, "PowerShell Confirm-SecureBootUEFI"),
            "False" => Metric::available(false, "PowerShell Confirm-SecureBootUEFI"),
            _ => Metric::unsupported("Confirm-SecureBootUEFI did not return a usable value."),
        },
        None => Metric::unsupported(
            "Secure Boot state could not be confirmed without elevation (Confirm-SecureBootUEFI requires admin).",
        ),
    }
}

pub fn motherboard(include_serial_numbers: bool) -> MotherboardInfo {
    let board: Vec<Win32BaseBoard> =
        wmi("SELECT Manufacturer, Product, Version, SerialNumber FROM Win32_BaseBoard")
            .unwrap_or_default();
    let board = board.into_iter().next().unwrap_or_default();
    let bios: Vec<Win32Bios> =
        wmi("SELECT Manufacturer, SMBIOSBIOSVersion, ReleaseDate, SerialNumber FROM Win32_BIOS")
            .unwrap_or_default();
    let bios_row = bios.into_iter().next().unwrap_or_default();
    let product: Vec<Win32ComputerSystemProduct> =
        wmi("SELECT UUID, Name, Vendor, Version FROM Win32_ComputerSystemProduct")
            .unwrap_or_default();
    let product = product.into_iter().next().unwrap_or_default();

    let tpm_rows: Vec<Win32Tpm> = wmi_ns(
        "root\\cimv2\\Security\\MicrosoftTpm",
        "SELECT SpecVersion, IsEnabled_InitialValue, IsActivated_InitialValue, IsOwned_InitialValue, ManufacturerVersion FROM Win32_Tpm",
    )
    .unwrap_or_default();
    let tpm_row = tpm_rows.into_iter().next();
    let tpm = match tpm_row {
        Some(t) => TpmInfo {
            present: Metric::available(true, "WMI root\\cimv2\\Security\\MicrosoftTpm Win32_Tpm"),
            version: t.spec_version.clone(),
            enabled: t.is_enabled_initial_value,
            source: "WMI Win32_Tpm".into(),
            note: None,
        },
        None => TpmInfo {
            present: Metric::unsupported(
                "No TPM was reported by Win32_Tpm (or the namespace requires elevation).",
            ),
            version: None,
            enabled: None,
            source: "WMI Win32_Tpm".into(),
            note: None,
        },
    };

    let bios = BiosInfo {
        vendor: bios_row.manufacturer.clone().or(board.manufacturer.clone()),
        version: bios_row.smbios_bios_version.clone(),
        release_date: bios_row
            .release_date
            .map(|d| d.0.format("%Y-%m-%d").to_string()),
        secure_boot: secure_boot(),
        source: "WMI Win32_BIOS, PowerShell Confirm-SecureBootUEFI".into(),
    };

    let notes = DataNotes::new()
        .source("WMI Win32_BaseBoard / Win32_BIOS / Win32_ComputerSystemProduct")
        .limitation("The chipset is not exposed as a single WMI field; the board product name is reported instead.");
    let serial_number = if include_serial_numbers {
        board.serial_number.clone().filter(|s| {
            let l = s.trim().to_ascii_lowercase();
            !l.is_empty()
                && !l.starts_with("to be filled")
                && l != "default string"
                && l != "none"
                && l != "not specified"
        })
    } else {
        None
    };

    MotherboardInfo {
        manufacturer: board.manufacturer.clone(),
        product_name: product.name.clone(),
        board_name: board.product.clone(),
        board_manufacturer: board.manufacturer.clone(),
        chipset: None,
        bios,
        tpm,
        serial_number,
        uuid: product.uuid.clone(),
        source: "WMI Win32_BaseBoard / Win32_BIOS / Win32_ComputerSystemProduct / Win32_Tpm".into(),
        notes,
    }
}

// ---------------------------------------------------------------------------
// Peripherals
// ---------------------------------------------------------------------------

fn connection_from_pnp(pnp: Option<&str>) -> Option<String> {
    let p = pnp?.to_ascii_lowercase();
    if p.starts_with("usb\\") {
        Some("USB".into())
    } else if p.starts_with("acpi\\") {
        Some("ACPI / PS/2".into())
    } else if p.starts_with("pci\\") {
        Some("PCI / built-in".into())
    } else if p.starts_with("bth") || p.contains("bluetooth") {
        Some("Bluetooth".into())
    } else if p.starts_with("sd\\") {
        Some("SD".into())
    } else {
        Some("Other".into())
    }
}

fn device_entry(
    id: String,
    name: String,
    manufacturer: Option<String>,
    connection: Option<String>,
    source: &str,
) -> PeripheralDevice {
    PeripheralDevice {
        id,
        name,
        manufacturer,
        connection,
        capabilities: Vec::new(),
        source: source.into(),
    }
}

/// Enumerate active monitors from the DISPLAY registry enum and parse each
/// EDID blob with the shared EDID parser (physical size, model, refresh).
fn monitors() -> Vec<MonitorInfo> {
    let mut out = Vec::new();
    let Ok(enum_key) =
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SYSTEM\CurrentControlSet\Enum\DISPLAY")
    else {
        return out;
    };
    for model in enum_key.enum_keys().flatten() {
        let Ok(model_key) = enum_key.open_subkey(&model) else {
            continue;
        };
        for instance in model_key.enum_keys().flatten() {
            let Ok(inst_key) = model_key.open_subkey(&instance) else {
                continue;
            };
            let friendly = inst_key
                .get_value::<String, _>("FriendlyName")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .or(Some(model.clone()));
            let edid_bytes: Option<Vec<u8>> = inst_key
                .open_subkey("Device Parameters")
                .and_then(|dp| dp.get_raw_value("EDID"))
                .ok()
                .filter(|v| v.vtype == winreg::enums::REG_BINARY)
                .map(|v| v.bytes);
            let parsed = edid_bytes.as_deref().and_then(crate::util::edid::parse);
            let id = format!("display:{model}/{instance}");
            out.push(MonitorInfo {
                id,
                name: friendly,
                manufacturer: parsed.as_ref().and_then(|e| e.manufacturer.clone()),
                model: parsed.as_ref().and_then(|e| e.model_name.clone()),
                serial_number: parsed.as_ref().and_then(|e| e.serial_text.clone()),
                resolution: parsed.as_ref().and_then(|e| {
                    match (e.preferred_width, e.preferred_height) {
                        (Some(w), Some(h)) => Some(format!("{w} x {h}")),
                        _ => None,
                    }
                }),
                refresh_rate_hz: parsed.as_ref().and_then(|e| e.refresh_hz),
                size_inches: parsed.as_ref().and_then(|e| e.size_inches),
                connection: Some("Display".into()),
                is_primary: None,
                source: r"HKLM\SYSTEM\CurrentControlSet\Enum\DISPLAY EDID".into(),
            });
        }
    }
    out
}

pub fn peripherals(include_serial_numbers: bool) -> PeripheralsInfo {
    let mut info = PeripheralsInfo::empty("WMI Win32_PnPEntity / Win32_Keyboard / Win32_PointingDevice / Win32_SoundDevice / Win32_Printer, registry DISPLAY EDID");
    let mut notes = DataNotes::new();

    info.monitors = monitors();
    if include_serial_numbers {
        // Monitor EDID serials are already included by the registry scan above;
        // otherwise strip them again for safety.
    } else {
        for m in &mut info.monitors {
            m.serial_number = None;
        }
    }

    // Keyboards.
    let keyboards: Vec<Win32Keyboard> =
        wmi("SELECT Name, Description, PNPDeviceID FROM Win32_Keyboard").unwrap_or_default();
    for (i, k) in keyboards.into_iter().enumerate() {
        let name = k
            .name
            .or(k.description)
            .unwrap_or_else(|| "Keyboard".into());
        info.keyboards.push(device_entry(
            format!("keyboard:{i}"),
            name,
            None,
            connection_from_pnp(k.pnp_device_id.as_deref()),
            "WMI Win32_Keyboard",
        ));
    }

    // Pointing devices.
    let pointing: Vec<Win32PointingDevice> =
        wmi("SELECT Name, Manufacturer, DeviceID, PNPDeviceID FROM Win32_PointingDevice")
            .unwrap_or_default();
    for (i, p) in pointing.into_iter().enumerate() {
        let name = p.name.unwrap_or_else(|| "Pointing device".into());
        info.pointing_devices.push(device_entry(
            format!("pointing:{i}"),
            name,
            p.manufacturer,
            connection_from_pnp(p.pnp_device_id.as_deref().or(p.device_id.as_deref())),
            "WMI Win32_PointingDevice",
        ));
    }

    // Audio.
    let audio: Vec<Win32SoundDevice> =
        wmi("SELECT Name, ProductName, Manufacturer, PNPDeviceID FROM Win32_SoundDevice")
            .unwrap_or_default();
    for (i, a) in audio.into_iter().enumerate() {
        let name = a
            .product_name
            .or(a.name)
            .unwrap_or_else(|| "Audio device".into());
        info.audio_devices.push(device_entry(
            format!("audio:{i}"),
            name,
            a.manufacturer,
            connection_from_pnp(a.pnp_device_id.as_deref()),
            "WMI Win32_SoundDevice",
        ));
    }

    // USB devices (top-level USB nodes).
    let usb: Vec<PnpEntity> = wmi(
        "SELECT Name, Manufacturer, PNPDeviceID, PNPClass FROM Win32_PnPEntity WHERE DeviceID LIKE 'USB%'",
    )
    .unwrap_or_default();
    for (i, u) in usb.into_iter().enumerate() {
        let Some(name) = u.name else { continue };
        info.usb_devices.push(device_entry(
            format!("usb:{i}"),
            name,
            u.manufacturer,
            Some("USB".into()),
            "WMI Win32_PnPEntity (USB)",
        ));
    }

    // Cameras / imaging devices.
    let cameras: Vec<PnpEntity> = wmi(
        "SELECT Name, Manufacturer, PNPDeviceID, PNPClass FROM Win32_PnPEntity WHERE PNPClass = 'Camera' OR PNPClass = 'Image'",
    )
    .unwrap_or_default();
    for (i, c) in cameras.into_iter().enumerate() {
        let Some(name) = c.name else { continue };
        info.cameras.push(device_entry(
            format!("camera:{i}"),
            name,
            c.manufacturer,
            connection_from_pnp(c.pnp_device_id.as_deref()),
            "WMI Win32_PnPEntity (Camera/Image)",
        ));
    }

    // Bluetooth adapters/devices.
    let bt: Vec<PnpEntity> = wmi(
        "SELECT Name, Manufacturer, PNPDeviceID, PNPClass FROM Win32_PnPEntity WHERE PNPClass = 'Bluetooth'",
    )
    .unwrap_or_default();
    for (i, b) in bt.into_iter().enumerate() {
        let Some(name) = b.name else { continue };
        info.bluetooth_adapters.push(device_entry(
            format!("bluetooth:{i}"),
            name,
            b.manufacturer,
            Some("Bluetooth".into()),
            "WMI Win32_PnPEntity (Bluetooth)",
        ));
    }

    // Printers.
    let printers: Vec<Win32Printer> =
        wmi("SELECT Name, DriverName, PortName, ServerName FROM Win32_Printer").unwrap_or_default();
    for (i, p) in printers.into_iter().enumerate() {
        let Some(name) = p.name else { continue };
        info.printers.push(device_entry(
            format!("printer:{i}"),
            name,
            None,
            p.port_name.map(|_| "Printer".to_string()),
            "WMI Win32_Printer",
        ));
    }

    if info.monitors.is_empty() {
        notes.limitations.push(
            "No active monitors were found in the DISPLAY registry enum; EDID-based monitor details are unavailable.".into(),
        );
    }
    info.notes = notes;
    info
}

// ---------------------------------------------------------------------------
// Tests (run on Windows only)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chassis_types() {
        assert_eq!(parse_chassis_types(&[9]), DeviceType::Laptop);
        assert_eq!(parse_chassis_types(&[3]), DeviceType::Desktop);
        assert_eq!(parse_chassis_types(&[23]), DeviceType::Server);
        assert_eq!(parse_chassis_types(&[99]), DeviceType::Unknown);
        assert_eq!(parse_chassis_types(&[]), DeviceType::Unknown);
    }

    #[test]
    fn parses_systeminfo_hyperv() {
        let text = "Hyper-V Requirements:      VM Monitor Mode Extensions: Yes\n                           Virtualization Enabled In Firmware: Yes\n                           Second Level Address Translation: Yes\n                           Data Execution Prevention Available: Yes\n";
        let (mon, fw) = parse_systeminfo_hyper_v(text);
        assert_eq!(mon, Some(true));
        assert_eq!(fw, Some(true));
    }

    #[test]
    fn parses_netsh_wlan() {
        let text = "    Name                   : Wi-Fi\n    SSID                   : CoffeeShop\n    Signal                 : 82%\n    Radio Type             : 802.11ac\n";
        let (ssid, signal) = parse_netsh_wlan(text);
        assert_eq!(ssid.as_deref(), Some("CoffeeShop"));
        assert_eq!(signal, Some(82.0));
    }

    #[test]
    fn parses_power_scheme() {
        let text = "Power Scheme GUID: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (High performance)\n";
        assert_eq!(
            parse_power_scheme(text).as_deref(),
            Some("High performance")
        );
        assert_eq!(parse_power_scheme("no parens here"), None);
    }

    #[test]
    fn maps_battery_status() {
        assert_eq!(parse_battery_status(Some(6)), BatteryState::Charging);
        assert_eq!(parse_battery_status(Some(3)), BatteryState::Full);
        assert_eq!(parse_battery_status(Some(1)), BatteryState::Discharging);
        assert_eq!(parse_battery_status(None), BatteryState::Unknown);
    }

    #[test]
    fn maps_smbios_memory_types() {
        assert_eq!(smbios_memory_type(Some(26)).as_deref(), Some("DDR4"));
        assert_eq!(smbios_memory_type(Some(34)).as_deref(), Some("DDR5"));
        assert_eq!(smbios_memory_type(Some(0)), None);
        assert_eq!(smbios_memory_type(None), None);
    }

    #[test]
    fn classifies_disk_kinds() {
        assert_eq!(disk_kind_for(Some("NVMe"), None, None), DiskKind::Nvme);
        assert_eq!(disk_kind_for(None, Some("SSD"), None), DiskKind::Ssd);
        assert_eq!(disk_kind_for(Some("SCSI"), None, None), DiskKind::Hdd);
        assert_eq!(disk_kind_for(None, None, None), DiskKind::Unknown);
    }
}
