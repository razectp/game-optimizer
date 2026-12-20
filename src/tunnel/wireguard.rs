//! WireGuard configuration and VPS tunnel integration.

#![allow(unsafe_code)]

use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::time::Instant;
#[cfg(windows)]
use windows::Win32::NetworkManagement::IpHelper::{
    IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, IP_OPTION_INFORMATION,
};

/// WireGuard embedded tunnel configuration.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireGuardConfig {
    /// Whether the VPS tunnel is enabled.
    #[serde(default)]
    pub enabled: bool,
    /// VPS endpoint address, e.g. "203.0.113.10:51820" or "vps.example.com:51820".
    #[serde(default)]
    pub endpoint: String,
    /// Client base64 private key.
    #[serde(default)]
    pub private_key: String,
    /// VPS base64 public key.
    #[serde(default)]
    pub peer_public_key: String,
    /// Optional extra pre-shared key for the VPS peer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preshared_key: Option<String>,
    /// Client IPv4 address in the tunnel, e.g. "10.0.0.2".
    #[serde(default = "default_tunnel_ip")]
    pub tunnel_ip: String,
    /// VPS IPv4 gateway address in the tunnel, e.g. "10.0.0.1".
    #[serde(default = "default_tunnel_gateway")]
    pub tunnel_gateway: String,
    /// DNS server to use (optional).
    #[serde(default)]
    pub dns: Option<String>,
    /// Tunnel interface MTU (default: 1420).
    #[serde(default = "default_mtu")]
    pub mtu: u16,
    /// Persistent keepalive interval in seconds (default: 25).
    #[serde(default = "default_keepalive")]
    pub keepalive: u16,
    /// Tunnel interface name.
    #[serde(default = "default_interface_name")]
    pub interface_name: String,
    /// Automatically route server connections of detected games.
    #[serde(default = "default_true")]
    pub auto_route_games: bool,
    /// Manual extra server IP/CIDR ranges to always tunnel for games.
    #[serde(default)]
    pub custom_routes: Vec<String>,
}

fn default_tunnel_ip() -> String {
    "10.0.0.2".into()
}

fn default_tunnel_gateway() -> String {
    "10.0.0.1".into()
}

fn default_mtu() -> u16 {
    1420
}

fn default_keepalive() -> u16 {
    25
}

fn default_interface_name() -> String {
    "GameOptTunnel".into()
}

fn default_true() -> bool {
    true
}

impl std::fmt::Debug for WireGuardConfig {
    /// Debug output redacts the private and pre-shared keys so a stray
    /// `{:?}` in a log can never leak tunnel credentials.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WireGuardConfig")
            .field("enabled", &self.enabled)
            .field("endpoint", &self.endpoint)
            .field("private_key", &"<redacted>")
            .field("peer_public_key", &self.peer_public_key)
            .field(
                "preshared_key",
                &self.preshared_key.as_ref().map(|_| "<redacted>"),
            )
            .field("tunnel_ip", &self.tunnel_ip)
            .field("tunnel_gateway", &self.tunnel_gateway)
            .field("dns", &self.dns)
            .field("mtu", &self.mtu)
            .field("keepalive", &self.keepalive)
            .field("interface_name", &self.interface_name)
            .field("auto_route_games", &self.auto_route_games)
            .field("custom_routes", &self.custom_routes)
            .finish()
    }
}

impl Default for WireGuardConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: String::new(),
            private_key: String::new(),
            peer_public_key: String::new(),
            preshared_key: None,
            tunnel_ip: default_tunnel_ip(),
            tunnel_gateway: default_tunnel_gateway(),
            dns: Some("1.1.1.1".into()),
            mtu: default_mtu(),
            keepalive: default_keepalive(),
            interface_name: default_interface_name(),
            auto_route_games: true,
            custom_routes: Vec::new(),
        }
    }
}

impl WireGuardConfig {
    /// Validates if the minimal configuration to connect is present.
    pub fn is_configured(&self) -> bool {
        !self.endpoint.trim().is_empty()
            && !self.private_key.trim().is_empty()
            && !self.peer_public_key.trim().is_empty()
    }

