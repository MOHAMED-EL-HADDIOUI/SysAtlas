//! Live, low-cost samples. These are intentionally separate from the
//! slower full snapshot so the dashboard can poll without re-enumerating
//! hardware or launching platform utilities.

use super::common::{Metric, TimestampMs};
use super::system::{BatteryState, PowerSource, SensorReading};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveMetrics {
    pub timestamp: TimestampMs,
    /// Wall-clock time since the previous sample, used to normalize counters.
    pub interval_ms: u64,
    pub cpu: LiveCpu,
    pub memory: LiveMemory,
    pub gpus: Vec<GpuLive>,
    pub disks: Vec<DiskActivity>,
    pub network: LiveNetwork,
    pub battery: Option<BatteryLive>,
    pub sensors: Vec<SensorReading>,
    pub load_average: Option<LoadAverage>,
    /// "warmup" on the first sample, "live" afterwards.
    pub sample_state: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveCpu {
    pub usage_percent: f32,
    pub per_core_usage: Vec<f32>,
    pub frequency_mhz: Option<u64>,
    pub temperature: Metric<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveMemory {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub free_bytes: u64,
    pub usage_percent: f32,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuLive {
    pub id: String,
    pub name: String,
    pub utilization: Metric<f32>,
    pub memory_utilization: Metric<f32>,
    pub temperature: Metric<f32>,
    pub fan_speed: Metric<f32>,
    pub core_clock_mhz: Metric<u32>,
    pub memory_clock_mhz: Metric<u32>,
    pub power_watts: Metric<f32>,
    pub vram_used_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskActivity {
    pub id: String,
    pub name: String,
    pub read_bytes_per_sec: f64,
    pub write_bytes_per_sec: f64,
    pub read_bytes_total: u64,
    pub write_bytes_total: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveNetwork {
    pub received_bytes_per_sec: f64,
    pub transmitted_bytes_per_sec: f64,
    pub received_bytes_total: u64,
    pub transmitted_bytes_total: u64,
    pub interfaces: Vec<InterfaceTraffic>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterfaceTraffic {
    pub name: String,
    pub received_bytes_per_sec: f64,
    pub transmitted_bytes_per_sec: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryLive {
    pub state: BatteryState,
    pub percentage: Option<f32>,
    pub power_source: PowerSource,
    pub time_remaining_seconds: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadAverage {
    pub one: f64,
    pub five: f64,
    pub fifteen: f64,
}

impl From<sysinfo::LoadAvg> for LoadAverage {
    fn from(value: sysinfo::LoadAvg) -> Self {
        Self {
            one: value.one,
            five: value.five,
            fifteen: value.fifteen,
        }
    }
}
