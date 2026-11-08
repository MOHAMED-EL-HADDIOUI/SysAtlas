//! Linux peripherals: DRM monitors (EDID), input devices, ALSA audio, USB,
//! cameras, Bluetooth adapters, and CUPS print queues.

use super::{read, util};
use crate::models::common::DataNotes;
use crate::models::system::{MonitorInfo, PeripheralDevice, PeripheralsInfo};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct InputDevice {
    pub name: String,
    pub handlers: Vec<String>,
    pub keys: bool,
    pub relative: bool,
    pub absolute: bool,
}

pub(crate) fn parse_input_devices(text: &str) -> Vec<InputDevice> {
    let mut devices = Vec::new();
    let mut block = BTreeMap::<String, String>::new();
    let mut flush = |block: &mut BTreeMap<String, String>| {
        if let Some(name) = block.get("Name").cloned() {
            let handlers = block
                .get("Handlers")
                .map(|value| value.split_whitespace().map(str::to_string).collect())
                .unwrap_or_default();
            devices.push(InputDevice {
                name,
                handlers,
                keys: block.contains_key("KEY"),
                relative: block.contains_key("REL"),
                absolute: block.contains_key("ABS"),
            });
        }
        block.clear();
    };
    for line in text.lines() {
        if line.trim().is_empty() {
            flush(&mut block);
            continue;
        }
        if let Some(name) = line.trim().strip_prefix("N: Name=") {
            block.insert("Name".into(), name.trim_matches('"').to_string());
        } else if let Some(handlers) = line.trim().strip_prefix("H: Handlers=") {
            block.insert("Handlers".into(), handlers.to_string());
        } else if line.trim().starts_with("B: KEY=") {
            block.insert("KEY".into(), "1".into());
        } else if line.trim().starts_with("B: REL=") {
            block.insert("REL".into(), "1".into());
        } else if line.trim().starts_with("B: ABS=") {
            block.insert("ABS".into(), "1".into());
        }
    }
    flush(&mut block);
    devices
}

pub(crate) fn parse_asound_cards(text: &str) -> Vec<(String, String)> {
    let mut cards = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let Some(bracket_start) = trimmed.find('[') else {
            continue;
        };
        let Some(bracket_end) = trimmed.find(']') else {
            continue;
        };
        if bracket_end <= bracket_start {
            continue;
        }
        let card = trimmed[bracket_start + 1..bracket_end].trim().to_string();
        let Some((_, rest)) = trimmed.split_once("]:") else {
            continue;
        };
        let rest = rest.trim();
        let (driver, name) = rest.split_once(" - ").unwrap_or(("", rest));
        let device_name = if name.trim().is_empty() {
            card
        } else {
            name.trim().to_string()
        };
        cards.push((device_name, driver.trim().to_string()));
    }
    cards
}

fn usb_class_name(class: &str) -> &'static str {
    match class.trim().trim_start_matches("0x") {
        "01" => "Audio",
        "02" => "Communications",
        "03" => "Human interface device",
        "06" => "Imaging",
        "07" => "Printer",
        "08" => "Mass storage",
        "09" => "Hub",
        "0e" => "Wireless",
        "ef" => "Miscellaneous / composite",
        _ => "USB device",
    }
}

fn usb_devices() -> Vec<PeripheralDevice> {
    let mut devices = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/bus/usb/devices") else {
        return devices;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.contains(':') {
            continue; // interface, not a device
        }
        let dir = entry.path();
        let vendor_id = read(dir.join("idVendor"));
        if vendor_id.as_deref() == Some("1d6b") {
            continue; // root hub / host controller
        }
        let product = read(dir.join("product"));
        let manufacturer = read(dir.join("manufacturer"));
        let product_id = read(dir.join("idProduct")).unwrap_or_else(|| "unknown".into());
        let class = read(dir.join("bDeviceClass")).unwrap_or_default();
        let display = product
            .clone()
            .or_else(|| manufacturer.clone())
            .unwrap_or_else(|| format!("USB device {product_id}"));
        devices.push(PeripheralDevice {
            id: format!("usb:{name}"),
            name: display,
            manufacturer,
            connection: Some("USB".into()),
            capabilities: vec![
                usb_class_name(&class).to_string(),
                format!(
                    "USB ID {}:{}",
                    vendor_id.unwrap_or_else(|| "----".into()),
                    product_id
                ),
            ],
            source: "Linux USB sysfs".into(),
        });
    }
    devices.sort_by(|a, b| a.name.cmp(&b.name));
    devices
}

