//! WireGuard tunnel modal and the .conf import confirmation dialog.

use super::*;

impl GuiApp {
    pub(crate) fn draw_import_confirm(&mut self, ctx: &egui::Context) {
        let Some(parsed) = self.pending_import.clone() else {
            return;
        };
        let file_name = self.pending_import_file.clone().unwrap_or_default();
        let endpoint = if parsed.endpoint.trim().is_empty() {
            "não definido".to_string()
        } else {
            parsed.endpoint.clone()
        };
        let client_ip = if parsed.tunnel_ip.trim().is_empty() {
            "não definido".to_string()
        } else {
            parsed.tunnel_ip.clone()
        };
        let peer_key = short_key_fingerprint(&parsed.peer_public_key);

        let mut apply = false;
        let mut cancel = false;
        let (closed, ()) = show_centered_modal(
            ctx,
            "import-wireguard-confirm",
            "Confirmar importação WireGuard",
            Some("Revise os dados antes de aplicar"),
            Vec2::new(540.0, 380.0),
            true,
            true,
            |ui| {
                if !file_name.is_empty() {
                    ui.label(
                        RichText::new(format!("Arquivo: {file_name}"))
                            .color(MUTED)
                            .size(12.0),
                    );
                    ui.add_space(6.0);
                }
                egui::Grid::new("import-confirm-grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Endpoint:").color(MUTED));
                        ui.label(RichText::new(endpoint.clone()).color(TEXT).strong());
                        ui.end_row();

                        ui.label(RichText::new("IP do cliente:").color(MUTED));
                        ui.label(RichText::new(client_ip.clone()).color(TEXT).strong());
                        ui.end_row();

                        ui.label(RichText::new("Chave pública do peer:").color(MUTED));
                        ui.label(
                            RichText::new(peer_key.clone())
                                .color(TUNNEL_COLOR)
                                .monospace(),
                        );
                        ui.end_row();
                    });
                ui.add_space(10.0);
                ui.label(
                    RichText::new(
                        "Importar substitui a configuração atual do túnel e o ativa imediatamente.",
                    )
                    .color(WARN)
                    .size(11.5),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, "Importar e ativar", None, 12.5).clicked() {
                        apply = true;
                    }
                    if secondary_button(ui, RichText::new("Cancelar").color(MUTED), None).clicked()
                    {
                        cancel = true;
                    }
                });
            },
        );
        if apply {
            self.confirm_pending_import();
        } else if cancel || closed {
            self.cancel_pending_import();
        }
    }

    pub(crate) fn draw_tunnel_modal(&mut self, ctx: &egui::Context) {
        let status_subtitle = match &self.tunnel_status {
            Some(s) if s.health == TunnelHealth::Healthy => match s.vps_ping_ms {
                Some(ms) => format!("Conectado • Latência VPS: {ms} ms"),
                None => "Conectado e saudável".to_string(),
            },
            Some(s) if s.health == TunnelHealth::Connecting => {
                "Aguardando handshake com a VPS…".to_string()
            }
            Some(s) if s.health == TunnelHealth::Degraded => {
                "Falha VPS • Fallback direto ativo".to_string()
            }
            _ if self.wireguard_cfg.enabled => "Configurado no perfil".to_string(),
            _ => "Túnel desativado no perfil".to_string(),
        };

        let (should_close, ()) = show_centered_modal(
            ctx,
            "tunnel_modal",
            "Configuração do Túnel WireGuard (VPS)",
            Some(&status_subtitle),
            Vec2::new(660.0, 560.0),
            false,
            true,
            |ui| {
                let body_h = (ui.available_height() - 52.0).max(120.0);
                egui::ScrollArea::vertical()
                    .id_salt(SCROLL_AREA_IDS[4])
                    .max_height(body_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let content_w = (ui.available_width() - 6.0).max(240.0);
                        ui.set_width(content_w);

                        if let Some((notice_col, notice_msg)) = self.tunnel_modal_notice.clone() {
                            let mut clear_notice = false;
                            egui::Frame::new()
                                .fill(BG_RAISED)
                                .stroke(Stroke::new(1.0, notice_col.gamma_multiply(0.7)))
                                .corner_radius(8.0)
                                .inner_margin(egui::Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        status_dot(ui, notice_col, 3.5);
                                        let text_w = (ui.available_width() - 32.0).max(120.0);
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(text_w, 0.0),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(&notice_msg)
                                                        .color(TEXT)
                                                        .size(11.5),
                                                );
                                            },
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .small_button(
                                                        RichText::new("✕").color(MUTED).size(11.0),
                                                    )
                                                    .clicked()
                                                {
                                                    clear_notice = true;
                                                }
                                            },
                                        );
                                    });
                                });
                            if clear_notice {
                                self.tunnel_modal_notice = None;
                            }
                            ui.add_space(8.0);
                        }

                        ui.label(
                            RichText::new(if cfg!(target_os = "linux") {
                                "O Game Optimizer vincula os jogos detectados ao túnel automaticamente. O Linux pode solicitar autorização para configurar a rede."
                            } else {
                                "Isolamento por PID: as conexões do jogo são direcionadas para a VPS."
                            })
                            .color(MUTED)
                            .size(12.0),
                        );
                        ui.add_space(8.0);

                        #[cfg(target_os = "linux")]
                        if let Some(status) = &self.tunnel_status {
                            ui.label(RichText::new(&status.message).color(TEXT).size(12.0));
                            ui.add_space(8.0);
                        }

                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .checkbox(
                                    &mut self.wireguard_cfg.enabled,
                                    RichText::new("Habilitar túnel no perfil")
                                        .strong()
                                        .color(TEXT),
                                )
                                .changed()
                                && cfg!(target_os = "linux")
                            {
                                self.commit_wireguard_config();
                            }
                            #[cfg(windows)]
                            if let Some(status) = &self.tunnel_status {
                                let (lbl, col) = match status.health {
                                    TunnelHealth::Healthy => match status.vps_ping_ms {
                                        Some(ms) => (format!("Latência VPS: {ms}ms"), OK),
                                        None => ("Conectado e saudável".to_string(), OK),
                                    },
                                    TunnelHealth::Connecting => {
                                        ("Aguardando handshake…".to_string(), ACCENT)
                                    }
                                    TunnelHealth::Degraded => {
                                        ("Falha VPS — Fallback ativo".to_string(), WARN)
                                    }
                                    TunnelHealth::Idle => (String::new(), MUTED),
                                };
                                if !lbl.is_empty() {
                                    ui.add_space(8.0);
                                    status_dot(ui, col, 3.5);
                                    ui.label(RichText::new(lbl).color(col).strong().size(12.0));
                                }
                            }
                        });

                        #[cfg(windows)]
                        if self.wireguard_cfg.enabled
                            && self
                                .tunnel_status
                                .as_ref()
                                .is_some_and(|s| s.health == TunnelHealth::Degraded)
                        {
                            ui.add_space(6.0);
                            egui::Frame::new()
                                .fill(Color32::from_rgb(38, 22, 18))
                                .stroke(Stroke::new(1.0, Color32::from_rgb(180, 80, 60)))
                                .corner_radius(7.0)
                                .inner_margin(8.0)
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("Proteção Ativa contra Quedas: A VPS não respondeu ou a conexão falhou. As rotas dos jogos foram desviadas automaticamente para a sua internet local. Seu jogo continua funcionando diretamente sem cair! Assim que a VPS voltar a responder, o tunelamento otimizado será reativado.")
                                            .color(Color32::from_rgb(255, 200, 180))
                                            .size(11.0),
                                    );
                                });
                        }

                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            if styled_button(
                                ui,
                                RichText::new("Importar / Reimportar (.conf)")
                                    .color(ACCENT)
                                    .strong()
                                    .size(12.0),
                                None,
                                ACCENT_SOFT,
                                Color32::from_rgb(78, 56, 24),
                                Color32::from_rgb(96, 68, 28),
                                Stroke::new(1.0, ACCENT.gamma_multiply(0.7)),
                                7,
                            )
                            .on_hover_text(
                                "Selecione um arquivo .conf do WireGuard para substituir as credenciais atuais",
                            )
                            .clicked()
                            {
                                self.import_conf_file();
                            }

                            if secondary_button(
                                ui,
                                RichText::new(if self.show_paste_conf {
                                    "Fechar Editor"
                                } else {
                                    "Colar Configuração (.conf)"
                                })
                                .color(TEXT)
                                .size(12.0),
                                None,
                            )
                            .on_hover_text("Abra um campo para colar o texto do arquivo .conf")
                            .clicked()
                            {
                                self.show_paste_conf = !self.show_paste_conf;
                            }

                            if secondary_button(
                                ui,
                                RichText::new("Recarregar do Perfil")
                                    .color(MUTED)
                                    .size(12.0),
                                None,
                            )
                            .on_hover_text("Recarregar configurações salvas no perfil")
                            .clicked()
                            {
                                self.reload_config_from_profile();
                            }
                        });

                        if self.show_paste_conf {
                            ui.add_space(8.0);
                            egui::Frame::new()
                                .fill(BG_RAISED)
                                .stroke(Stroke::new(1.0, STROKE))
                                .corner_radius(8.0)
                                .inner_margin(10.0)
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(
                                            "Cole o conteúdo do seu arquivo WireGuard .conf abaixo:",
                                        )
                                        .color(MUTED)
                                        .size(11.5),
                                    );
                                    ui.add_space(4.0);
                                    ui.add(
                                        egui::TextEdit::multiline(&mut self.paste_conf_text)
                                            .hint_text("[Interface]\nPrivateKey = ...\nAddress = 10.8.0.2/24\n\n[Peer]\nPublicKey = ...\nEndpoint = 198.51.100.1:51820")
                                            .desired_rows(6)
                                            .desired_width(ui.available_width()),
                                    );
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        if primary_button(
                                            ui,
                                            "Aplicar Texto Colado",
                                            None,
                                            12.0,
                                        )
                                        .clicked()
                                        {
                                            match WireGuardConfig::parse_conf(&self.paste_conf_text)
                                            {
                                                Ok(parsed) => {
                                                    self.wireguard_cfg = parsed;
                                                    let msg = "Configuração WireGuard colada e aplicada com sucesso.";
                                                    self.tunnel_modal_notice =
                                                        Some((OK, msg.to_string()));
                                                    self.push_log(msg);
                                                    self.commit_wireguard_config();
                                                    self.show_paste_conf = false;
                                                    self.paste_conf_text.clear();
                                                }
                                                Err(err) => {
                                                    let msg = format!(
                                                        "Erro no formato colado: {err}"
                                                    );
                                                    self.tunnel_modal_notice =
                                                        Some((WARN, msg.clone()));
                                                    self.push_log(msg);
                                                }
                                            }
                                        }
                                        if secondary_button(
                                            ui,
                                            RichText::new("Cancelar").color(MUTED).size(12.0),
                                            None,
                                        )
                                        .clicked()
                                        {
                                            self.show_paste_conf = false;
                                        }
                                    });
                                });
                        }

                        ui.add_space(10.0);
                        let field_w = (content_w - 190.0).max(180.0);
                        egui::Grid::new("wg_grid")
                            .num_columns(2)
                            .spacing([12.0, 8.0])
                            .show(ui, |ui| {
                                ui.label("Endpoint VPS (IP:Porta):");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.wireguard_cfg.endpoint)
                                        .hint_text("ex: 198.51.100.1:51820")
                                        .desired_width(field_w),
                                );
                                ui.end_row();

                                ui.label("Chave Privada (Cliente):");
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let key_w = (field_w - 78.0).max(100.0);
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut self.wireguard_cfg.private_key,
                                        )
                                        .password(!self.show_wg_private_key)
                                        .hint_text("Chave privada base64")
                                        .desired_width(key_w),
                                    );
                                    if secondary_button(
                                        ui,
                                        RichText::new(if self.show_wg_private_key {
                                            "Ocultar"
                                        } else {
                                            "Mostrar"
                                        })
                                        .color(MUTED)
                                        .size(11.0),
                                        Some(Vec2::new(72.0, 26.0)),
                                    )
                                    .clicked()
                                    {
                                        self.show_wg_private_key = !self.show_wg_private_key;
                                    }
                                });
                                ui.end_row();

                                ui.label("Chave Pública (VPS):");
                                ui.add(
                                    egui::TextEdit::singleline(
                                        &mut self.wireguard_cfg.peer_public_key,
                                    )
                                    .hint_text("Chave pública base64 da VPS")
                                    .desired_width(field_w),
                                );
                                ui.end_row();

                                ui.label("IP do Cliente no Túnel:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.wireguard_cfg.tunnel_ip)
                                        .hint_text("10.0.0.2")
                                        .desired_width(field_w),
                                );
                                ui.end_row();

                                ui.label("Gateway da VPN (VPS):");
                                ui.add(
                                    egui::TextEdit::singleline(
                                        &mut self.wireguard_cfg.tunnel_gateway,
                                    )
                                    .hint_text("10.0.0.1")
                                    .desired_width(field_w),
                                );
                                ui.end_row();

                                ui.label("DNS Opcional:");
                                let mut dns_str = self.wireguard_cfg.dns.clone().unwrap_or_default();
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut dns_str)
                                            .hint_text("1.1.1.1")
                                            .desired_width(field_w),
                                    )
                                    .changed()
                                {
                                    self.wireguard_cfg.dns = if dns_str.trim().is_empty() {
                                        None
                                    } else {
                                        Some(dns_str)
                                    };
                                }
                                ui.end_row();
                            });

                        if let Some(status) = &self.tunnel_status {
                            if !status.routed_destinations.is_empty() {
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(format!(
                                        "Rotas de servidores ativas no momento ({}):",
                                        status.routed_destinations.len()
                                    ))
                                    .color(OK)
                                    .size(12.0)
                                    .strong(),
                                );
                                for dest in &status.routed_destinations {
                                    ui.label(
                                        RichText::new(format!("  • {dest} -> VPS Gateway"))
                                            .color(TEXT)
                                            .monospace()
                                            .size(11.0),
                                    );
                                }
                            }
                        }

                        ui.add_space(10.0);
                        ui.collapsing("Comandos necessários na VPS Linux", |ui| {
                            ui.label(
                                RichText::new(
                                    "Para que a VPS encaminhe os pacotes dos jogos para os servidores de jogo, garanta na VPS:\n\
                                    1. sysctl -w net.ipv4.ip_forward=1\n\
                                    2. iptables -t nat -A POSTROUTING -o eth0 -j MASQUERADE\n\
                                    (Substitua eth0 pelo nome da interface pública da sua VPS se for diferente).",
                                )
                                .color(MUTED)
                                .size(11.0),
                            );
                        });
                    });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    if secondary_button(
                        ui,
                        RichText::new("Testar Ping VPS").color(TEXT).size(12.0),
                        Some(Vec2::new(130.0, 32.0)),
                    )
                    .clicked()
                    {
                        let _ = self.ui_tx.send(UiCmd::TestVpsPing);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(
                            ui,
                            "Salvar no perfil",
                            Some(Vec2::new(140.0, 32.0)),
                            12.5,
                        )
                        .clicked()
                        {
                            self.commit_wireguard_config();
                        }

                        if self.wireguard_cfg != self.app_config.wireguard {
                            egui::Frame::new()
                                .fill(ACCENT_SOFT)
                                .stroke(Stroke::new(1.0, ACCENT.gamma_multiply(0.6)))
                                .corner_radius(6.0)
                                .inner_margin(egui::Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("Alterações não salvas")
                                            .color(ACCENT)
                                            .size(11.0)
                                            .strong(),
                                    );
                                });
                        }
                    });
                });
            },
        );

        if should_close {
            self.active_modal = None;
            self.show_wg_private_key = false;
        }
    }
}
