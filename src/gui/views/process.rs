//! Process, registered-games and memory-trim management modal.

use super::*;

impl GuiApp {
    fn draw_process_row_actions(&mut self, ui: &mut egui::Ui, proc: &RunningProcessInfo) {
        if proc.is_game {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(16, 185, 129, 28))
                .stroke(Stroke::new(1.0, OK.gamma_multiply(0.45)))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(RichText::new("Jogo ativo").color(OK).size(11.0).strong());
                });

            if danger_button(ui, "Remover", None, 11.0)
                .on_hover_text("Remover jogo do monitoramento")
                .clicked()
            {
                self.remove_process_as_game(proc);
            }
        } else if primary_button(ui, "Monitorar Jogo", None, 11.0)
            .on_hover_text("Monitora o processo e sua raiz como parte do jogo")
            .clicked()
        {
            self.add_process_as_game(proc);
        }

        #[cfg(windows)]
        if !proc.is_game {
            let is_reclaim = self
                .app_config
                .reclaim_names
                .contains(&proc.normalized_name);
            if is_reclaim {
                if secondary_button(ui, RichText::new("Trim ✓").color(OK).size(11.0), None)
                    .on_hover_text("Clique para remover do Trim")
                    .clicked()
                {
                    self.app_config.remove_reclaim_name(&proc.normalized_name);
                    self.save_app_config();
                    self.refresh_running_processes();
                }
            } else if secondary_button(ui, RichText::new("Trim").color(MUTED).size(11.0), None)
                .on_hover_text("Adicionar ao trim de memória de segundo plano")
                .clicked()
            {
                self.app_config.add_reclaim_name(&proc.normalized_name);
                self.save_app_config();
                self.refresh_running_processes();
            }

            let is_protected = self
                .app_config
                .never_trim_names
                .contains(&proc.normalized_name);
            if is_protected {
                if secondary_button(ui, RichText::new("Protegido ✓").color(OK).size(11.0), None)
                    .on_hover_text("Clique para desproteger")
                    .clicked()
                {
                    self.app_config
                        .remove_never_trim_name(&proc.normalized_name);
                    self.save_app_config();
                    self.refresh_running_processes();
                }
            } else if secondary_button(ui, RichText::new("Proteger").color(MUTED).size(11.0), None)
                .on_hover_text("Proteger este processo contra trim")
                .clicked()
            {
                self.app_config.add_never_trim_name(&proc.normalized_name);
                self.save_app_config();
                self.refresh_running_processes();
            }
        }
    }

    pub(crate) fn draw_process_modal(&mut self, ctx: &egui::Context) {
        let modal_title = if cfg!(windows) {
            "Gerenciador de Processos, Jogos & Trim"
        } else {
            "Gerenciador de Processos & Jogos"
        };
        let (should_close, ()) = show_centered_modal(
            ctx,
            "process_modal",
            modal_title,
            Some("Escolha processos abertos para monitorar ou gerencie jogos cadastrados"),
            Vec2::new(780.0, 580.0),
            false,
            true,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    let tab_btn = |ui: &mut egui::Ui, active: bool, label: &str| {
                        styled_button(
                            ui,
                            RichText::new(label)
                                .color(if active { ACCENT } else { TEXT })
                                .strong()
                                .size(12.5),
                            None,
                            if active { ACCENT_SOFT } else { BG_RAISED },
                            if active {
                                Color32::from_rgb(78, 56, 24)
                            } else {
                                BG_ROW
                            },
                            ACCENT_SOFT,
                            Stroke::new(1.0, if active { ACCENT } else { STROKE }),
                            7,
                        )
                    };

                    if tab_btn(
                        ui,
                        self.process_tab == ProcessTab::RunningProcesses,
                        "Processos em Execução",
                    )
                    .clicked()
                    {
                        self.process_tab = ProcessTab::RunningProcesses;
                        self.refresh_running_processes();
                    }
                    if tab_btn(
                        ui,
                        self.process_tab == ProcessTab::Games,
                        "Jogos Cadastrados",
                    )
                    .clicked()
                    {
                        self.process_tab = ProcessTab::Games;
                    }
                    if cfg!(windows)
                        && tab_btn(
                            ui,
                            self.process_tab == ProcessTab::MemoryTrim,
                            "Memória & Regras de Trim",
                        )
                        .clicked()
                    {
                        self.process_tab = ProcessTab::MemoryTrim;
                    }
                });
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(6.0);

                match self.process_tab {
                    ProcessTab::RunningProcesses => {
                        ui.label(
                            RichText::new(
                                "Escolha diretamente qualquer processo aberto no seu sistema. O Game Optimizer detecta automaticamente o processo e a raiz para otimização e tunelamento.",
                            )
                            .color(MUTED)
                            .size(12.0),
                        );
                        ui.add_space(8.0);

                        ui.horizontal_wrapped(|ui| {
                            let filter_w = (ui.available_width() - 250.0).clamp(160.0, 320.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.process_search_filter)
                                    .hint_text("Filtrar por nome ou PID...")
                                    .desired_width(filter_w),
                            );
                            if secondary_button(
                                ui,
                                RichText::new("Atualizar Lista").color(TEXT).size(12.0),
                                None,
                            )
                            .on_hover_text("Atualiza a lista de processos ativos")
                            .clicked()
                            {
                                self.refresh_running_processes();
                            }

                            ui.label(
                                RichText::new(format!(
                                    "{} processos ativos",
                                    self.running_processes.len()
                                ))
                                .color(MUTED)
                                .size(11.5),
                            );
                        });

                        ui.add_space(6.0);

                        let filter = self.process_search_filter.trim().to_lowercase();
                        let filtered_procs: Vec<RunningProcessInfo> = self
                            .running_processes
                            .iter()
                            .filter(|p| {
                                if filter.is_empty() {
                                    true
                                } else {
                                    p.normalized_name.contains(&filter)
                                        || p.name.to_lowercase().contains(&filter)
                                        || p.root_name.contains(&filter)
                                        || p.pid.to_string().contains(&filter)
                                        || p.root_pid.to_string().contains(&filter)
                                }
                            })
                            .cloned()
                            .collect();

                        if filtered_procs.is_empty() {
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("Nenhum processo encontrado com este filtro.")
                                        .color(MUTED),
                                );
                            });
                        } else {
                            let list_h = ui.available_height().max(140.0);
                            let list = egui::ScrollArea::vertical()
                                .id_salt(SCROLL_AREA_IDS[6])
                                .max_height(list_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    let row_w = (ui.available_width() - 6.0).max(220.0);
                                    for proc in &filtered_procs {
                                        egui::Frame::new()
                                            .fill(BG_ROW)
                                            .stroke(Stroke::new(1.0, STROKE))
                                            .corner_radius(7.0)
                                            .inner_margin(egui::Margin::symmetric(10, 8))
                                            .show(ui, |ui| {
                                                let inner_w = (row_w - 20.0).max(180.0);
                                                ui.set_width(inner_w);
                                                ui.scope(|ui| {
                                                    ui.spacing_mut().button_padding =
                                                        Vec2::new(8.0, 4.0);
                                                    let right_reserve = if cfg!(windows) {
                                                        350.0
                                                    } else {
                                                        205.0
                                                    };
                                                    if inner_w >= 540.0 {
                                                        let left_w =
                                                            (inner_w - right_reserve).max(120.0);
                                                        ui.horizontal(|ui| {
                                                            ui.allocate_ui_with_layout(
                                                                Vec2::new(left_w, 0.0),
                                                                egui::Layout::top_down(
                                                                    egui::Align::Min,
                                                                ),
                                                                |ui| {
                                                                    ui.set_max_width(left_w);
                                                                    ui.horizontal(|ui| {
                                                                        status_dot(
                                                                            ui,
                                                                            if proc.is_game {
                                                                                OK
                                                                            } else {
                                                                                MUTED
                                                                            },
                                                                            3.5,
                                                                        );
                                                                        ui.add(
                                                                            egui::Label::new(
                                                                                RichText::new(
                                                                                    &proc.name,
                                                                                )
                                                                                .color(TEXT)
                                                                                .strong()
                                                                                .size(13.0),
                                                                            )
                                                                            .truncate(),
                                                                        );
                                                                        ui.label(
                                                                            RichText::new(format!(
                                                                                "PID {}",
                                                                                proc.pid
                                                                            ))
                                                                            .color(MUTED)
                                                                            .size(11.0)
                                                                            .monospace(),
                                                                        );
                                                                    });

                                                                    if proc.root_pid != proc.pid
                                                                        || proc.root_name
                                                                            != proc.normalized_name
                                                                    {
                                                                        ui.add(
                                                                            egui::Label::new(
                                                                                RichText::new(format!(
                                                                                    "↳ Raiz detectada: {} (PID {})",
                                                                                    display_exec_name(&proc.root_name),
                                                                                    proc.root_pid
                                                                                ))
                                                                                .color(ACCENT)
                                                                                .size(11.0),
                                                                            )
                                                                            .truncate(),
                                                                        );
                                                                    }
                                                                },
                                                            );

                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.label(
                                                                        RichText::new(format_mib(
                                                                            proc.memory_bytes,
                                                                        ))
                                                                        .color(ACCENT)
                                                                        .strong()
                                                                        .size(12.0),
                                                                    );
                                                                    ui.add_space(6.0);
                                                                    self.draw_process_row_actions(
                                                                        ui, proc,
                                                                    );
                                                                },
                                                            );
                                                        });
                                                    } else {
                                                        ui.horizontal(|ui| {
                                                            status_dot(
                                                                ui,
                                                                if proc.is_game { OK } else { MUTED },
                                                                3.5,
                                                            );
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(&proc.name)
                                                                        .color(TEXT)
                                                                        .strong()
                                                                        .size(13.0),
                                                                )
                                                                .truncate(),
                                                            );
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.label(
                                                                        RichText::new(format_mib(
                                                                            proc.memory_bytes,
                                                                        ))
                                                                        .color(ACCENT)
                                                                        .strong()
                                                                        .size(11.5),
                                                                    );
                                                                    ui.label(
                                                                        RichText::new(format!(
                                                                            "PID {}",
                                                                            proc.pid
                                                                        ))
                                                                        .color(MUTED)
                                                                        .size(11.0)
                                                                        .monospace(),
                                                                    );
                                                                },
                                                            );
                                                        });
                                                        if proc.root_pid != proc.pid
                                                            || proc.root_name
                                                                != proc.normalized_name
                                                        {
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(format!(
                                                                        "↳ Raiz detectada: {} (PID {})",
                                                                        display_exec_name(&proc.root_name),
                                                                        proc.root_pid
                                                                    ))
                                                                    .color(ACCENT)
                                                                    .size(11.0),
                                                                )
                                                                .truncate(),
                                                            );
                                                        }
                                                        ui.add_space(4.0);
                                                        ui.horizontal_wrapped(|ui| {
                                                            self.draw_process_row_actions(ui, proc);
                                                        });
                                                    }
                                                });
                                            });
                                        ui.add_space(4.0);
                                    }
                                });
                            contain_list_scroll(ui, list.inner_rect);
                        }
                    }

                    ProcessTab::Games => {
                        ui.label(
                            RichText::new(if cfg!(target_os = "linux") {
                                "Jogos detectados usam o túnel WireGuard quando ele está ativo."
                            } else {
                                "Processos identificados como jogos recebem prioridade alta, P-Cores exclusivos e tunelamento WireGuard automático."
                            })
                            .color(MUTED)
                            .size(12.0),
                        );
                        ui.add_space(8.0);

                        ui.horizontal_wrapped(|ui| {
                            if primary_button(ui, "Escolher dos Processos", None, 12.0)
                                .on_hover_text(
                                    "Escolha diretamente da lista de processos abertos no sistema",
                                )
                                .clicked()
                            {
                                self.process_tab = ProcessTab::RunningProcesses;
                                self.refresh_running_processes();
                            }

                            let pick_label = if cfg!(windows) {
                                "Procurar .exe"
                            } else {
                                "Procurar executável"
                            };
                            if secondary_button(
                                ui,
                                RichText::new(pick_label).strong().color(TEXT).size(12.0),
                                None,
                            )
                            .on_hover_text("Selecione o executável do jogo no sistema")
                            .clicked()
                            {
                                self.pick_game_exe();
                            }

                            ui.label(RichText::new("ou").color(MUTED).size(12.0));

                            let input_resp = ui.add(
                                egui::TextEdit::singleline(&mut self.new_game_input)
                                    .hint_text("Nome (ex: mir4)")
                                    .desired_width(150.0),
                            );
                            let enter_pressed = input_resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if enter_pressed
                                || secondary_button(
                                    ui,
                                    RichText::new("+ Adicionar").color(TEXT).size(12.0),
                                    None,
                                )
                                .clicked()
                            {
                                self.submit_new_game_input();
                            }
                        });

                        ui.add_space(10.0);

                        let body_h = ui.available_height().max(120.0);
                        let games_scroll = egui::ScrollArea::vertical()
                            .id_salt(SCROLL_AREA_IDS[7])
                            .max_height(body_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                section_label(ui, "JOGOS PERSONALIZADOS DO USUÁRIO");

                                let custom_games = self.app_config.user_custom_games();
                                if custom_games.is_empty() {
                                    ui.label(
                                        RichText::new(
                                            "Nenhum jogo personalizado cadastrado ainda. Use a aba 'Processos em Execução' acima para selecionar jogos abertos.",
                                        )
                                        .color(MUTED)
                                        .size(11.5),
                                    );
                                } else {
                                    for game in &custom_games {
                                        egui::Frame::new()
                                            .fill(BG_ROW)
                                            .stroke(Stroke::new(1.0, STROKE))
                                            .corner_radius(6.0)
                                            .inner_margin(egui::Margin::symmetric(10, 6))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    status_dot(ui, OK, 3.5);
                                                    ui.label(
                                                        RichText::new(display_exec_name(game))
                                                            .color(TEXT)
                                                            .strong()
                                                            .monospace(),
                                                    );
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if danger_button(
                                                                ui,
                                                                "Remover",
                                                                None,
                                                                11.0,
                                                            )
                                                            .on_hover_text("Remover jogo da lista")
                                                            .clicked()
                                                            {
                                                                self.app_config
                                                                    .remove_game_name(game);
                                                                self.push_log(format!(
                                                                    "Jogo removido: {game}"
                                                                ));
                                                                self.save_app_config();
                                                                let _ =
                                                                    self.ui_tx.send(UiCmd::Scan);
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                        ui.add_space(4.0);
                                    }
                                }

                                ui.add_space(10.0);
                                ui.collapsing("Lista de Jogos Nativos Pré-configurados", |ui| {
                                    ui.label(
                                        RichText::new(
                                            "O Game Optimizer reconhece nativamente os processos abaixo sem precisar cadastrá-los:",
                                        )
                                        .color(MUTED)
                                        .size(11.0),
                                    );
                                    ui.add_space(4.0);
                                    let builtin_scroll = egui::ScrollArea::vertical()
                                        .id_salt(SCROLL_AREA_IDS[8])
                                        .max_height(130.0)
                                        .show(ui, |ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                for name in
                                                    crate::config::GameCatalog::builtin_names()
                                                {
                                                    ui.label(
                                                        RichText::new(display_exec_name(&name))
                                                            .color(MUTED)
                                                            .size(11.0)
                                                            .monospace(),
                                                    );
                                                }
                                            });
                                        });
                                    contain_list_scroll(ui, builtin_scroll.inner_rect);
                                });
                            });
                        contain_list_scroll(ui, games_scroll.inner_rect);
                    }

                    ProcessTab::MemoryTrim => {
                        let trim_h = ui.available_height().max(140.0);
                        let trim_scroll = egui::ScrollArea::vertical()
                            .id_salt(SCROLL_AREA_IDS[5])
                            .max_height(trim_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(
                                        "Configure as regras de otimização de memória RAM para jogos e aplicativos em segundo plano.",
                                    )
                                    .color(MUTED)
                                    .size(12.0),
                                );
                                ui.add_space(8.0);

                                let mut changed = false;
                                if ui
                                    .checkbox(
                                        &mut self.trim_game_memory,
                                        RichText::new(
                                            "Trim de memória nos Jogos (libera páginas frias do próprio jogo)",
                                        )
                                        .color(TEXT)
                                        .size(12.0),
                                    )
                                    .changed()
                                {
                                    self.app_config.trim_game_memory = self.trim_game_memory;
                                    changed = true;
                                }

                                if ui
                                    .checkbox(
                                        &mut self.app_config.trim_non_game_memory,
                                        RichText::new(
                                            "Trim de memória em Apps de Segundo Plano (Browsers e apps pesados)",
                                        )
                                        .color(TEXT)
                                        .size(12.0),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }

                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    let mut mb = (self.app_config.memory_trim_threshold_bytes
                                        / (1024 * 1024))
                                        as u32;
                                    ui.label(
                                        RichText::new("Consumo mínimo para liberar:")
                                            .color(MUTED)
                                            .size(12.0),
                                    );
                                    if ui
                                        .add(egui::Slider::new(&mut mb, 100..=1024).suffix(" MB"))
                                        .changed()
                                    {
                                        self.app_config.memory_trim_threshold_bytes =
                                            (mb as u64) * 1024 * 1024;
                                        changed = true;
                                    }
                                });

                                if changed {
                                    self.save_app_config();
                                }

                                ui.add_space(10.0);
                                section_label(ui, "APLICATIVOS ALVO DE TRIM (SEGUNDO PLANO)");
                                ui.label(
                                    RichText::new(
                                        "Apenas estes programas terão memória liberada quando o trim de 2º plano estiver ativo:",
                                    )
                                    .color(MUTED)
                                    .size(11.0),
                                );

                                let reclaim_list: Vec<String> =
                                    self.app_config.reclaim_names.iter().cloned().collect();
                                let reclaim_scroll = egui::ScrollArea::vertical()
                                    .id_salt(SCROLL_AREA_IDS[9])
                                    .max_height(96.0)
                                    .show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            for app in &reclaim_list {
                                                egui::Frame::new()
                                                    .fill(BG_ROW)
                                                    .corner_radius(6.0)
                                                    .inner_margin(egui::Margin::symmetric(8, 3))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.label(
                                                                RichText::new(app)
                                                                    .color(TEXT)
                                                                    .size(11.0),
                                                            );
                                                            if ui.small_button("✕").clicked() {
                                                                self.app_config
                                                                    .remove_reclaim_name(app);
                                                                self.save_app_config();
                                                            }
                                                        });
                                                    });
                                            }
                                        });
                                    });
                                contain_list_scroll(ui, reclaim_scroll.inner_rect);

                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut self.new_reclaim_input)
                                            .hint_text("Nome do app (ex: opera)")
                                            .desired_width(170.0),
                                    );
                                    let enter = resp.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    if enter
                                        || secondary_button(
                                            ui,
                                            RichText::new("+ Adicionar para Trim")
                                                .color(TEXT)
                                                .size(11.5),
                                            None,
                                        )
                                        .clicked()
                                    {
                                        let name = self.new_reclaim_input.trim().to_string();
                                        if !name.is_empty() {
                                            self.app_config.add_reclaim_name(&name);
                                            self.save_app_config();
                                            self.new_reclaim_input.clear();
                                        }
                                    }
                                });

                                ui.add_space(12.0);
                                section_label(ui, "LISTA DE PROTEÇÃO (NUNCA SOFREM TRIM)");
                                ui.label(
                                    RichText::new(
                                        "Estes processos NUNCA sofrerão esvaziamento de memória (Discord, OBS, gravadores, IDEs):",
                                    )
                                    .color(MUTED)
                                    .size(11.0),
                                );

                                let never_trim_list: Vec<String> =
                                    self.app_config.never_trim_names.iter().cloned().collect();
                                let protected_scroll = egui::ScrollArea::vertical()
                                    .id_salt(SCROLL_AREA_IDS[10])
                                    .max_height(96.0)
                                    .show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            for app in &never_trim_list {
                                                egui::Frame::new()
                                                    .fill(BG_ROW)
                                                    .corner_radius(6.0)
                                                    .inner_margin(egui::Margin::symmetric(8, 3))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.label(
                                                                RichText::new(app)
                                                                    .color(OK)
                                                                    .size(11.0),
                                                            );
                                                            if ui.small_button("✕").clicked() {
                                                                self.app_config
                                                                    .remove_never_trim_name(app);
                                                                self.save_app_config();
                                                            }
                                                        });
                                                    });
                                            }
                                        });
                                    });
                                contain_list_scroll(ui, protected_scroll.inner_rect);

                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut self.new_never_trim_input)
                                            .hint_text("Nome protegido (ex: obs64)")
                                            .desired_width(170.0),
                                    );
                                    let enter = resp.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    if enter
                                        || secondary_button(
                                            ui,
                                            RichText::new("+ Proteger App")
                                                .color(TEXT)
                                                .size(11.5),
                                            None,
                                        )
                                        .clicked()
                                    {
                                        let name = self.new_never_trim_input.trim().to_string();
                                        if !name.is_empty() {
                                            self.app_config.add_never_trim_name(&name);
                                            self.save_app_config();
                                            self.new_never_trim_input.clear();
                                        }
                                    }
                                });
                            });
                        contain_list_scroll(ui, trim_scroll.inner_rect);
                    }
                }
            },
        );

        if should_close {
            self.active_modal = None;
        }
    }

    fn submit_new_game_input(&mut self) {
        let name = self.new_game_input.trim().to_string();
        if !name.is_empty() && self.app_config.add_game_name(&name) {
            self.push_log(format!("Jogo adicionado: {name}"));
            self.save_app_config();
            self.new_game_input.clear();
            let _ = self.ui_tx.send(UiCmd::Scan);
        }
    }
}
