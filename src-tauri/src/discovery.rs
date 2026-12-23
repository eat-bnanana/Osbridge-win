use super::{hello_packet, Settings, DISCOVERY_PORT, TRANSFER_PORT};
use if_addrs::{get_if_addrs, IfAddr, Ifv4Addr, Interface};
use serde_json::Value;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Adapter {
    Lan,
    Bridged,
    Ignore,
}

fn classify_name(name: &str) -> Adapter {
    let name = name.to_ascii_lowercase();
    // A Hyper-V external switch may be the only connection to the physical LAN.
    let bridged = name.contains("vethernet") || name.contains("hyper-v");
    if [
        "vpn",
        "wireguard",
        "wintun",
        "tailscale",
        "zerotier",
        "clash",
        "mihomo",
        "sing-box",
        "utun",
        "tunnel",
        "vmnet",
        "host-only",
        "docker",
        "wsl",
        "default switch",
        "默认交换机",
    ]
    .iter()
    .any(|tag| name.contains(tag))
        || name.starts_with("tun")
        || name.starts_with("tap")
        || (name.contains("virtual") && !bridged)
    {
        Adapter::Ignore
    } else if bridged {
        Adapter::Bridged
    } else {
        Adapter::Lan
    }
}

fn classify(interface: &Interface) -> Adapter {
    let kind = classify_name(&interface.name);
    #[cfg(windows)]
    if let Some(index) = interface.index.filter(|_| kind != Adapter::Ignore) {
        use windows_sys::Win32::NetworkManagement::{
            IpHelper::{
                GetIfEntry2, IF_TYPE_PPP, IF_TYPE_SOFTWARE_LOOPBACK, IF_TYPE_TUNNEL, MIB_IF_ROW2,
            },
            Ndis::IfOperStatusUp,
        };
        let mut row = MIB_IF_ROW2 {
            InterfaceIndex: index,
            ..Default::default()
        };
        // SAFETY: row is initialized with the adapter index and lasts for the entire call.
        if unsafe { GetIfEntry2(&mut row) } == 0 {
            if row.OperStatus != IfOperStatusUp
                || matches!(
                    row.Type,
                    IF_TYPE_PPP | IF_TYPE_TUNNEL | IF_TYPE_SOFTWARE_LOOPBACK
                )
            {
                return Adapter::Ignore;
            }
            let description = row
                .Description
                .split(|&c| c == 0)
                .next()
                .unwrap_or_default();
            let driver = classify_name(&String::from_utf16_lossy(description));
            if driver != Adapter::Lan {
                return driver;
            }
        }
    }
    kind
}

#[derive(Default)]
pub struct Networks {
    active: Vec<Ifv4Addr>,
    excluded: Vec<Ifv4Addr>,
}

impl Networks {
    pub fn detect() -> Self {
        let interfaces = get_if_addrs().unwrap_or_default();
        Self::select(interfaces.iter().filter_map(|interface| {
            let IfAddr::V4(address) = &interface.addr else {
                return None;
            };
            address
                .ip
                .is_private()
                .then(|| (classify(interface), address.clone()))
        }))
    }

    fn select(interfaces: impl Iterator<Item = (Adapter, Ifv4Addr)>) -> Self {
        let mut networks = Self::default();
        let mut bridged = Vec::new();
        for (kind, mut address) in interfaces {
            // Windows can list a host-only /32 before the actual on-link prefix.
            if (1..=32).contains(&address.prefixlen) {
                address.netmask = Ipv4Addr::from(u32::MAX << (32 - address.prefixlen));
                address.broadcast = Some(address.ip | !address.netmask);
            }
            match kind {
                Adapter::Lan => networks.active.push(address),
                Adapter::Ignore => networks.excluded.push(address),
                Adapter::Bridged => bridged.push(address),
            }
        }
        if networks.active.is_empty() {
            networks.active = bridged;
        } else {
            networks.excluded.extend(bridged);
        }
        networks
    }

    pub fn primary(&self) -> Ipv4Addr {
        self.active
            .first()
            .map(|a| a.ip)
            .unwrap_or(Ipv4Addr::LOCALHOST)
    }

