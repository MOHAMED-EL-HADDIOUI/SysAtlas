//! Tauri commands exposed to the React frontend.
//!
//! Security rules enforced here:
//! - every input is validated or clamped before it reaches the core crate;
//! - snapshot ids are restricted to `[A-Za-z0-9_-]{1,128}` so they can never
//!   traverse the snapshot directory;
//! - all expensive work runs inside `spawn_blocking`, never on the UI thread;
//! - serial numbers are only collected when the user explicitly asks for them.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde::Serialize;
use sysatlas_core::models::export::{
    ExportPayload, ExportRequest, SaveSnapshotRequest, SavedSnapshot, SavedSnapshotMetadata,
    SnapshotComparison,
};
use sysatlas_core::models::live::LiveMetrics;
use sysatlas_core::models::processes::{ProcessQuery, ProcessSnapshot};
use sysatlas_core::models::{DiagnosticReport, SystemSnapshot};
use sysatlas_core::snapshots::SnapshotStore;
use sysatlas_core::{collect_snapshot, diagnostics, export, CollectionOptions};
use tauri::State;

use crate::state::AppState;

const MAX_PROCESS_LIMIT: usize = 5000;
const MAX_LABEL_CHARS: usize = 80;

/// Process-list limit clamp: never below 1, never above the hard cap, so a
/// crafted query can never make the backend enumerate unbounded processes.
fn clamp_process_limit(limit: usize) -> usize {
    limit.clamp(1, MAX_PROCESS_LIMIT)
}

/// Snapshot ids are generated as `snap-<ms>-<pid>-<counter>`; this check is
/// deliberately strict so a crafted id can never escape the store directory.
fn validate_snapshot_id(id: &str) -> Result<(), String> {
    let valid = !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if valid {
        Ok(())
    } else {
        Err("invalid snapshot id".to_string())
    }
}

fn validate_label(label: &str) -> Result<(), String> {
    let trimmed = label.trim();
    if trimmed.chars().count() > MAX_LABEL_CHARS {
        return Err(format!(
            "snapshot label must be at most {MAX_LABEL_CHARS} characters"
        ));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err("snapshot label contains control characters".to_string());
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub schema_version: u32,
    pub platform: String,
    pub platform_label: String,
    pub arch: String,
    pub os: String,
    pub data_dir: String,
    pub snapshot_store: String,
}

#[tauri::command]
pub async fn app_info(state: State<'_, AppState>) -> Result<AppInfo, String> {
    let family = sysatlas_core::models::PlatformFamily::current();
    Ok(AppInfo {
        version: state.version.clone(),
        schema_version: sysatlas_core::models::SNAPSHOT_SCHEMA_VERSION,
        platform: format!("{:?}", family).to_lowercase(),
        platform_label: family.label().to_string(),
        arch: std::env::consts::ARCH.to_string(),
        os: std::env::consts::OS.to_string(),
        data_dir: state.data_dir.clone(),
        snapshot_store: format!("{}/snapshots", state.data_dir),
    })
}

/// Full, normalized system snapshot. Expensive: run on a blocking thread.
#[tauri::command]
pub async fn system_snapshot(
    state: State<'_, AppState>,
    include_serial_numbers: bool,
) -> Result<SystemSnapshot, String> {
    let last = state.last_snapshot.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let snapshot = collect_snapshot(CollectionOptions {
            include_serial_numbers,
        });
        if let Ok(mut guard) = last.lock() {
            *guard = Some(snapshot.clone());
        }
        snapshot
    })
    .await
    .map_err(|e| format!("snapshot task failed: {e}"))
}

/// One low-cost live sample from the monitoring engine.
#[tauri::command]
pub async fn live_metrics(state: State<'_, AppState>) -> Result<LiveMetrics, String> {
    let monitor = state.monitor.clone();
    let seeded = state.gpu_inventory_seeded.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = monitor
            .lock()
            .map_err(|_| "the monitor lock was poisoned".to_string())?;
        if guard.is_none() {
            *guard = Some(
                sysatlas_core::monitor::MonitorEngine::new()
                    .map_err(|e| format!("the live monitor could not start: {e}"))?,
            );
        }
        let engine = guard.as_mut().expect("monitor engine just initialized");
        if !seeded.swap(true, Ordering::SeqCst) {
            let gpus = sysatlas_core::collectors::gpu::collect(false);
            engine.set_gpu_inventory(gpus);
        }
        Ok(engine.sample())
    })
    .await
    .map_err(|e| format!("live sample task failed: {e}"))?
}

/// Read-only process listing. The limit is clamped; the viewer can never
/// terminate or modify a process.
#[tauri::command]
pub async fn process_list(
    state: State<'_, AppState>,
    mut query: ProcessQuery,
) -> Result<ProcessSnapshot, String> {
    query.limit = clamp_process_limit(query.limit);
    let processes = state.processes.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = processes
            .lock()
            .map_err(|_| "the process sampler lock was poisoned".to_string())?;
        if guard.is_none() {
            *guard = Some(
                sysatlas_core::processes::ProcessSampler::new()
                    .map_err(|e| format!("the process sampler could not start: {e}"))?,
            );
        }
        let sampler = guard.as_mut().expect("sampler just initialized");
        Ok(sampler.sample(&query))
    })
    .await
    .map_err(|e| format!("process sampling task failed: {e}"))?
}