fn input_devices() -> (Vec<PeripheralDevice>, Vec<PeripheralDevice>) {
    let mut keyboards = Vec::new();
    let mut pointing = Vec::new();
    let text = read("/proc/bus/input/devices").unwrap_or_default();
    for device in parse_input_devices(&text) {
        let is_keyboard = device.handlers.iter().any(|h| h.contains("kbd"));
        let is_pointer = device.handlers.iter().any(|h| h.contains("mouse")) || device.relative;
        if !is_keyboard && !is_pointer {
            continue;
        }
        let lower = device.name.to_ascii_lowercase();
        if lower.contains("power button")
            || lower.contains("video bus")
            || lower.contains("sleep button")
            || lower.contains("lid switch")
        {
            continue;
        }
        let mut capabilities = Vec::new();
        if device.keys {
            capabilities.push("Key input".into());
        }
        if device.relative {
            capabilities.push("Relative motion".into());
        }
        if device.absolute {
            capabilities.push("Absolute motion".into());
        }
        if capabilities.is_empty() {
            capabilities.push("Input device".into());
        }
        let periph = PeripheralDevice {
            id: format!("input:{}", device.name),
            name: device.name,
            manufacturer: None,
            connection: None,
            capabilities,
            source: "Linux /proc/bus/input/devices".into(),
        };
        if is_keyboard {
            keyboards.push(periph);
        } else if is_pointer {
            pointing.push(periph);
        }
    }
    keyboards.sort_by(|a, b| a.name.cmp(&b.name));
    pointing.sort_by(|a, b| a.name.cmp(&b.name));
    (keyboards, pointing)
}

fn audio_devices() -> Vec<PeripheralDevice> {
    let text = read("/proc/asound/cards").unwrap_or_default();
    parse_asound_cards(&text)
        .into_iter()
        .map(|(name, driver)| PeripheralDevice {
            id: format!("audio:{name}"),
            name,
            manufacturer: None,
            connection: Some("Internal / bus".into()),
            capabilities: if driver.is_empty() {
                vec!["Audio device".into()]
            } else {
                vec![format!("ALSA driver: {driver}")]
            },
            source: "Linux ALSA /proc/asound/cards".into(),
        })
        .collect()
}

fn cameras() -> Vec<PeripheralDevice> {
    let mut seen = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir("/sys/class/video4linux") else {
        return Vec::new();
    };
    for entry in entries.flatten() {
        let name = read(entry.path().join("name"))
            .unwrap_or_else(|| entry.file_name().to_string_lossy().to_string());
        let node = entry.file_name().to_string_lossy().to_string();
        let connection = std::fs::canonicalize(entry.path())
            .ok()
            .filter(|path| path.to_string_lossy().contains("/usb"))
            .map(|_| "USB".to_string());
        seen.entry(name.clone())
            .or_insert_with(|| PeripheralDevice {
                id: format!("camera:{node}"),
                name,
                manufacturer: None,
                connection,
                capabilities: vec!["Video capture".into()],
                source: "Linux video4linux sysfs".into(),
            });
    }
    seen.into_values().collect()
}

fn bluetooth_adapters() -> Vec<PeripheralDevice> {
    let mut adapters = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/class/bluetooth") else {
        return adapters;
    };
    for entry in entries.flatten() {
        let node = entry.file_name().to_string_lossy().to_string();
        let name = read(entry.path().join("device/name"))
            .unwrap_or_else(|| format!("Bluetooth adapter {node}"));
        adapters.push(PeripheralDevice {
            id: format!("bluetooth:{node}"),
            name,
            manufacturer: None,
            connection: Some("Bluetooth".into()),
            capabilities: vec!["Bluetooth controller".into()],
            source: "Linux Bluetooth sysfs".into(),
        });
    }
    adapters.sort_by(|a, b| a.name.cmp(&b.name));
    adapters
}

