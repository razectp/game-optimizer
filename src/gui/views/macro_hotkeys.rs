//! Macro/hotkey helpers shared by the game cards and the macro modal.

use super::*;

impl GuiApp {
    pub(crate) fn open_macro_modal_for_game(
        &mut self,
        pid: u32,
        name: &str,
        normalized_name: &str,
    ) {
        self.macro_target_pid = Some(pid);
        self.macro_target_name = name.to_string();
        self.macro_target_normalized = normalized_name.to_string();
        self.capturing_macro_key_for = None;
        self.recording_macro_sequence = false;
        self.confirm_clear_macros = false;
        self.active_modal = Some(ActiveModal::Macro);
    }

    pub(crate) fn instance_profile_key(
        &self,
        normalized_name: &str,
        window_title: Option<&str>,
        pid: u32,
    ) -> String {
        let candidate = instance_profile_key(normalized_name, window_title, pid);
        if !candidate.contains("#pid:") {
            for st in &self.macro_statuses {
                if st.pid == pid {
                    break;
                }
                if instance_profile_key(&st.normalized_name, st.window_title.as_deref(), st.pid)
                    == candidate
                {
                    return format!("{candidate}#pid:{pid}");
                }
            }
        }
        candidate
    }

    pub(crate) fn set_game_macro_active(&mut self, pid: u32, normalized_name: &str, active: bool) {
        if let Some(inst) = self.macro_statuses.iter_mut().find(|s| s.pid == pid) {
            inst.active = active;
        }
        let _ = self.ui_tx.send(UiCmd::SetMacroActive {
            pid,
            normalized_name: normalized_name.to_string(),
            active,
        });
    }