/// Safe, read-only diagnostics derived from a fresh snapshot.
#[tauri::command]
pub async fn run_diagnostics(state: State<'_, AppState>) -> Result<DiagnosticReport, String> {
    let last = state.last_snapshot.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let snapshot = collect_snapshot(CollectionOptions::default());
        if let Ok(mut guard) = last.lock() {
            *guard = Some(snapshot.clone());
        }
        Ok(diagnostics::run(&snapshot))
    })
    .await
    .map_err(|e| format!("diagnostics task failed: {e}"))?
}

/// Build an export payload (JSON/CSV/HTML) in memory. The frontend saves the
/// returned contents through the OS save dialog; nothing is written or sent
/// automatically.
#[tauri::command]
pub async fn export_report(
    state: State<'_, AppState>,
    request: ExportRequest,
) -> Result<ExportPayload, String> {
    let version = state.version.clone();
    let last = state.last_snapshot.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let snapshot = if request.privacy.include_serial_numbers {
            collect_snapshot(CollectionOptions {
                include_serial_numbers: true,
            })
        } else {
            match last.lock() {
                Ok(guard) => match guard.as_ref() {
                    Some(cached) => cached.clone(),
                    None => collect_snapshot(CollectionOptions::default()),
                },
                Err(_) => collect_snapshot(CollectionOptions::default()),
            }
        };
        export::export(&snapshot, &request, &version).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("export task failed: {e}"))?
}

#[tauri::command]
pub async fn save_snapshot(
    state: State<'_, AppState>,
    request: SaveSnapshotRequest,
) -> Result<SavedSnapshotMetadata, String> {
    validate_label(&request.label)?;
    let store = state.store.clone();
    let version = state.version.clone();
    let last = state.last_snapshot.clone();
    let want_serials = request.privacy.include_serial_numbers;
    tauri::async_runtime::spawn_blocking(move || {
        let snapshot = snapshot_from_shared(&last, want_serials);
        store
            .save(&snapshot, &request.label, &version, &request.privacy)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("snapshot save task failed: {e}"))?
}

#[tauri::command]
pub async fn list_snapshots(
    state: State<'_, AppState>,
) -> Result<Vec<SavedSnapshotMetadata>, String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.list().map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("snapshot list task failed: {e}"))?
}

#[tauri::command]
pub async fn load_snapshot(
    state: State<'_, AppState>,
    id: String,
) -> Result<SavedSnapshot, String> {
    validate_snapshot_id(&id)?;
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.load(&id).map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("snapshot load task failed: {e}"))?
}

#[tauri::command]
pub async fn delete_snapshot(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    validate_snapshot_id(&id)?;
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.delete(&id).map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("snapshot delete task failed: {e}"))?
}

#[tauri::command]
pub async fn compare_snapshots(
    state: State<'_, AppState>,
    left_id: String,
    right_id: String,
) -> Result<SnapshotComparison, String> {
    validate_snapshot_id(&left_id)?;
    validate_snapshot_id(&right_id)?;
    let store: Arc<SnapshotStore> = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        store
            .compare(&left_id, &right_id)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("snapshot compare task failed: {e}"))?
}

fn snapshot_from_shared(last: &crate::state::SharedSnapshot, want_serials: bool) -> SystemSnapshot {
    if !want_serials {
        if let Ok(guard) = last.lock() {
            if let Some(cached) = guard.as_ref() {
                return cached.clone();
            }
        }
    }
    collect_snapshot(CollectionOptions {
        include_serial_numbers: want_serials,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_ids_accept_only_safe_characters() {
        assert!(validate_snapshot_id("snap-1760000000000-1234-0").is_ok());
        assert!(validate_snapshot_id("a").is_ok());
        assert!(validate_snapshot_id("A_b-9").is_ok());
        assert!(validate_snapshot_id(&"x".repeat(128)).is_ok());
        // empty, path traversal, separators, spaces, non-ASCII and over-length
        assert!(validate_snapshot_id("").is_err());
        assert!(validate_snapshot_id("../etc/passwd").is_err());
        assert!(validate_snapshot_id("..").is_err());
        assert!(validate_snapshot_id("a/b").is_err());
        assert!(validate_snapshot_id("a\\b").is_err());
        assert!(validate_snapshot_id("with space").is_err());
        assert!(validate_snapshot_id("snäp").is_err());
        assert!(validate_snapshot_id(&"x".repeat(129)).is_err());
    }

    #[test]
    fn labels_are_length_and_control_char_bounded() {
        assert!(validate_label("baseline").is_ok());
        assert!(validate_label("").is_ok());
        assert!(validate_label(&"a".repeat(80)).is_ok());
        // surrounding whitespace is trimmed before measuring
        assert!(validate_label(&format!("  {}  ", "a".repeat(80))).is_ok());
        assert!(validate_label(&"a".repeat(81)).is_err());
        assert!(validate_label("bad\nlabel").is_err());
        assert!(validate_label("bell\u{0007}").is_err());
        assert!(validate_label(&"ä".repeat(81)).is_err());
    }

    #[test]
    fn process_limit_is_clamped_to_the_safe_range() {
        assert_eq!(clamp_process_limit(0), 1);
        assert_eq!(clamp_process_limit(1), 1);
        assert_eq!(clamp_process_limit(200), 200);
        assert_eq!(clamp_process_limit(5000), MAX_PROCESS_LIMIT);
        assert_eq!(clamp_process_limit(5001), MAX_PROCESS_LIMIT);
        assert_eq!(clamp_process_limit(usize::MAX), MAX_PROCESS_LIMIT);
    }
}
