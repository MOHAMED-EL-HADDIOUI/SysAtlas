//! Diagnostics, snapshots and export models.

use super::common::TimestampMs;
use super::system::{SnapshotPrivacy, SystemSnapshot};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiagnosticStatus {
    Ok,
    Info,
    Warning,
    Unavailable,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticCheck {
    pub id: String,
    pub title: String,
    pub status: DiagnosticStatus,
    pub summary: String,
    pub explanation: String,
    pub data_source: String,
    pub timestamp: TimestampMs,
    pub remediation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticReport {
    pub generated_at: TimestampMs,
    pub snapshot_generated_at: TimestampMs,
    pub status: DiagnosticStatus,
    pub checks: Vec<DiagnosticCheck>,
    pub summary: String,
    pub disclaimer: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSnapshotRequest {
    pub label: String,
    pub privacy: ExportPrivacy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSnapshotMetadata {
    pub id: String,
    pub label: String,
    pub created_at: TimestampMs,
    pub app_version: String,
    pub platform: String,
    pub hostname: Option<String>,
    pub redactions_applied: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSnapshot {
    pub id: String,
    pub label: String,
    pub created_at: TimestampMs,
    pub app_version: String,
    pub snapshot: SystemSnapshot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDiffEntry {
    pub group: String,
    pub label: String,
    pub left: String,
    pub right: String,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotComparison {
    pub left: SavedSnapshotMetadata,
    pub right: SavedSnapshotMetadata,
    pub generated_at: TimestampMs,
    pub differences: Vec<SnapshotDiffEntry>,
    pub changed_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[derive(Default)]
pub struct ExportPrivacy {
    pub include_username: bool,
    pub include_hostname: bool,
    pub include_serial_numbers: bool,
    pub include_mac_addresses: bool,
    pub include_ip_addresses: bool,
    pub include_wifi_names: bool,
}

impl ExportPrivacy {
    pub fn all_included() -> Self {
        Self {
            include_username: true,
            include_hostname: true,
            include_serial_numbers: true,
            include_mac_addresses: true,
            include_ip_addresses: true,
            include_wifi_names: true,
        }
    }

    pub fn redaction_labels(&self) -> Vec<String> {
        let mut labels = Vec::new();
        if !self.include_username {
            labels.push("username".into());
        }
        if !self.include_hostname {
            labels.push("hostname".into());
        }
        if !self.include_serial_numbers {
            labels.push("serial numbers".into());
        }
        if !self.include_mac_addresses {
            labels.push("MAC addresses".into());
        }
        if !self.include_ip_addresses {
            labels.push("IP addresses".into());
        }
        if !self.include_wifi_names {
            labels.push("Wi-Fi names".into());
        }
        labels
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportFormat {
    Json,
    Csv,
    Html,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub format: ExportFormat,
    pub privacy: ExportPrivacy,
    /// Only used by CSV. Unknown sections are rejected.
    #[serde(default = "default_sections")]
    pub sections: Vec<String>,
}

fn default_sections() -> Vec<String> {
    vec!["system".into()]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPayload {
    pub filename: String,
    pub mime_type: String,
    pub contents: String,
    pub redactions_applied: Vec<String>,
    pub generated_at: TimestampMs,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RedactedSnapshot {
    pub snapshot: SystemSnapshot,
    pub privacy: SnapshotPrivacy,
    pub redactions_applied: Vec<String>,
}
