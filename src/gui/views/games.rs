//! Running-games cards: per-game tunnel state and macro controls.

use super::*;

impl GuiApp {
    pub(crate) fn draw_games(&mut self, ui: &mut egui::Ui) {
        let games = match &self.report {
            Some(report) => report.games.clone(),
            None => {
                ui.label(RichText::new("Carregando processos…").color(MUTED));
                return;
            }
        };

        if games.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(12.0);
                ui.label(
                    RichText::new("Nenhum jogo detectado no momento.")
                        .color(TEXT)
                        .strong()
                        .size(13.5),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Inicie seu jogo ou escolha diretamente dos processos em execução.",
                    )
                    .color(MUTED)
                    .size(12.0),
                );
                ui.add_space(10.0);
                if styled_button(
                    ui,
                    RichText::new("Escolher dos Processos em Execução")
                        .color(ACCENT)
                        .strong()
                        .size(12.5),
                    Some(Vec2::new(260.0, 34.0)),
                    ACCENT_SOFT,
                    Color32::from_rgb(78, 56, 24),
                    Color32::from_rgb(96, 68, 28),
                    Stroke::new(1.0, ACCENT.gamma_multiply(0.7)),
                    7,
                )
                .on_hover_text(
                    "Escolha diretamente da lista de processos abertos sem navegar pastas",
                )
                .clicked()
                {
                    self.active_modal = Some(ActiveModal::Process);
                    self.process_tab = ProcessTab::RunningProcesses;
                    self.refresh_running_processes();
                }
                ui.add_space(12.0);
            });
        } else {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("JOGOS ATIVOS")
                        .color(MUTED)
                        .size(11.0)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(
                        ui,
                        RichText::new("+ Adicionar processo").color(TEXT).size(11.5),
                        None,
                    )
                    .on_hover_text("Escolha outro processo aberto para monitorar")
                    .clicked()
                    {
                        self.active_modal = Some(ActiveModal::Process);
                        self.process_tab = ProcessTab::RunningProcesses;
                        self.refresh_running_processes();
                    }
                });
            });
            ui.add_space(6.0);

            let total_w = ui.available_width();
            let (cols, card_w) = game_card_layout(total_w);
            let macro_supported = crate::macros::input_supported();
            let card_min_h = if macro_supported { 148.0 } else { 88.0 };

            for row in games.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
                    for game in row {
                        let inst_status = self
                            .macro_statuses
                            .iter()
                            .find(|s| s.pid == game.pid)
                            .cloned();
                        let profile_key = self.instance_profile_key(
                            &game.normalized_name,
                            inst_status.as_ref().and_then(|s| s.window_title.as_deref()),
                            game.pid,
                        );
                        let fallback_profile = self
                            .app_config
                            .macros
                            .get(&profile_key)
                            .cloned()
                            .unwrap_or_default()
                            .normalized();
                        let rules_count = inst_status
                            .as_ref()
                            .map(|s| s.rules.len())
                            .unwrap_or(fallback_profile.rules.len());
                        let enabled_rules_count = inst_status
                            .as_ref()
                            .map(|s| s.rules.iter().filter(|r| r.enabled).count())
                            .unwrap_or_else(|| fallback_profile.enabled_rules_count());
                        let is_macro_active = inst_status.as_ref().is_some_and(|s| s.active);
                        let total_sent = inst_status.as_ref().map(|s| s.total_triggers).unwrap_or(0);
                        let win_title = inst_status.as_ref().and_then(|s| s.window_title.clone());
                        let toggle_key = inst_status
                            .as_ref()
                            .map(|s| s.toggle_key.clone())
                            .unwrap_or(fallback_profile.toggle_key);
                        let toggle_label = if toggle_key.trim().is_empty() {
                            "Atalho"
                        } else {
                            key_display_label(&toggle_key)
                        };

                        let card_stroke = if is_macro_active {
                            Stroke::new(1.4, OK.gamma_multiply(0.8))
                        } else {
                            Stroke::new(1.0, STROKE)
                        };

                        ui.allocate_ui_with_layout(
                            Vec2::new(card_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                egui::Frame::new()
                                    .fill(BG_ROW)
                                    .stroke(card_stroke)
                                    .corner_radius(CornerRadius::same(12))
                                    .inner_margin(14.0)
                                    .show(ui, |ui| {
                                        let inner_w = (card_w - 28.0).max(180.0);
                                        ui.set_width(inner_w);
                                        ui.set_min_height(card_min_h - 28.0);

                                        // 1. Card Header: Reserved title space + right-aligned RAM badge
                                        ui.horizontal(|ui| {
                                            let ram_str = format_mib(game.memory_bytes);
                                            let title_w = (inner_w - 88.0).max(80.0);
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(title_w, 22.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.set_max_width(title_w);
                                                    if macro_supported {
                                                        let title_btn = ui
                                                            .add(
                                                                egui::Button::new(
                                                                    RichText::new(&game.name)
                                                                        .color(TEXT)
                                                                        .strong()
                                                                        .size(14.5),
                                                                )
                                                                .frame(false)
                                                                .truncate(),
                                                            )
                                                            .on_hover_cursor(
                                                                egui::CursorIcon::PointingHand,
                                                            )
                                                            .on_hover_text(
                                                                "Clique para abrir a configuração de Hotkeys / Macros autônomas desta janela",
                                                            );
                                                        if title_btn.clicked() {
                                                            self.open_macro_modal_for_game(
                                                                game.pid,
                                                                &game.name,
                                                                &game.normalized_name,
                                                            );
                                                        }
                                                    } else {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&game.name)
                                                                    .color(TEXT)
                                                                    .strong()
                                                                    .size(14.5),
                                                            )
                                                            .truncate(),
                                                        );
                                                    }
                                                },
                                            );

                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    egui::Frame::new()
                                                        .fill(BG_RAISED)
                                                        .stroke(Stroke::new(1.0, STROKE))
                                                        .corner_radius(6.0)
                                                        .inner_margin(egui::Margin::symmetric(6, 2))
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                RichText::new(ram_str)
                                                                    .color(ACCENT)
                                                                    .strong()
                                                                    .size(11.5),
                                                            );
                                                        });
                                                },
                                            );
                                        });

                                        // Single clean metadata line (window + PID)
                                        let win_pill_text = match win_title
                                            .as_deref()
                                            .map(str::trim)
                                            .filter(|t| {
                                                !t.is_empty() && !t.eq_ignore_ascii_case(&game.name)
                                            }) {
                                            Some(t) => format!("Janela: {t} • PID {}", game.pid),
                                            None => format!("PID {}", game.pid),
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(win_pill_text)
                                                    .color(MUTED)
                                                    .size(11.5)
                                                    .monospace(),
                                            )
                                            .truncate(),
                                        );

                                        #[cfg(target_os = "linux")]
                                        {
                                            if let Some(instance) = GameProcess::read(game.pid) {
                                                let enabled = self
                                                    .game_tunnel_overrides
                                                    .get(&instance)
                                                    .copied()
                                                    .unwrap_or(self.wireguard_cfg.auto_route_games);
                                                let scoped = is_scoped_game(game.pid);
                                                let ready = self
                                                    .tunnel_status
                                                    .as_ref()
                                                    .is_some_and(|status| status.active);
                                                let configured = self.wireguard_cfg.enabled
                                                    && self.wireguard_cfg.is_configured();
                                                let (label, color) = if !configured {
                                                    ("Conexão local (túnel desativado)", MUTED)
                                                } else if !enabled && scoped {
                                                    ("Mudando para a rota local…", MUTED)
                                                } else if !enabled {
                                                    ("Conexão local", MUTED)
                                                } else if !ready {
                                                    ("Aguardando o túnel da VPS", ACCENT)
                                                } else if !scoped {
                                                    ("Vinculando jogo ao túnel…", ACCENT)
                                                } else {
                                                    ("Túnel ativo para novas conexões", OK)
                                                };
                                                ui.add_space(4.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().button_padding =
                                                        Vec2::new(8.0, 4.0);
                                                    if ui
                                                        .add_enabled(
                                                            self.config_valid && configured,
                                                            egui::Button::new(
                                                                RichText::new(if enabled {
                                                                    "Desativar túnel"
                                                                } else {
                                                                    "Ativar túnel"
                                                                })
                                                                .size(11.0),
                                                            )
                                                            .corner_radius(6),
                                                        )
                                                        .on_hover_text(
                                                            "Troca a rota desta instância e solicita a reconexão TCP do jogo.",
                                                        )
                                                        .clicked()
                                                        && self
                                                            .ui_tx
                                                            .send(UiCmd::SetGameTunnel(
                                                                instance, !enabled,
                                                            ))
                                                            .is_ok()
                                                    {
                                                        self.game_tunnel_overrides
                                                            .insert(instance, !enabled);
                                                    }
                                                    status_dot(ui, color, 3.5);
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(label)
                                                                .color(color)
                                                                .size(11.0),
                                                        )
                                                        .truncate(),
                                                    );
                                                });
                                            }
                                            if !macro_supported {
                                                return;
                                            }
                                        }

                                        ui.add_space(6.0);
                                        ui.separator();
                                        ui.add_space(6.0);

                                        // 2. Status Pills Section
                                        #[cfg(windows)]
                                        {
                                            let (tunnel_text, tunnel_dot_col) = match &self.tunnel_status {
                                                Some(status) if status.health == TunnelHealth::Healthy => {
                                                    let route_suffix = status
                                                        .routed_destinations
                                                        .first()
                                                        .map(|d| format!(" • {d}"))
                                                        .unwrap_or_default();
                                                    (format!("Tunelado via VPS{route_suffix}"), OK)
                                                }
                                                Some(status)
                                                    if status.health == TunnelHealth::Connecting =>
                                                {
                                                    ("Conectando VPS…".to_string(), ACCENT)
                                                }
                                                Some(status)
                                                    if status.health == TunnelHealth::Degraded =>
                                                {
                                                    ("Fallback direto ativo".to_string(), WARN)
                                                }
                                                _ => ("Otimizado (Local)".to_string(), MUTED),
                                            };
                                            ui.horizontal(|ui| {
                                                status_dot(ui, tunnel_dot_col, 3.5);
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(tunnel_text)
                                                            .color(tunnel_dot_col)
                                                            .size(11.5)
                                                            .strong(),
                                                    )
                                                    .truncate(),
                                                );
                                            });
                                            ui.add_space(3.0);
                                        }

                                        let (macro_text, macro_col) = if is_macro_active {
                                            (
                                                format!(
                                                    "Macro Ativo • {enabled_rules_count} tecla(s) ({total_sent}x) • [{toggle_label}]"
                                                ),
                                                OK,
                                            )
                                        } else if rules_count > 0 {
                                            (
                                                format!(
                                                    "Pausado • {rules_count} tecla(s) • [{toggle_label}]"
                                                ),
                                                ACCENT,
                                            )
                                        } else {
                                            ("Sem hotkeys configuradas".to_string(), MUTED)
                                        };
                                        ui.horizontal(|ui| {
                                            status_dot(ui, macro_col, 3.5);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(macro_text)
                                                        .color(macro_col)
                                                        .size(11.5),
                                                )
                                                .truncate(),
                                            );
                                        });

                                        ui.add_space(8.0);

                                        // 3. Card Footer Action Buttons
                                        ui.scope(|ui| {
                                            ui.spacing_mut().button_padding = Vec2::new(8.0, 5.0);
                                            if rules_count > 0 {
                                                let btn_w = ((inner_w - 6.0) * 0.5).max(80.0);
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    if is_macro_active {
                                                        if danger_button(
                                                            ui,
                                                            &format!("⏸ Pausar ({toggle_label})"),
                                                            Some(Vec2::new(btn_w, 28.0)),
                                                            11.0,
                                                        )
                                                        .on_hover_text(
                                                            "Pausar o envio autônomo de hotkeys apenas para esta janela",
                                                        )
                                                        .clicked()
                                                        {
                                                            self.set_game_macro_active(
                                                                game.pid,
                                                                &game.normalized_name,
                                                                false,
                                                            );
                                                        }
                                                    } else {
                                                        let can_start = enabled_rules_count > 0;
                                                        let start_btn = ui
                                                            .add_enabled_ui(can_start, |ui| {
                                                                primary_button(
                                                                    ui,
                                                                    &format!(
                                                                        "▶ Iniciar ({toggle_label})"
                                                                    ),
                                                                    Some(Vec2::new(btn_w, 28.0)),
                                                                    11.0,
                                                                )
                                                            })
                                                            .inner;
                                                        if start_btn
                                                            .on_hover_text(
                                                                "Iniciar o envio autônomo de hotkeys apenas para esta janela",
                                                            )
                                                            .clicked()
                                                        {
                                                            self.set_game_macro_active(
                                                                game.pid,
                                                                &game.normalized_name,
                                                                true,
                                                            );
                                                        }
                                                    }

                                                    if secondary_button(
                                                        ui,
                                                        RichText::new(format!(
                                                            "Hotkeys ({rules_count})"
                                                        ))
                                                        .color(TEXT)
                                                        .size(11.0)
                                                        .strong(),
                                                        Some(Vec2::new(btn_w, 28.0)),
                                                    )
                                                    .on_hover_text(
                                                        "Configurar hotkeys exclusivas para esta janela do jogo",
                                                    )
                                                    .clicked()
                                                    {
                                                        self.open_macro_modal_for_game(
                                                            game.pid,
                                                            &game.name,
                                                            &game.normalized_name,
                                                        );
                                                    }
                                                });
                                            } else if secondary_button(
                                                ui,
                                                RichText::new("Configurar Hotkeys")
                                                    .color(TEXT)
                                                    .size(11.5)
                                                    .strong(),
                                                Some(Vec2::new(inner_w, 28.0)),
                                            )
                                            .on_hover_text(
                                                "Configurar envio autônomo de teclas exclusivo para esta janela do jogo",
                                            )
                                            .clicked()
                                            {
                                                self.open_macro_modal_for_game(
                                                    game.pid,
                                                    &game.name,
                                                    &game.normalized_name,
                                                );
                                            }
                                        });
                                    });
                            },
                        );
                    }
                });
                ui.add_space(10.0);
            }
        }
    }
}