    pub(crate) fn update_game_macro_rules(
        &mut self,
        pid: u32,
        normalized_name: &str,
        mode: MacroExecutionMode,
        cycle_interval_ms: u64,
        toggle_key: String,
        rules: Vec<MacroRule>,
    ) {
        let clean: Vec<MacroRule> = rules.into_iter().map(MacroRule::normalized).collect();
        let clean_cycle = if cycle_interval_ms == 0 {
            DEFAULT_CYCLE_INTERVAL_MS
        } else {
            cycle_interval_ms.clamp(MIN_MACRO_INTERVAL_MS, MAX_MACRO_INTERVAL_MS)
        };
        let win_title = self
            .macro_statuses
            .iter()
            .find(|s| s.pid == pid)
            .and_then(|s| s.window_title.clone());
        let profile_key = self.instance_profile_key(normalized_name, win_title.as_deref(), pid);
        let entry = self.app_config.macros.entry(profile_key).or_default();
        entry.mode = mode;
        entry.cycle_interval_ms = clean_cycle;
        entry.toggle_key = toggle_key.clone();
        entry.rules = clean.clone();
        if let Some(inst) = self.macro_statuses.iter_mut().find(|s| s.pid == pid) {
            inst.mode = mode;
            inst.cycle_interval_ms = clean_cycle;
            inst.toggle_key = toggle_key.clone();
            inst.rules = clean.clone();
            inst.rule_triggers.resize(clean.len(), 0);
        }
        let _ = self.ui_tx.send(UiCmd::SetMacroRules {
            pid,
            normalized_name: normalized_name.to_string(),
            mode,
            cycle_interval_ms: clean_cycle,
            toggle_key,
            rules: clean,
        });
        self.save_app_config();
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_macro_steps_list(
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
        let mut rules_mut = profile.rules.clone();
        let total_rules = rules_mut.len();
        let mut rules_changed = false;
        let mut remove_idx: Option<usize> = None;
        let mut swap_pair: Option<(usize, usize)> = None;
        let row_w = (ui.available_width() - 6.0).max(240.0);

        for (idx, rule) in rules_mut.iter_mut().enumerate() {
            let trig = rule_triggers.get(idx).copied().unwrap_or(0);
            let is_current_step = is_active
                && profile.mode == MacroExecutionMode::Sequential
                && current_step_idx == Some(idx);

            let border_stroke = if is_current_step {
                Stroke::new(1.6, OK)
            } else if rule.enabled && is_active {
                Stroke::new(1.0, OK.gamma_multiply(0.45))
            } else {
                Stroke::new(1.0, STROKE)
            };

            egui::Frame::new()
                .fill(BG_ROW)
                .stroke(border_stroke)
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(12, 9))
                .show(ui, |ui| {
                    ui.set_width((row_w - 24.0).max(220.0));

                    // Row 1: Checkbox + Step badge + Key dropdown + Capture + Right-aligned actions
                    ui.horizontal(|ui| {
                        if ui
                            .checkbox(&mut rule.enabled, "")
                            .on_hover_text("Ativar ou desativar este passo")
                            .changed()
                        {
                            rules_changed = true;
                        }

                        let step_badge = if is_current_step {
                            format!("▶ PASSO {}", idx + 1)
                        } else {
                            format!("PASSO {}", idx + 1)
                        };
                        egui::Frame::new()
                            .fill(if is_current_step {
                                Color32::from_rgb(16, 68, 48)
                            } else {
                                BG_RAISED
                            })
                            .corner_radius(5.0)
                            .inner_margin(egui::Margin::symmetric(7, 3))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(step_badge)
                                        .color(if is_current_step { OK } else { ACCENT })
                                        .size(11.0)
                                        .strong()
                                        .monospace(),
                                );
                            });

                        if key_combo_box(
                            ui,
                            ("rule-key-combo", idx),
                            &mut rule.key,
                            150.0,
                            false,
                            false,
                        ) {
                            rules_changed = true;
                        }

                        let is_cap_row = self.capturing_macro_key_for == Some(Some(idx));
                        if styled_button(
                            ui,
                            RichText::new(if is_cap_row {
                                "Aperte... (Esc)"
                            } else {
                                "Capturar"
                            })
                            .color(if is_cap_row { ACCENT } else { MUTED })
                            .size(11.0),
                            None,
                            if is_cap_row { ACCENT_SOFT } else { BG_RAISED },
                            BG_ROW,
                            ACCENT_SOFT,
                            Stroke::new(1.0, if is_cap_row { ACCENT } else { STROKE }),
                            5,
                        )
                        .on_hover_text(
                            "Clique aqui e aperte uma tecla do teclado para definir neste passo",
                        )
                        .clicked()
                        {
                            self.confirm_clear_macros = false;
                            self.capturing_macro_key_for = if is_cap_row {
                                None
                            } else {
                                Some(Some(idx))
                            };
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().button_padding = Vec2::new(7.0, 3.0);
                            if danger_button(ui, "Remover", None, 11.0)
                                .on_hover_text("Remover este passo")
                                .clicked()
                            {
                                remove_idx = Some(idx);
                            }

                            if secondary_button(
                                ui,
                                RichText::new("Testar").color(TEXT).size(11.0),
                                None,
                            )
                            .on_hover_text("Enviar esta tecla 1 vez agora para testar no jogo")
                            .clicked()
                            {
                                let _ = self.ui_tx.send(UiCmd::TestMacroKey {
                                    pid: target_pid,
                                    normalized_name: norm_name.to_string(),
                                    key: rule.key.clone(),
                                });
                            }

                            if total_rules > 1 {
                                if ui
                                    .add_enabled(
                                        idx + 1 < total_rules,
                                        egui::Button::new(RichText::new("↓").size(11.0)).small(),
                                    )
                                    .on_hover_text("Mover passo para baixo")
                                    .clicked()
                                {
                                    swap_pair = Some((idx, idx + 1));
                                }
                                if ui
                                    .add_enabled(
                                        idx > 0,
                                        egui::Button::new(RichText::new("↑").size(11.0)).small(),
                                    )
                                    .on_hover_text("Mover passo para cima")
                                    .clicked()
                                {
                                    swap_pair = Some((idx, idx - 1));
                                }
                            }

                            ui.label(
                                RichText::new(format!("{trig}x"))
                                    .color(if trig > 0 { OK } else { MUTED })
                                    .size(11.0)
                                    .monospace(),
                            )
                            .on_hover_text("Quantas vezes este passo já foi enviado nesta sessão");
                        });
                    });

                    ui.add_space(4.0);

