//! Linux battery and AC power through `/sys/class/power_supply`.

use super::read;
use crate::models::common::DataNotes;
use crate::models::system::{BatteryInfo, BatteryState, PowerSource};
use crate::models::Metric;
use std::path::Path;

fn parse_f32(path: impl AsRef<Path>) -> Option<f32> {
    read(path)?.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn parse_u64(path: impl AsRef<Path>) -> Option<u64> {
    read(path)?.parse::<u64>().ok()
}

fn state_from(raw: &str) -> BatteryState {
    match raw.trim().to_ascii_lowercase().as_str() {
        "charging" => BatteryState::Charging,
        "discharging" => BatteryState::Discharging,
        "full" => BatteryState::Full,
        "not charging" => BatteryState::NotCharging,
        _ => BatteryState::Unknown,
    }
}

/// Convert charge (microamp-hours) and voltage (microvolts) to milliwatt-hours.
fn charge_to_mwh(charge_uah: f32, voltage_uv: f32) -> f32 {
    charge_uah * voltage_uv / 1_000_000_000.0
}

fn power_profile() -> Option<String> {
    let raw = read("/sys/firmware/acpi/platform_profile")?;
    let value = raw.trim().to_ascii_lowercase();
    if value.is_empty() {
        None
    } else {
        Some(match value.as_str() {
            "quiet" => "Quiet".into(),
            "balanced" => "Balanced".into(),
            "performance" => "Performance".into(),
            "low-power" => "Low power".into(),
            other => other.to_string(),
        })
    }
}

fn ac_online() -> bool {
    let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") else {
        return false;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let supply_type = read(dir.join("type")).unwrap_or_default();
        if (supply_type.eq_ignore_ascii_case("mains")
            || supply_type.eq_ignore_ascii_case("usb_pd")
            || supply_type.eq_ignore_ascii_case("usb"))
            && read(dir.join("online")).as_deref() == Some("1")
        {
            return true;
        }
    }
    false
}

fn battery_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") else {
        return dirs;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if read(dir.join("type"))
            .map(|t| t.eq_ignore_ascii_case("battery"))
            .unwrap_or(false)
        {
            dirs.push(dir);
        }
    }
    dirs.sort();
    dirs
}

fn capacity_values(dir: &Path) -> (Option<f32>, Option<f32>, Option<f32>) {
    let design = parse_f32(dir.join("energy_full_design")).map(|v| v / 1000.0);
    let full = parse_f32(dir.join("energy_full")).map(|v| v / 1000.0);
    let now = parse_f32(dir.join("energy_now")).map(|v| v / 1000.0);
    if design.is_some() || full.is_some() || now.is_some() {
        return (design, full, now);
    }
    let voltage = parse_f32(dir.join("voltage_now"))
        .or_else(|| parse_f32(dir.join("voltage_min_design")))
        .unwrap_or(0.0);
    if voltage <= 0.0 {
        return (None, None, None);
    }
    (
        parse_f32(dir.join("charge_full_design")).map(|v| charge_to_mwh(v, voltage)),
        parse_f32(dir.join("charge_full")).map(|v| charge_to_mwh(v, voltage)),
        parse_f32(dir.join("charge_now")).map(|v| charge_to_mwh(v, voltage)),
    )
}

fn battery_power_mw(dir: &Path) -> Option<f32> {
    if let Some(value) = parse_f32(dir.join("power_now")) {
        return Some(value / 1000.0);
    }
    let current = parse_f32(dir.join("current_now"))?.abs();
    let voltage = parse_f32(dir.join("voltage_now"))?;
    Some(current * voltage / 1_000_000_000.0)
}

