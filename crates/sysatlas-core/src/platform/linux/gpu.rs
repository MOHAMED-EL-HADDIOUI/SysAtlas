//! Linux graphcs discovery through PCI sysfs, lspci, AMD/Intel sysfs
//! telemetry, and NVML (feature-gated) for NVIDIA.

use super::read;
use crate::models::common::DataNotes;
use crate::models::{GpuInfo, GpuKind, GpuLive, Metric};
use crate::platform::nvml;
use crate::util::run_command;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn parse_lspci(text: &str) -> BTreeMap<String, (String, String, String)> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        // 0000:01:00.0 "VGA compatible controller" "NVIDIA Corporation" "GA104 [GeForce RTX 3070]" -r01 "ASUSTeK..."
        let mut rest = line.trim();
        let Some(space) = rest.find(char::is_whitespace) else {
            continue;
        };
        let bdf = rest[..space].to_string();
        rest = rest[space..].trim();
        let mut fields = Vec::new();
        while let Some(start) = rest.find('"') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('"') else {
                break;
            };
            fields.push(after[..end].to_string());
            rest = &after[end + 1..];
        }
        if fields.len() >= 3 {
            map.insert(
                bdf,
                (fields[0].clone(), fields[1].clone(), fields[2].clone()),
            );
        }
    }
    map
}

pub(super) fn lspci_names() -> BTreeMap<String, (String, String, String)> {
    match run_command("lspci", &["-D", "-mm"], Duration::from_secs(3)) {
        Ok(output) if output.success => parse_lspci(&output.stdout),
        _ => BTreeMap::new(),
    }
}

fn vendor_name(id: &str) -> &'static str {
    match id.to_ascii_lowercase().as_str() {
        "0x10de" | "10de" => "NVIDIA",
        "0x1002" | "1002" => "AMD",
        "0x8086" | "8086" => "Intel",
        "0x1af4" | "1af4" => "Red Hat (virtio)",
        "0x15ad" | "15ad" => "VMware",
        "0x106b" | "106b" => "Apple",
        _ => "Unknown",
    }
}

fn is_display_class(class: &str) -> bool {
    // PCI class codes are 24-bit: class byte, subclass byte, prog-if byte,
    // e.g. "0x030000" (VGA), "0x030200" (3D controller), "0x038000" (other).
    let normalized = class.trim().trim_start_matches("0x").to_ascii_lowercase();
    if normalized.len() < 6 {
        return false;
    }
    let base = &normalized[..2];
    let subclass = &normalized[2..4];
    base == "03" && matches!(subclass, "00" | "01" | "02" | "80")
}

fn read_u64(path: &Path) -> Option<u64> {
    read(path).and_then(|v| v.parse().ok())
}

fn hwmon_dirs(device: &Path) -> Vec<PathBuf> {
    let base = device.join("hwmon");
    let mut dirs = Vec::new();
    if let Ok(entries) = std::fs::read_dir(base) {
        for entry in entries.flatten() {
            dirs.push(entry.path());
        }
    }
    dirs
}

fn hwmon_value(device: &Path, file: &str, divisor: f32) -> Option<f32> {
    for dir in hwmon_dirs(device) {
        if let Some(value) = read(dir.join(file)).and_then(|v| v.parse::<f32>().ok()) {
            if value.is_finite() {
                return Some((value / divisor * 10.0).round() / 10.0);
            }
        }
    }
    None
}

fn pci_attr(device: &Path, name: &str) -> Option<String> {
    read(device.join(name))
}

fn driver_name(device: &Path) -> Option<String> {
    std::fs::read_link(device.join("driver"))
        .ok()
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_string())
        })
}

fn nvidia_driver_version() -> Option<String> {
    let text = read("/proc/driver/nvidia/version")?;
    let after = text.split("Kernel Module").nth(1)?.trim();
    after.split_whitespace().next().map(|v| v.to_string())
}

fn gpu_path(gpu: &GpuInfo) -> Option<PathBuf> {
    let bdf = gpu.id.strip_prefix("pci:")?;
    Some(Path::new("/sys/bus/pci/devices").join(bdf))
}