    /// Strict validation for configurations about to be generated or started.
    ///
    /// `parse_conf` stays tolerant on import, but anything emitted by
    /// `generate_conf` or handed to a tunnel start must pass this check:
    /// keys must be base64 decoding to exactly 32 bytes, addresses must be
    /// IPv4, the endpoint must be a socket address or a clean host:port,
    /// MTU/keepalive must be in sane ranges, and no field may smuggle
    /// CR/LF/NUL (or other control characters) into a generated config.
    pub fn validate(&self) -> Result<(), String> {
        validate_key("chave privada", &self.private_key)?;
        validate_key("chave pública da VPS", &self.peer_public_key)?;
        if let Some(key) = &self.preshared_key {
            validate_key("chave pré-compartilhada", key)?;
        }
        parse_ipv4_field("endereço IPv4 do cliente", &self.tunnel_ip)?;
        parse_ipv4_field("gateway IPv4", &self.tunnel_gateway)?;
        if let Some(dns) = &self.dns {
            let dns = dns.trim();
            // An empty DNS value means "unset" (see `generate_conf`).
            if !dns.is_empty() {
                reject_control_line("DNS", dns)?;
                dns.parse::<Ipv4Addr>()
                    .map_err(|_| "DNS do túnel inválido (esperado um IPv4).".to_string())?;
            }
        }
        validate_endpoint(&self.endpoint)?;
        if !(576..=9000).contains(&self.mtu) {
            return Err(format!(
                "MTU inválido ({}): esperado entre 576 e 9000.",
                self.mtu
            ));
        }
        if self.keepalive > 3600 {
            return Err(format!(
                "PersistentKeepalive inválido ({}): esperado no máximo 3600.",
                self.keepalive
            ));
        }
        reject_control_line("nome da interface", self.interface_name.trim())?;
        Ok(())
    }

    /// Resolves the endpoint host to an IPv4 address.
    pub fn resolve_endpoint_ip(&self) -> Option<Ipv4Addr> {
        let endpoint = self.endpoint.trim();
        if endpoint.is_empty() {
            return None;
        }

        // Try direct SocketAddr parse
        if let Ok(addr) = endpoint.parse::<SocketAddr>() {
            return match addr.ip() {
                IpAddr::V4(v4) => Some(v4),
                IpAddr::V6(_) => None,
            };
        }

        // Try hostname resolution
        if let Ok(mut addrs) = endpoint.to_socket_addrs() {
            for addr in &mut addrs {
                if let IpAddr::V4(v4) = addr.ip() {
                    return Some(v4);
                }
            }
        }

        None
    }

    /// Generate a standard WireGuard `.conf` payload.
    ///
    /// Fails when the configuration does not pass [`Self::validate`], so an
    /// invalid or line-injecting value is never emitted into a `.conf` file.
    ///
    /// NOTE: We deliberately do NOT set `AllowedIPs = 0.0.0.0/0` without `Table = off`!
    /// By specifying the tunnel gateway subnet in `AllowedIPs` and keeping standard routing,
    /// normal PC traffic is NEVER redirected, preserving complete isolation.
    pub fn generate_conf(&self) -> Result<String, String> {
        self.validate()?;
        let mut conf = String::new();
        conf.push_str("[Interface]\n");
        conf.push_str(&format!("PrivateKey = {}\n", self.private_key.trim()));
        conf.push_str(&format!("Address = {}/24\n", self.tunnel_ip.trim()));
        if let Some(dns) = &self.dns {
            if !dns.trim().is_empty() {
                conf.push_str(&format!("DNS = {}\n", dns.trim()));
            }
        }
        conf.push_str(&format!("MTU = {}\n", self.mtu));
        // Table = off ensures Windows does not auto-add a default 0.0.0.0/0 route!
        conf.push_str("Table = off\n\n");

        conf.push_str("[Peer]\n");
        conf.push_str(&format!("PublicKey = {}\n", self.peer_public_key.trim()));
        if let Some(key) = &self.preshared_key {
            conf.push_str(&format!("PresharedKey = {}\n", key.trim()));
        }
        conf.push_str(&format!("Endpoint = {}\n", self.endpoint.trim()));
        // AllowedIPs covers the tunnel subnet plus 0.0.0.0/0 in crypto-routing,
        // but because Table = off, Windows routes are managed strictly by Game Optimizer.
        conf.push_str("AllowedIPs = 0.0.0.0/0\n");
        if self.keepalive > 0 {
            conf.push_str(&format!("PersistentKeepalive = {}\n", self.keepalive));
        }

        Ok(conf)
    }

