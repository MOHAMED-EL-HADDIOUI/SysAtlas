//! Linux network inventory. Addresses and counters come from the OS;
//! gateway and DNS are read from local configuration; Wi-Fi names are only
//! read for the currently connected network (no scanning).

use super::read;
use crate::models::common::DataNotes;
use crate::models::system::{LinkStatus, NetworkInfo, NetworkInterface, NetworkKind};
use crate::models::Metric;
use crate::util::{command_exists, run_command};
use std::collections::BTreeMap;
use std::net::IpAddr;
use std::time::Duration;
use sysinfo::{InterfaceOperationalState, Networks};

pub(crate) fn parse_default_route(text: &str) -> Option<(String, String)> {
    for line in text.lines().skip(1) {
        let mut fields = line.split_whitespace();
        let interface = fields.next()?.to_string();
        let destination = fields.next()?;
        let gateway_hex = fields.next()?;
        if destination == "00000000" {
            if let Some(gateway) = hex_le_ipv4(gateway_hex) {
                return Some((interface, gateway));
            }
        }
    }
    None
}

pub(crate) fn hex_le_ipv4(value: &str) -> Option<String> {
    let number = u32::from_str_radix(value.trim(), 16).ok()?;
    let bytes = number.to_le_bytes();
    Some(format!(
        "{}.{}.{}.{}",
        bytes[0], bytes[1], bytes[2], bytes[3]
    ))
}

pub(crate) fn parse_resolv_conf(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with('#') || line.starts_with(';') {
                return None;
            }
            let mut parts = line.split_whitespace();
            if parts.next()? == "nameserver" {
                let ip = parts.next()?;
                ip.parse::<IpAddr>().ok().map(|v| v.to_string())
            } else {
                None
            }
        })
        .collect()
}

pub(crate) fn parse_iw_link(text: &str) -> (Option<String>, Option<f32>) {
    let mut ssid = None;
    let mut signal = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("SSID:") {
            let value = value.trim();
            if !value.is_empty() && !value.eq_ignore_ascii_case("hidden") {
                let printable: String = value.chars().take_while(|c| !c.is_control()).collect();
                if !printable.trim().is_empty() {
                    ssid = Some(printable);
                }
            }
        }
        if let Some(value) = line.strip_prefix("signal:") {
            let Ok(dbm) = value.trim().trim_end_matches("dBm").trim().parse::<f32>() else {
                continue;
            };
            // Common link-quality approximation: 2 dB above -100 dBm per percent.
            signal = Some(((dbm + 100.0) * 2.0).clamp(0.0, 100.0));
        }
    }
    (ssid, signal)
}

fn wifi_details(name: &str) -> (Metric<String>, Metric<f32>) {
    if command_exists("iw") {
        if let Ok(output) = run_command("iw", &["dev", name, "link"], Duration::from_secs(2)) {
            let (ssid, signal) = parse_iw_link(&output.stdout);
            let ssid_metric = ssid
                .map(|ssid| Metric::available(ssid, "iw (current connection only)"))
                .unwrap_or_else(|| {
                    Metric::unsupported(
                        "Not connected to a wireless network, or the SSID is hidden from this process.",
                    )
                });
            let signal_metric = signal
                .map(|value| Metric::available(value, "iw link quality"))
                .unwrap_or_else(|| {
                    Metric::unsupported("The wireless driver did not expose signal strength.")
                });
            return (ssid_metric, signal_metric);
        }
    }
    if command_exists("iwgetid") {
        if let Ok(output) = run_command("iwgetid", &["-r", name], Duration::from_secs(2)) {
            let ssid = output.stdout.trim();
            if output.success && !ssid.is_empty() {
                return (
                    Metric::available(ssid.to_string(), "iwgetid (current connection only)"),
                    Metric::unsupported(
                        "Signal strength requires the optional `iw` utility on this system.",
                    ),
                );
            }
        }
    }
    (
        Metric::unsupported(
            "SSID access requires the optional `iw` or `iwgetid` utility. SysAtlas never scans wireless networks.",
        ),
        Metric::unsupported(
            "Signal strength is not exposed by the available wireless interface.",
        ),
    )
}

