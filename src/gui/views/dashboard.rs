//! Main dashboard: responsive game/log panels and the sidebar controls.

use super::*;

impl GuiApp {
    pub(crate) fn draw_body(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        if !self.config_valid {
            egui::Frame::new()
                .fill(Color32::from_rgb(55, 25, 22))
                .stroke(Stroke::new(1.0, WARN))
                .corner_radius(8.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Configuração inválida. Otimizações e gravações estão bloqueadas para preservar o perfil. Use ‘Recarregar do Perfil’ após corrigir o arquivo.")
                            .color(TEXT)
                            .strong(),
                    );
                });
            ui.add_space(6.0);
        }
        let available = ui.available_height().max(1.0);
        let width = ui.available_width();
        if narrow_layout(width) || available < 340.0 {
            let content_w = (width - ui.spacing().scroll.bar_width - 4.0).max(280.0);
            egui::ScrollArea::vertical()
                .id_salt(SCROLL_AREA_IDS[0])
                .max_height(available)
                .show(ui, |ui| {
                    ui.set_width(content_w);
                    self.draw_game_panels(ui, available, false);
                    ui.add_space(12.0);
                    self.draw_controls(ui);
                });
        } else {
            let gap = ui.spacing().item_spacing.x;
            let sidebar_width = (width * 0.34).clamp(260.0, 330.0);
            let main_width = (width - sidebar_width - gap).max(280.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(main_width, available),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.draw_game_panels(ui, available, true),
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(sidebar_width, available),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt(SCROLL_AREA_IDS[3])
                            .max_height(available)
                            .auto_shrink([false; 2])
                            .show(ui, |ui| self.draw_controls(ui));
                    },
                );
            });
        }
    }

    fn draw_game_panels(&mut self, ui: &mut egui::Ui, available: f32, contain_scroll: bool) {
        let (list_h, log_h) = if contain_scroll {
            let usable = (available - 82.0).max(220.0);
            let list_h = (usable * 0.68).max(160.0);
            let log_h = (usable - list_h).max(88.0);
            (list_h, log_h)
        } else {
            (260.0, 150.0)
        };

        section_label(ui, "JOGOS EM EXECUÇÃO");
        egui::Frame::new()
            .fill(BG_RAISED)
            .stroke(Stroke::new(1.0, STROKE))
            .corner_radius(10.0)
            .inner_margin(12.0)
            .show(ui, |ui| {
                let list = egui::ScrollArea::vertical()
                    .id_salt(SCROLL_AREA_IDS[1])
                    .max_height(list_h)
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        self.draw_games(ui);
                    });
                if contain_scroll {
                    contain_list_scroll(ui, list.inner_rect);
                }
            });

        ui.add_space(10.0);
        section_label(ui, "LOG DE ATIVIDADES DO TÚNEL & SISTEMA");
        egui::Frame::new()
            .fill(Color32::from_rgb(11, 13, 17))
            .stroke(Stroke::new(1.0, STROKE))
            .corner_radius(10.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                let rest = if contain_scroll {
                    ui.available_height().min(log_h).max(75.0)
                } else {
                    log_h
                };
                let log = egui::ScrollArea::vertical()
                    .id_salt(SCROLL_AREA_IDS[2])
                    .max_height(rest)
                    .auto_shrink([false; 2])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        for line in self.logs.iter().rev().take(50).rev() {
                            let col = if line.contains("Túnel VPS") {
                                TUNNEL_COLOR
                            } else if line.contains("Otimização") || line.contains("ok") {
                                OK
                            } else if line.contains("Erro") || line.contains("Falha") {
                                WARN
                            } else {
                                MUTED
                            };
                            ui.label(RichText::new(line).color(col).size(12.0).monospace());
                        }
                    });
                if contain_scroll {
                    contain_list_scroll(ui, log.inner_rect);
                }
            });
    }

    fn draw_controls(&mut self, ui: &mut egui::Ui) {
        section_label(ui, "AÇÕES");
        egui::Frame::new()
            .fill(BG_RAISED)
            .stroke(Stroke::new(1.0, STROKE))
            .corner_radius(10.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                let full_w = ui.available_width();
                if secondary_button(
                    ui,
                    RichText::new("Atualizar Detecção").color(TEXT).strong(),
                    Some(Vec2::new(full_w, 34.0)),
                )
                .clicked()
                {
                    let _ = self.ui_tx.send(UiCmd::Scan);
                }
                ui.add_space(6.0);
                if self.watching {
                    if danger_button(ui, "Parar Vigilância", Some(Vec2::new(full_w, 34.0)), 13.0)
                        .clicked()
                    {
                        self.watching = false;
                        self.app_config.gui.watch_enabled = false;
                        let _ = self.ui_tx.send(UiCmd::StopWatch);
                        self.save_app_config();
                    }
                } else if self.config_valid
                    && secondary_button(
                        ui,
                        RichText::new("Vigiar Automaticamente").color(TEXT).strong(),
                        Some(Vec2::new(full_w, 34.0)),
                    )
                    .clicked()
                {
                    self.watching = true;
                    self.app_config.gui.watch_enabled = true;
                    let _ = self.ui_tx.send(UiCmd::StartWatch {
                        interval: self.watch_interval,
                        trim_game: self.trim_game_memory,
                    });
                    self.save_app_config();
                }
            });

        ui.add_space(10.0);
        section_label(ui, "AJUSTES");
        egui::Frame::new()
            .fill(BG_RAISED)
            .stroke(Stroke::new(1.0, STROKE))
            .corner_radius(10.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                let full_w = ui.available_width();
                if ui
                    .checkbox(
                        &mut self.autostart,
                        RichText::new("Iniciar ao entrar na sessão")
                            .color(TEXT)
                            .size(13.0),
                    )
                    .on_hover_text(if cfg!(windows) {
                        "O Windows pedirá autorização de administrador (UAC) ao entrar."
                    } else {
                        "Abre o Game Optimizer ao entrar na sessão gráfica."
                    })
                    .changed()
                {
                    let requested = self.autostart;
                    match autostart::set_enabled(requested) {
                        Ok(()) => self.push_log(if self.autostart {
                            "Inicialização automática ativada."
                        } else {
                            "Inicialização automática desativada."
                        }),
                        Err(err) => {
                            self.autostart = autostart::is_enabled();
                            self.push_log(format!(
                                "Falha ao alterar inicialização automática: {err}"
                            ));
                        }
                    }
                }

                #[cfg(windows)]
                {
                    ui.add_space(4.0);
                    if ui
                        .checkbox(
                            &mut self.trim_game_memory,
                            RichText::new("Trim de memória nos Jogos")
                                .color(TEXT)
                                .size(13.0),
                        )
                        .changed()
                    {
                        self.push_log(if self.trim_game_memory {
                            "Trim de memória ativado EXCLUSIVAMENTE para jogos."
                        } else {
                            "Trim de memória de jogos desativado."
                        });
                        self.app_config.trim_game_memory = self.trim_game_memory;
                        if self.watching {
                            let _ = self.ui_tx.send(UiCmd::StartWatch {
                                interval: self.watch_interval,
                                trim_game: self.trim_game_memory,
                            });
                        }
                        self.save_app_config();
                    }
                    ui.label(
                        RichText::new(
                            "Focado apenas nos jogos ativos. Apps em 2º plano nunca sofrem trim.",
                        )
                        .color(MUTED)
                        .size(11.0),
                    );
                }

                ui.add_space(8.0);
                ui.label(
                    RichText::new("Intervalo de vigilância (s)")
                        .color(MUTED)
                        .size(12.0),
                );
                ui.spacing_mut().slider_width = (full_w - 75.0).max(100.0);
                let interval_changed = ui
                    .add(
                        egui::Slider::new(&mut self.watch_interval, 15..=120)
                            .clamping(egui::SliderClamping::Always),
                    )
                    .changed();
                if interval_changed {
                    self.app_config.gui.watch_interval_secs = self.watch_interval;
                    if self.watching {
                        let _ = self.ui_tx.send(UiCmd::StartWatch {
                            interval: self.watch_interval,
                            trim_game: self.trim_game_memory,
                        });
                    }
                    self.save_app_config();
                }

                ui.add_space(6.0);
                if secondary_button(
                    ui,
                    RichText::new("Gerenciar Jogos & Processos")
                        .color(TEXT)
                        .strong(),
                    Some(Vec2::new(full_w, 34.0)),
                )
                .clicked()
                {
                    self.active_modal = Some(ActiveModal::Process);
                    self.process_tab = ProcessTab::RunningProcesses;
                    self.refresh_running_processes();
                }

                ui.add_space(10.0);
                section_label(ui, "TÚNEL WIREGUARD (VPS)");

                if styled_button(
                    ui,
                    RichText::new("Importar / Reimportar (.conf)")
                        .color(ACCENT)
                        .strong(),
                    Some(Vec2::new(full_w, 34.0)),
                    ACCENT_SOFT,
                    Color32::from_rgb(78, 56, 24),
                    Color32::from_rgb(96, 68, 28),
                    Stroke::new(1.0, ACCENT.gamma_multiply(0.7)),
                    7,
                )
                .on_hover_text(
                    "Selecione um arquivo .conf do WireGuard para importar ou reimportar suas credenciais imediatamente",
                )
                .clicked()
                {
                    self.import_conf_file();
                }

                ui.add_space(4.0);
                if secondary_button(
                    ui,
                    RichText::new("Configurações do Túnel")
                        .color(TEXT)
                        .strong(),
                    Some(Vec2::new(full_w, 32.0)),
                )
                .on_hover_text(
                    "Abra a janela de opções do túnel WireGuard, ping da VPS e rotas ativas",
                )
                .clicked()
                {
                    self.active_modal = Some(ActiveModal::Tunnel);
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Perfil:").color(MUTED).size(11.0));
                    let path_str = self.config_path.display().to_string();
                    ui.add(
                        egui::Label::new(
                            RichText::new(&path_str)
                                .color(ACCENT)
                                .size(11.0)
                                .monospace(),
                        )
                        .truncate(),
                    )
                    .on_hover_text(path_str);
                });
            });
    }
}