    /// Write configuration to disk (e.g. for WireGuard CLI / Service).
    pub fn write_conf_file(&self, path: impl AsRef<Path>) -> std::io::Result<PathBuf> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = self.generate_conf().map_err(std::io::Error::other)?;
        crate::config::atomic_write(&path, content.as_bytes()).map_err(std::io::Error::other)?;
        Ok(path)
    }

    /// Parse a standard WireGuard `.conf` payload into `WireGuardConfig`.
    pub fn parse_conf(content: &str) -> anyhow::Result<Self> {
        let mut cfg = Self::default();
        let mut section = "";

        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }

            if line.starts_with('[') && line.ends_with(']') {
                let s = line[1..line.len() - 1].trim();
                if s.eq_ignore_ascii_case("interface") {
                    section = "interface";
                } else if s.eq_ignore_ascii_case("peer") {
                    section = "peer";
                } else {
                    section = "";
                }
                continue;
            }

            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let val = val.trim();

            match section {
                "interface" => match key.as_str() {
                    "privatekey" => cfg.private_key = val.to_string(),
                    "address" => {
                        let first = val.split(',').next().unwrap_or(val).trim();
                        let ip_str = first.split('/').next().unwrap_or(first).trim();
                        if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
                            cfg.tunnel_ip = ip.to_string();
                            let octets = ip.octets();
                            let gw = Ipv4Addr::new(octets[0], octets[1], octets[2], 1);
                            cfg.tunnel_gateway = gw.to_string();
                        }
                    }
                    "dns" => {
                        let first_dns = val.split(',').next().unwrap_or(val).trim();
                        if !first_dns.is_empty() {
                            cfg.dns = Some(first_dns.to_string());
                        }
                    }
                    "mtu" => {
                        if let Ok(mtu) = val.parse::<u16>() {
                            cfg.mtu = mtu;
                        }
                    }
                    _ => {}
                },
                "peer" => match key.as_str() {
                    "publickey" => cfg.peer_public_key = val.to_string(),
                    "presharedkey" => cfg.preshared_key = Some(val.to_string()),
                    "endpoint" => cfg.endpoint = val.to_string(),
                    "persistentkeepalive" => {
                        if let Ok(ka) = val.parse::<u16>() {
                            cfg.keepalive = ka;
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        if cfg.private_key.is_empty() {
            anyhow::bail!("Arquivo .conf inválido: PrivateKey não encontrada na seção [Interface]");
        }
        if cfg.peer_public_key.is_empty() {
            anyhow::bail!("Arquivo .conf inválido: PublicKey não encontrada na seção [Peer]");
        }
        if cfg.endpoint.is_empty() {
            anyhow::bail!("Arquivo .conf inválido: Endpoint não encontrado na seção [Peer]");
        }

        cfg.enabled = true;
        Ok(cfg)
    }

    /// Measure ICMP round-trip time (ping) to the VPS endpoint or internal gateway in milliseconds.
    pub fn ping_vps(&self, timeout: Duration) -> Result<u32, String> {
        // First try the internal tunnel gateway (direct inside-tunnel ping)
        if let Ok(gw_ip) = self.tunnel_gateway.trim().parse::<Ipv4Addr>() {
            if let Ok(ms) = ping_ipv4(gw_ip, Duration::from_millis(600)) {
                return Ok(ms);
            }
        }

        // Fallback to resolving and pinging the public endpoint IP
        let ip = self
            .resolve_endpoint_ip()
            .ok_or_else(|| "Não foi possível resolver o IP do endpoint da VPS".to_string())?;

        ping_ipv4(ip, timeout)
    }
}

fn reject_control_line(field: &str, value: &str) -> Result<(), String> {
    if value
        .chars()
        .any(|ch| ch == '\r' || ch == '\n' || ch == '\0' || ch.is_control())
    {
        return Err(format!(
            "Campo {field} contém CR/LF/NUL ou caracteres de controle inválidos."
        ));
    }
    Ok(())
}

fn validate_key(label: &str, key: &str) -> Result<(), String> {
    let key = key.trim();
    reject_control_line(label, key)?;
    let decoded = STANDARD
        .decode(key)
        .map_err(|_| format!("{label} do WireGuard inválida (esperados 32 bytes em Base64)."))?;
    if decoded.len() != 32 {
        return Err(format!(
            "{label} do WireGuard inválida (decodifica para {} bytes, esperados 32).",
            decoded.len()
        ));
    }
    Ok(())
}

fn parse_ipv4_field(label: &str, value: &str) -> Result<Ipv4Addr, String> {
    let value = value.trim();
    reject_control_line(label, value)?;
    value
        .parse::<Ipv4Addr>()
        .map_err(|_| format!("{label} inválido (esperado um IPv4)."))
}

fn validate_endpoint(raw: &str) -> Result<(), String> {
    let endpoint = raw.trim();
    if endpoint.is_empty() {
        return Err("Endpoint WireGuard vazio.".into());
    }
    if endpoint
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return Err("Endpoint WireGuard inválido: não pode conter espaços ou controles.".into());
    }
    if endpoint.parse::<SocketAddr>().is_ok() {
        return Ok(());
    }
    // Hostname form: host:port with a clean hostname (or IPv4 host).
    let Some((host, port)) = endpoint.rsplit_once(':') else {
        return Err("Endpoint WireGuard inválido (esperado host:porta).".into());
    };
    if host.is_empty() || port.parse::<u16>().map_or(true, |port| port == 0) {
        return Err("Endpoint WireGuard inválido (esperado host:porta).".into());
    }
    if host.parse::<Ipv4Addr>().is_ok() {
        return Ok(());
    }
    if host.len() > 253 {
        return Err("Endpoint WireGuard inválido (hostname longo demais).".into());
    }
    for label in host.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err("Endpoint WireGuard inválido (hostname inválido).".into());
        }
    }
    Ok(())
}

