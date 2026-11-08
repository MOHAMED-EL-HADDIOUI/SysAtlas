//! Read-only process viewer model.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub virtual_memory_bytes: u64,
    pub status: String,
    pub owner: Option<String>,
    pub executable_path: Option<String>,
    pub parent_pid: Option<u32>,
    pub started_at: Option<u64>,
    pub run_time_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessSnapshot {
    pub timestamp: u64,
    pub total_processes: usize,
    pub processes: Vec<ProcessInfo>,
    pub owner_resolution: String,
    pub path_visibility: String,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProcessSortKey {
    Cpu,
    Memory,
    Name,
    Pid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessQuery {
    pub limit: usize,
    pub include_paths: bool,
    pub sort_by: ProcessSortKey,
}
