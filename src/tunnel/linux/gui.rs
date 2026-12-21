//! GUI-side tunnel facade that supervises the privileged helper process.

use std::collections::HashMap;
use std::time::Duration;

use super::super::linux_game_group::GameProcess;
use super::super::{TunnelHealth, TunnelPassReport, TunnelStatus, WireGuardConfig};
use super::helper::{HelperEvent, HelperProcess};

/// Manages the privileged WireGuard child from the unprivileged Linux GUI worker.
pub(crate) struct GuiTunnel {
    config: WireGuardConfig,
    helper: Option<HelperProcess>,
    status: TunnelStatus,
    attempted: bool,
    helper_error: bool,
    game_overrides: HashMap<GameProcess, bool>,
}

impl GuiTunnel {
    pub(crate) fn new(config: WireGuardConfig) -> Self {
        Self {
            config,
            helper: None,
            status: TunnelStatus {
                active: false,
                health: TunnelHealth::Idle,
                vps_ping_ms: None,
                active_routes_count: 0,
                routed_destinations: Vec::new(),
                message: "Túnel em repouso.".into(),
            },
            attempted: false,
            helper_error: false,
            game_overrides: HashMap::new(),
        }
    }

    pub(crate) fn update_config(&mut self, config: WireGuardConfig) {
        if self.config != config {
            self.shutdown();
            self.config = config;
        }
    }

    pub(crate) fn retry(&mut self) {
        if self.helper.is_none() {
            self.attempted = false;
        }
    }

    pub(crate) fn set_game_enabled(&mut self, game: GameProcess, enabled: bool) {
        self.game_overrides.insert(game, enabled);
    }

    fn set_health(&mut self, health: TunnelHealth, message: String) {
        self.status.active = health == TunnelHealth::Healthy;
        self.status.health = health;
        self.status.active_routes_count = usize::from(self.status.active);
        self.status.message = message;
    }

    pub(crate) fn process_game_pids(&mut self, pids: &[u32]) -> TunnelPassReport {
        let old = self.status.health;
        while let Some(event) = self
            .helper
            .as_ref()
            .and_then(|helper| helper.events.try_recv().ok())
        {
            let stopping = self
                .helper
                .as_ref()
                .is_some_and(|helper| helper.input.is_none());
            match event {
                HelperEvent::Status(health, message) if !stopping => {
                    if let Some(helper) = &mut self.helper {
                        helper.accepting_games = true;
                    }
                    self.set_health(health, message);
                }
                HelperEvent::Error(message) if !stopping => {
                    self.helper_error = true;
                    self.set_health(TunnelHealth::Degraded, message);
                }
                HelperEvent::Exited(result) => {
                    self.helper = None;
                    if !stopping && !self.helper_error {
                        let message = match result.ok().and_then(|status| status.code()) {
                            Some(126) => "Autorização cancelada. Salve o perfil para tentar novamente.",
                            Some(127) => "O Linux não autorizou o túnel. Confirme que há um agente gráfico do Polkit.",
                            _ => "O processo que gerencia o túnel foi encerrado. Salve o perfil para tentar novamente.",
                        };
                        self.set_health(TunnelHealth::Degraded, message.into());
                    }
                }
                _ => {}
            }
        }

        if self.config.enabled
            && self.config.is_configured()
            && self.helper.is_none()
            && !self.attempted
        {
            self.attempted = true;
            self.helper_error = false;
            self.set_health(
                TunnelHealth::Connecting,
                "Aguardando autorização do Linux…".into(),
            );
            match HelperProcess::spawn(&self.config) {
                Ok(helper) => self.helper = Some(helper),
                Err(err) => self.set_health(TunnelHealth::Degraded, err.to_string()),
            }
        }
        if let Some(helper) = &mut self.helper {
            self.game_overrides
                .retain(|game, _| GameProcess::read(game.pid) == Some(*game));
            let games = pids
                .iter()
                .copied()
                .filter_map(GameProcess::read)
                .map(|game| {
                    let enabled = self
                        .game_overrides
                        .get(&game)
                        .copied()
                        .unwrap_or(self.config.auto_route_games);
                    (game, enabled)
                });
            if let Err(err) = helper.send_games(games) {
                self.helper_error = true;
                helper.accepting_games = false;
                self.set_health(
                    TunnelHealth::Degraded,
                    format!("Falha ao enviar jogos ao túnel: {err}"),
                );
            }
        }
        TunnelPassReport {
            active_routes_count: self.status.active_routes_count,
            fallback_bypassed: old == TunnelHealth::Healthy
                && self.status.health == TunnelHealth::Degraded,
            recovered: old == TunnelHealth::Degraded && self.status.active,
            ..TunnelPassReport::default()
        }
    }

    pub(crate) fn test_vps_ping(&mut self) -> Result<u32, String> {
        let ms = self.config.ping_vps(Duration::from_millis(1500))?;
        self.status.vps_ping_ms = Some(ms);
        Ok(ms)
    }

    pub(crate) fn status(&self) -> TunnelStatus {
        self.status.clone()
    }

    pub(crate) fn shutdown(&mut self) {
        if let Some(helper) = &mut self.helper {
            helper.input = None;
        }
        self.attempted = false;
        self.status.vps_ping_ms = None;
        self.set_health(TunnelHealth::Idle, "Túnel em repouso.".into());
    }
}