/// Send an ICMP echo ping to an IPv4 address and return latency in milliseconds.
#[cfg(windows)]
pub fn ping_ipv4(target: Ipv4Addr, timeout: Duration) -> Result<u32, String> {
    // SAFETY: IcmpCreateFile creates an ICMP echo handle in Windows.
    let handle = match unsafe { IcmpCreateFile() } {
        Ok(h) => h,
        Err(e) => return Err(format!("Falha ao abrir handle ICMP: {e}")),
    };

    let ip_bytes = target.octets();
    let dest_addr = u32::from_ne_bytes(ip_bytes);

    let send_data = b"GameOptimizerPingPayload";
    let reply_size = std::mem::size_of::<
        windows::Win32::NetworkManagement::IpHelper::ICMP_ECHO_REPLY,
    >() + send_data.len()
        + 8;
    let mut reply_buffer = vec![0u8; reply_size];

    let start = Instant::now();

    // SAFETY: Buffer and handle are correctly initialized and bounded.
    let replies = unsafe {
        IcmpSendEcho(
            handle,
            dest_addr,
            send_data.as_ptr() as *const _,
            send_data.len() as u16,
            Some(&IP_OPTION_INFORMATION::default() as *const _),
            reply_buffer.as_mut_ptr() as *mut _,
            reply_size as u32,
            timeout.as_millis().min(5000) as u32,
        )
    };

    let elapsed = start.elapsed().as_millis() as u32;

    // SAFETY: Handle cleanup.
    let _ = unsafe { IcmpCloseHandle(handle) };

    if replies > 0 {
        // Read round-trip time from echo reply
        let reply = unsafe {
            &*(reply_buffer.as_ptr()
                as *const windows::Win32::NetworkManagement::IpHelper::ICMP_ECHO_REPLY)
        };
        if reply.Status == 0 {
            let rtt = if reply.RoundTripTime > 0 {
                reply.RoundTripTime
            } else {
                elapsed.max(1)
            };
            return Ok(rtt);
        }
    }

    Err(format!(
        "VPS não respondeu ao ping (timeout de {}ms)",
        timeout.as_millis()
    ))
}