fn amd_live(gpu: &GpuInfo, path: &Path) -> GpuLive {
    let utilization = read_u64(&path.join("gpu_busy_percent"))
        .map(|v| Metric::available(v.min(100) as f32, "Linux amdgpu sysfs"))
        .unwrap_or_else(|| {
            Metric::unsupported("The amdgpu driver did not expose GPU busy percentage.")
        });
    let memory_utilization = read_u64(&path.join("mem_busy_percent"))
        .map(|v| Metric::available(v.min(100) as f32, "Linux amdgpu sysfs"))
        .unwrap_or_else(|| {
            Metric::unsupported("The amdgpu driver did not expose memory busy percentage.")
        });
    let temperature = hwmon_value(path, "temp1_input", 1000.0)
        .map(|v| Metric::available(v, "Linux amdgpu hwmon"))
        .unwrap_or_else(|| {
            Metric::unsupported("The amdgpu driver did not expose a GPU temperature.")
        });
    let fan = hwmon_value(path, "fan1_input", 1.0)
        .map(|v| Metric::available(v.round(), "Linux amdgpu hwmon"))
        .unwrap_or_else(|| {
            Metric::unsupported(
                "The amdgpu driver did not expose fan speed (common on fanless or laptop designs).",
            )
        });
    let core_clock = parse_dpm_clock(&path.join("pp_dpm_sclk"))
        .map(|v| Metric::available(v, "Linux amdgpu power profile sysfs"))
        .unwrap_or_else(|| {
            Metric::unsupported("The amdgpu driver did not expose the active GPU clock.")
        });
    let memory_clock = parse_dpm_clock(&path.join("pp_dpm_mclk"))
        .map(|v| Metric::available(v, "Linux amdgpu power profile sysfs"))
        .unwrap_or_else(|| {
            Metric::unsupported("The amdgpu driver did not expose the memory clock.")
        });
    let power = hwmon_value(path, "power1_average", 1_000_000.0)
        .map(|v| Metric::available(v, "Linux amdgpu hwmon"))
        .unwrap_or_else(|| Metric::unsupported("The amdgpu driver did not expose power draw."));

    GpuLive {
        id: gpu.id.clone(),
        name: gpu.name.clone(),
        utilization,
        memory_utilization,
        temperature,
        fan_speed: fan,
        core_clock_mhz: core_clock,
        memory_clock_mhz: memory_clock,
        power_watts: power,
        vram_used_bytes: read(path.join("mem_info_vram_used"))
            .and_then(|value| value.parse::<u64>().ok()),
    }
}

fn parse_dpm_clock(path: &Path) -> Option<u32> {
    let text = read(path)?;
    for line in text.lines() {
        if line.trim_end().ends_with('*') {
            let after_colon = line.split_once(':')?.1;
            let number: String = after_colon
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(value) = number.parse::<u32>() {
                return Some(value);
            }
        }
    }
    None
}

fn intel_live(gpu: &GpuInfo, path: &Path) -> GpuLive {
    let temperature = hwmon_value(path, "temp1_input", 1000.0)
        .map(|v| Metric::available(v, "Linux i915/Xe hwmon"))
        .unwrap_or_else(|| {
            Metric::unsupported("The Intel graphics driver did not expose a GPU temperature.")
        });
    let frequency = read_u64(&path.join("gt_cur_freq_mhz"))
        .or_else(|| read_u64(&path.join("gt/gt0/rps_cur_freq_mhz")))
        .map(|v| Metric::available(v as u32, "Linux Intel graphics sysfs"));

    GpuLive {
        id: gpu.id.clone(),
        name: gpu.name.clone(),
        utilization: Metric::unsupported(
            "Intel does not expose per-GPU utilization through a stable unprivileged Linux sysfs interface; SysAtlas does not estimate it.",
        ),
        memory_utilization: Metric::unsupported(
            "Intel shared-memory usage is not exposed through a supported unprivileged interface.",
        ),
        temperature,
        fan_speed: Metric::unsupported("Integrated GPU fan speed is not applicable or not exposed."),
        core_clock_mhz: frequency
            .unwrap_or_else(|| Metric::unsupported("Current Intel GPU frequency is not exposed.")),
        memory_clock_mhz: Metric::unsupported("Integrated GPUs share system memory; a separate memory clock is not reported."),
        power_watts: Metric::unsupported("Intel iGPU power is not exposed through a supported interface."),
        vram_used_bytes: None,
    }
}

fn unsupported_live(gpu: &GpuInfo, reason: &str) -> GpuLive {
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
}

