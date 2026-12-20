//! Macro automation modal: fixed header/footer around a single scrollable
//! rule list, sized to most of the viewport.

use super::*;

impl GuiApp {
    #[allow(clippy::too_many_arguments)]
    fn draw_macro_modal_content(
        &mut self,
        ui: &mut egui::Ui,
        target_pid: u32,
        norm_name: &str,
        display_name: &str,
        profile_key: &str,
        mut profile: GameMacroProfile,
        running_games: &[crate::ProcessSnapshot],
        is_running: bool,
        is_active: bool,
        waiting_for_next_cycle: bool,
        current_step_idx: Option<usize>,
        window_title: Option<&str>,
        total_sent: u64,
        rule_triggers: &[u64],
    ) {
        egui::Panel::top("macro-modal-header")
            .frame(egui::Frame::NONE)
            .show_separator_line(false)
            .show(ui, |ui| {
                self.draw_macro_modal_header(
                    ui,
                    target_pid,
                    norm_name,
                    display_name,
                    profile_key,
                    &mut profile,
                    running_games,
                    is_running,
                    is_active,
                    window_title,
                    total_sent,
                );
            });

        egui::Panel::bottom("macro-modal-footer")
            .frame(egui::Frame::NONE)
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
                self.draw_macro_modal_footer(ui, target_pid, norm_name, &mut profile);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                ui.add_space(8.0);
                self.draw_macro_modal_rules(
                    ui,
                    target_pid,
                    norm_name,
                    &profile,
                    is_active,
                    waiting_for_next_cycle,
                    current_step_idx,
                    rule_triggers,
                );
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_macro_modal_header(
        &mut self,
        ui: &mut egui::Ui,
        target_pid: u32,
        norm_name: &str,
        display_name: &str,
        profile_key: &str,
        profile: &mut GameMacroProfile,
        running_games: &[crate::ProcessSnapshot],
        is_running: bool,
        is_active: bool,
        window_title: Option<&str>,
        total_sent: u64,
    ) {
        if self.recording_macro_sequence || self.capturing_macro_key_for.is_some() {
            let banner_text = if self.recording_macro_sequence {
                "Gravação ativa: pressione as teclas no teclado na ordem desejada ou Esc para parar."
            } else {
                "Aguardando tecla: pressione qualquer tecla do teclado para definir ou Esc para cancelar."
            };
            let btn_label = if self.recording_macro_sequence {
                "Parar gravação"
            } else {
                "Cancelar"
            };
            egui::Frame::new()
                .fill(ACCENT_SOFT)
                .stroke(Stroke::new(1.0, ACCENT))
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        status_dot(ui, ACCENT, 4.0);
                        let msg_w = (ui.available_width() - 135.0).max(120.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(msg_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.label(
                                    RichText::new(banner_text).color(ACCENT).strong().size(12.0),
                                );
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary_button(
                                ui,
                                RichText::new(btn_label).color(TEXT).size(11.5),
                                None,
                            )
                            .clicked()
                            {
                                self.recording_macro_sequence = false;
                                self.capturing_macro_key_for = None;
                            }
                        });
                    });
                });
            ui.add_space(8.0);
        }

        #[cfg(target_os = "linux")]
        {
            ui.label(
                RichText::new("O macro pode continuar em segundo plano. Use o atalho com o jogo em foco para iniciar ou pausar.")
                    .color(MUTED)
                    .size(11.5),
            );
            ui.add_space(6.0);
        }

        // 1. Multi-window switcher if multiple game windows are open
        if running_games.len() > 1 {
            section_label(ui, "JANELA SELECIONADA");
            ui.horizontal_wrapped(|ui| {
                for g in running_games {
                    let selected = g.pid == target_pid;
                    let g_status = self.macro_statuses.iter().find(|s| s.pid == g.pid);
                    let g_active = g_status.is_some_and(|s| s.active);
                    let g_win_title = g_status
                        .and_then(|s| s.window_title.as_deref())
                        .map(str::trim)
                        .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case(&g.name));
                    let status_mark = if g_active { "●" } else { "○" };
                    let btn_label = match g_win_title {
                        Some(t) => format!("{status_mark} {} • {t} (PID {})", g.name, g.pid),
                        None => format!("{status_mark} {} (PID {})", g.name, g.pid),
                    };
                    if styled_button(
                        ui,
                        RichText::new(btn_label)
                            .color(if g_active {
                                OK
                            } else if selected {
                                ACCENT
                            } else {
                                TEXT
                            })
                            .size(11.5)
                            .strong(),
                        None,
                        if selected { ACCENT_SOFT } else { BG_RAISED },
                        BG_ROW,
                        ACCENT_SOFT,
                        Stroke::new(1.0, if selected { ACCENT } else { STROKE }),
                        6,
                    )
                    .clicked()
                    {
                        self.macro_target_pid = Some(g.pid);
                        self.macro_target_name = g.name.clone();
                        self.macro_target_normalized = g.normalized_name.clone();
                        self.capturing_macro_key_for = None;
                        self.recording_macro_sequence = false;
                        self.confirm_clear_macros = false;
                    }
                }
            });
            ui.add_space(8.0);
        }

        // 2. Top Control Card (Status + Play/Pause Button cleanly separated)
        egui::Frame::new()
            .fill(BG_RAISED)
            .stroke(Stroke::new(1.2, if is_active { OK } else { STROKE }))
            .corner_radius(10.0)
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (dot_col, status_title) = if !is_running {
                        (MUTED, "PROCESSO ENCERRADO")
                    } else if is_active {
                        (OK, "AUTOMAÇÃO EM EXECUÇÃO NESTA JANELA")
                    } else {
                        (ACCENT, "AUTOMAÇÃO PAUSADA NESTA JANELA")
                    };

                    let left_w = (ui.available_width() - 196.0).max(140.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_max_width(left_w);
                            ui.horizontal(|ui| {
                                status_dot(ui, dot_col, 5.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(status_title)
                                            .color(dot_col)
                                            .strong()
                                            .size(13.0),
                                    )
                                    .truncate(),
                                );
                            });
                            let win_desc = match window_title {
                                Some(t) => format!(
                                    "Janela: \"{t}\" (PID {target_pid}) • Ações enviadas: {total_sent}"
                                ),
                                None => format!(
                                    "Processo: {display_name} (PID {target_pid}) • Ações enviadas: {total_sent}"
                                ),
                            };
                            ui.add(
                                egui::Label::new(RichText::new(win_desc).color(TEXT).size(12.0))
                                    .truncate(),
                            );
                        },
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let can_start =
                            is_running && profile.rules.iter().any(MacroRule::is_ready);
                        if is_active {
                            if danger_button(
                                ui,
                                "⏸  Pausar Automação",
                                Some(Vec2::new(184.0, 36.0)),
                                12.5,
                            )
                            .clicked()
                            {
                                self.set_game_macro_active(target_pid, norm_name, false);
                            }
                        } else {
                            let btn = ui
                                .add_enabled_ui(can_start, |ui| {
                                    primary_button(
                                        ui,
                                        "▶  Iniciar Automação",
                                        Some(Vec2::new(184.0, 36.0)),
                                        12.5,
                                    )
                                })
                                .inner;
                            if btn
                                .on_disabled_hover_text(
                                    "Adicione pelo menos 1 passo abaixo para iniciar",
                                )
                                .clicked()
                            {
                                self.set_game_macro_active(target_pid, norm_name, true);
                            }
                        }
                    });
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                // Execution Mode selector
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Modo de reprodução:")
                            .color(MUTED)
                            .size(12.0)
                            .strong(),
                    );
                    let is_seq = profile.mode == MacroExecutionMode::Sequential;
                    if styled_button(
                        ui,
                        RichText::new("1 → 2 → 3  Em Sequência")
                            .color(if is_seq { ACCENT } else { TEXT })
                            .size(11.5)
                            .strong(),
                        None,
                        if is_seq { ACCENT_SOFT } else { BG_ROW },
                        Color32::from_rgb(45, 52, 66),
                        ACCENT_SOFT,
                        Stroke::new(1.0, if is_seq { ACCENT } else { STROKE }),
                        6,
                    )
                    .on_hover_text(
                        "Executa a sequência de teclas em ordem (ex: 50ms entre elas) e aguarda o tempo de disparo configurado para repetir a sequência",
                    )
                    .clicked()
                        && !is_seq
                    {
                        self.update_game_macro_rules(
                            target_pid,
                            norm_name,
                            MacroExecutionMode::Sequential,
                            profile.cycle_interval_ms,
                            profile.toggle_key.clone(),
                            profile.rules.clone(),
                        );
                    }

                    if styled_button(
                        ui,
                        RichText::new("Simultâneo (Timers independentes)")
                            .color(if !is_seq { ACCENT } else { TEXT })
                            .size(11.5)
                            .strong(),
                        None,
                        if !is_seq { ACCENT_SOFT } else { BG_ROW },
                        Color32::from_rgb(45, 52, 66),
                        ACCENT_SOFT,
                        Stroke::new(1.0, if !is_seq { ACCENT } else { STROKE }),
                        6,
                    )
                    .on_hover_text(
                        "Cada tecla tem seu próprio cronômetro separado e dispara independentemente das outras",
                    )
                    .clicked()
                        && is_seq
                    {
                        self.update_game_macro_rules(
                            target_pid,
                            norm_name,
                            MacroExecutionMode::Parallel,
                            profile.cycle_interval_ms,
                            profile.toggle_key.clone(),
                            profile.rules.clone(),
                        );
                    }
                });

                if profile.mode == MacroExecutionMode::Sequential {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("Disparar a sequência a cada:")
                                .color(TEXT)
                                .size(12.0)
                                .strong(),
                        );
                        let mut cycle_ms = profile.cycle_interval_ms;
                        if ui
                            .add(
                                egui::DragValue::new(&mut cycle_ms)
                                    .speed(100.0)
                                    .range(MIN_MACRO_INTERVAL_MS..=MAX_MACRO_INTERVAL_MS)
                                    .suffix(" ms"),
                            )
                            .on_hover_text(
                                "Tempo de espera após terminar a sequência completa antes de disparar o Passo 1 novamente (ex: 5000 ms = 5 segundos)",
                            )
                            .changed()
                        {
                            profile.cycle_interval_ms = cycle_ms;
                            self.update_game_macro_rules(
                                target_pid,
                                norm_name,
                                profile.mode,
                                cycle_ms,
                                profile.toggle_key.clone(),
                                profile.rules.clone(),
                            );
                        }
                        ui.label(
                            RichText::new(format!(
                                "({:.1}s)",
                                profile.cycle_interval_ms as f64 / 1000.0
                            ))
                            .color(ACCENT)
                            .size(11.5)
                            .strong()
                            .monospace(),
                        );

                        for (lbl, ms) in [
                            ("1s", 1_000u64),
                            ("2s", 2_000),
                            ("3s", 3_000),
                            ("5s", 5_000),
                            ("10s", 10_000),
                            ("15s", 15_000),
                            ("30s", 30_000),
                        ] {
                            let active_preset = profile.cycle_interval_ms == ms;
                            if styled_button(
                                ui,
                                RichText::new(lbl)
                                    .color(if active_preset { ACCENT } else { MUTED })
                                    .size(11.0)
                                    .strong(),
                                None,
                                if active_preset { ACCENT_SOFT } else { BG_ROW },
                                Color32::from_rgb(45, 52, 66),
                                ACCENT_SOFT,
                                Stroke::new(1.0, if active_preset { ACCENT } else { STROKE }),
                                5,
                            )
                            .on_hover_text(format!(
                                "Repetir a sequência inteira a cada {lbl} ({ms} ms)"
                            ))
                            .clicked()
                            {
                                profile.cycle_interval_ms = ms;
                                self.update_game_macro_rules(
                                    target_pid,
                                    norm_name,
                                    profile.mode,
                                    ms,
                                    profile.toggle_key.clone(),
                                    profile.rules.clone(),
                                );
                            }
                        }
                    });
                }

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Atalho para Parar / Iniciar no jogo:")
                            .color(TEXT)
                            .size(12.0)
                            .strong(),
                    );
                    if key_combo_box(
                        ui,
                        "macro-window-toggle-key",
                        &mut profile.toggle_key,
                        140.0,
                        true,
                        true,
                    ) {
                        self.update_game_macro_rules(
                            target_pid,
                            norm_name,
                            profile.mode,
                            profile.cycle_interval_ms,
                            profile.toggle_key.clone(),
                            profile.rules.clone(),
                        );
                    }

                    let is_cap_toggle = self.capturing_macro_key_for == Some(None);
                    if styled_button(
                        ui,
                        RichText::new(if is_cap_toggle {
                            "Aperte a tecla... (Esc)"
                        } else {
                            "Capturar"
                        })
                        .color(if is_cap_toggle { ACCENT } else { MUTED })
                        .size(11.0),
                        None,
                        if is_cap_toggle { ACCENT_SOFT } else { BG_ROW },
                        Color32::from_rgb(45, 52, 66),
                        ACCENT_SOFT,
                        Stroke::new(1.0, if is_cap_toggle { ACCENT } else { STROKE }),
                        5,
                    )
                    .on_hover_text(
                        "Clique e aperte a tecla que deseja usar dentro da janela do jogo para ligar/desligar o macro naquela janela",
                    )
                    .clicked()
                    {
                        self.recording_macro_sequence = false;
                        self.confirm_clear_macros = false;
                        self.capturing_macro_key_for =
                            if is_cap_toggle { None } else { Some(None) };
                    }

                    ui.label(
                        RichText::new(if profile.toggle_key.is_empty() {
                            "(Atalho desativado)".to_string()
                        } else {
                            format!(
                                "• Alterna apenas nesta janela ({})",
                                key_display_label(&profile.toggle_key)
                            )
                        })
                        .color(MUTED)
                        .size(11.0),
                    );
                });

                ui.add_space(4.0);
                let mode_hint = match profile.mode {
                    MacroExecutionMode::Sequential => {
                        "Executa os passos em ordem (ex: 50 ms entre teclas) e, após o último, aguarda o intervalo de ciclo acima antes de repetir."
                    }
                    MacroExecutionMode::Parallel => {
                        "Cada tecla da lista roda em seu próprio intervalo de tempo de forma independente."
                    }
                };
                ui.label(RichText::new(mode_hint).color(MUTED).size(11.0));

                ui.add_space(4.0);
                let mut auto_start = profile.auto_start;
                if ui
                    .checkbox(
                        &mut auto_start,
                        RichText::new(
                            "Iniciar automaticamente quando esta janela do jogo abrir (Opcional)",
                        )
                        .color(MUTED)
                        .size(11.5),
                    )
                    .changed()
                {
                    self.app_config
                        .macros
                        .entry(profile_key.to_string())
                        .or_default()
                        .auto_start = auto_start;
                    self.save_app_config();
                }
            });
        ui.add_space(4.0);
    }

    fn draw_macro_modal_footer(
        &mut self,
        ui: &mut egui::Ui,
        target_pid: u32,
        norm_name: &str,
        profile: &mut GameMacroProfile,
    ) {
        // 3. Toolbar (clean wrapped layout, no separator or RTL inside wrap)
        ui.horizontal_wrapped(|ui| {
            if primary_button(ui, "+ Adicionar Passo", None, 12.0)
                .on_hover_text(
                    "Adiciona um novo passo na sequência e aguarda você pressionar ou selecionar a tecla",
                )
                .clicked()
            {
                self.recording_macro_sequence = false;
                self.confirm_clear_macros = false;
                let mut updated = profile.rules.clone();
                let new_idx = updated.len();
                updated.push(
                    MacroRule {
                        label: String::new(),
                        key: String::new(),
                        interval_ms: self.default_macro_delay_ms,
                        hold_ms: DEFAULT_MACRO_HOLD_MS,
                        enabled: true,
                    }
                    .normalized(),
                );
                self.capturing_macro_key_for = Some(Some(new_idx));
                self.update_game_macro_rules(
                    target_pid,
                    norm_name,
                    profile.mode,
                    profile.cycle_interval_ms,
                    profile.toggle_key.clone(),
                    updated,
                );
            }

            let rec_active = self.recording_macro_sequence;
            if styled_button(
                ui,
                RichText::new(if rec_active {
                    "Parar Gravação (Esc)"
                } else {
                    "● Gravar Sequência"
                })
                .color(if rec_active { ACCENT } else { TEXT })
                .strong()
                .size(12.0),
                None,
                if rec_active { ACCENT_SOFT } else { BG_RAISED },
                BG_ROW,
                ACCENT_SOFT,
                Stroke::new(1.0, if rec_active { ACCENT } else { STROKE }),
                7,
            )
            .on_hover_text(
                "Clique e vá apertando as teclas no teclado na ordem desejada; cada tecla será adicionada com o intervalo ao lado",
            )
            .clicked()
            {
                self.recording_macro_sequence = !rec_active;
                self.capturing_macro_key_for = None;
                self.confirm_clear_macros = false;
            }

            ui.label(
                RichText::new("Tempo entre teclas:")
                    .color(MUTED)
                    .size(11.5),
            );
            ui.add(
                egui::DragValue::new(&mut self.default_macro_delay_ms)
                    .speed(5.0)
                    .range(MIN_MACRO_INTERVAL_MS..=MAX_MACRO_INTERVAL_MS)
                    .suffix(" ms"),
            )
            .on_hover_text(
                "Intervalo padrão entre uma tecla e a próxima da sequência (ex: 50 ms)",
            );

            if !profile.rules.is_empty() {
                if secondary_button(
                    ui,
                    RichText::new(format!(
                        "Aplicar {} ms a todos",
                        self.default_macro_delay_ms
                    ))
                    .color(TEXT)
                    .size(11.0),
                    None,
                )
                .on_hover_text(
                    "Define este intervalo entre teclas em todos os passos da sequência abaixo",
                )
                .clicked()
                {
                    self.confirm_clear_macros = false;
                    let updated: Vec<MacroRule> = profile
                        .rules
                        .iter()
                        .cloned()
                        .map(|mut r| {
                            r.interval_ms = self.default_macro_delay_ms;
                            r.normalized()
                        })
                        .collect();
                    self.update_game_macro_rules(
                        target_pid,
                        norm_name,
                        profile.mode,
                        profile.cycle_interval_ms,
                        profile.toggle_key.clone(),
                        updated,
                    );
                }

                if self.confirm_clear_macros {
                    if danger_button(ui, "Confirmar Limpar", None, 11.0).clicked() {
                        self.recording_macro_sequence = false;
                        self.capturing_macro_key_for = None;
                        self.confirm_clear_macros = false;
                        self.set_game_macro_active(target_pid, norm_name, false);
                        self.update_game_macro_rules(
                            target_pid,
                            norm_name,
                            profile.mode,
                            profile.cycle_interval_ms,
                            profile.toggle_key.clone(),
                            Vec::new(),
                        );
                    }
                    if secondary_button(
                        ui,
                        RichText::new("Cancelar").color(MUTED).size(11.0),
                        None,
                    )
                    .clicked()
                    {
                        self.confirm_clear_macros = false;
                    }
                } else if secondary_button(
                    ui,
                    RichText::new("Limpar Tudo").color(MUTED).size(11.0),
                    None,
                )
                .clicked()
                {
                    self.confirm_clear_macros = true;
                }
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_macro_modal_rules(
        &mut self,
        ui: &mut egui::Ui,
        target_pid: u32,
        norm_name: &str,
        profile: &GameMacroProfile,
        is_active: bool,
        waiting_for_next_cycle: bool,
        current_step_idx: Option<usize>,
        rule_triggers: &[u64],
    ) {
        // 4. Unified Step-by-Step Sequence List
        if profile.rules.is_empty() {
            egui::Frame::new()
                .fill(BG_RAISED)
                .stroke(Stroke::new(1.0, STROKE))
                .corner_radius(8.0)
                .inner_margin(20.0)
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Nenhum passo configurado ainda.")
                                .color(TEXT)
                                .strong()
                                .size(13.5),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "Use '+ Adicionar Passo' ou '● Gravar Sequência' no rodapé para definir suas teclas na ordem desejada (padrão: 50 ms entre cada tecla).",
                            )
                            .color(MUTED)
                            .size(12.0),
                        );
                    });
                });
        } else {
            let list_h = ui.available_height().max(0.0);
            let list = egui::ScrollArea::vertical()
                .id_salt(SCROLL_AREA_IDS[12])
                .max_height(list_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    self.draw_macro_steps_list(
                        ui,
                        target_pid,
                        norm_name,
                        profile,
                        is_active,
                        waiting_for_next_cycle,
                        current_step_idx,
                        rule_triggers,
                    );
                });
            contain_list_scroll(ui, list.inner_rect);
        }
    }

    pub(super) fn draw_macro_modal(&mut self, ctx: &egui::Context) {
        let Some(target_pid) = self.macro_target_pid else {
            self.active_modal = None;
            return;
        };

        // Keep target metadata synced if the user switches between running game windows
        let running_games = self
            .report
            .as_ref()
            .map(|r| r.games.clone())
            .unwrap_or_default();
        if let Some(g) = running_games.iter().find(|g| g.pid == target_pid) {
            self.macro_target_name = g.name.clone();
            self.macro_target_normalized = g.normalized_name.clone();
        }

        let norm_name = self.macro_target_normalized.clone();
        let display_name = if self.macro_target_name.is_empty() {
            norm_name.clone()
        } else {
            self.macro_target_name.clone()
        };

        let inst_status = self
            .macro_statuses
            .iter()
            .find(|s| s.pid == target_pid)
            .cloned();
        let is_running = running_games.iter().any(|g| g.pid == target_pid);
        let is_active = inst_status.as_ref().is_some_and(|s| s.active);
        let waiting_for_next_cycle = inst_status
            .as_ref()
            .is_some_and(|s| s.waiting_for_next_cycle);
        let current_step_idx = inst_status.as_ref().and_then(|s| s.current_step_index);
        let window_title = inst_status.as_ref().and_then(|s| s.window_title.clone());
        let total_sent = inst_status.as_ref().map(|s| s.total_triggers).unwrap_or(0);
        let rule_triggers = inst_status
            .as_ref()
            .map(|s| s.rule_triggers.clone())
            .unwrap_or_default();

        let profile_key =
            self.instance_profile_key(&norm_name, window_title.as_deref(), target_pid);
        let mut profile: GameMacroProfile = self
            .app_config
            .macros
            .get(&profile_key)
            .cloned()
            .unwrap_or_default()
            .normalized();
        if let Some(st) = &inst_status {
            profile.mode = st.mode;
            profile.cycle_interval_ms = if st.cycle_interval_ms > 0 {
                st.cycle_interval_ms
            } else {
                DEFAULT_CYCLE_INTERVAL_MS
            };
            profile.toggle_key = st.toggle_key.clone();
            profile.rules = st.rules.clone();
        }

        // Handle continuous sequence recording or single-step / toggle-key capture
        let mut escape_consumed = false;
        if self.recording_macro_sequence {
            let mut captured_codes: Vec<&'static str> = Vec::new();
            let mut stop_recording = false;
            ctx.input_mut(|input| {
                if input.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                    stop_recording = true;
                    return;
                }
                for event in &input.events {
                    if let egui::Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        ..
                    } = event
                    {
                        if let Some(code) = egui_key_to_code(*key) {
                            captured_codes.push(code);
                        }
                    }
                }
            });
            if stop_recording {
                self.recording_macro_sequence = false;
                escape_consumed = true;
            } else if !captured_codes.is_empty() {
                for code in captured_codes {
                    profile.rules.push(
                        MacroRule {
                            label: String::new(),
                            key: code.to_string(),
                            interval_ms: self.default_macro_delay_ms,
                            hold_ms: DEFAULT_MACRO_HOLD_MS,
                            enabled: true,
                        }
                        .normalized(),
                    );
                }
                self.update_game_macro_rules(
                    target_pid,
                    &norm_name,
                    profile.mode,
                    profile.cycle_interval_ms,
                    profile.toggle_key.clone(),
                    profile.rules.clone(),
                );
            }
        } else if let Some(target_slot) = self.capturing_macro_key_for {
            let mut captured_code: Option<&'static str> = None;
            let mut cancel_capture = false;
            ctx.input_mut(|input| {
                if input.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                    cancel_capture = true;
                    return;
                }
                for event in &input.events {
                    if let egui::Event::Key {
                        key, pressed: true, ..
                    } = event
                    {
                        if let Some(code) = egui_key_to_code(*key) {
                            captured_code = Some(code);
                            break;
                        }
                    }
                }
            });
            if cancel_capture {
                self.capturing_macro_key_for = None;
                escape_consumed = true;
            } else if let Some(code) = captured_code {
                self.capturing_macro_key_for = None;
                match target_slot {
                    None => {
                        profile.toggle_key = code.to_string();
                        self.update_game_macro_rules(
                            target_pid,
                            &norm_name,
                            profile.mode,
                            profile.cycle_interval_ms,
                            profile.toggle_key.clone(),
                            profile.rules.clone(),
                        );
                    }
                    Some(rule_idx) => {
                        if let Some(rule) = profile.rules.get_mut(rule_idx) {
                            rule.key = code.to_string();
                            self.update_game_macro_rules(
                                target_pid,
                                &norm_name,
                                profile.mode,
                                profile.cycle_interval_ms,
                                profile.toggle_key.clone(),
                                profile.rules.clone(),
                            );
                        }
                    }
                }
            }
        }

        let subtitle = match &window_title {
            Some(t) if !t.trim().is_empty() && !t.eq_ignore_ascii_case(&display_name) => {
                format!("{display_name} • \"{t}\" (PID {target_pid})")
            }
            _ => format!("{display_name} (PID {target_pid})"),
        };
        let allow_escape_close = !escape_consumed
            && !self.recording_macro_sequence
            && self.capturing_macro_key_for.is_none();

        let (should_close, ()) = show_centered_modal(
            ctx,
            "macro_modal",
            "Automação de Teclas (Macros)",
            Some(&subtitle),
            macro_modal_ideal_size(ctx.content_rect()),
            true,
            allow_escape_close,
            |ui| {
                self.draw_macro_modal_content(
                    ui,
                    target_pid,
                    &norm_name,
                    &display_name,
                    &profile_key,
                    profile,
                    &running_games,
                    is_running,
                    is_active,
                    waiting_for_next_cycle,
                    current_step_idx,
                    window_title.as_deref(),
                    total_sent,
                    &rule_triggers,
                );
            },
        );

        if should_close {
            self.active_modal = None;
            self.capturing_macro_key_for = None;
            self.recording_macro_sequence = false;
            self.confirm_clear_macros = false;
        }
    }
}
