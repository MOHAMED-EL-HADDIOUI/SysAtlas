//! Shared, serializable value types used by every SysAtlas collector.
//!
//! The frontend consumes a single normalized model and never needs to know
//! which platform API produced a value. Values that cannot be measured are
//! represented by [`Metric::Unsupported`] rather than by fabricated defaults.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Marks where a value came from. Kept short and human readable.
pub type Source = String;

/// A value that may be available, unsupported, or blocked by permissions.
///
/// Serialized as `{ "status": "available", "value": ..., "source": ... }`
/// or `{ "status": "unsupported", "reason": ..., "requiresPermission": ... }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Metric<T> {
    Available {
        value: T,
        source: Source,
    },
    Unsupported {
        reason: String,
        #[serde(default)]
        requires_permission: bool,
    },
}

impl<T> Metric<T> {
    pub fn available(value: T, source: impl Into<Source>) -> Self {
        Self::Available {
            value,
            source: source.into(),
        }
    }

    pub fn unsupported(reason: impl Into<String>) -> Self {
        Self::Unsupported {
            reason: reason.into(),
            requires_permission: false,
        }
    }

    pub fn permission_required(reason: impl Into<String>) -> Self {
        Self::Unsupported {
            reason: reason.into(),
            requires_permission: true,
        }
    }

    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available { .. })
    }

    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Available { value, .. } => Some(value),
            Self::Unsupported { .. } => None,
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Metric<U> {
        match self {
            Self::Available { value, source } => Metric::Available {
                value: f(value),
                source,
            },
            Self::Unsupported {
                reason,
                requires_permission,
            } => Metric::Unsupported {
                reason,
                requires_permission,
            },
        }
    }

    pub fn source(&self) -> Option<&str> {
        match self {
            Self::Available { source, .. } => Some(source),
            Self::Unsupported { .. } => None,
        }
    }
}

/// Availability of a complete subsystem (for example SMART health).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CapabilityStatus {
    Supported,
    Partial,
    Unsupported,
    PermissionRestricted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub id: String,
    pub label: String,
    pub status: CapabilityStatus,
    pub detail: String,
    pub source: Source,
}

impl Capability {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        status: CapabilityStatus,
        detail: impl Into<String>,
        source: impl Into<Source>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            status,
            detail: detail.into(),
            source: source.into(),
        }
    }
}

/// Notes attached to a report section when data is incomplete.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataNotes {
    pub sources: Vec<Source>,
    pub limitations: Vec<String>,
}

impl DataNotes {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn source(mut self, source: impl Into<Source>) -> Self {
        self.sources.push(source.into());
        self
    }

    pub fn limitation(mut self, note: impl Into<String>) -> Self {
        self.limitations.push(note.into());
        self
    }
}

/// A free-form key/value pair used by exports and snapshot diffs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyValue {
    pub key: String,
    pub value: String,
}

/// Epoch milliseconds.
pub type TimestampMs = u64;

/// Chassis / machine form factor, when it can be determined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceType {
    Laptop,
    Desktop,
    Server,
    Tablet,
    VirtualMachine,
    Unknown,
}

/// The platform family, normalized for display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlatformFamily {
    Windows,
    Macos,
    Linux,
    Unknown,
}

impl PlatformFamily {
    pub fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Macos
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else {
            Self::Unknown
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Macos => "macOS",
            Self::Linux => "Linux",
            Self::Unknown => "Unknown",
        }
    }
}

/// Arbitrary, explicitly non-sensitive labels from a platform API.
pub type Labels = BTreeMap<String, String>;