fn static_from_sysfs(
    device: &Path,
    bdf: &str,
    lspci: &BTreeMap<String, (String, String, String)>,
    nvml_available: bool,
) -> Option<GpuInfo> {
    let class = pci_attr(device, "class")?;
    if !is_display_class(&class) {
        return None;
    }
    let vendor_id = pci_attr(device, "vendor").unwrap_or_default();
    let device_id = pci_attr(device, "device").unwrap_or_default();
    let vendor = vendor_name(&vendor_id).to_string();
    if vendor == "NVIDIA" && nvml_available {
        return None;
    }
    let names = lspci.get(bdf);
    let name = names
        .map(|(_, _, device)| device.clone())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| {
            format!(
                "{} graphics device {}",
                if vendor == "Unknown" { "PCI" } else { &vendor },
                device_id
            )
        });
    let manufacturer = names
        .map(|(_, vendor, _)| vendor.clone())
        .or_else(|| (vendor != "Unknown").then(|| vendor.clone()));
    let driver = driver_name(device);
    let vram_bytes = read_u64(&device.join("mem_info_vram_total"));
    let shared = None;
    let kind = match vendor.as_str() {
        "NVIDIA" => GpuKind::Dedicated,
        "Intel" => GpuKind::Integrated,
        "AMD" => {
            if vram_bytes.unwrap_or(0) > 0 {
                GpuKind::Dedicated
            } else {
                GpuKind::Integrated
            }
        }
        _ => GpuKind::Unknown,
    };
    let utilization = read_u64(&device.join("gpu_busy_percent"))
        .map(|v| Metric::available(v.min(100) as f32, "Linux amdgpu sysfs"))
        .unwrap_or_else(|| {
            if vendor == "NVIDIA" {
                Metric::unsupported(
                    "NVIDIA NVML is unavailable (driver not installed or not accessible); live metrics are not estimated.",
                )
            } else if vendor == "AMD" {
                Metric::unsupported("The amdgpu driver did not expose GPU utilization.")
            } else {
                Metric::unsupported(
                    "This platform/driver does not expose GPU utilization through a supported local interface.",
                )
            }
        });
    let temperature = hwmon_value(device, "temp1_input", 1000.0)
        .map(|v| Metric::available(v, "Linux GPU hwmon"))
        .unwrap_or_else(|| {
            Metric::unsupported("No GPU temperature sensor was exposed by the driver.")
        });
    let fan_speed = hwmon_value(device, "fan1_input", 1.0)
        .map(|v| Metric::available(v, "Linux GPU hwmon"))
        .unwrap_or_else(|| Metric::unsupported("No GPU fan sensor was exposed."));
    let power_watts = hwmon_value(device, "power1_average", 1_000_000.0)
        .map(|v| Metric::available(v, "Linux GPU hwmon"))
        .unwrap_or_else(|| Metric::unsupported("No GPU power sensor was exposed."));
    let core_clock = if vendor == "AMD" {
        parse_dpm_clock(&device.join("pp_dpm_sclk"))
            .map(|v| Metric::available(v, "Linux amdgpu sysfs"))
            .unwrap_or_else(|| Metric::unsupported("GPU clock was not exposed."))
    } else if vendor == "Intel" {
        read_u64(&device.join("gt_cur_freq_mhz"))
            .map(|v| Metric::available(v as u32, "Linux Intel graphics sysfs"))
            .unwrap_or_else(|| Metric::unsupported("GPU clock was not exposed."))
    } else {
        Metric::unsupported("GPU clock was not exposed.")
    };
    let driver_version = if vendor == "NVIDIA" {
        nvidia_driver_version().or(driver.clone())
    } else {
        driver.as_ref().map(|driver| {
            format!(
                "{driver} (kernel {})",
                sysinfo::System::kernel_version().unwrap_or_else(|_| "unknown".into())
            )
        })
    };
    let mut notes = DataNotes::new()
        .source("Linux PCI sysfs, lspci, GPU driver sysfs/hwmon")
        .limitation("Graphics API support is not inferred from driver presence.");
    if vendor == "NVIDIA" {
        notes.limitations.push(
            "NVIDIA live metrics require a working NVML (NVIDIA driver) installation.".into(),
        );
    }
    if vendor == "Intel" {
        notes.limitations.push(
            "Intel GPU utilization is not exposed through stable unprivileged sysfs; frequency and temperature may still be available."
                .into(),
        );
    }
    Some(GpuInfo {
        id: format!("pci:{bdf}"),
        name,
        manufacturer,
        vendor,
        kind,
        vram_bytes,
        shared_memory_bytes: shared,
        utilization,
        memory_utilization: read_u64(&device.join("mem_busy_percent"))
            .map(|v| Metric::available(v.min(100) as f32, "Linux amdgpu sysfs"))
            .unwrap_or_else(|| {
                Metric::unsupported("Memory utilization is not exposed by this driver.")
            }),
        temperature,
        fan_speed,
        core_clock_mhz: core_clock,
        memory_clock_mhz: Metric::unsupported(
            "Memory clock is not exposed through a supported unprivileged interface.",
        ),
        power_watts,
        driver_version,
        api_support: Vec::new(),
        source: "Linux sysfs / lspci / GPU driver".into(),
        notes,
    })
}

