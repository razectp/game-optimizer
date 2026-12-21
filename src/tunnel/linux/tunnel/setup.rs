//! Privileged setup of the WireGuard interface and policy-routing rules.

use std::collections::HashSet;
use std::env;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::time::Instant;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use wireguard_uapi::{set, WgSocket};

use crate::tunnel::linux_game_group::GameGroup;
use crate::tunnel::WireGuardConfig;

use super::super::network_manager::NetworkManagerExclusion;
use super::super::tools::{policy_rule, run, run_with_input};
use super::{LinuxTunnel, GAME_RULE, MARK, OUTER_MARK, OUTER_RULE, PROBE_RULE, ROUTE_TABLE};

impl LinuxTunnel {
    pub(in crate::tunnel::linux) fn start(config: &WireGuardConfig) -> Result<Self, String> {
        config.validate()?;
        let uid = env::var("PKEXEC_UID")
            .or_else(|_| env::var("SUDO_UID"))
            .ok()
            .and_then(|value| value.parse().ok())
            .filter(|uid: &u32| *uid != 0)
            .ok_or("Não foi possível identificar a sessão de usuário que autorizou o túnel.")?;
        let interface = config.interface_name.trim();
        if interface.is_empty()
            || interface.len() > 15
            || !interface
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        {
            return Err("Nome de interface WireGuard inválido no Linux (até 15 letras, dígitos, '_' ou '-').".into());
        }
        let address: Ipv4Addr = config
            .tunnel_ip
            .trim()
            .parse()
            .map_err(|_| "Endereço IPv4 do cliente WireGuard inválido.")?;
        let gateway: Ipv4Addr = config
            .tunnel_gateway
            .trim()
            .parse()
            .map_err(|_| "Gateway IPv4 WireGuard inválido.")?;
        if address.is_unspecified() || gateway.is_unspecified() || address == gateway {
            return Err("Configure endereços IPv4 distintos para o cliente e o gateway.".into());
        }
        let endpoint = config
            .endpoint
            .trim()
            .to_socket_addrs()
            .map_err(|e| format!("Falha ao resolver endpoint WireGuard: {e}"))?
            .find_map(|address| match address {
                SocketAddr::V4(address) => Some(address),
                SocketAddr::V6(_) => None,
            })
            .ok_or("O endpoint WireGuard precisa de um endereço IPv4.")?;
        let private_key = decode_key(&config.private_key, "privada")?;
        let peer_public_key = decode_key(&config.peer_public_key, "pública da VPS")?;
        let preshared_key = config
            .preshared_key
            .as_deref()
            .map(|key| decode_key(key, "pré-compartilhada"))
            .transpose()?;
        let mut tunnel = Self {
            interface: interface.into(),
            endpoint,
            gateway,
            games: GameGroup::new(uid)
                .map_err(|err| format!("Falha ao preparar o grupo de jogos: {err}"))?,
            rebound: HashSet::new(),
            owns_table: false,
            owns_link: false,
            network_manager_exclusion: None,
            has_mark_rule: false,
            has_outer_rule: false,
            has_probe_rule: false,
            started: Instant::now(),
            last_probe: None,
            gateway_ping_worked: false,
            first_gateway_ping_failure: None,
            routing: false,
        };

        // Create (rather than add) claims the table exclusively. The table starts with an
        // empty lease set, so setup and partial failures never divert game traffic.
        run_with_input("nft", &["-f", "-"], &tunnel.ruleset())?;
        tunnel.owns_table = true;
        if let Ok(routes) = run("ip", &["-4", "route", "show", "table", ROUTE_TABLE]) {
            if !routes.trim().is_empty() {
                return Err(format!("A tabela de rotas {ROUTE_TABLE} já está ocupada."));
            }
        }
        if run("ip", &["link", "show", "dev", interface]).is_ok() {
            return Err(format!("A interface {interface} já está em uso."));
        }
        // Exclude only our interface before it appears, so NM creates no external profile.
        tunnel.network_manager_exclusion = NetworkManagerExclusion::install(interface)?;
        run(
            "ip",
            &["link", "add", "name", interface, "type", "wireguard"],
        )?;
        tunnel.owns_link = true;

        let endpoint = SocketAddr::V4(endpoint);
        let any = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
        let mut peer = set::Peer::from_public_key(&peer_public_key)
            .endpoint(&endpoint)
            .persistent_keepalive_interval(config.keepalive)
            .allowed_ips(vec![set::AllowedIp {
                ipaddr: &any,
                cidr_mask: Some(0),
            }]);
        if let Some(key) = &preshared_key {
            peer = peer.preshared_key(key);
        }
        let device = set::Device::from_ifname(interface)
            .private_key(&private_key)
            .fwmark(OUTER_MARK)
            .peers(vec![peer]);
        WgSocket::connect()
            .map_err(|error| format!("Falha ao abrir WireGuard no kernel: {error}"))?
            .set_device(device)
            .map_err(|error| format!("Falha ao configurar WireGuard no kernel: {error}"))?;
        run(
            "ip",
            &[
                "-4",
                "address",
                "add",
                &format!("{address}/32"),
                "dev",
                interface,
            ],
        )?;
        run(
            "sysctl",
            &["-w", &format!("net.ipv4.conf.{interface}.rp_filter=2")],
        )?;
        run(
            "ip",
            &[
                "link",
                "set",
                "dev",
                interface,
                "mtu",
                &config.mtu.to_string(),
                "up",
            ],
        )?;
        run(
            "ip",
            &[
                "-4",
                "route",
                "add",
                "default",
                "dev",
                interface,
                "table",
                ROUTE_TABLE,
            ],
        )?;
        let outer_mark = OUTER_MARK.to_string();
        policy_rule(
            "add",
            OUTER_RULE,
            &["fwmark", &outer_mark, "lookup", "main"],
        )?;
        tunnel.has_outer_rule = true;
        policy_rule("add", GAME_RULE, &["fwmark", MARK, "lookup", ROUTE_TABLE])?;
        tunnel.has_mark_rule = true;
        policy_rule(
            "add",
            PROBE_RULE,
            &["oif", interface, "lookup", ROUTE_TABLE],
        )?;
        tunnel.has_probe_rule = true;
        Ok(tunnel)
    }
}

fn decode_key(key: &str, label: &str) -> Result<[u8; 32], String> {
    STANDARD
        .decode(key.trim())
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(|| {
            format!("Chave {label} do WireGuard inválida (esperados 32 bytes em Base64).")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wireguard_keys_cannot_inject_configuration_lines() {
        assert!(decode_key(&format!("{}=", "A".repeat(43)), "privada").is_ok());
        assert!(decode_key(&format!("{}\n=", "A".repeat(42)), "privada").is_err());
    }
}