/// Send an ICMP echo ping using Linux iputils and return latency in milliseconds.
#[cfg(target_os = "linux")]
pub fn ping_ipv4(target: Ipv4Addr, timeout: Duration) -> Result<u32, String> {
    let output = std::process::Command::new("ping")
        .env("LC_ALL", "C")
        .args([
            "-4",
            "-n",
            "-c",
            "1",
            "-W",
            &format!("{:.3}", timeout.as_secs_f64().max(0.001)),
            &target.to_string(),
        ])
        .output()
        .map_err(|err| format!("Falha ao executar ping: {err}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Sem resposta ICMP de {target}. {}", detail.trim()));
    }
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .find_map(|text| {
            text.strip_prefix("time=")
                .or_else(|| text.strip_prefix("time<"))
        })
        .and_then(|text| text.parse::<f64>().ok())
        .map(|ms| ms.round().max(1.0) as u32)
        .ok_or_else(|| "O ping não informou o tempo de resposta.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_not_enabled() {
        let cfg = WireGuardConfig::default();
        assert!(!cfg.enabled);
        assert!(!cfg.is_configured());
    }

    #[test]
    fn conf_generation_includes_table_off() {
        let client_priv = STANDARD.encode([1u8; 32]);
        let server_pub = STANDARD.encode([2u8; 32]);
        let cfg = WireGuardConfig {
            endpoint: "198.51.100.1:51820".into(),
            private_key: client_priv.clone(),
            peer_public_key: server_pub.clone(),
            tunnel_ip: "10.0.0.2".into(),
            ..WireGuardConfig::default()
        };

        let conf = cfg.generate_conf().expect("config validada");
        assert!(conf.contains("Table = off"));
        assert!(conf.contains(&format!("PrivateKey = {client_priv}")));
        assert!(conf.contains(&format!("PublicKey = {server_pub}")));
        assert!(conf.contains("Address = 10.0.0.2/24"));
    }

    #[test]
    fn resolve_endpoint_ipv4() {
        let cfg = WireGuardConfig {
            endpoint: "127.0.0.1:51820".into(),
            ..WireGuardConfig::default()
        };
        assert_eq!(cfg.resolve_endpoint_ip(), Some(Ipv4Addr::new(127, 0, 0, 1)));
    }

    #[test]
    fn parse_valid_wireguard_conf() {
        let conf_text = r#"
            # Client configuration
            [Interface]
            PrivateKey = AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=
            Address = 10.8.0.5/24
            DNS = 1.1.1.1, 8.8.8.8
            MTU = 1380

            [Peer]
            PublicKey = AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI=
            Endpoint = 203.0.113.50:51820
            PresharedKey = AwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwM=
            AllowedIPs = 0.0.0.0/0
            PersistentKeepalive = 30
        "#;

        let cfg = WireGuardConfig::parse_conf(conf_text).expect("deve fazer o parse com sucesso");
        assert!(cfg.enabled);
        assert_eq!(
            cfg.private_key,
            "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE="
        );
        assert_eq!(
            cfg.peer_public_key,
            "AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI="
        );
        assert_eq!(cfg.endpoint, "203.0.113.50:51820");
        assert_eq!(cfg.tunnel_ip, "10.8.0.5");
        assert_eq!(cfg.tunnel_gateway, "10.8.0.1");
        assert_eq!(cfg.dns, Some("1.1.1.1".to_string()));
        assert_eq!(cfg.mtu, 1380);
        assert_eq!(cfg.keepalive, 30);
        assert_eq!(
            cfg.preshared_key.as_deref(),
            Some("AwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwM=")
        );
        assert!(cfg
            .generate_conf()
            .expect("config validada")
            .contains("PresharedKey = "));
    }

    #[test]
    fn parse_conf_missing_required_fields_fails() {
        let invalid = "[Interface]\nAddress = 10.8.0.2\n";
        assert!(WireGuardConfig::parse_conf(invalid).is_err());
    }
}
