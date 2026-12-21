//! Linux tunnel coordinator that owns the interface lifecycle.

use std::time::{Duration, Instant};

use super::super::linux_game_group::GameProcess;
use super::super::{TunnelHealth, TunnelPassReport, TunnelStatus, WireGuardConfig};
use super::helper::GameSelection;
use super::tunnel::LinuxTunnel;
use super::{RETRY, TICK};

/// Native Linux tunnel coordinator. Socket membership in the launch slice controls routing.
#[derive(Debug)]
pub struct TunnelManager {
    config: WireGuardConfig,
    tunnel: Option<LinuxTunnel>,
    health: TunnelHealth,
    status_text: String,
    last_tick: Option<Instant>,
    last_ping: Option<u32>,
}

impl TunnelManager {
    /// Create an inactive Linux tunnel manager.
    pub fn new(config: WireGuardConfig) -> Self {
        Self {
            config,
            tunnel: None,
            health: TunnelHealth::Idle,
            status_text: "Túnel pronto.".into(),
            last_tick: None,
            last_ping: None,
        }
    }

    /// Replace the tunnel settings and tear down resources owned by the old session.
    pub fn update_config(&mut self, config: WireGuardConfig) {
        if self.config != config {
            self.shutdown();
            self.config = config;
            self.last_ping = None;
        }
    }

    pub(super) fn start(&mut self) -> Result<(), String> {
        self.tunnel = Some(LinuxTunnel::start(&self.config)?);
        Ok(())
    }

    /// Enroll the currently detected game processes and refresh the routing lease.
    pub fn process_game_pids(&mut self, pids: &[u32]) -> TunnelPassReport {
        let detected = pids.iter().copied().filter_map(GameProcess::read).collect();
        let mut games = GameSelection::default();
        if self.config.auto_route_games {
            games.tunnel = detected;
        } else {
            games.local = detected;
        }
        self.process_games(&games)
    }

    pub(super) fn process_games(&mut self, selection: &GameSelection) -> TunnelPassReport {
        let mut report = TunnelPassReport::default();
        if !self.config.enabled || !self.config.is_configured() {
            self.shutdown();
            self.status_text = "Túnel desativado ou configuração incompleta.".into();
            return report;
        }
        let now = Instant::now();
        let interval = if self.tunnel.is_some() { TICK } else { RETRY };
        let was_healthy = self.health == TunnelHealth::Healthy;
        if self
            .last_tick
            .is_none_or(|last| now.duration_since(last) >= interval)
        {
            self.last_tick = Some(now);
            let result = if let Some(tunnel) = &mut self.tunnel {
                tunnel.tick()
            } else {
                self.start().map(|_| TunnelHealth::Connecting)
            };
            match result {
                Ok(health) => {
                    self.health = health;
                    self.status_text = match health {
                        TunnelHealth::Healthy => "WireGuard ativo para jogos detectados.",
                        TunnelHealth::Connecting => "Conectando à VPS (aguardando handshake)…",
                        TunnelHealth::Degraded => {
                            "Túnel sem resposta da VPS. Novas conexões seguem pela rota normal."
                        }
                        TunnelHealth::Idle => "Túnel em repouso.",
                    }
                    .into();
                }
                Err(error) => {
                    self.tunnel = None;
                    self.health = TunnelHealth::Degraded;
                    self.status_text = error;
                }
            }
        }
        if let Some(tunnel) = &mut self.tunnel {
            use super::super::linux_reconnect::{reconnect, Route};

            let games = &selection.tunnel;
            let (released, group_result) = tunnel.games.synchronize(games, &selection.local);
            tunnel
                .rebound
                .retain(|game| tunnel.routing && games.contains(game));
            if let Err(err) = group_result {
                self.status_text = format!("Falha ao alterar o vínculo do jogo com o túnel: {err}");
            }

            let endpoint = *tunnel.endpoint.ip();
            match reconnect(&released, &tunnel.games, endpoint, Route::Local) {
                Ok(0) => {}
                Ok(count) => {
                    self.status_text = format!(
                        "Reconexão pela rota local solicitada para {count} conexão(ões) TCP."
                    )
                }
                Err(err) => {
                    self.status_text =
                        format!("Falha ao solicitar reconexão pela rota local: {err}")
                }
            }
            if tunnel.routing {
                let pending: Vec<_> = games
                    .iter()
                    .copied()
                    .filter(|game| {
                        !tunnel.rebound.contains(game) && tunnel.games.contains_game(*game)
                    })
                    .collect();
                if !pending.is_empty() {
                    // Request fresh sockets once per game instance and after a tunnel recovery.
                    // Sockets opened during fallback can already belong to the managed cgroup.
                    tunnel.rebound.extend(pending.iter().copied());
                    match reconnect(&pending, &tunnel.games, endpoint, Route::Tunnel) {
                        Ok(0) => {}
                        Ok(count) => {
                            self.status_text = format!(
                                "Reconexão pelo túnel solicitada para {count} conexão(ões) TCP."
                            )
                        }
                        Err(err) => {
                            self.status_text =
                                format!("Túnel ativo; reconexão automática indisponível: {err}")
                        }
                    }
                }
            }
        }
        report.fallback_bypassed = was_healthy && self.health == TunnelHealth::Degraded;
        report.recovered = self.health == TunnelHealth::Healthy && !was_healthy;
        report.active_routes_count = usize::from(self.health == TunnelHealth::Healthy);
        report
    }

    /// Measure latency to the configured VPS and cache the result.
    pub fn test_vps_ping(&mut self) -> Result<u32, String> {
        let ms = self.config.ping_vps(Duration::from_millis(1500))?;
        self.last_ping = Some(ms);
        Ok(ms)
    }

    pub(super) fn status_text(&self) -> &str {
        &self.status_text
    }

    /// Return the current Linux tunnel status.
    pub fn status(&self) -> TunnelStatus {
        let active = self.health == TunnelHealth::Healthy;
        TunnelStatus {
            active,
            health: self.health,
            vps_ping_ms: self.last_ping,
            active_routes_count: usize::from(active),
            routed_destinations: Vec::new(),
            message: self.status_text.clone(),
        }
    }

    /// Stop routing and release resources owned by this session.
    pub fn shutdown(&mut self) {
        self.tunnel = None;
        self.health = TunnelHealth::Idle;
        self.last_tick = None;
        self.status_text = "Túnel em repouso.".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_config_stays_idle_without_creating_an_interface() {
        let mut manager = TunnelManager::new(WireGuardConfig::default());
        assert_eq!(
            manager
                .process_games(&GameSelection::default())
                .active_routes_count,
            0
        );
        assert_eq!(manager.status().health, TunnelHealth::Idle);
        assert!(manager.tunnel.is_none());
    }
}
