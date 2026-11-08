//! SysAtlas core: local-first, cross-platform system information collection.
//!
//! The crate is UI-independent so it can be tested without a webview. The
//! Tauri layer in `src-tauri` only validates command inputs, schedules work
//! off the UI thread, and persists user-requested exports and snapshots.

pub mod collectors;
pub mod diagnostics;
pub mod export;
pub mod models;
pub mod monitor;
pub mod platform;
pub mod processes;
pub mod sensors;
pub mod snapshots;
pub mod util;

pub use collectors::{collect_snapshot, CollectionOptions};
pub use models::SystemSnapshot;
