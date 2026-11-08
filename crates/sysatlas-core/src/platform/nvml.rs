//! NVIDIA Management Library integration. NVML is loaded at runtime, so
//! machines without an NVIDIA driver (or without NVIDIA hardware) build and
//! run normally. No metrics are simulated.

use crate::models::common::DataNotes;
use crate::models::{GpuInfo, GpuKind, GpuLive, Metric};
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use nvml_wrapper::Nvml;

pub struct NvmlInventory {
    pub gpus: Vec<GpuInfo>,
}

fn supported(value: u32) -> Metric<f32> {
    Metric::available(value as f32, "NVIDIA NVML")
}

fn supported_u32(value: u32) -> Metric<u32> {
    Metric::available(value, "NVIDIA NVML")
}

fn temp(device: &nvml_wrapper::Device<'_>) -> Metric<f32> {
    match device.temperature(TemperatureSensor::Gpu) {
        Ok(value) => Metric::available(value as f32, "NVIDIA NVML"),
        Err(_) => Metric::unsupported("The NVIDIA driver did not report a GPU temperature."),
    }
}

fn fan(device: &nvml_wrapper::Device<'_>) -> Metric<f32> {
    match device.fan_speed(0) {
        Ok(value) => supported(value),
        Err(_) => Metric::unsupported(
            "The NVIDIA driver did not report fan speed (common on laptop GPUs and fanless devices).",
        ),
    }
}

fn clock(device: &nvml_wrapper::Device<'_>, clock: Clock) -> Metric<u32> {
    match device.clock_info(clock) {
        Ok(value) => supported_u32(value),
        Err(_) => Metric::unsupported("Clock domain was not reported by the NVIDIA driver."),
    }
}

fn memory(
    device: &nvml_wrapper::Device<'_>,
) -> Option<nvml_wrapper::struct_wrappers::device::MemoryInfo> {
    device.memory_info().ok()
}

pub fn inventory() -> NvmlInventory {
    let nvml = match Nvml::init() {
        Ok(nvml) => nvml,
        Err(error) => {
            let _ = error;
            return NvmlInventory { gpus: Vec::new() };
        }
    };
    let driver_version = nvml.sys_driver_version().ok();
    let count = match nvml.device_count() {
        Ok(count) => count,
        Err(error) => {
            let _ = error;
            return NvmlInventory { gpus: Vec::new() };
        }
    };
    let mut gpus = Vec::new();
    for index in 0..count {
        let Ok(device) = nvml.device_by_index(index) else {
            continue;
        };
        let name = device
            .name()
            .unwrap_or_else(|_| format!("NVIDIA GPU {index}"));
        let mem = memory(&device);
        let utilization = device.utilization_rates().ok();
        let mut notes = DataNotes::new()
            .source("NVIDIA Management Library (NVML)")
            .limitation("NVIDIA exposes its own utilization, memory, thermal, fan, and clock telemetry. Graphics API support is not inferred by SysAtlas.");
        if mem.is_none() {
            notes
                .limitations
                .push("Video memory size was not reported by NVML for this device.".into());
        }
        gpus.push(GpuInfo {
            id: format!("nvml:{index}"),
            name,
            manufacturer: Some("NVIDIA Corporation".into()),
            vendor: "NVIDIA".into(),
            kind: GpuKind::Dedicated,
            vram_bytes: mem.as_ref().map(|m| m.total),
            shared_memory_bytes: None,
            utilization: utilization
                .as_ref()
                .map(|u| supported(u.gpu))
                .unwrap_or_else(|| {
                    Metric::unsupported("NVML did not report utilization for this device.")
                }),
            memory_utilization: utilization
                .as_ref()
                .map(|u| supported(u.memory))
                .unwrap_or_else(|| {
                    Metric::unsupported("NVML did not report memory utilization for this device.")
                }),
            temperature: temp(&device),
            fan_speed: fan(&device),
            core_clock_mhz: clock(&device, Clock::Graphics),
            memory_clock_mhz: clock(&device, Clock::Memory),
            power_watts: device
                .power_usage()
                .ok()
                .map(|mw| Metric::available(mw as f32 / 1000.0, "NVIDIA NVML"))
                .unwrap_or_else(|| {
                    Metric::unsupported("Power draw is not reported by this GPU/driver.")
                }),
            driver_version: driver_version.clone(),
            api_support: Vec::new(),
            source: "NVIDIA NVML".into(),
            notes,
        });
    }

    NvmlInventory { gpus }
}

pub fn live() -> Result<Vec<GpuLive>, String> {
    let nvml = Nvml::init().map_err(|e| e.to_string())?;
    let count = nvml.device_count().map_err(|e| e.to_string())?;
    let mut samples = Vec::new();
    for index in 0..count {
        let Ok(device) = nvml.device_by_index(index) else {
            continue;
        };
        let name = device.name().unwrap_or_default();
        let utilization = device.utilization_rates().ok();
        let mem = memory(&device);
        samples.push(GpuLive {
            id: format!("nvml:{index}"),
            name,
            utilization: utilization
                .as_ref()
                .map(|u| supported(u.gpu))
                .unwrap_or_else(|| Metric::unsupported("NVML did not report utilization.")),
            memory_utilization: utilization
                .as_ref()
                .map(|u| supported(u.memory))
                .unwrap_or_else(|| Metric::unsupported("NVML did not report memory utilization.")),
            temperature: temp(&device),
            fan_speed: fan(&device),
            core_clock_mhz: clock(&device, Clock::Graphics),
            memory_clock_mhz: clock(&device, Clock::Memory),
            power_watts: device
                .power_usage()
                .ok()
                .map(|mw| Metric::available(mw as f32 / 1000.0, "NVIDIA NVML"))
                .unwrap_or_else(|| Metric::unsupported("Power draw is not reported.")),
            vram_used_bytes: mem.as_ref().map(|m| m.used),
        });
    }
    Ok(samples)
}
