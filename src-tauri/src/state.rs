//! Application state shared between Tauri commands.
//!
//! All potentially expensive engines live behind `Arc<Mutex<..>>` so commands
//! can move them into `spawn_blocking` without blocking the UI thread. The
//! engines are created lazily on first use and reused for the app lifetime.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use sysatlas_core::monitor::MonitorEngine;
use sysatlas_core::processes::ProcessSampler;
use sysatlas_core::snapshots::SnapshotStore;
use sysatlas_core::SystemSnapshot;

pub type SharedSnapshot = Arc<Mutex<Option<SystemSnapshot>>>;

pub struct AppState {
    /// Live monitoring engine (CPU/RAM/disk/network counters, cached sensors).
    pub monitor: Arc<Mutex<Option<MonitorEngine>>>,
    /// Whether the GPU inventory has been pushed into the monitor engine.
    pub gpu_inventory_seeded: Arc<AtomicBool>,
    /// Read-only process sampler.
    pub processes: Arc<Mutex<Option<ProcessSampler>>>,
    /// Local snapshot store (user-saved snapshots under the app data dir).
    pub store: Arc<SnapshotStore>,
    /// Most recent full snapshot, reused by diagnostics/export when fresh enough.
    pub last_snapshot: SharedSnapshot,
    /// App version reported to exports and the About UI.
    pub version: String,
    /// App data directory (surfaced in About; snapshots live in `<dir>/snapshots`).
    pub data_dir: String,
}

impl AppState {
    pub fn new(store: SnapshotStore, data_dir: String, version: String) -> Self {
        Self {
            monitor: Arc::new(Mutex::new(None)),
            gpu_inventory_seeded: Arc::new(AtomicBool::new(false)),
            processes: Arc::new(Mutex::new(None)),
            store: Arc::new(store),
            last_snapshot: Arc::new(Mutex::new(None)),
            version,
            data_dir,
        }
    }
}