fn printers() -> Vec<PeripheralDevice> {
    if !util::command_exists("lpstat") {
        return Vec::new();
    }
    match util::run_command("lpstat", &["-e"], std::time::Duration::from_secs(2)) {
        Ok(output) if output.success => output
            .stdout
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|name| PeripheralDevice {
                id: format!("printer:{name}"),
                name: name.to_string(),
                manufacturer: None,
                connection: None,
                capabilities: vec!["CUPS print queue".into()],
                source: "CUPS lpstat".into(),
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn connection_for(connector: &str) -> Option<String> {
    let upper = connector.to_ascii_uppercase();
    if upper.starts_with("EDP") || upper.starts_with("LVDS") || upper.starts_with("DSI") {
        Some("Internal display".into())
    } else if upper.starts_with("HDMI") {
        Some("HDMI".into())
    } else if upper.starts_with("DP") {
        Some("DisplayPort".into())
    } else if upper.starts_with("DVI") {
        Some("DVI".into())
    } else if upper.starts_with("VGA") {
        Some("VGA".into())
    } else {
        Some(connector.to_string())
    }
}

fn monitors(include_serial_numbers: bool) -> Vec<MonitorInfo> {
    let mut monitors = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/class/drm") else {
        return monitors;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some((card, connector)) = name.split_once('-') else {
            continue;
        };
        if !card.starts_with("card") || card == "card" {
            continue;
        }
        if read(entry.path().join("status")).as_deref() != Some("connected") {
            continue;
        }
        let edid = std::fs::read(entry.path().join("edid")).ok();
        let parsed = edid.as_deref().and_then(util::edid::parse);
        let (manufacturer, model, resolution, refresh, inches, serial) = if let Some(info) = parsed
        {
            (
                info.manufacturer,
                info.model_name,
                match (info.preferred_width, info.preferred_height) {
                    (Some(w), Some(h)) => Some(format!("{w} × {h}")),
                    _ => None,
                },
                info.refresh_hz,
                info.size_inches,
                if include_serial_numbers {
                    info.serial_text
                } else {
                    None
                },
            )
        } else {
            (None, None, None, None, None, None)
        };
        monitors.push(MonitorInfo {
            id: format!("drm:{name}"),
            name: Some(connector.replace('-', " ")),
            manufacturer,
            model,
            serial_number: serial,
            resolution,
            refresh_rate_hz: refresh,
            size_inches: inches,
            connection: connection_for(connector),
            is_primary: None,
            source: "Linux DRM sysfs + EDID".into(),
        });
    }
    monitors.sort_by(|a, b| a.id.cmp(&b.id));
    monitors
}

pub fn details(include_serial_numbers: bool) -> PeripheralsInfo {
    let (keyboards, pointing_devices) = input_devices();
    let usb_devices = usb_devices();
    let audio_devices = audio_devices();
    let cameras = cameras();
    let bluetooth_adapters = bluetooth_adapters();
    let printer_devices = printers();
    let monitor_devices = monitors(include_serial_numbers);

    let mut notes = DataNotes::new().source("Linux sysfs, /proc, ALSA, CUPS");
    notes.limitations.push(
        "Linux does not expose a single cross-vendor device database. Peripheral names and capabilities come from kernel sysfs/ALSA/CUPS and may omit vendor marketing names."
            .into(),
    );
    if !util::command_exists("lpstat") {
        notes
            .limitations
            .push("CUPS (`lpstat`) is not installed; printer discovery is unavailable.".into());
    }
    if monitor_devices.is_empty() {
        notes.limitations.push(
            "No connected DRM display was reported. On headless systems and some remote sessions, display enumeration is unavailable."
                .into(),
        );
    }

    PeripheralsInfo {
        monitors: monitor_devices,
        keyboards,
        pointing_devices,
        audio_devices,
        cameras,
        usb_devices,
        bluetooth_adapters,
        printers: printer_devices,
        source: "Linux sysfs / proc / ALSA / CUPS".into(),
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_input_devices() {
        let text = r#"I: Bus=0011 Vendor=0001 Product=0001 Version=ab41
N: Name="AT Translated Set 2 keyboard"
H: Handlers=sysrq kbd event3 leds
B: PROP=0
B: EV=120013
B: KEY=402000000 3803078f800d001 feffffdfffefffff fffffffffffffffe

I: Bus=0011 Vendor=0002 Product=0007 Version=01b1
N: Name="SynPS/2 Synaptics TouchPad"
H: Handlers=mouse0 event5
B: EV=b
B: KEY=6420 0 0 0 0 0
B: ABS=260800000000003
"#;
        let devices = parse_input_devices(text);
        assert_eq!(devices.len(), 2);
        assert!(devices[0].handlers.contains(&"kbd".to_string()));
        assert_eq!(devices[1].name, "SynPS/2 Synaptics TouchPad");
        assert!(devices[1].relative || devices[1].absolute);
    }

    #[test]
    fn parses_alsa_cards() {
        let text = " 0 [PCH            ]: HDA-Intel - HDA Intel PCH\n                      HDA Intel PCH at 0x... irq 100\n 1 [HDMI           ]: HDA-Intel - HDA Intel HDMI\n                      HDA Intel HDMI at 0x... irq 101\n";
        let cards = parse_asound_cards(text);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].0, "HDA Intel PCH");
        assert_eq!(cards[0].1, "HDA-Intel");
        assert_eq!(cards[1].0, "HDA Intel HDMI");
    }

    #[test]
    fn maps_usb_classes() {
        assert_eq!(usb_class_name("0x03"), "Human interface device");
        assert_eq!(usb_class_name("08"), "Mass storage");
        assert_eq!(usb_class_name("ff"), "USB device");
    }
}
