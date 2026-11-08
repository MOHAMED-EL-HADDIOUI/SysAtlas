//! Linux motherboard, firmware, Secure Boot, and TPM information from
//! DMI sysfs, EFI variables, and sysfs.

use super::{clean_dmi, gpu::lspci_names, read};
use crate::models::common::DataNotes;
use crate::models::system::{BiosInfo, MotherboardInfo, TpmInfo};
use crate::models::Metric;
use std::path::Path;

fn dmi(name: &str) -> Option<String> {
    clean_dmi(read(format!("/sys/class/dmi/id/{name}")))
}

fn secure_boot() -> Metric<bool> {
    if !Path::new("/sys/firmware/efi").exists() {
        return Metric::unsupported(
            "The system does not expose EFI variables (legacy BIOS boot or virtualized firmware).",
        );
    }
    let Ok(entries) = std::fs::read_dir("/sys/firmware/efi/efivars") else {
        return Metric::permission_required(
            "EFI variables are not readable by this process; Secure Boot status cannot be determined without privileges.",
        );
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("SecureBoot-") {
            match std::fs::read(entry.path()) {
                Ok(bytes) => {
                    // efivar layout: 4-byte attributes followed by the value.
                    if let Some(value) = bytes.get(4) {
                        return Metric::available(*value == 1, "Linux EFI SecureBoot variable");
                    }
                    return Metric::unsupported(
                        "The Secure Boot EFI variable has an unexpected format.",
                    );
                }
                Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                    return Metric::permission_required(
                        "Reading the Secure Boot EFI variable requires privileges on this system.",
                    );
                }
                Err(_) => {
                    return Metric::unsupported(
                        "The Secure Boot EFI variable exists but could not be read.",
                    );
                }
            }
        }
    }
    Metric::unsupported("Firmware booted through EFI but did not expose a SecureBoot variable.")
}

fn tpm() -> TpmInfo {
    let version = read("/sys/class/tpm/tpm0/tpm_version_major")
        .or_else(|| {
            let caps = read("/sys/class/tpm/tpm0/caps")?;
            // "2.0" style capability dumps tend to start with the spec level.
            Some(caps.chars().take(3).collect())
        })
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let present =
        Path::new("/sys/class/tpm/tpm0").exists() || Path::new("/sys/class/tpm/tpmrm0").exists();
    if present {
        TpmInfo {
            present: Metric::available(true, "Linux /sys/class/tpm"),
            version,
            enabled: Some(true),
            source: "Linux TPM sysfs".into(),
            note: Some(
                "A TPM device is exposed by the kernel. Firmware-level enablement and ownership state are not queried."
                    .into(),
            ),
        }
    } else {
        TpmInfo {
            present: Metric::unsupported(
                "No TPM device is exposed at /sys/class/tpm. A firmware TPM may be disabled or the kernel module may not be loaded.",
            ),
            version: None,
            enabled: None,
            source: "Linux TPM sysfs".into(),
            note: Some("Absence of the sysfs device is not proof that no TPM hardware exists.".into()),
        }
    }
}

fn chipset() -> Option<String> {
    let map = lspci_names();
    let mut isa = None;
    let mut host = None;
    for (class, _vendor, device) in map.values() {
        if class.to_ascii_lowercase().contains("isa bridge") {
            isa = Some(device.clone());
        } else if class.to_ascii_lowercase().contains("host bridge") {
            host = Some(device.clone());
        }
    }
    isa.or(host)
}

pub fn details(include_serial_numbers: bool) -> MotherboardInfo {
    let mut notes = DataNotes::new()
        .source("Linux DMI sysfs")
        .source("Linux EFI vars / sysfs");
    if !util_has_lspci() {
        notes.limitations.push(
            "The optional `lspci` utility is not installed, so chipset details are unavailable."
                .into(),
        );
    }

    MotherboardInfo {
        manufacturer: dmi("board_vendor").or_else(|| dmi("sys_vendor")),
        product_name: dmi("product_name"),
        board_name: dmi("board_name"),
        board_manufacturer: dmi("board_vendor"),
        chipset: chipset(),
        bios: BiosInfo {
            vendor: dmi("bios_vendor"),
            version: dmi("bios_version"),
            release_date: dmi("bios_date"),
            secure_boot: secure_boot(),
            source: "Linux DMI sysfs + EFI variables".into(),
        },
        tpm: tpm(),
        serial_number: include_serial_numbers
            .then(|| dmi("product_serial"))
            .flatten(),
        uuid: include_serial_numbers
            .then(|| dmi("product_uuid"))
            .flatten(),
        source: "Linux DMI sysfs, EFI vars, sysfs TPM".into(),
        notes,
    }
}

fn util_has_lspci() -> bool {
    crate::util::command_exists("lspci")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secure_boot_is_never_guessed() {
        // This test asserts the parser has no fabricated fallback: on a
        // non-EFI environment it must be Unsupported, never Available(false).
        let metric = secure_boot();
        if !Path::new("/sys/firmware/efi").exists() {
            assert!(matches!(metric, Metric::Unsupported { .. }));
        }
    }
}
