//! Top bar: brand, primary actions and the KPI strip.

use super::*;

impl GuiApp {
    fn draw_header_actions(&mut self, ui: &mut egui::Ui, rtl: bool) {
        let mut draw_buttons = |ui: &mut egui::Ui| {
            let primary_label = if cfg!(target_os = "linux") {
                "Buscar Jogos"
            } else {
                "Otimizar Agora"
            };
            let primary = ui
                .add_enabled_ui(self.config_valid, |ui| {
                    primary_button(ui, primary_label, Some(Vec2::new(150.0, 36.0)), 13.0)
                })
                .inner;
            if primary.clicked() {
                let command = if cfg!(target_os = "linux") {
                    UiCmd::Scan
                } else {
                    UiCmd::Optimize {
                        trim_game: self.trim_game_memory,
                    }
                };
                let _ = self.ui_tx.send(command);
            }

            if self.has_tray()
                && secondary_button(
                    ui,
                    RichText::new("Bandeja").color(MUTED).size(12.0),
                    Some(Vec2::new(84.0, 36.0)),
                )
                .on_hover_text("Minimizar para a bandeja do sistema")
                .clicked()
            {
                self.hide_to_tray(ui.ctx());
            }
        };

        if rtl {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                draw_buttons(ui);
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                draw_buttons(ui);
            });
        }
    }

    pub(crate) fn draw_header(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_os = "linux")]
        let subtitle = "Tunelamento VPS WireGuard & Macros de Jogos";
        #[cfg(not(target_os = "linux"))]
        let subtitle = "Tunelamento VPS Autônomo & Acelerador de Jogos";

        let watching = self.watching;
        let draw_brand = |ui: &mut egui::Ui| {
            ui.horizontal(|ui| {
                let mark = ui.allocate_response(Vec2::splat(32.0), Sense::hover());
                ui.painter().circle_filled(
                    mark.rect.center(),
                    15.0,
                    Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), 36),
                );
                ui.painter().circle_filled(mark.rect.center(), 9.0, ACCENT);

                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Game Optimizer")
                                .font(FontId::new(21.0, FontFamily::Proportional))
                                .color(TEXT)
                                .strong(),
                        );
                        ui.add_space(6.0);
                        status_chip(ui, watching);
                    });
                    ui.label(RichText::new(subtitle).color(MUTED).size(12.0));
                });
            });
        };

        if ui.available_width() >= 660.0 {
            ui.horizontal(|ui| {
                draw_brand(ui);
                self.draw_header_actions(ui, true);
            });
        } else {
            draw_brand(ui);
            ui.add_space(6.0);
            self.draw_header_actions(ui, false);
        }

        ui.add_space(10.0);
        // Metric KPI strip — uniform 28px pills
        ui.horizontal_wrapped(|ui| {
            if kpi_button(
                ui,
                "Jogos:",
                &self.game_count().to_string(),
                None,
                ACCENT,
                "Clique para gerenciar jogos monitorados",
            )
            .clicked()
            {
                self.process_tab = ProcessTab::Games;
                self.active_modal = Some(ActiveModal::Process);
            }

            #[cfg(windows)]
            {
                let (trim_label, trim_color) = if self.trim_game_memory {
                    ("Ativo (Jogos)", OK)
                } else if self.app_config.trim_non_game_memory {
                    ("Ativo (Segundo Plano)", OK)
                } else {
                    ("Desativado", MUTED)
                };
                if kpi_button(
                    ui,
                    "Trim:",
                    trim_label,
                    Some(trim_color),
                    trim_color,
                    "Clique para gerenciar regras de trim de memória",
                )
                .clicked()
                {
                    self.process_tab = ProcessTab::MemoryTrim;
                    self.active_modal = Some(ActiveModal::Process);
                }
            }

            kpi_badge(
                ui,
                "Intervalo:",
                &format!("{}s", self.watch_interval),
                None,
                TEXT,
            );

            let (tunnel_label, tunnel_col) = match &self.tunnel_status {
                Some(s) if s.health == TunnelHealth::Healthy => {
                    if let Some(ms) = s.vps_ping_ms {
                        (format!("Ativo ({ms}ms)"), OK)
                    } else if cfg!(windows) {
                        (format!("Ativo ({} rota(s))", s.active_routes_count), OK)
                    } else {
                        ("Ativo".into(), OK)
                    }
                }
                Some(s) if s.health == TunnelHealth::Connecting => ("Conectando…".into(), ACCENT),
                Some(s) if s.health == TunnelHealth::Degraded => ("Ver detalhes".into(), WARN),
                _ if self.wireguard_cfg.enabled => ("Pronto".into(), ACCENT),
                _ => ("Desativado".into(), MUTED),
            };

            if kpi_button(
                ui,
                "Túnel VPS:",
                &tunnel_label,
                Some(tunnel_col),
                tunnel_col,
                "Clique para abrir configurações e opções do túnel WireGuard",
            )
            .clicked()
            {
                self.active_modal = Some(ActiveModal::Tunnel);
            }
        });
    }
}