pub fn details() -> BatteryInfo {
    let dirs = battery_dirs();
    let ac = ac_online();
    let profile = power_profile();
    let mut notes = DataNotes::new().source("Linux /sys/class/power_supply");
    if dirs.is_empty() {
        let mut absent = BatteryInfo::absent("Linux /sys/class/power_supply");
        absent.power_source = if ac {
            PowerSource::Ac
        } else {
            PowerSource::Unknown
        };
        absent.power_profile = profile;
        absent.notes = notes;
        absent.notes.limitations.push(
            "No battery was detected. This is expected on most desktop systems and virtual machines."
                .into(),
        );
        return absent;
    }

    let mut total_design = 0.0f32;
    let mut total_full = 0.0f32;
    let mut total_now = 0.0f32;
    let mut design_known = true;
    let mut full_known = true;
    let mut now_known = true;
    let mut percentage_weighted = 0.0f32;
    let mut weight = 0.0f32;
    let mut state = BatteryState::Unknown;
    let mut cycle_count = None;
    let mut time_remaining = None;
    let mut temperature = None;
    let mut count = 0usize;

    for dir in &dirs {
        let (design, full, now) = capacity_values(dir);
        match design {
            Some(v) => total_design += v,
            None => design_known = false,
        }
        match full {
            Some(v) => total_full += v,
            None => full_known = false,
        }
        match now {
            Some(v) => total_now += v,
            None => now_known = false,
        }
        if let Some(percent) = parse_f32(dir.join("capacity")) {
            let w = full.or(now).unwrap_or(1.0).max(1.0);
            percentage_weighted += percent.clamp(0.0, 100.0) * w;
            weight += w;
        }
        let dir_state = read(dir.join("status"))
            .map(|s| state_from(&s))
            .unwrap_or(BatteryState::Unknown);
        if dir_state != BatteryState::Unknown {
            state = dir_state;
        }
        if cycle_count.is_none() {
            cycle_count = parse_u64(dir.join("cycle_count")).map(|v| v as u32);
        }
        if temperature.is_none() {
            temperature = parse_f32(dir.join("temp")).map(|v| {
                let celsius = if v.abs() > 100.0 { v / 10.0 } else { v };
                (celsius * 10.0).round() / 10.0
            });
        }
        if state == BatteryState::Discharging && time_remaining.is_none() {
            if let (Some(power), Some(now)) = (battery_power_mw(dir), now) {
                if power > 0.1 {
                    time_remaining = Some((now * 3600.0 / power).round() as u64);
                }
            }
        }
        count += 1;
    }

    let percentage = if weight > 0.0 {
        Some((percentage_weighted / weight * 10.0).round() / 10.0)
    } else if total_full > 0.0 && now_known {
        Some((total_now / total_full * 100.0).clamp(0.0, 100.0))
    } else {
        None
    };

    let health = if design_known && full_known && total_design > 0.0 {
        Metric::available(
            (total_full / total_design * 100.0)
                .clamp(0.0, 200.0)
                .round(),
            "Linux power_supply energy/charge counters",
        )
    } else {
        Metric::unsupported(
            "Design capacity or full-charge capacity is not exposed by the battery firmware.",
        )
    };

    if count > 1 {
        notes.limitations.push(format!(
            "{count} batteries were detected; percentages are weighted by capacity and are approximate."
        ));
    }
    if health.is_available() {
        notes.limitations.push(
            "Battery health is reported as full-charge capacity divided by design capacity by the firmware. Capacity estimates vary with temperature and calibration."
                .into(),
        );
    }

    BatteryInfo {
        present: true,
        state,
        percentage,
        health_percent: health,
        design_capacity_mwh: design_known.then(|| total_design.round() as u32),
        full_charge_capacity_mwh: full_known.then(|| total_full.round() as u32),
        current_capacity_mwh: now_known.then(|| total_now.round() as u32),
        cycle_count,
        time_remaining_seconds: time_remaining,
        power_source: if ac {
            PowerSource::Ac
        } else if state != BatteryState::Unknown {
            PowerSource::Battery
        } else {
            PowerSource::Unknown
        },
        power_profile: profile,
        temperature: temperature
            .map(|v| Metric::available(v, "Linux power_supply temperature"))
            .unwrap_or_else(|| {
                Metric::unsupported("The battery did not expose a temperature sensor.")
            }),
        source: "Linux /sys/class/power_supply".into(),
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_charge_to_energy() {
        // 5000 mAh at 12 V is 60 Wh.
        assert!((charge_to_mwh(5_000_000.0, 12_000_000.0) - 60_000.0).abs() < 1.0);
    }

    #[test]
    fn maps_battery_states() {
        assert_eq!(state_from("Charging"), BatteryState::Charging);
        assert_eq!(state_from("discharging"), BatteryState::Discharging);
        assert_eq!(state_from("Full"), BatteryState::Full);
        assert_eq!(state_from("Not charging"), BatteryState::NotCharging);
        assert_eq!(state_from("mystery"), BatteryState::Unknown);
    }
}