fn kind_for(name: &str) -> NetworkKind {
    if name == "lo" {
        return NetworkKind::Loopback;
    }
    let wireless = std::path::Path::new("/sys/class/net")
        .join(name)
        .join("wireless")
        .exists();
    let lower = name.to_ascii_lowercase();
    if wireless || lower.starts_with("wl") || lower.starts_with("wlan") {
        return NetworkKind::Wifi;
    }
    if lower.starts_with("wg")
        || lower.starts_with("tun")
        || lower.starts_with("tap")
        || lower.starts_with("ipsec")
        || lower.starts_with("ppp")
    {
        return NetworkKind::Vpn;
    }
    if lower.starts_with("docker")
        || lower.starts_with("veth")
        || lower.starts_with("virbr")
        || lower.starts_with("br-")
        || lower.starts_with("podman")
        || lower.starts_with("cni")
        || lower.starts_with("flannel")
    {
        return NetworkKind::Virtual;
    }
    if lower.starts_with("en")
        || lower.starts_with("eth")
        || lower.starts_with("eno")
        || lower.starts_with("ens")
        || lower.starts_with("enp")
    {
        return NetworkKind::Ethernet;
    }
    if lower.starts_with("bnep") || lower.starts_with("bt") {
        return NetworkKind::Bluetooth;
    }
    NetworkKind::Other
}

fn status_for(state: InterfaceOperationalState) -> LinkStatus {
    match state {
        InterfaceOperationalState::Up => LinkStatus::Up,
        InterfaceOperationalState::Down
        | InterfaceOperationalState::Testing
        | InterfaceOperationalState::Dormant
        | InterfaceOperationalState::LowerLayerDown
        | InterfaceOperationalState::NotPresent => LinkStatus::Down,
        _ => LinkStatus::Unknown,
    }
}

fn read_gateway_and_dns() -> ((Option<String>, String), Vec<String>) {
    let route = read("/proc/net/route").unwrap_or_default();
    let default = parse_default_route(&route);
    let dns = read("/etc/resolv.conf")
        .map(|text| parse_resolv_conf(&text))
        .unwrap_or_default();
    match default {
        Some((interface, gateway)) => ((Some(interface), gateway), dns),
        None => ((None, String::new()), dns),
    }
}

