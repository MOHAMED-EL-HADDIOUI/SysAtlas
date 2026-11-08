//! Full snapshot orchestration. Every expensive call runs inside the calling
//! blocking worker (the Tauri layer uses `spawn_blocking`).

pub mod capabilities;
pub mod cpu;
pub mod gpu;
pub mod memory;
pub mod os;
pub mod storage;

use crate::models::SystemSnapshot;
use crate::platform;
use crate::sensors;
use std::time::Instant;

#[derive(Debug, Clone, Copy, Default)]
pub struct CollectionOptions {
    pub include_serial_numbers: bool,
}

pub fn collect_snapshot(options: CollectionOptions) -> SystemSnapshot {
    let started = Instant::now();
    let (mut host, _) = os::collect();

    let sensor_collection = sensors::collect();
    let sensors_snapshot = sensor_collection.snapshot;

    let cpu = cpu::collect(sensors_snapshot.cpu_temperature.clone());
    let memory = memory::collect();
    let gpus = gpu::collect(options.include_serial_numbers);
    let storage = storage::collect(options.include_serial_numbers);
    let battery = platform::battery();
    let network = platform::network();
    let motherboard = platform::motherboard(options.include_serial_numbers);
    let peripherals = platform::peripherals(options.include_serial_numbers);

    host.device_type = os::infer_device_type(host.device_type, battery.present);
    let privacy = os::privacy(options.include_serial_numbers);

    let mut snapshot = SystemSnapshot {
        schema_version: crate::models::SNAPSHOT_SCHEMA_VERSION,
        generated_at: crate::util::now_ms(),
        collection_duration_ms: 0,
        host,
        cpu,
        memory,
        gpus,
        storage,
        battery,
        network,
        motherboard,
        peripherals,
        sensors: sensors_snapshot,
        capabilities: Vec::new(),
        privacy,
    };
    snapshot.capabilities = capabilities::derive(&snapshot, &snapshot.privacy);
    snapshot.collection_duration_ms = started.elapsed().as_millis() as u64;
    snapshot
}