                    // Row 2: Delay / interval control
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(28.0);
                        let is_last_seq_step = profile.mode == MacroExecutionMode::Sequential
                            && idx + 1 == total_rules;
                        if is_last_seq_step {
                            ui.label(
                                RichText::new("→ Última tecla da sequência")
                                    .color(MUTED)
                                    .size(11.5),
                            );
                        } else {
                            let wait_label = match profile.mode {
                                MacroExecutionMode::Sequential => "→ Próxima tecla em:",
                                MacroExecutionMode::Parallel => "Repetir a cada:",
                            };
                            ui.label(RichText::new(wait_label).color(MUTED).size(11.5));
                            if ui
                                .add(
                                    egui::DragValue::new(&mut rule.interval_ms)
                                        .speed(5.0)
                                        .range(MIN_MACRO_INTERVAL_MS..=MAX_MACRO_INTERVAL_MS)
                                        .suffix(" ms"),
                                )
                                .on_hover_text(
                                    "Tempo de espera (em milissegundos) antes da próxima tecla. Ex: 50 ms executa a próxima tecla 50ms depois desta.",
                                )
                                .changed()
                            {
                                rules_changed = true;
                            }
                            if rule.interval_ms >= 1000 {
                                ui.label(
                                    RichText::new(format!(
                                        "({:.1}s)",
                                        rule.interval_ms as f64 / 1000.0
                                    ))
                                    .color(MUTED)
                                    .size(11.0)
                                    .monospace(),
                                );
                            }
                        }
                    });
                });

            if profile.mode == MacroExecutionMode::Sequential {
                if idx + 1 < total_rules {
                    ui.horizontal(|ui| {
                        ui.add_space(28.0);
                        ui.label(
                            RichText::new(format!("↓  após {} ms executa:", rule.interval_ms))
                                .color(MUTED)
                                .size(10.5),
                        );
                    });
                } else {
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(if waiting_for_next_cycle {
                            Color32::from_rgb(16, 68, 48)
                        } else {
                            BG_RAISED
                        })
                        .stroke(Stroke::new(
                            1.0,
                            if waiting_for_next_cycle { OK } else { STROKE },
                        ))
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            let cycle_sec = profile.cycle_interval_ms as f64 / 1000.0;
                            let text = if waiting_for_next_cycle {
                                format!(
                                    "▶  Fim da sequência — aguardando {} ms ({cycle_sec:.1}s) para disparar novamente do Passo 1...",
                                    profile.cycle_interval_ms
                                )
                            } else {
                                format!(
                                    "●  Ao terminar este último passo, aguarda {} ms ({cycle_sec:.1}s) e repete a sequência do Passo 1",
                                    profile.cycle_interval_ms
                                )
                            };
                            ui.label(
                                RichText::new(text)
                                    .color(if waiting_for_next_cycle { OK } else { ACCENT })
                                    .size(11.5)
                                    .strong(),
                            );
                        });
                }
            } else {
                ui.add_space(4.0);
            }
        }

        if let Some((a, b)) = swap_pair {
            rules_mut.swap(a, b);
            rules_changed = true;
        }
        if let Some(idx) = remove_idx {
            rules_mut.remove(idx);
            rules_changed = true;
        }
        if rules_changed {
            self.update_game_macro_rules(
                target_pid,
                norm_name,
                profile.mode,
                profile.cycle_interval_ms,
                profile.toggle_key.clone(),
                rules_mut,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::macros::instance_profile_key;

    #[test]
    fn macro_profile_key_isolates_windows_and_games() {
        let win1 = instance_profile_key("mir4g", Some("Mir4G[1]"), 101);
        let win2 = instance_profile_key("mir4g", Some("Mir4G[2]"), 202);
        let generic1 = instance_profile_key("mir4g", Some("Mir4G"), 101);
        let generic2 = instance_profile_key("mir4g", None, 202);
        let other_game = instance_profile_key("albion-online", None, 303);

        assert_eq!(win1, "mir4g::Mir4G[1]");
        assert_eq!(win2, "mir4g::Mir4G[2]");
        assert_ne!(win1, win2);
        assert_eq!(generic1, "mir4g#pid:101");
        assert_eq!(generic2, "mir4g#pid:202");
        assert_ne!(generic1, generic2);
        assert_ne!(generic1, other_game);
    }
}