pub fn details() -> NetworkInfo {
    let mut notes = DataNotes::new()
        .source("sysinfo network counters")
        .source("/proc/net/route")
        .source("/etc/resolv.conf");
    notes.limitations.push(
        "Network identifiers (IP, MAC, Wi-Fi, DNS) are displayed locally and are redacted by default in reports."
            .into(),
    );

    let ((default_interface, gateway), dns) = read_gateway_and_dns();
    if dns.iter().any(|ip| ip == "127.0.0.53") {
        notes.limitations.push(
            "DNS is managed by systemd-resolved; /etc/resolv.conf exposes only the local stub 127.0.0.53, so upstream resolvers are not listed. SysAtlas does not run privileged resolver commands."
                .into(),
        );
    }

    let mut interfaces = Vec::new();
    let mut total_rx = 0u64;
    let mut total_tx = 0u64;
    let mut by_interface: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let networks = Networks::new_with_refreshed_list();
    if let Ok(networks) = networks {
        for (name, data) in &networks {
            let name = name.to_string_lossy().to_string();
            let kind = kind_for(&name);
            let is_default = default_interface.as_deref() == Some(name.as_str());
            let mut ipv4 = Vec::new();
            let mut ipv6 = Vec::new();
            for network in data.ip_networks() {
                match network.addr {
                    IpAddr::V4(_) => ipv4.push(network.to_string()),
                    IpAddr::V6(addr) => {
                        // Link-local addresses are noisy but real; keep them.
                        if !addr.is_unspecified() {
                            ipv6.push(network.to_string());
                        }
                    }
                }
            }
            ipv4.sort();
            ipv6.sort();
            let mac = data.mac_address().to_string();
            let mac =
                if mac.is_empty() || mac == "00:00:00:00:00:00" || mac == "00:00:00:00:00:00:00:00"
                {
                    None
                } else {
                    Some(mac)
                };
            let speed = data
                .transmit_link_speed()
                .or(data.receive_link_speed())
                .map(|bits| bits / 1_000_000)
                .filter(|mbps| *mbps > 0);
            let (ssid, signal) = if kind == NetworkKind::Wifi {
                wifi_details(&name)
            } else {
                (
                    Metric::unsupported("Not a wireless interface."),
                    Metric::unsupported("Not a wireless interface."),
                )
            };
            let rx = data.total_received();
            let tx = data.total_transmitted();
            by_interface.insert(name.clone(), (rx, tx));
            total_rx += rx;
            total_tx += tx;
            interfaces.push(NetworkInterface {
                name: name.clone(),
                display_name: Some(name.clone()),
                kind,
                status: status_for(data.operational_state()),
                is_default,
                mac_address: mac,
                ipv4_addresses: ipv4,
                ipv6_addresses: ipv6,
                speed_mbps: speed,
                mtu: Some(data.mtu()),
                received_bytes_total: rx,
                transmitted_bytes_total: tx,
                ssid,
                signal_strength_percent: signal,
                gateway: is_default
                    .then(|| gateway.clone())
                    .filter(|g| !g.is_empty()),
                dns_servers: if is_default { dns.clone() } else { Vec::new() },
                source: "sysinfo network counters + Linux sysfs".into(),
            });
        }
    } else {
        notes
            .limitations
            .push("The OS network interface list could not be enumerated.".into());
    }

    // Add interfaces known to the kernel even if sysinfo did not report data.
    if let Ok(entries) = std::fs::read_dir("/sys/class/net") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !interfaces.iter().any(|i| i.name == name) {
                let kind = kind_for(&name);
                interfaces.push(NetworkInterface {
                    name: name.clone(),
                    display_name: Some(name),
                    kind,
                    status: LinkStatus::Unknown,
                    is_default: false,
                    mac_address: read(entry.path().join("address")),
                    ipv4_addresses: Vec::new(),
                    ipv6_addresses: Vec::new(),
                    speed_mbps: None,
                    mtu: read(entry.path().join("mtu")).and_then(|v| v.parse().ok()),
                    received_bytes_total: 0,
                    transmitted_bytes_total: 0,
                    ssid: Metric::unsupported("No wireless data available."),
                    signal_strength_percent: Metric::unsupported("No wireless data available."),
                    gateway: None,
                    dns_servers: Vec::new(),
                    source: "Linux /sys/class/net".into(),
                });
            }
        }
    }

    interfaces.sort_by(|a, b| {
        let rank = |i: &NetworkInterface| match i.kind {
            NetworkKind::Ethernet => 0,
            NetworkKind::Wifi => 1,
            NetworkKind::Vpn => 2,
            NetworkKind::Other => 3,
            NetworkKind::Bluetooth => 4,
            NetworkKind::Virtual => 5,
            NetworkKind::Loopback => 6,
            NetworkKind::Unknown => 7,
        };
        rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name))
    });

    NetworkInfo {
        interfaces,
        received_bytes_total: total_rx,
        transmitted_bytes_total: total_tx,
        default_gateway: (!gateway.is_empty()).then_some(gateway),
        dns_servers: dns,
        source: "Linux /sys/class/net, /proc/net/route, /etc/resolv.conf".into(),
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_route() {
        let text = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\neth0\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\neth0\t0000A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0\n";
        let route = parse_default_route(text).unwrap();
        assert_eq!(route.0, "eth0");
        assert_eq!(route.1, "192.168.1.1");
    }

    #[test]
    fn converts_little_endian_gateway() {
        assert_eq!(hex_le_ipv4("0101A8C0").as_deref(), Some("192.168.1.1"));
        assert_eq!(hex_le_ipv4("00000000").as_deref(), Some("0.0.0.0"));
    }

    #[test]
    fn parses_dns_servers() {
        let dns = parse_resolv_conf(
            "# comment\nnameserver 1.1.1.1\nnameserver 8.8.8.8 # x\nsearch lan\n",
        );
        assert_eq!(dns, vec!["1.1.1.1", "8.8.8.8"]);
    }

    #[test]
    fn parses_iw_link_information() {
        let (ssid, signal) = parse_iw_link(
            "Connected to aa:bb:cc:dd:ee:ff (on wlan0)\n\tSSID: Home Network\n\tfreq: 5180\n\tsignal: -55 dBm\n\ttx bitrate: 866.7 MBit/s\n",
        );
        assert_eq!(ssid.as_deref(), Some("Home Network"));
        assert_eq!(signal, Some(90.0));
    }

    #[test]
    fn classifies_common_interfaces() {
        assert_eq!(kind_for("lo"), NetworkKind::Loopback);
        assert_eq!(kind_for("enp3s0"), NetworkKind::Ethernet);
        assert_eq!(kind_for("wlan0"), NetworkKind::Wifi);
        assert_eq!(kind_for("wg0"), NetworkKind::Vpn);
        assert_eq!(kind_for("docker0"), NetworkKind::Virtual);
    }
}
