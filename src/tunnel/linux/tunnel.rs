//! Kernel WireGuard interface, nftables policy routing and routing lease.

mod setup;

use std::collections::HashSet;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wireguard_uapi::{DeviceInterface, WgSocket};

use super::super::linux_game_group::{GameGroup, GameProcess};
use super::super::linux_reconnect::WEB_AND_DNS_PORTS;
use super::super::TunnelHealth;
use super::health::gateway_ping_healthy;
use super::network_manager::NetworkManagerExclusion;
use super::tools::{policy_rule, run, run_with_input};

const TABLE: &str = "gameoptimizer";
const ROUTE_TABLE: &str = "51821";
const MARK: &str = "0x474f5054";
const OUTER_MARK: u32 = 0x474f5055;
const GAME_RULE: &str = "10000";
const PROBE_RULE: &str = "10001";
const OUTER_RULE: &str = "9999";

#[derive(Debug)]
pub(super) struct LinuxTunnel {
    interface: String,
    pub(super) endpoint: SocketAddrV4,
    gateway: Ipv4Addr,
    pub(super) games: GameGroup,
    pub(super) rebound: HashSet<GameProcess>,
    owns_table: bool,
    owns_link: bool,
    network_manager_exclusion: Option<NetworkManagerExclusion>,
    has_mark_rule: bool,
    has_outer_rule: bool,
    has_probe_rule: bool,
    started: Instant,
    last_probe: Option<Instant>,
    gateway_ping_worked: bool,
    first_gateway_ping_failure: Option<Instant>,
    pub(super) routing: bool,
}

impl LinuxTunnel {
    fn ruleset(&self) -> String {
        let interface = &self.interface;
        let endpoint = self.endpoint.ip();
        let cgroup = self.games.cgroup().to_string_lossy();
        let level = cgroup.split('/').count();
        let excluded_ports = WEB_AND_DNS_PORTS
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "create table ip {TABLE}\n\
             add set ip {TABLE} ready {{ type mark; flags timeout; }}\n\
             add chain ip {TABLE} output {{ type route hook output priority mangle; policy accept; }}\n\
             add chain ip {TABLE} game\n\
             add rule ip {TABLE} output meta mark @ready ip daddr != {{ {endpoint}, 0.0.0.0/8, 10.0.0.0/8, 127.0.0.0/8, 169.254.0.0/16, 172.16.0.0/12, 192.168.0.0/16, 224.0.0.0/3 }} meta l4proto {{ tcp, udp }} th dport != {{ {excluded_ports} }} socket cgroupv2 level {level} \"{cgroup}\" jump game\n\
             add rule ip {TABLE} game ct mark 0 ct state new ct status & confirmed == 0 ct mark set {MARK}\n\
             add rule ip {TABLE} game ct mark {MARK} meta mark set {MARK}\n\
             add chain ip {TABLE} postrouting {{ type nat hook postrouting priority srcnat; policy accept; }}\n\
             add rule ip {TABLE} postrouting oifname \"{interface}\" meta mark {MARK} masquerade\n",
        )
    }

    pub(super) fn tick(&mut self) -> Result<TunnelHealth, String> {
        let now = Instant::now();
        if self
            .last_probe
            .is_none_or(|last| now.duration_since(last) >= super::RETRY)
        {
            self.last_probe = Some(now);
            // Outbound traffic to the inner gateway initiates/retries a handshake.
            // Authentication is checked via WireGuard, even if ICMP replies are blocked.
            let probe = run(
                "ping",
                &[
                    "-n",
                    "-4",
                    "-I",
                    &self.interface,
                    "-c",
                    "1",
                    "-W",
                    "1",
                    &self.gateway.to_string(),
                ],
            );
            if probe.is_ok() {
                self.gateway_ping_worked = true;
                self.first_gateway_ping_failure = None;
            } else {
                self.first_gateway_ping_failure.get_or_insert(now);
            }
        }
        let device = WgSocket::connect()
            .map_err(|error| format!("Falha ao consultar WireGuard: {error}"))?
            .get_device(DeviceInterface::from_name(self.interface.as_str()))
            .map_err(|error| format!("Falha ao consultar o túnel: {error}"))?;
        let unix_now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let has_recent_handshake = device.peers.iter().any(|peer| {
            let timestamp = peer.last_handshake_time.as_secs();
            timestamp > 0 && unix_now.abs_diff(timestamp) < 180
        });
        let healthy = gateway_ping_healthy(
            has_recent_handshake,
            self.gateway_ping_worked,
            self.first_gateway_ping_failure,
            now,
        );
        if healthy || self.routing {
            // The kernel expires the diversion after eight seconds if the app stops refreshing it.
            let mut rules = format!("flush set ip {TABLE} ready\n");
            if healthy {
                rules.push_str(&format!(
                    "add element ip {TABLE} ready {{ 0 timeout 8s }}\n"
                ));
            }
            run_with_input("nft", &["-f", "-"], &rules)?;
        }
        self.routing = healthy;
        Ok(if healthy {
            TunnelHealth::Healthy
        } else if now.duration_since(self.started) < Duration::from_secs(15) {
            TunnelHealth::Connecting
        } else {
            TunnelHealth::Degraded
        })
    }
}

impl Drop for LinuxTunnel {
    fn drop(&mut self) {
        if self.owns_table {
            let _ = run("nft", &["delete", "table", "ip", TABLE]);
        }
        if self.has_probe_rule {
            let _ = policy_rule(
                "del",
                PROBE_RULE,
                &["oif", &self.interface, "lookup", ROUTE_TABLE],
            );
        }
        if self.has_mark_rule {
            let _ = policy_rule("del", GAME_RULE, &["fwmark", MARK, "lookup", ROUTE_TABLE]);
        }
        if self.has_outer_rule {
            let _ = policy_rule(
                "del",
                OUTER_RULE,
                &["fwmark", &OUTER_MARK.to_string(), "lookup", "main"],
            );
        }
        if self.owns_link {
            let _ = run("ip", &["link", "del", "dev", &self.interface]);
        }
    }
}
