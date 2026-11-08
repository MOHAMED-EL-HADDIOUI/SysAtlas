//! Normalized snapshot of the machine.

use super::common::{Capability, DataNotes, DeviceType, Metric, PlatformFamily, TimestampMs};
use serde::{Deserialize, Serialize};

pub const SNAPSHOT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub schema_version: u32,
    pub generated_at: TimestampMs,
    pub collection_duration_ms: u64,
    pub host: HostInfo,
    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
    pub gpus: Vec<GpuInfo>,
    pub storage: StorageInfo,
    pub battery: BatteryInfo,
    pub network: NetworkInfo,
    pub motherboard: MotherboardInfo,
    pub peripherals: PeripheralsInfo,
    pub sensors: SensorSnapshot,
    pub capabilities: Vec<Capability>,
    pub privacy: SnapshotPrivacy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotPrivacy {
    /// Serial numbers were explicitly requested for this collection.
    pub serial_numbers_included: bool,
    /// Values below were redacted by an export step.
    pub redactions_applied: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostInfo {
    pub hostname: Option<String>,
    pub device_name: Option<String>,
    pub username: Option<String>,
    pub platform: PlatformFamily,
    pub os: OsInfo,
    pub uptime_seconds: u64,
    pub boot_time: Option<TimestampMs>,
    pub timezone: Option<String>,
    pub default_shell: Option<String>,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub device_type: DeviceType,
    pub is_virtual_machine: bool,
    pub install_date: Option<TimestampMs>,
    pub install_date_note: Option<String>,
    /// Installed update history when a supported, free local source exists.
    pub system_updates: Metric<Vec<SystemUpdate>>,
    pub notes: DataNotes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OsInfo {
    pub name: String,
    pub edition: Option<String>,
    pub version: Option<String>,
    pub build: Option<String>,
    pub kernel_version: Option<String>,
    pub architecture: String,
    pub family: PlatformFamily,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemUpdate {
    pub id: String,
    pub description: Option<String>,
    pub installed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuInfo {
    pub manufacturer: String,
    pub brand: String,
    pub architecture: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub base_frequency_mhz: Option<u64>,
    pub current_frequency_mhz: Option<u64>,
    pub max_frequency_mhz: Option<u64>,
    pub usage_percent: f32,
    pub per_core_usage: Vec<f32>,
    pub temperature: Metric<f32>,
    pub caches: Vec<CacheInfo>,
    pub virtualization: VirtualizationInfo,
    pub instruction_sets: Vec<String>,
    pub socket_count: Option<u32>,
    pub source: String,
    pub notes: DataNotes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheInfo {
    pub level: u8,
    pub kind: String,
    pub size_bytes: u64,
    pub shared_by: Option<u32>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VirtualizationInfo {
    pub supported: Metric<bool>,
    pub enabled: Metric<bool>,
    pub hypervisor_present: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryInfo {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub free_bytes: u64,
    pub usage_percent: f32,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_free_bytes: u64,
    pub modules: Metric<Vec<MemoryModule>>,
    pub speed_mhz: Option<u32>,
    pub memory_type: Option<String>,
    pub source: String,
    pub notes: DataNotes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryModule {
    pub locator: Option<String>,
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
    pub size_bytes: u64,
    pub speed_mhz: Option<u32>,
    pub memory_type: Option<String>,
    pub form_factor: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GpuKind {
    Integrated,
    Dedicated,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub id: String,
    pub name: String,
    pub manufacturer: Option<String>,
    pub vendor: String,
    pub kind: GpuKind,
    pub vram_bytes: Option<u64>,
    pub shared_memory_bytes: Option<u64>,
    pub utilization: Metric<f32>,
    pub memory_utilization: Metric<f32>,
    pub temperature: Metric<f32>,
    pub fan_speed: Metric<f32>,
    pub core_clock_mhz: Metric<u32>,
    pub memory_clock_mhz: Metric<u32>,
    pub power_watts: Metric<f32>,
    pub driver_version: Option<String>,
    pub api_support: Vec<String>,
    pub source: String,
    pub notes: DataNotes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiskKind {
    Hdd,
    Ssd,
    Nvme,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HealthStatus {
    Good,
    Warning,
    Critical,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageInfo {
    pub disks: Vec<DiskInfo>,
    pub volumes: Vec<VolumeInfo>,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub source: String,
    pub notes: DataNotes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub id: String,
    pub name: String,
    pub model: Option<String>,
    pub manufacturer: Option<String>,
    pub kind: DiskKind,
    pub size_bytes: u64,
    pub removable: bool,
    pub bus: Option<String>,
    /// Only populated when the user explicitly enabled serial numbers.
    pub serial_number: Option<String>,
    pub smart: SmartHealth,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartHealth {
    pub status: HealthStatus,
    pub status_reason: String,
    pub temperature: Metric<f32>,
    pub power_on_hours: Option<u64>,
    pub percentage_used: Option<f32>,
    pub available_spare_percent: Option<f32>,
    pub data_source: String,
    pub requires_permission: bool,
    pub note: Option<String>,
}

impl SmartHealth {
    pub fn unavailable(reason: impl Into<String>, requires_permission: bool) -> Self {
        let reason = reason.into();
        Self {
            status: HealthStatus::Unknown,
            status_reason: reason.clone(),
            temperature: if requires_permission {
                Metric::permission_required(reason)
            } else {
                Metric::unsupported(reason)
            },
            power_on_hours: None,
            percentage_used: None,
            available_spare_percent: None,
            data_source: "SMART / NVMe health log".to_string(),
            requires_permission,
            note: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeInfo {
    pub id: String,
    pub name: String,
    pub mount_point: String,
    pub device: Option<String>,
    pub file_system: String,
    pub kind: DiskKind,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub usage_percent: f32,
    pub removable: bool,
    pub read_only: bool,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BatteryState {
    Charging,
    Discharging,
    Full,
    NotCharging,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PowerSource {
    Ac,
    Battery,
    Ups,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryInfo {
    pub present: bool,
    pub state: BatteryState,
    pub percentage: Option<f32>,
    pub health_percent: Metric<f32>,
    pub design_capacity_mwh: Option<u32>,
    pub full_charge_capacity_mwh: Option<u32>,
    pub current_capacity_mwh: Option<u32>,
    pub cycle_count: Option<u32>,
    pub time_remaining_seconds: Option<u64>,
    pub power_source: PowerSource,
    pub power_profile: Option<String>,
    pub temperature: Metric<f32>,
    pub source: String,
    pub notes: DataNotes,
}

impl BatteryInfo {
    pub fn absent(source: impl Into<String>) -> Self {
        let source = source.into();
        Self {
            present: false,
            state: BatteryState::Unknown,
            percentage: None,
            health_percent: Metric::unsupported(
                "Battery health is not available because no battery was detected.",
            ),
            design_capacity_mwh: None,
            full_charge_capacity_mwh: None,
            current_capacity_mwh: None,
            cycle_count: None,
            time_remaining_seconds: None,
            power_source: PowerSource::Ac,
            power_profile: None,
            temperature: Metric::unsupported("No battery sensor is present."),
            source,
            notes: DataNotes::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NetworkKind {
    Ethernet,
    Wifi,
    Loopback,
    Virtual,
    Vpn,
    Bluetooth,
    Other,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkStatus {
    Up,
    Down,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInfo {
    pub interfaces: Vec<NetworkInterface>,
    pub received_bytes_total: u64,
    pub transmitted_bytes_total: u64,
    pub default_gateway: Option<String>,
    pub dns_servers: Vec<String>,
    pub source: String,
    pub notes: DataNotes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInterface {
    pub name: String,
    pub display_name: Option<String>,
    pub kind: NetworkKind,
    pub status: LinkStatus,
    pub is_default: bool,
    pub mac_address: Option<String>,
    pub ipv4_addresses: Vec<String>,
    pub ipv6_addresses: Vec<String>,
    pub speed_mbps: Option<u64>,
    pub mtu: Option<u64>,
    pub received_bytes_total: u64,
    pub transmitted_bytes_total: u64,
    pub ssid: Metric<String>,
    pub signal_strength_percent: Metric<f32>,
    pub gateway: Option<String>,
    pub dns_servers: Vec<String>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MotherboardInfo {
    pub manufacturer: Option<String>,
    pub product_name: Option<String>,
    pub board_name: Option<String>,
    pub board_manufacturer: Option<String>,
    pub chipset: Option<String>,
    pub bios: BiosInfo,
    pub tpm: TpmInfo,
    pub serial_number: Option<String>,
    pub uuid: Option<String>,
    pub source: String,
    pub notes: DataNotes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BiosInfo {
    pub vendor: Option<String>,
    pub version: Option<String>,
    pub release_date: Option<String>,
    pub secure_boot: Metric<bool>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TpmInfo {
    pub present: Metric<bool>,
    pub version: Option<String>,
    pub enabled: Option<bool>,
    pub source: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub id: String,
    pub name: Option<String>,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub serial_number: Option<String>,
    pub resolution: Option<String>,
    pub refresh_rate_hz: Option<f64>,
    pub size_inches: Option<f64>,
    pub connection: Option<String>,
    pub is_primary: Option<bool>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeripheralDevice {
    pub id: String,
    pub name: String,
    pub manufacturer: Option<String>,
    pub connection: Option<String>,
    pub capabilities: Vec<String>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeripheralsInfo {
    pub monitors: Vec<MonitorInfo>,
    pub keyboards: Vec<PeripheralDevice>,
    pub pointing_devices: Vec<PeripheralDevice>,
    pub audio_devices: Vec<PeripheralDevice>,
    pub cameras: Vec<PeripheralDevice>,
    pub usb_devices: Vec<PeripheralDevice>,
    pub bluetooth_adapters: Vec<PeripheralDevice>,
    pub printers: Vec<PeripheralDevice>,
    pub source: String,
    pub notes: DataNotes,
}

impl PeripheralsInfo {
    pub fn empty(source: impl Into<String>) -> Self {
        Self {
            monitors: Vec::new(),
            keyboards: Vec::new(),
            pointing_devices: Vec::new(),
            audio_devices: Vec::new(),
            cameras: Vec::new(),
            usb_devices: Vec::new(),
            bluetooth_adapters: Vec::new(),
            printers: Vec::new(),
            source: source.into(),
            notes: DataNotes::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SensorKind {
    Temperature,
    Fan,
    Voltage,
    Power,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SensorReading {
    pub id: String,
    pub label: String,
    pub kind: SensorKind,
    pub value: f32,
    pub unit: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SensorSnapshot {
    pub readings: Vec<SensorReading>,
    pub cpu_temperature: Metric<f32>,
    pub source: String,
    pub notes: DataNotes,
}
