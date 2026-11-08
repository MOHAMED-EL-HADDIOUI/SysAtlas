//! Small shared helpers. Deliberately dependency-light.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use wait_timeout::ChildExt;

const MAX_CAPTURE_BYTES: usize = 4 * 1024 * 1024;
const MAX_TEXT_FILE_BYTES: u64 = 4 * 1024 * 1024;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn system_time_ms(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn file_created_or_modified(path: impl AsRef<Path>) -> Option<u64> {
    let meta = fs::metadata(path.as_ref()).ok()?;
    meta.created()
        .or_else(|_| meta.modified())
        .ok()
        .map(system_time_ms)
}

/// Read a UTF-8 text file, rejecting unusually large inputs.
pub fn read_text_file(path: impl AsRef<Path>) -> Result<String, String> {
    let path = path.as_ref();
    let meta = fs::metadata(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if meta.len() > MAX_TEXT_FILE_BYTES {
        return Err(format!(
            "{} is larger than the safe read limit",
            path.display()
        ));
    }
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if bytes.contains(&0) {
        // Sysfs binary attributes (efivars, DMI tables) are handled separately.
        return Err(format!("{} contains binary data", path.display()));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn read_trimmed(path: impl AsRef<Path>) -> Option<String> {
    let text = read_text_file(path).ok()?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn read_string(path: impl AsRef<Path>) -> Option<String> {
    read_trimmed(path)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub success: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error("{program} is not installed or not on PATH")]
    NotFound { program: String },
    #[error("{program} took longer than {} ms", timeout.as_millis())]
    Timeout { program: String, timeout: Duration },
    #[error("{program} could not be started: {message}")]
    Io { program: String, message: String },
}

fn capture(mut reader: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = reader
            .by_ref()
            .take(MAX_CAPTURE_BYTES as u64)
            .read_to_end(&mut buffer);
        buffer
    })
}

/// Run a fixed, programmatically-defined command. Callers must never pass
/// user-controlled strings as arguments. No shell is involved.
pub fn run_command(
    program: &str,
    args: &[&str],
    timeout: Duration,
) -> Result<CommandOutput, CommandError> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                CommandError::NotFound {
                    program: program.to_string(),
                }
            } else {
                CommandError::Io {
                    program: program.to_string(),
                    message: e.to_string(),
                }
            }
        })?;

    let stdout = child.stdout.take().map(capture);
    let stderr = child.stderr.take().map(capture);

    let status = match child.wait_timeout(timeout).map_err(|e| CommandError::Io {
        program: program.to_string(),
        message: e.to_string(),
    })? {
        Some(status) => status,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CommandError::Timeout {
                program: program.to_string(),
                timeout,
            });
        }
    };

    let stdout = stdout
        .and_then(|handle| handle.join().ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    let stderr = stderr
        .and_then(|handle| handle.join().ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();

    Ok(CommandOutput {
        success: status.success(),
        code: status.code(),
        stdout,
        stderr,
    })
}

pub fn command_exists(program: &str) -> bool {
    #[cfg(windows)]
    {
        run_command("where", &[program], Duration::from_secs(2))
            .map(|out| out.success)
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        // `command -v` is a shell builtin, so check likely PATH entries instead
        // to avoid invoking a shell.
        std::env::var_os("PATH")
            .map(|paths| {
                std::env::split_paths(&paths).any(|dir| {
                    let candidate = dir.join(program);
                    candidate.is_file()
                        || cfg!(windows) && dir.join(format!("{program}.exe")).is_file()
                })
            })
            .unwrap_or(false)
    }
}

pub fn parse_number<T: std::str::FromStr>(value: &str) -> Option<T> {
    value.trim().replace(',', "").parse().ok()
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes == 0 {
        return "0 B".to_string();
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn format_duration(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

pub fn percent(part: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        ((part as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
    }
}

/// Convert days since 1970-01-01 back into a civil date.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
}

/// Human-readable UTC timestamp for reports and diagnostics.
pub fn format_epoch_utc(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let days = (total_seconds / 86_400) as i64;
    let seconds_of_day = total_seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        seconds_of_day / 3600,
        (seconds_of_day % 3600) / 60,
        seconds_of_day % 60
    )
}

/// Compact UTC timestamp safe for filenames.
pub fn timestamp_for_filename(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let days = (total_seconds / 86_400) as i64;
    let seconds_of_day = total_seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        seconds_of_day / 3600,
        (seconds_of_day % 3600) / 60,
        seconds_of_day % 60
    )
}

pub fn round1(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

/// Normalize architectures into names a person recognizes while preserving
/// the underlying value in the second tuple element.
pub fn normalize_arch(raw: &str) -> String {
    match raw.to_ascii_lowercase().as_str() {
        "x86_64" | "amd64" | "x64" => "x64".to_string(),
        "aarch64" | "arm64" => "ARM64".to_string(),
        "x86" | "i386" | "i686" => "x86".to_string(),
        "arm" | "armv7l" => "ARM".to_string(),
        other => other.to_string(),
    }
}

/// Parse common vendor size strings ("8 GB", "4096 MB", "1.5 TB").
pub fn parse_size_string(raw: &str) -> Option<u64> {
    let cleaned = raw.trim().replace(',', ".");
    let mut parts = cleaned.split_whitespace();
    let value: f64 = parts.next()?.parse().ok()?;
    let unit = parts.next().unwrap_or("B").to_ascii_lowercase();
    let multiplier = match unit.trim_end_matches('b') {
        "k" | "kb" | "kib" => 1024_f64,
        "m" | "mb" | "mib" => 1024_f64.powi(2),
        "g" | "gb" | "gib" => 1024_f64.powi(3),
        "t" | "tb" | "tib" => 1024_f64.powi(4),
        _ => 1.0,
    };
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    Some((value * multiplier).round() as u64)
}

pub fn sanitize_label(label: &str, max_chars: usize) -> String {
    let cleaned: String = label
        .chars()
        .filter(|c| !c.is_control() && *c != '/' && *c != '\\')
        .take(max_chars)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "System snapshot".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Parse a WMI CIM datetime, e.g. `20240115123045.000000-480`.
pub fn parse_wmi_datetime(raw: &str) -> Option<u64> {
    let raw = raw.trim();
    if raw.len() < 14 || !raw.as_bytes()[..14].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let year: i64 = raw.get(0..4)?.parse().ok()?;
    let month: u32 = raw.get(4..6)?.parse().ok()?;
    let day: u32 = raw.get(6..8)?.parse().ok()?;
    let hour: u32 = raw.get(8..10)?.parse().ok()?;
    let minute: u32 = raw.get(10..12)?.parse().ok()?;
    let second: u32 = raw.get(12..14)?.parse().ok()?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let offset_minutes = raw
        .get(21..)
        .and_then(|rest| {
            let rest = rest.trim();
            let sign = rest.chars().next()?;
            if sign != '+' && sign != '-' {
                return None;
            }
            let digits: String = rest[1..].chars().take(4).collect();
            let minutes: i64 = digits.parse().ok()?;
            let hours = minutes / 60;
            let mins = minutes % 60;
            let total = hours * 60 + mins;
            Some(if sign == '+' { -total } else { total })
        })
        .unwrap_or(0);

    let days = days_from_civil(year, month, day);
    let seconds = days * 86_400
        + i64::from(hour) * 3_600
        + i64::from(minute) * 60
        + i64::from(second)
        + offset_minutes * 60;
    if seconds < 0 {
        None
    } else {
        Some(seconds as u64 * 1_000)
    }
}

/// Convert a civil date to days since 1970-01-01 (Howard Hinnant's algorithm).
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let month = i64::from(month);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parse an ISO date (`2024-01-15`) into epoch milliseconds at UTC midnight.
pub fn parse_iso_date(raw: &str) -> Option<u64> {
    let mut parts = raw.trim().split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    let days = days_from_civil(year, month, day);
    if days < 0 {
        None
    } else {
        Some(days as u64 * 86_400_000)
    }
}

/// A conservative EDID 1.x parser used for monitor names and native modes.
pub mod edid {
    #[derive(Debug, Clone, PartialEq)]
    pub struct EdidInfo {
        pub manufacturer: Option<String>,
        pub product_code: Option<u16>,
        pub year: Option<u16>,
        pub model_name: Option<String>,
        pub serial_text: Option<String>,
        pub preferred_width: Option<u32>,
        pub preferred_height: Option<u32>,
        pub refresh_hz: Option<f64>,
        pub size_inches: Option<f64>,
    }

    fn manufacturer(bytes: &[u8]) -> Option<String> {
        if bytes.len() < 10 {
            return None;
        }
        let value = u16::from_be_bytes([bytes[8], bytes[9]]);
        let letters = [
            ((value >> 10) & 0x1f) as u8,
            ((value >> 5) & 0x1f) as u8,
            (value & 0x1f) as u8,
        ];
        if letters.iter().any(|&b| !(1..=26).contains(&b)) {
            return None;
        }
        Some(
            letters
                .iter()
                .map(|&b| (b + b'A' - 1) as char)
                .collect::<String>(),
        )
    }

    fn descriptor_text(block: &[u8]) -> Option<String> {
        let text: String = block
            .iter()
            .map(|&b| {
                if b.is_ascii_graphic() || b == b' ' {
                    b as char
                } else {
                    ' '
                }
            })
            .collect();
        let trimmed = text.trim().trim_end_matches(' ').trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }

    pub fn parse(bytes: &[u8]) -> Option<EdidInfo> {
        if bytes.len() < 128 || bytes[0..8] != [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00] {
            return None;
        }
        let manufacturer = manufacturer(bytes);
        let product_code = Some(u16::from_le_bytes([bytes[10], bytes[11]]));
        let week = bytes[16];
        let year = 1990 + u16::from(bytes[17]);
        let year = if year >= 1990 { Some(year) } else { None };
        let _ = week;

        let mut model_name = None;
        let mut serial_text = None;
        let mut preferred_width = None;
        let mut preferred_height = None;
        let mut refresh_hz = None;
        let mut size_inches = None;

        for start in [54usize, 72, 90, 108] {
            if start + 18 > bytes.len() {
                break;
            }
            let block = &bytes[start..start + 18];
            if block[0] == 0 && block[1] == 0 && block[2] == 0 {
                match block[3] {
                    0xfc => model_name = descriptor_text(&block[5..18]),
                    0xff => serial_text = descriptor_text(&block[5..18]),
                    _ => {}
                }
                continue;
            }
            if preferred_width.is_some() {
                continue;
            }
            let pixel_clock_10khz = u32::from(u16::from_le_bytes([block[0], block[1]])) * 10;
            if pixel_clock_10khz == 0 {
                continue;
            }
            let h_active = (u32::from(block[4] >> 4) << 8) | u32::from(block[2]);
            let h_blank = (u32::from(block[4] & 0x0f) << 8) | u32::from(block[3]);
            let v_active = (u32::from(block[7] >> 4) << 8) | u32::from(block[5]);
            let v_blank = (u32::from(block[7] & 0x0f) << 8) | u32::from(block[6]);
            let width_mm = (u32::from(block[12] >> 4) << 8) | u32::from(block[13]);
            let height_mm = (u32::from(block[12] & 0x0f) << 8) | u32::from(block[14]);
            let horizontal = h_active + h_blank;
            let vertical = v_active + v_blank;
            if horizontal == 0 || vertical == 0 {
                continue;
            }
            preferred_width = Some(h_active);
            preferred_height = Some(v_active);
            let refresh =
                (pixel_clock_10khz as f64 * 1000.0) / (horizontal as f64 * vertical as f64);
            if (20.0..=360.0).contains(&refresh) {
                refresh_hz = Some((refresh * 10.0).round() / 10.0);
            }
            if width_mm > 0 && height_mm > 0 {
                let diagonal = ((width_mm * width_mm + height_mm * height_mm) as f64).sqrt();
                size_inches = Some((diagonal / 25.4 * 10.0).round() / 10.0);
            }
        }

        Some(EdidInfo {
            manufacturer,
            product_code,
            year,
            model_name,
            serial_text,
            preferred_width,
            preferred_height,
            refresh_hz,
            size_inches,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(16 * 1024 * 1024 * 1024), "16.0 GiB");
    }

    #[test]
    fn parses_vendor_sizes() {
        assert_eq!(parse_size_string("8 GB"), Some(8 * 1024 * 1024 * 1024));
        assert_eq!(parse_size_string("512 MB"), Some(512 * 1024 * 1024));
        assert_eq!(parse_size_string("1.5 TB"), Some(1_649_267_441_664));
        assert_eq!(parse_size_string("nope"), None);
    }

    #[test]
    fn parses_wmi_datetime_with_offset() {
        let parsed = parse_wmi_datetime("20240115123045.000000-480").unwrap();
        // 12:30:45 at UTC-08:00 is 20:30:45 UTC.
        let expected = (days_from_civil(2024, 1, 15) * 86_400 + 20 * 3600 + 30 * 60 + 45) * 1000;
        assert_eq!(parsed, expected as u64);
    }

    #[test]
    fn rejects_invalid_wmi_datetime() {
        assert_eq!(parse_wmi_datetime("20241399999999.000000+000"), None);
        assert_eq!(parse_wmi_datetime("not a date"), None);
    }

    #[test]
    fn parses_iso_dates() {
        assert_eq!(parse_iso_date("1970-01-02"), Some(86_400_000));
        assert_eq!(parse_iso_date("2024-01-15"), Some(1_705_276_800_000));
    }

    #[test]
    fn normalizes_architecture() {
        assert_eq!(normalize_arch("x86_64"), "x64");
        assert_eq!(normalize_arch("aarch64"), "ARM64");
        assert_eq!(normalize_arch("riscv64"), "riscv64");
    }

    #[test]
    fn clamps_percentages() {
        assert_eq!(percent(5, 10), 50.0);
        assert_eq!(percent(20, 10), 100.0);
        assert_eq!(percent(1, 0), 0.0);
    }

    #[test]
    fn sanitizes_snapshot_labels() {
        assert_eq!(
            sanitize_label("  Before\u{0} upgrade  ", 40),
            "Before upgrade"
        );
        assert_eq!(sanitize_label("////", 40), "System snapshot");
        assert_eq!(sanitize_label(&"x".repeat(80), 10).len(), 10);
    }

    #[test]
    fn parses_edid_monitor_descriptor() {
        let mut bytes = vec![0u8; 128];
        bytes[0..8].copy_from_slice(&[0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00]);
        // Manufacturer "ACM" (Acer), product 0x1234, week 1, year 2024.
        let mfg: u16 = (1 << 10) | (3 << 5) | 13;
        bytes[8..10].copy_from_slice(&mfg.to_be_bytes());
        bytes[10..12].copy_from_slice(&0x1234u16.to_le_bytes());
        bytes[16] = 1;
        bytes[17] = 34;
        // Preferred 1920x1080 @ 60 Hz, 527x296 mm.
        let pixel_clock: u16 = (148_500u32 / 10) as u16;
        bytes[54..56].copy_from_slice(&pixel_clock.to_le_bytes());
        bytes[56] = (1920u32 & 0xff) as u8;
        bytes[57] = (280u32 & 0xff) as u8;
        bytes[58] = ((1920 >> 8) as u8 & 0x0f) << 4 | ((280 >> 8) as u8 & 0x0f);
        bytes[59] = (1080u32 & 0xff) as u8;
        bytes[60] = (45u32 & 0xff) as u8;
        bytes[61] = (((1080 >> 8) as u8 & 0x0f) << 4) | ((45 >> 8) as u8 & 0x0f);
        // Descriptor bytes 12-14 (absolute 66-68): image size in mm, high nibbles shared.
        bytes[66] = ((((527u16 >> 8) & 0x0f) << 4) | ((296u16 >> 8) & 0x0f)) as u8;
        bytes[67] = (527u32 & 0xff) as u8;
        bytes[68] = (296u32 & 0xff) as u8;
        // Monitor name descriptor.
        bytes[72..77].copy_from_slice(&[0, 0, 0, 0xfc, 0]);
        bytes[77..87].copy_from_slice(b"Acer 27\"X\n");

        let info = edid::parse(&bytes).expect("valid edid");
        assert_eq!(info.manufacturer.as_deref(), Some("ACM"));
        assert_eq!(info.model_name.as_deref(), Some("Acer 27\"X"));
        assert_eq!(info.preferred_width, Some(1920));
        assert_eq!(info.preferred_height, Some(1080));
        assert!((info.refresh_hz.unwrap() - 60.0).abs() < 0.2);
        assert!(info.size_inches.unwrap() > 23.0);
    }
}
