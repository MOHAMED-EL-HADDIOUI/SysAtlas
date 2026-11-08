//! Platform adapters. Each target implements the same small surface so the
//! collectors and the React application only see normalized data.

use crate::models::common::DataNotes;
use crate::models::system::CacheInfo;
use crate::models::{
    BatteryInfo, DeviceType, DiskInfo, GpuInfo, Metric, MotherboardInfo, NetworkInfo,
    PeripheralsInfo, SensorReading, SystemUpdate,
};

#[cfg(target_os = "linux")]
pub(crate) mod linux;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
#[cfg(target_os = "windows")]
pub(crate) mod windows;

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
// NVML is only exercised by the Linux/Windows GPU adapters; on macOS the module
// is compiled but unused.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) mod nvml;

#[cfg(target_os = "linux")]
pub(crate) use linux as native;
#[cfg(target_os = "macos")]
pub(crate) use macos as native;
#[cfg(target_os = "windows")]
pub(crate) use windows as native;

#[derive(Debug, Clone)]
pub struct OsPlatformDetails {
    pub name: String,
    pub edition: Option<String>,
    pub version: Option<String>,
    pub build: Option<String>,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub device_name: Option<String>,
    pub username: Option<String>,
    pub timezone: Option<String>,
    pub default_shell: Option<String>,
    pub device_type: DeviceType,
    pub is_virtual_machine: bool,
    pub install_date: Option<u64>,
    pub install_date_note: Option<String>,
    pub system_updates: Metric<Vec<SystemUpdate>>,
    pub source: String,
    pub notes: DataNotes,
}

#[derive(Debug, Clone)]
pub struct CpuPlatformDetails {
    pub manufacturer: String,
    pub brand: Option<String>,
    pub base_frequency_mhz: Option<u64>,
    pub current_frequency_mhz: Option<u64>,
    pub max_frequency_mhz: Option<u64>,
    pub caches: Vec<CacheInfo>,
    pub virtualization_supported: Metric<bool>,
    pub virtualization_enabled: Metric<bool>,
    pub hypervisor_present: bool,
    pub instruction_sets: Vec<String>,
    pub socket_count: Option<u32>,
    pub source: String,
    pub notes: DataNotes,
}

impl Default for CpuPlatformDetails {
    fn default() -> Self {
        Self {
            manufacturer: "Unknown".into(),
            brand: None,
            base_frequency_mhz: None,
            current_frequency_mhz: None,
            max_frequency_mhz: None,
            caches: Vec::new(),
            virtualization_supported: Metric::unsupported(
                "Virtualization support is not exposed by this platform.",
            ),
            virtualization_enabled: Metric::unsupported(
                "Virtualization status is not exposed by this platform.",
            ),
            hypervisor_present: false,
            instruction_sets: Vec::new(),
            socket_count: None,
            source: "Unknown".into(),
            notes: DataNotes::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MemoryPlatformDetails {
    pub modules: Metric<Vec<crate::models::MemoryModule>>,
    pub speed_mhz: Option<u32>,
    pub memory_type: Option<String>,
    pub source: String,
    pub notes: DataNotes,
}

#[derive(Debug, Clone)]
pub struct StoragePlatformDetails {
    pub disks: Vec<DiskInfo>,
    pub notes: DataNotes,
}

/// Extra sensors beyond those sysinfo can expose. Values are plain readings;
/// the collector merges them with sysinfo components and picks CPU temperature.
pub fn os_details() -> OsPlatformDetails {
    native::os_details()
}

pub fn cpu_details() -> CpuPlatformDetails {
    native::cpu_details()
}

pub fn memory_details() -> MemoryPlatformDetails {
    native::memory_details()
}

pub fn extra_sensors() -> Vec<SensorReading> {
    native::extra_sensors()
}

pub fn live_gpus(static_gpus: &[GpuInfo]) -> Vec<crate::models::GpuLive> {
    native::live_gpus(static_gpus)
}

pub fn gpu_details(include_serial_numbers: bool) -> Vec<GpuInfo> {
    native::gpu_details(include_serial_numbers)
}

pub fn physical_disks(include_serial_numbers: bool) -> StoragePlatformDetails {
    native::physical_disks(include_serial_numbers)
}

pub fn battery() -> BatteryInfo {
    native::battery()
}

pub fn network() -> NetworkInfo {
    native::network()
}

pub fn motherboard(include_serial_numbers: bool) -> MotherboardInfo {
    native::motherboard(include_serial_numbers)
}

pub fn peripherals(include_serial_numbers: bool) -> PeripheralsInfo {
    native::peripherals(include_serial_numbers)
}
