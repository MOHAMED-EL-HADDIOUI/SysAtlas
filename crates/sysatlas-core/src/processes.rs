//! Read-only process viewer. No command in SysAtlas can terminate or modify a
//! process; this module only samples metadata.

use crate::models::processes::{ProcessInfo, ProcessQuery, ProcessSnapshot, ProcessSortKey};
use crate::util::now_ms;
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind, Users};

const MIN_SAMPLE_INTERVAL: Duration = Duration::from_millis(500);

pub struct ProcessSampler {
    system: System,
    last_refresh: Option<Instant>,
    users: Option<Users>,
    last_user_refresh: Option<Instant>,
    logical_cores: usize,
    sample_count: u64,
}

impl ProcessSampler {
    pub fn new() -> Result<Self, String> {
        let system = System::new()
            .map_err(|error| format!("The process sampler could not start: {error}"))?;
        Ok(Self {
            system,
            last_refresh: None,
            users: None,
            last_user_refresh: None,
            logical_cores: std::thread::available_parallelism()
                .map(|v| v.get())
                .unwrap_or(1)
                .max(1),
            sample_count: 0,
        })
    }

    fn refresh_users(&mut self) {
        let should_refresh = self
            .last_user_refresh
            .map(|last| last.elapsed() > Duration::from_secs(60))
            .unwrap_or(true);
        if should_refresh || self.users.is_none() {
            self.users = Users::new_with_refreshed_list().ok();
            self.last_user_refresh = Some(Instant::now());
        }
    }

    fn refresh(&mut self, include_paths: bool) {
        let now = Instant::now();
        let mut refresh_kind = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_user(UpdateKind::OnlyIfNotSet);
        if include_paths {
            refresh_kind = refresh_kind.with_exe(UpdateKind::OnlyIfNotSet);
        }
        // First refresh establishes the CPU baseline. Wait a bounded amount
        // before the second refresh so the first view has real deltas.
        let wait = match self.last_refresh {
            None => Some(MIN_SAMPLE_INTERVAL),
            Some(last) => {
                let elapsed = now.saturating_duration_since(last);
                (elapsed < MIN_SAMPLE_INTERVAL).then(|| MIN_SAMPLE_INTERVAL - elapsed)
            }
        };
        if let Some(wait) = wait {
            std::thread::sleep(wait.min(MIN_SAMPLE_INTERVAL));
        }
        self.system
            .refresh_processes_specifics(ProcessesToUpdate::All, true, refresh_kind);
        self.last_refresh = Some(Instant::now());
        self.sample_count += 1;
        self.refresh_users();
    }

    pub fn sample(&mut self, query: &ProcessQuery) -> ProcessSnapshot {
        self.refresh(query.include_paths);
        let timestamp = now_ms();

        let owner_source = if self.users.is_some() {
            "OS account database".to_string()
        } else {
            "Unavailable (account list not readable)".to_string()
        };
        let processes = self.system.processes();
        let total_processes = processes.len();
        let mut items = Vec::with_capacity(processes.len());
        for (pid, process) in processes {
            let owner = process
                .user_id()
                .and_then(|uid| self.users.as_ref()?.get_user_by_id(uid))
                .map(|user| user.name().to_string());
            let raw_cpu = process.cpu_usage();
            let cpu = if raw_cpu.is_finite() {
                (raw_cpu / self.logical_cores as f32).clamp(0.0, 100.0)
            } else {
                0.0
            };
            items.push(ProcessInfo {
                pid: pid.as_u32(),
                name: process.name().to_string_lossy().to_string(),
                cpu_percent: (cpu * 10.0).round() / 10.0,
                memory_bytes: process.memory(),
                virtual_memory_bytes: process.virtual_memory(),
                status: process_status(process.status()),
                owner,
                executable_path: if query.include_paths {
                    process.exe().map(|path| path.to_string_lossy().to_string())
                } else {
                    None
                },
                parent_pid: process.parent().map(|pid| pid.as_u32()),
                started_at: Some(process.start_time().saturating_mul(1000)),
                run_time_seconds: process.run_time(),
            });
        }

        match query.sort_by {
            ProcessSortKey::Cpu => items.sort_by(|a, b| {
                b.cpu_percent
                    .total_cmp(&a.cpu_percent)
                    .then_with(|| a.name.cmp(&b.name))
            }),
            ProcessSortKey::Memory => items.sort_by(|a, b| {
                b.memory_bytes
                    .cmp(&a.memory_bytes)
                    .then_with(|| a.name.cmp(&b.name))
            }),
            ProcessSortKey::Name => items.sort_by_key(|a| a.name.to_ascii_lowercase()),
            ProcessSortKey::Pid => items.sort_by_key(|p| p.pid),
        }
        let limit = query.limit.clamp(1, 2000);
        let retained = items.len().min(limit);
        items.truncate(retained);

        let mut notes = vec![
            "CPU percentages are normalized to total system capacity (0–100%).".to_string(),
            "This view is read-only; SysAtlas cannot terminate processes in this version."
                .to_string(),
        ];
        if !query.include_paths {
            notes.push("Executable paths are hidden. Enable “Show executable paths” in the Processes page to reveal them.".into());
        }
        if self.sample_count < 2 {
            notes.push("The first sample may show lower CPU values while counters warm up.".into());
        }

        ProcessSnapshot {
            timestamp,
            total_processes,
            processes: items,
            owner_resolution: owner_source,
            path_visibility: if query.include_paths {
                "Requested; paths are shown only where the OS grants read access.".into()
            } else {
                "Disabled by user setting; paths are not requested from the OS.".into()
            },
            notes,
        }
    }
}

fn process_status(status: ProcessStatus) -> String {
    match status {
        ProcessStatus::Run => "Running",
        ProcessStatus::Sleep => "Sleeping",
        ProcessStatus::Idle => "Idle",
        ProcessStatus::Stop => "Stopped",
        ProcessStatus::Zombie => "Zombie",
        ProcessStatus::Tracing => "Tracing",
        ProcessStatus::Dead => "Dead",
        ProcessStatus::Wakekill => "Wakekill",
        ProcessStatus::Waking => "Waking",
        ProcessStatus::Parked => "Parked",
        ProcessStatus::LockBlocked => "Lock blocked",
        ProcessStatus::UninterruptibleDiskSleep => "Disk sleep",
        ProcessStatus::Suspended => "Suspended",
        ProcessStatus::Unknown(_) => "Unknown",
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_real_processes() {
        let mut sampler = ProcessSampler::new().expect("process sampler should start");
        let snapshot = sampler.sample(&ProcessQuery {
            limit: 20,
            include_paths: false,
            sort_by: ProcessSortKey::Memory,
        });
        assert!(snapshot.total_processes > 0);
        assert!(!snapshot.processes.is_empty());
        assert!(snapshot.processes.len() <= 20);
        assert!(snapshot.timestamp > 0);
        for process in &snapshot.processes {
            assert!(process.cpu_percent >= 0.0);
            assert!(process.cpu_percent <= 100.0);
        }
    }

    #[test]
    fn path_visibility_is_respected() {
        let mut sampler = ProcessSampler::new().expect("process sampler should start");
        let snapshot = sampler.sample(&ProcessQuery {
            limit: 50,
            include_paths: false,
            sort_by: ProcessSortKey::Name,
        });
        assert!(snapshot
            .processes
            .iter()
            .all(|p| p.executable_path.is_none()));
    }
}