pub fn details(_include_serial_numbers: bool) -> Vec<GpuInfo> {
    let lspci = lspci_names();
    let nvml_inventory = nvml::inventory();
    let nvml_available = !nvml_inventory.gpus.is_empty();
    let mut gpus = Vec::new();

    if let Ok(entries) = std::fs::read_dir("/sys/bus/pci/devices") {
        for entry in entries.flatten() {
            let path = entry.path();
            let bdf = entry.file_name().to_string_lossy().to_string();
            if let Some(gpu) = static_from_sysfs(&path, &bdf, &lspci, nvml_available) {
                gpus.push(gpu);
            }
        }
    }

    gpus.extend(nvml_inventory.gpus);
    // An NVML load/enumeration error is not a graphics device. Do not insert a
    // synthetic GPU: any real NVIDIA adapter is still discovered from PCI
    // sysfs, and the UI renders an explicit empty state when nothing exists.

    if gpus.is_empty() {
        // Do not invent a graphics device. The UI renders an explicit empty
        // state when this array is empty.
        return gpus;
    }
    gpus
}

pub fn live(static_gpus: &[GpuInfo]) -> Vec<GpuLive> {
    let nvml_samples = nvml::live().ok().unwrap_or_default();
    let nvml_by_id: BTreeMap<&str, &GpuLive> = nvml_samples
        .iter()
        .map(|sample| (sample.id.as_str(), sample))
        .collect();

    static_gpus
        .iter()
        .map(|gpu| {
            if let Some(sample) = nvml_by_id.get(gpu.id.as_str()) {
                return (*sample).clone();
            }
            let Some(path) = gpu_path(gpu) else {
                return unsupported_live(
                    gpu,
                    "No supported live telemetry interface is available for this device.",
                );
            };
            match gpu.vendor.as_str() {
                "AMD" => amd_live(gpu, &path),
                "Intel" => intel_live(gpu, &path),
                _ => unsupported_live(
                    gpu,
                    "Live GPU metrics are only available through supported vendor interfaces (NVML or amdgpu sysfs).",
                ),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lspci_machine_output() {
        let text = r#"0000:00:02.0 "VGA compatible controller" "Intel Corporation" "Alder Lake-P GT2 [Iris Xe Graphics]" -r04 "Dell Inc."
0000:01:00.0 "3D controller" "NVIDIA Corporation" "GA107M [GeForce RTX 3050 Mobile]" -ra1 "Dell Inc."
"#;
        let map = parse_lspci(text);
        assert_eq!(map["0000:00:02.0"].1, "Intel Corporation");
        assert_eq!(map["0000:01:00.0"].2, "GA107M [GeForce RTX 3050 Mobile]");
    }

    #[test]
    fn classifies_display_classes() {
        assert!(is_display_class("0x030000"));
        assert!(is_display_class("0x030200"));
        assert!(!is_display_class("0x020000"));
        assert!(!is_display_class("garbage"));
    }

    #[test]
    fn parses_active_dpm_clock() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pp_dpm_sclk");
        std::fs::write(&file, "0: 500Mhz\n1: 1100Mhz *\n2: 1700Mhz\n").unwrap();
        assert_eq!(parse_dpm_clock(&file), Some(1100));
    }

    #[test]
    fn maps_vendors() {
        assert_eq!(vendor_name("0x10de"), "NVIDIA");
        assert_eq!(vendor_name("0x1002"), "AMD");
        assert_eq!(vendor_name("0x8086"), "Intel");
        assert_eq!(vendor_name("0x1234"), "Unknown");
    }
}