    pub fn accepts(&self, source: IpAddr) -> bool {
        let IpAddr::V4(ip) = source else { return false };
        if ip.is_loopback() {
            return true;
        }
        let same_subnet =
            |addr: &Ifv4Addr| addr.prefixlen > 0 && (ip & addr.netmask) == (addr.ip & addr.netmask);
        ip.is_private()
            && !self.active.is_empty()
            && (self.active.iter().any(same_subnet) || !self.excluded.iter().any(same_subnet))
    }

    pub fn announce(&self, settings: &Settings) {
        // Bind per interface so even the limited broadcast avoids the default VPN route.
        for address in &self.active {
            let Ok(socket) = UdpSocket::bind((address.ip, 0)) else {
                continue;
            };
            let _ = socket.set_broadcast(true);
            let packet = hello_packet(settings, address.ip);
            let _ = socket.send_to(&packet, (Ipv4Addr::BROADCAST, DISCOVERY_PORT));
            if let Some(target) = address.broadcast {
                if address.prefixlen < 31 && target != Ipv4Addr::BROADCAST {
                    let _ = socket.send_to(&packet, (target, DISCOVERY_PORT));
                }
            }
        }
    }
}

pub fn transfer_port(value: Option<&Value>) -> u16 {
    value
        .and_then(|v| {
            if let Some(number) = v.as_u64() {
                u16::try_from(number).ok()
            } else {
                v.as_str()?.parse().ok()
            }
        })
        .filter(|&n| n != 0)
        .unwrap_or(TRANSFER_PORT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn address(ip: &str) -> Ifv4Addr {
        Ifv4Addr {
            ip: ip.parse().unwrap(),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            prefixlen: 24,
            broadcast: None,
        }
    }

    #[test]
    fn physical_lan_precedes_bridges_and_vpn_routes_are_excluded() {
        for name in [
            "OpenVPN",
            "TAP-Windows Adapter V9",
            "WireGuard Tunnel",
            "VMware VMnet8",
            "vEthernet (WSL)",
            "vEthernet (Default Switch)",
        ] {
            assert!(classify_name(name) == Adapter::Ignore);
        }
        let interfaces = [
            (
                classify_name("vEthernet (External)"),
                address("192.168.98.12"),
            ),
            (classify_name("Client VPN"), address("10.0.20.1")),
            (classify_name("Wi-Fi"), address("192.168.1.2")),
        ];
        let networks = Networks::select(interfaces.into_iter());
        assert_eq!(networks.primary(), Ipv4Addr::new(192, 168, 1, 2));
        assert!(networks.accepts("192.168.1.19".parse().unwrap()));
        assert!(networks.accepts("127.0.0.1".parse().unwrap()));
        for ip in [
            "10.0.20.3",
            "192.168.98.2",
            "169.254.7.2",
            "198.18.1.4",
            "8.8.8.8",
        ] {
            assert!(!networks.accepts(ip.parse().unwrap()));
        }
    }

    #[test]
    fn only_external_hyper_v_switch_is_still_usable() {
        let networks = Networks::select(
            [
                (
                    classify_name("vEthernet (Default Switch)"),
                    address("172.16.1.1"),
                ),
                (
                    classify_name("vEthernet (External)"),
                    address("192.168.0.2"),
                ),
            ]
            .into_iter(),
        );
        assert_eq!(networks.primary(), Ipv4Addr::new(192, 168, 0, 2));
    }

    #[test]
    fn subnet_broadcast_uses_on_link_prefix_instead_of_host_route() {
        let mut interface = address("10.0.37.22");
        interface.netmask = Ipv4Addr::BROADCAST;
        interface.broadcast = Some(interface.ip);
        interface.prefixlen = 20;
        let networks = Networks::select([(Adapter::Lan, interface)].into_iter());
        assert_eq!(
            networks.active[0].broadcast,
            Some(Ipv4Addr::new(10, 0, 47, 255))
        );
    }

    #[test]
    fn discovery_normalizes_invalid_ports_without_wrapping() {
        for value in [json!(0), json!("0"), json!(-1), json!(65537), Value::Null] {
            assert_eq!(transfer_port(Some(&value)), TRANSFER_PORT);
        }
        assert_eq!(transfer_port(Some(&json!("56789"))), 56789);
    }
}
