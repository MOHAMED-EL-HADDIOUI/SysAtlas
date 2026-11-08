//! Sensor collection shared by snapshots and live monitoring.
//!
//! sysinfo supplies cross-platform component temperatures where the OS
//! exposes them. Platform adapters add fan, power, and extra temperature
//! readings from native interfaces. Nothing is synthesized.

use crate::models::common::DataNotes;
use crate::models::{Metric, SensorKind, SensorReading, SensorSnapshot};
use crate::platform;
use sysinfo::Components;

pub struct SensorCollection {
    pub snapshot: SensorSnapshot,
    pub extra_readings: Vec<SensorReading>,
}

pub fn collect() -> SensorCollection {
    let mut readings = Vec::new();
    let mut sources = Vec::new();
    let mut notes = DataNotes::new();

    match Components::new_with_refreshed_list() {
        Ok(components) => {
            for component in &components {
                if let Some(value) = component.temperature() {
                    if value.is_finite() && (-40.0..=200.0).contains(&value) {
                        let label = component.label().trim();
                        if !label.is_empty() {
                            readings.push(SensorReading {
                                id: format!("component:{}", label.to_ascii_lowercase()),
                                label: label.to_string(),
                                kind: SensorKind::Temperature,
                                value: (value * 10.0).round() / 10.0,
                                unit: "°C".into(),
                                source: "sysinfo hardware components".into(),
                            });
                        }
                    }
                }
            }
            if !components.is_empty() {
                sources.push("sysinfo hardware components".to_string());
            }
        }
        Err(_) => notes.limitations.push(
            "The operating system did not expose component temperatures through the portable sensor API.".into(),
        ),
    }

    let extra = platform::extra_sensors();
    for reading in extra {
        let duplicate = readings.iter().any(|existing| {
            existing.kind == reading.kind
                && existing.label.eq_ignore_ascii_case(&reading.label)
                && (existing.value - reading.value).abs() < 0.2
        });
        if !duplicate {
            if !sources.iter().any(|s| s == &reading.source) {
                sources.push(reading.source.clone());
            }
            readings.push(reading);
        }
    }

    readings.sort_by(|a, b| {
        kind_rank(a.kind)
            .cmp(&kind_rank(b.kind))
            .then_with(|| a.label.cmp(&b.label))
    });

    let cpu_temperature = select_cpu_temperature(&readings);
    if let Metric::Unsupported {
        reason,
        requires_permission,
    } = &cpu_temperature
    {
        notes.limitations.push(reason.clone());
        let _ = requires_permission;
    }
    if readings.is_empty() {
        notes
            .limitations
            .push(platform::native::sensor_limitation().to_string());
    }

    if sources.is_empty() {
        sources.push("No sensor source available".into());
    }

    let source = sources.join(" · ");
    let extra_readings = readings.clone();

    SensorCollection {
        snapshot: SensorSnapshot {
            readings,
            cpu_temperature: cpu_temperature.clone(),
            source,
            notes,
        },
        extra_readings,
    }
}

fn kind_rank(kind: SensorKind) -> u8 {
    match kind {
        SensorKind::Temperature => 0,
        SensorKind::Fan => 1,
        SensorKind::Power => 2,
        SensorKind::Voltage => 3,
        SensorKind::Other => 4,
    }
}

pub fn select_cpu_temperature(readings: &[SensorReading]) -> Metric<f32> {
    let is_cpu = |label: &str| {
        let lower = label.to_ascii_lowercase();
        (lower.contains("package id 0")
            || lower.contains("tctl")
            || lower.contains("tdie")
            || lower.contains("cpu")
            || lower.contains("coretemp")
            || lower.contains("k10temp"))
            && !lower.contains("gpu")
            && !lower.contains("nvme")
            && !lower.contains("drive")
    };
    let temperature = readings
        .iter()
        .find(|r| r.kind == SensorKind::Temperature && is_cpu(&r.label))
        .or_else(|| readings.iter().find(|r| r.kind == SensorKind::Temperature));
    match temperature {
        Some(reading) => Metric::available(reading.value, reading.source.clone()),
        None => Metric::unsupported(platform::native::sensor_limitation()),
    }
}

/// Merge sensors discovered after a snapshot (used by live monitoring).
pub fn merge_unique(
    target: &mut Vec<SensorReading>,
    additions: impl IntoIterator<Item = SensorReading>,
) {
    for reading in additions {
        let duplicate = target.iter().any(|existing| {
            existing.kind == reading.kind && existing.label.eq_ignore_ascii_case(&reading.label)
        });
        if !duplicate {
            target.push(reading);
        }
    }
}

/// Build a live sensor list without the more expensive full component scan.
pub fn live_readings(include_components: bool) -> Vec<SensorReading> {
    let mut readings = platform::extra_sensors();
    if include_components {
        if let Ok(components) = Components::new_with_refreshed_list() {
            for component in &components {
                if let Some(value) = component.temperature() {
                    if value.is_finite() && (-40.0..=200.0).contains(&value) {
                        let label = component.label().trim();
                        if label.is_empty() {
                            continue;
                        }
                        let reading = SensorReading {
                            id: format!("component:{}", label.to_ascii_lowercase()),
                            label: label.to_string(),
                            kind: SensorKind::Temperature,
                            value: (value * 10.0).round() / 10.0,
                            unit: "°C".into(),
                            source: "sysinfo hardware components".into(),
                        };
                        merge_unique(&mut readings, [reading]);
                    }
                }
            }
        }
    }
    readings
}
