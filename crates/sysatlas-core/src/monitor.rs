//! Low-cost live monitor. The full snapshot is intentionally not recomputed
//! on every tick: this engine refreshes only counters that support delta
//! sampling and caches slow subsystems (sensors, battery, GPU inventory).

use crate::models::live::{
    BatteryLive, DiskActivity, GpuLive, InterfaceTraffic, LiveCpu, LiveMemory, LiveMetrics,
    LiveNetwork, LoadAverage,
};
use crate::models::system::BatteryInfo;
use crate::models::{GpuInfo, Metric, SensorReading};
use crate::platform;
use crate::sensors;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use sysinfo::{
    CpuRefreshKind, DiskRefreshKind, Disks, MemoryRefreshKind, Networks, RefreshKind, System,
};

const SENSOR_CACHE: Duration = Duration::from_secs(5);
const BATTERY_CACHE: Duration = Duration::from_secs(10);
const MIN_TICK: Duration = Duration::from_millis(300);

pub struct MonitorEngine {
    system: System,
    networks: Option<Networks>,
    disks: Option<Disks>,
    last_sample: Instant,
    gpu_inventory: Vec<GpuInfo>,
    sensors: Vec<SensorReading>,
    sensor_refresh: Option<Instant>,
    battery: Option<BatteryInfo>,
    battery_refresh: Option<Instant>,
    samples: u64,
}

impl MonitorEngine {
    pub fn new() -> Result<Self, String> {
        let system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_memory(MemoryRefreshKind::everything())
                .with_cpu(CpuRefreshKind::everything()),
        )
        .map_err(|error| format!("The live monitor could not start the OS sampler: {error}"))?;
        Ok(Self {
            system,
            networks: Networks::new_with_refreshed_list().ok(),
            disks: Disks::new_with_refreshed_list_specifics(
                DiskRefreshKind::nothing().with_storage().with_io_usage(),
            )
            .ok(),
            last_sample: Instant::now(),
            gpu_inventory: Vec::new(),
            sensors: Vec::new(),
            sensor_refresh: None,
            battery: None,
            battery_refresh: None,
            samples: 0,
        })
    }

    pub fn set_gpu_inventory(&mut self, gpus: Vec<GpuInfo>) {
        self.gpu_inventory = gpus;
    }

    pub fn sample(&mut self) -> LiveMetrics {
        let elapsed_since_last = self.last_sample.elapsed();
        if elapsed_since_last < MIN_TICK {
            std::thread::sleep(MIN_TICK - elapsed_since_last);
        }
        let interval = self.last_sample.elapsed();
        let interval_ms = interval.as_millis().max(1) as u64;

        self.system.refresh_cpu_all();
        self.system
            .refresh_memory_specifics(MemoryRefreshKind::everything());
        let cpu_usage = self.system.global_cpu_usage().clamp(0.0, 100.0);
        let per_core = self
            .system
            .cpus()
            .iter()
            .map(|cpu| {
                let usage = cpu.usage();
                if usage.is_finite() {
                    usage.clamp(0.0, 100.0)
                } else {
                    0.0
                }
            })
            .collect();
        let frequency = {
            let cpus = self.system.cpus();
            if cpus.is_empty() {
                None
            } else {
                let avg = cpus.iter().map(|c| c.frequency()).sum::<u64>() / cpus.len() as u64;
                (avg > 0).then_some(avg)
            }
        };

        let memory = LiveMemory {
            total_bytes: self.system.total_memory(),
            used_bytes: self.system.used_memory(),
            available_bytes: self.system.available_memory(),
            free_bytes: self.system.free_memory(),
            usage_percent: crate::util::percent(
                self.system.used_memory(),
                self.system.total_memory(),
            ),
            swap_total_bytes: self.system.total_swap(),
            swap_used_bytes: self.system.used_swap(),
        };

        let mut total_rx = 0.0;
        let mut total_tx = 0.0;
        let mut total_rx_bytes = 0u64;
        let mut total_tx_bytes = 0u64;
        let mut interfaces = Vec::new();
        if let Some(networks) = self.networks.as_mut() {
            networks.refresh(true);
            for (name, data) in networks.iter() {
                let name = name.to_string_lossy().to_string();
                let rx = data.received() as f64 / interval.as_secs_f64();
                let tx = data.transmitted() as f64 / interval.as_secs_f64();
                let rx_total = data.total_received();
                let tx_total = data.total_transmitted();
                total_rx_bytes += rx_total;
                total_tx_bytes += tx_total;
                if !is_loopback(&name) {
                    total_rx += rx;
                    total_tx += tx;
                }
                interfaces.push(InterfaceTraffic {
                    name: name.clone(),
                    received_bytes_per_sec: rx,
                    transmitted_bytes_per_sec: tx,
                });
            }
            interfaces.sort_by(|a, b| a.name.cmp(&b.name));
        }

        let mut disk_activity = Vec::new();
        if let Some(disks) = self.disks.as_mut() {
            disks.refresh_specifics(
                true,
                DiskRefreshKind::nothing().with_storage().with_io_usage(),
            );
            let mut seen = BTreeSet::new();
            for disk in disks.iter() {
                let device = disk.name().to_string_lossy().to_string();
                let key = if device.is_empty() {
                    disk.mount_point().to_string_lossy().to_string()
                } else {
                    device.clone()
                };
                if !seen.insert(key.clone()) {
                    continue;
                }
                let usage = disk.usage();
                disk_activity.push(DiskActivity {
                    id: format!("disk-io:{}", disk.mount_point().to_string_lossy()),
                    name: key,
                    read_bytes_per_sec: usage.read_bytes as f64 / interval.as_secs_f64(),
                    write_bytes_per_sec: usage.written_bytes as f64 / interval.as_secs_f64(),
                    read_bytes_total: usage.total_read_bytes,
                    write_bytes_total: usage.total_written_bytes,
                });
            }
            disk_activity.sort_by(|a, b| {
                (b.read_bytes_per_sec + b.write_bytes_per_sec)
                    .total_cmp(&(a.read_bytes_per_sec + a.write_bytes_per_sec))
            });
        }

        let should_refresh_sensors = self
            .sensor_refresh
            .map(|last| last.elapsed() >= SENSOR_CACHE)
            .unwrap_or(true);
        if should_refresh_sensors {
            self.sensors = sensors::live_readings(true);
            self.sensor_refresh = Some(Instant::now());
        }
        let cpu_temperature = sensors::select_cpu_temperature(&self.sensors);

        let should_refresh_battery = self
            .battery_refresh
            .map(|last| last.elapsed() >= BATTERY_CACHE)
            .unwrap_or(true);
        if should_refresh_battery || self.samples == 0 {
            self.battery = Some(platform::battery());
            self.battery_refresh = Some(Instant::now());
        }
        let battery = self.battery.as_ref().and_then(|battery| {
            if !battery.present {
                None
            } else {
                Some(BatteryLive {
                    state: battery.state,
                    percentage: battery.percentage,
                    power_source: battery.power_source,
                    time_remaining_seconds: battery.time_remaining_seconds,
                })
            }
        });

        let gpus: Vec<GpuLive> = if self.gpu_inventory.is_empty() {
            Vec::new()
        } else {
            platform::live_gpus(&self.gpu_inventory)
        };

        let load_average = System::load_average().ok().map(LoadAverage::from);
        let sample_state = if self.samples == 0 {
            "warmup".to_string()
        } else {
            "live".to_string()
        };
        self.samples += 1;
        self.last_sample = Instant::now();

        LiveMetrics {
            timestamp: crate::util::now_ms(),
            interval_ms,
            cpu: LiveCpu {
                usage_percent: if cpu_usage.is_finite() {
                    cpu_usage
                } else {
                    0.0
                },
                per_core_usage: per_core,
                frequency_mhz: frequency,
                temperature: cpu_temperature,
            },
            memory,
            gpus,
            disks: disk_activity,
            network: LiveNetwork {
                received_bytes_per_sec: total_rx,
                transmitted_bytes_per_sec: total_tx,
                received_bytes_total: total_rx_bytes,
                transmitted_bytes_total: total_tx_bytes,
                interfaces,
            },
            battery,
            sensors: self.sensors.clone(),
            load_average,
            sample_state,
        }
    }

    /// Exposed for diagnostics/tests: avoids re-vendoring hardware inventory.
    pub fn gpu_inventory(&self) -> &[GpuInfo] {
        &self.gpu_inventory
    }

    pub fn elapsed_since_sample(&self) -> Duration {
        self.last_sample.elapsed()
    }

    pub fn sensor_cache_age(&self) -> Option<Duration> {
        self.sensor_refresh.map(|t| t.elapsed())
    }

    pub fn samples(&self) -> u64 {
        self.samples
    }

    pub fn battery_state(&self) -> Option<&BatteryInfo> {
        self.battery.as_ref()
    }

    pub fn cpu_temperature(&self) -> Metric<f32> {
        sensors::select_cpu_temperature(&self.sensors)
    }

    pub fn sensor_readings(&self) -> &[SensorReading] {
        &self.sensors
    }
}

fn is_loopback(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "lo" || lower == "lo0" || lower.contains("loopback")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_real_live_counters() {
        let mut engine = MonitorEngine::new().expect("live monitor should start");
        let first = engine.sample();
        assert!(first.memory.total_bytes > 0);
        assert_eq!(first.sample_state, "warmup");
        std::thread::sleep(Duration::from_millis(350));
        let second = engine.sample();
        assert_eq!(second.sample_state, "live");
        assert!(second.interval_ms >= 300);
        assert!(second.cpu.usage_percent >= 0.0 && second.cpu.usage_percent <= 100.0);
        assert!(second.network.received_bytes_per_sec >= 0.0);
        assert!(second.network.transmitted_bytes_per_sec >= 0.0);
    }

    #[test]
    fn loopback_is_excluded_from_aggregate_rates() {
        assert!(is_loopback("lo"));
        assert!(is_loopback("lo0"));
        assert!(!is_loopback("eth0"));
    }
}
