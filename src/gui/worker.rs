//! Worker thread: UI-to-worker commands, worker-to-UI messages and the
//! background loop that scans processes, drives macros and keeps the tunnel
//! in sync.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::config::AppConfig;
use crate::detect::RunningProcessInfo;
use crate::macros::{
    key_display_label, MacroExecutionMode, MacroInstanceStatus, MacroManager, MacroRule,
};
use crate::optimize::{optimize_system, OptimizeReport, OptimizeRequest};
#[cfg(windows)]
use crate::tunnel::TunnelManager as UiTunnelManager;
use crate::tunnel::TunnelStatus;
#[cfg(target_os = "linux")]
use crate::tunnel::{GameProcess, GuiTunnel as UiTunnelManager};

use super::*;

pub(super) enum WorkerMsg {
    Report(OptimizeReport),
    Log(String),
    Watching(bool),
    Tunnel(TunnelStatus),
    Macros(Vec<MacroInstanceStatus>),
    Processes(Vec<RunningProcessInfo>),
    Stopped,
}

pub(super) enum UiCmd {
    Optimize {
        trim_game: bool,
    },
    Scan,
    RefreshProcesses(Box<AppConfig>),
    StartWatch {
        interval: u64,
        trim_game: bool,
    },
    StopWatch,
    UpdateConfig(Box<AppConfig>),
    ReplaceConfig(Box<AppConfig>),
    CommitConfig(Box<AppConfig>),
    TestVpsPing,
    #[cfg(target_os = "linux")]
    SetGameTunnel(GameProcess, bool),
    SetMacroActive {
        pid: u32,
        normalized_name: String,
        active: bool,
    },
    SetMacroRules {
        pid: u32,
        normalized_name: String,
        mode: MacroExecutionMode,
        cycle_interval_ms: u64,
        toggle_key: String,
        rules: Vec<MacroRule>,
    },
    TestMacroKey {
        pid: u32,
        normalized_name: String,
        key: String,
    },
    Shutdown,
}

pub(super) fn send_worker(ctx: &egui::Context, tx: &Sender<WorkerMsg>, msg: WorkerMsg) {
    let repaint = !matches!(&msg, WorkerMsg::Tunnel(_));
    if tx.send(msg).is_ok() && repaint {
        ctx.request_repaint();
    }
}

pub(super) fn spawn_worker(
    config_path: PathBuf,
    initial_config: AppConfig,
    mut config_valid: bool,
    ui_rx: Receiver<UiCmd>,
    worker_tx: Sender<WorkerMsg>,
    watch_flag: Arc<AtomicBool>,
    ctx: egui::Context,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut interval = initial_config.gui.watch_interval_secs;
        let mut trim_game = initial_config.trim_game_memory;
        let mut config = initial_config;
        let mut tunnel_mgr = UiTunnelManager::new(config.wireguard.clone());
        let mut macro_mgr = MacroManager::new(config.macros.clone());
        let mut save_due: Option<Instant> = None;

        // Start last_scan in the past so already-open games are scanned immediately on app launch
        let mut last_scan = Instant::now() - Duration::from_secs(10);
        let mut last_optimize = Instant::now();
        let mut prev_game_count = 0usize;
        let mut active_game_pids: Vec<u32> = Vec::new();
        let mut active_games: Vec<(u32, String)> = Vec::new();
        let mut last_fast_tunnel_sync = Instant::now();
        let mut last_macro_ui_sync = Instant::now();

        let sync_tunnel = |mgr: &mut UiTunnelManager, pids: &[u32], tx: &Sender<WorkerMsg>| {
            let before = mgr.status();
            let pass = mgr.process_game_pids(pids);
            let after = mgr.status();
            #[cfg(target_os = "linux")]
            if before != after {
                ctx.request_repaint();
            }
            if cfg!(target_os = "linux") && before == after {
                return;
            }
            if pass.fallback_bypassed {
                send_worker(&ctx, tx, WorkerMsg::Log(
                    "⚠️ [Túnel VPS] Falha na conexão com a VPS detectada! Fallback automático ativado para novas conexões via operadora".to_string(),
                ));
            }
            if pass.recovered {
                send_worker(&ctx, tx, WorkerMsg::Log(
                    "🟢 [Túnel VPS] Conexão com a VPS restabelecida com sucesso! Reativando tunelamento otimizado".to_string(),
                ));
            }
            for conn in &pass.newly_routed {
                send_worker(
                    &ctx,
                    tx,
                    WorkerMsg::Log(format!(
                        "[Túnel VPS] Roteando {} ({}:{}) via VPS",
                        conn.protocol, conn.remote_ip, conn.remote_port
                    )),
                );
            }
            if !pass.removed_routes.is_empty() && !pass.fallback_bypassed {
                send_worker(
                    &ctx,
                    tx,
                    WorkerMsg::Log(format!(
                        "[Túnel VPS] {} rota(s) removida(s) de jogo finalizado",
                        pass.removed_routes.len()
                    )),
                );
            }
            send_worker(&ctx, tx, WorkerMsg::Tunnel(after));
        };

        #[cfg(target_os = "linux")]
        if config_valid {
            sync_tunnel(&mut tunnel_mgr, &[], &worker_tx);
        }
        let mut pending_macro_test = None;

        let test_macro_key =
            |mgr: &mut MacroManager, pid: u32, normalized_name: &str, key: &str| {
                let sent = mgr.test_single_key(pid, normalized_name, key);
                let label = key_display_label(key);
                let message = if sent > 0 {
                    format!("Teste de '{label}' enviado para {normalized_name} (PID {pid}).")
                } else if cfg!(target_os = "linux") {
                    format!("A janela do jogo não aceitou o teste de '{label}'.")
                } else {
                    format!("Janela visível indisponível para PID {pid} ao testar '{label}'.")
                };
                send_worker(&ctx, &worker_tx, WorkerMsg::Log(message));
            };

        loop {
            let poll_wait = if macro_mgr.has_active_instances() {
                Duration::from_millis(10)
            } else if macro_mgr.has_configured_instances() {
                Duration::from_millis(30)
            } else {
                Duration::from_millis(150)
            };
            match ui_rx.recv_timeout(poll_wait) {
                Ok(UiCmd::Scan) => {
                    if !config_valid {
                        continue;
                    }
                    let report = optimize_system(&OptimizeRequest {
                        config: config.clone(),
                        dry_run: true,
                    });
                    prev_game_count = report.games.len();
                    active_game_pids = report.games.iter().map(|g| g.pid).collect();
                    active_games = report
                        .games
                        .iter()
                        .map(|g| (g.pid, g.normalized_name.clone()))
                        .collect();
                    send_worker(
                        &ctx,
                        &worker_tx,
                        WorkerMsg::Log(format!(
                            "Scan: {} jogo(s) monitorado(s).",
                            report.games.len()
                        )),
                    );
                    sync_tunnel(&mut tunnel_mgr, &active_game_pids, &worker_tx);
                    let macro_statuses = macro_mgr.tick(&active_games, Instant::now());
                    send_worker(&ctx, &worker_tx, WorkerMsg::Macros(macro_statuses));
                    send_worker(&ctx, &worker_tx, WorkerMsg::Report(report));
                    last_scan = Instant::now();
                }
                Ok(UiCmd::RefreshProcesses(config)) => {
                    if !config_valid {
                        continue;
                    }
                    let processes = crate::detect::list_running_processes(&config);
                    send_worker(&ctx, &worker_tx, WorkerMsg::Processes(processes));
                }
                Ok(UiCmd::Optimize { trim_game: tg }) => {
                    if !config_valid {
                        continue;
                    }
                    trim_game = tg;
                    config.trim_game_memory = trim_game;
                    let report = optimize_system(&OptimizeRequest {
                        config: config.clone(),
                        dry_run: false,
                    });
                    prev_game_count = report.games.len();
                    active_game_pids = report.games.iter().map(|g| g.pid).collect();
                    active_games = report
                        .games
                        .iter()
                        .map(|g| (g.pid, g.normalized_name.clone()))
                        .collect();
                    let ok = report.results.iter().filter(|r| r.ok).count();
                    let fail = report.results.iter().filter(|r| !r.ok).count();
                    send_worker(
                        &ctx,
                        &worker_tx,
                        WorkerMsg::Log(format!(
                            "Otimização: {ok} ok, {fail} falha(s), {} jogo(s).",
                            report.games.len()
                        )),
                    );
                    sync_tunnel(&mut tunnel_mgr, &active_game_pids, &worker_tx);
                    let macro_statuses = macro_mgr.tick(&active_games, Instant::now());
                    send_worker(&ctx, &worker_tx, WorkerMsg::Macros(macro_statuses));
                    send_worker(&ctx, &worker_tx, WorkerMsg::Report(report));
                    last_optimize = Instant::now();
                    last_scan = Instant::now();
                }
                Ok(UiCmd::StartWatch {
                    interval: secs,
                    trim_game: tg,
                }) => {
                    if !config_valid {
                        continue;
                    }
                    interval = secs.max(15);
                    trim_game = tg;
                    config.gui.watch_enabled = true;
                    config.gui.watch_interval_secs = interval;
                    config.trim_game_memory = trim_game;
                    watch_flag.store(true, Ordering::SeqCst);
                    send_worker(&ctx, &worker_tx, WorkerMsg::Watching(true));
                    send_worker(
                        &ctx,
                        &worker_tx,
                        WorkerMsg::Log(format!("Vigilância a cada {interval}s.")),
                    );
                    last_optimize = Instant::now();
                }
                Ok(UiCmd::StopWatch) => {
                    watch_flag.store(false, Ordering::SeqCst);
                    config.gui.watch_enabled = false;
                    send_worker(&ctx, &worker_tx, WorkerMsg::Watching(false));
                    send_worker(
                        &ctx,
                        &worker_tx,
                        WorkerMsg::Log("Vigilância parada.".into()),
                    );
                }
                Ok(UiCmd::UpdateConfig(new_cfg)) => {
                    config = *new_cfg;
                    trim_game = config.trim_game_memory;
                    interval = config.gui.watch_interval_secs;
                    macro_mgr.update_profiles(config.macros.clone());
                    save_due = Some(Instant::now());
                }
                Ok(UiCmd::ReplaceConfig(new_cfg)) => {
                    config = *new_cfg;
                    config_valid = true;
                    interval = config.gui.watch_interval_secs;
                    trim_game = config.trim_game_memory;
                    watch_flag.store(config.gui.watch_enabled, Ordering::SeqCst);
                    tunnel_mgr.update_config(config.wireguard.clone());
                    macro_mgr.update_profiles(config.macros.clone());
                    send_worker(&ctx, &worker_tx, WorkerMsg::Tunnel(tunnel_mgr.status()));
                    let macro_statuses = macro_mgr.tick(&active_games, Instant::now());
                    send_worker(&ctx, &worker_tx, WorkerMsg::Macros(macro_statuses));
                }
                Ok(UiCmd::CommitConfig(new_cfg)) => {
                    config = *new_cfg;
                    config_valid = true;
                    interval = config.gui.watch_interval_secs;
                    trim_game = config.trim_game_memory;
                    tunnel_mgr.update_config(config.wireguard.clone());
                    #[cfg(target_os = "linux")]
                    tunnel_mgr.retry();
                    macro_mgr.update_profiles(config.macros.clone());
                    match config.save_to_path(&config_path) {
                        Ok(()) => {
                            save_due = None;
                            send_worker(
                                &ctx,
                                &worker_tx,
                                WorkerMsg::Log("Configuração salva no perfil.".into()),
                            );
                        }
                        Err(err) => {
                            send_worker(
                                &ctx,
                                &worker_tx,
                                WorkerMsg::Log(format!("Erro ao salvar configuração: {err}")),
                            );
                        }
                    }
                    send_worker(&ctx, &worker_tx, WorkerMsg::Tunnel(tunnel_mgr.status()));
                }
                #[cfg(target_os = "linux")]
                Ok(UiCmd::SetGameTunnel(game, enabled)) => {
                    if config_valid
                        && active_game_pids.contains(&game.pid)
                        && GameProcess::read(game.pid) == Some(game)
                    {
                        tunnel_mgr.set_game_enabled(game, enabled);
                        sync_tunnel(&mut tunnel_mgr, &active_game_pids, &worker_tx);
                    }
                }
                Ok(UiCmd::TestVpsPing) => {
                    if !config_valid {
                        continue;
                    }
                    send_worker(
                        &ctx,
                        &worker_tx,
                        WorkerMsg::Log("Testando ping para o endpoint da VPS...".into()),
                    );
                    match tunnel_mgr.test_vps_ping() {
                        Ok(ms) => {
                            send_worker(
                                &ctx,
                                &worker_tx,
                                WorkerMsg::Log(format!("Ping VPS: {ms}ms.")),
                            );
                        }
                        Err(err) => {
                            send_worker(&ctx, &worker_tx, WorkerMsg::Log(format!(
                                "Aviso ping VPS: Sem resposta ICMP ({err}). Se o firewall da sua VPS bloquear ping, isso é normal — o túnel WireGuard UDP opera normalmente e não depende de ping."
                            )));
                        }
                    }
                    send_worker(&ctx, &worker_tx, WorkerMsg::Tunnel(tunnel_mgr.status()));
                }
                Ok(UiCmd::SetMacroActive {
                    pid,
                    normalized_name,
                    active,
                }) => {
                    let st = macro_mgr.set_instance_active(pid, &normalized_name, active);
                    let state_str = if st.active { "ATIVADA" } else { "PAUSADA" };
                    send_worker(
                        &ctx,
                        &worker_tx,
                        WorkerMsg::Log(format!(
                            "⌨️ [Macro] Automação {state_str} para {normalized_name} (PID {pid})."
                        )),
                    );
                    let statuses = macro_mgr.tick(&active_games, Instant::now());
                    send_worker(&ctx, &worker_tx, WorkerMsg::Macros(statuses));
                }
                Ok(UiCmd::SetMacroRules {
                    pid,
                    normalized_name,
                    mode,
                    cycle_interval_ms,
                    toggle_key,
                    rules,
                }) => {
                    macro_mgr.set_instance_rules(
                        pid,
                        &normalized_name,
                        mode,
                        cycle_interval_ms,
                        toggle_key,
                        rules,
                    );
                    let statuses = macro_mgr.tick(&active_games, Instant::now());
                    send_worker(&ctx, &worker_tx, WorkerMsg::Macros(statuses));
                }
                Ok(UiCmd::TestMacroKey {
                    pid,
                    normalized_name,
                    key,
                }) => {
                    if cfg!(target_os = "linux") {
                        #[cfg(target_os = "linux")]
                        macro_mgr.prepare_background_test(pid);
                        pending_macro_test = Some((
                            Instant::now() + Duration::from_secs(3),
                            pid,
                            normalized_name,
                            key,
                        ));
                        send_worker(
                            &ctx,
                            &worker_tx,
                            WorkerMsg::Log("Teste de macro em 3 segundos.".into()),
                        );
                    } else {
                        test_macro_key(&mut macro_mgr, pid, &normalized_name, &key);
                    }
                    let statuses = macro_mgr.tick(&active_games, Instant::now());
                    send_worker(&ctx, &worker_tx, WorkerMsg::Macros(statuses));
                }
                Ok(UiCmd::Shutdown) => {
                    watch_flag.store(false, Ordering::SeqCst);
                    macro_mgr.shutdown();
                    tunnel_mgr.shutdown();
                    if save_due.take().is_some() && config_valid {
                        if let Err(err) = config.save_to_path(&config_path) {
                            send_worker(
                                &ctx,
                                &worker_tx,
                                WorkerMsg::Log(format!(
                                    "Erro ao salvar perfil no encerramento: {err}"
                                )),
                            );
                        }
                    }
                    send_worker(&ctx, &worker_tx, WorkerMsg::Stopped);
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if pending_macro_test
                        .as_ref()
                        .is_some_and(|(due, ..)| Instant::now() >= *due)
                    {
                        if let Some((_, pid, name, key)) = pending_macro_test.take() {
                            if active_games.iter().any(|(active_pid, active_name)| {
                                *active_pid == pid && *active_name == name
                            }) {
                                test_macro_key(&mut macro_mgr, pid, &name, &key);
                                send_worker(
                                    &ctx,
                                    &worker_tx,
                                    WorkerMsg::Macros(
                                        macro_mgr.tick(&active_games, Instant::now()),
                                    ),
                                );
                            }
                        }
                    }

                    if !active_games.is_empty()
                        && (macro_mgr.has_active_instances()
                            || macro_mgr.has_configured_instances())
                    {
                        let statuses = macro_mgr.tick(&active_games, Instant::now());
                        let mut any_toggled = false;
                        for st in &statuses {
                            if st.toggled_by_hotkey {
                                any_toggled = true;
                                let state_str = if st.active { "INICIADA" } else { "PAUSADA" };
                                let win_label =
                                    st.window_title.as_deref().unwrap_or(&st.normalized_name);
                                send_worker(
                                    &ctx,
                                    &worker_tx,
                                    WorkerMsg::Log(format!(
                                        "⌨️ [Macro] Tecla {} pressionada na janela \"{win_label}\" (PID {}): Automação {state_str} apenas nesta janela.",
                                        key_display_label(&st.toggle_key),
                                        st.pid
                                    )),
                                );
                            }
                        }
                        if any_toggled || last_macro_ui_sync.elapsed() >= Duration::from_millis(100)
                        {
                            last_macro_ui_sync = Instant::now();
                            send_worker(&ctx, &worker_tx, WorkerMsg::Macros(statuses));
                        }
                    }
                    if save_due.is_some_and(|changed_at| {
                        debounce_elapsed(changed_at, Instant::now(), Duration::from_millis(450))
                    }) && config_valid
                    {
                        save_due = None;
                        match config.save_to_path(&config_path) {
                            Ok(()) => send_worker(
                                &ctx,
                                &worker_tx,
                                WorkerMsg::Log("Preferências salvas.".into()),
                            ),
                            Err(err) => send_worker(
                                &ctx,
                                &worker_tx,
                                WorkerMsg::Log(format!("Erro ao salvar preferências: {err}")),
                            ),
                        }
                    }
                    // Fast socket sync loop: Every 150ms when games are active,
                    // catch new game server connections instantaneously!
                    if config_valid
                        && (cfg!(target_os = "linux") || !active_game_pids.is_empty())
                        && last_fast_tunnel_sync.elapsed() >= Duration::from_millis(150)
                    {
                        last_fast_tunnel_sync = Instant::now();
                        sync_tunnel(&mut tunnel_mgr, &active_game_pids, &worker_tx);
                    }

                    // Periodic system scan every 2 seconds to detect new/closed processes
                    if config_valid && last_scan.elapsed() >= Duration::from_secs(2) {
                        last_scan = Instant::now();
                        let is_watch_active = watch_flag.load(Ordering::SeqCst);
                        let should_optimize = !cfg!(target_os = "linux")
                            && is_watch_active
                            && last_optimize.elapsed() >= Duration::from_secs(interval.max(15));

                        config.trim_game_memory = trim_game;
                        let report = optimize_system(&OptimizeRequest {
                            config: config.clone(),
                            dry_run: !should_optimize,
                        });

                        if should_optimize {
                            last_optimize = Instant::now();
                            let ok = report.results.iter().filter(|r| r.ok).count();
                            send_worker(
                                &ctx,
                                &worker_tx,
                                WorkerMsg::Log(format!(
                                    "Vigilância periódica: {ok} ações aplicadas."
                                )),
                            );
                        }

                        active_game_pids = report.games.iter().map(|g| g.pid).collect();
                        active_games = report
                            .games
                            .iter()
                            .map(|g| (g.pid, g.normalized_name.clone()))
                            .collect();
                        if !report.games.is_empty() || prev_game_count > 0 {
                            sync_tunnel(&mut tunnel_mgr, &active_game_pids, &worker_tx);
                            let statuses = macro_mgr.tick(&active_games, Instant::now());
                            send_worker(&ctx, &worker_tx, WorkerMsg::Macros(statuses));
                            send_worker(&ctx, &worker_tx, WorkerMsg::Report(report.clone()));
                        }
                        prev_game_count = report.games.len();
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    if save_due.is_some() && config_valid {
                        if let Err(err) = config.save_to_path(&config_path) {
                            eprintln!("Erro ao salvar configuração no encerramento: {err}");
                        }
                    }
                    macro_mgr.shutdown();
                    tunnel_mgr.shutdown();
                    send_worker(&ctx, &worker_tx, WorkerMsg::Stopped);
                    break;
                }
            }
        }
    })
}

impl GuiApp {
    /// Join the worker thread only once it has finished, so the UI never blocks.
    /// A panicked worker is reported instead of leaving a zombie app behind.
    pub(super) fn join_worker_if_finished(&mut self) {
        if !self
            .worker_handle
            .as_ref()
            .is_some_and(|handle| handle.is_finished())
        {
            return;
        }
        let Some(handle) = self.worker_handle.take() else {
            return;
        };
        if let Err(payload) = handle.join() {
            let reason = if let Some(text) = payload.downcast_ref::<&str>() {
                (*text).to_string()
            } else if let Some(text) = payload.downcast_ref::<String>() {
                text.clone()
            } else {
                "motivo desconhecido".to_string()
            };
            self.push_log(format!(
                "Worker encerrou inesperadamente (panic: {reason}). A janela continua aberta, mas otimizações, macros e túnel podem estar parados; reinicie o aplicativo."
            ));
        }
    }

    pub(super) fn poll_worker(&mut self) {
        loop {
            let msg = match self.worker_rx.try_recv() {
                Ok(msg) => msg,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.worker_stopped = true;
                    self.join_worker_if_finished();
                    break;
                }
            };
            match msg {
                WorkerMsg::Report(report) => {
                    #[cfg(target_os = "linux")]
                    self.game_tunnel_overrides
                        .retain(|game, _| GameProcess::read(game.pid) == Some(*game));
                    self.report = Some(report);
                }
                WorkerMsg::Log(line) => {
                    if tunnel_log_relevant(&line) {
                        append_tunnel_log(&line);
                    }
                    if line.starts_with("Ping VPS:")
                        || line.starts_with("Configuração salva no perfil.")
                    {
                        self.tunnel_modal_notice = Some((OK, line.clone()));
                    } else if line.starts_with("Aviso ping VPS:") {
                        self.tunnel_modal_notice = Some((ACCENT, line.clone()));
                    } else if line.starts_with("Erro ao salvar configuração:") {
                        self.tunnel_modal_notice = Some((WARN, line.clone()));
                    }
                    self.push_log(line);
                }
                WorkerMsg::Watching(active) => {
                    self.watching = active;
                }
                WorkerMsg::Tunnel(status) => {
                    let previous = self.tunnel_status.as_ref().map(|s| s.health);
                    if previous != Some(status.health) {
                        let transition = match previous {
                            Some(prev) => format!(
                                "Saúde do túnel: {} -> {}",
                                tunnel_health_label(prev),
                                tunnel_health_label(status.health)
                            ),
                            None => {
                                format!("Saúde do túnel: {}", tunnel_health_label(status.health))
                            }
                        };
                        append_tunnel_log(&format!("{transition} ({})", status.message));
                    }
                    #[cfg(target_os = "linux")]
                    if status
                        .message
                        .starts_with("Reconexão pelo túnel solicitada")
                    {
                        self.push_log(&status.message);
                    }
                    self.tunnel_status = Some(status);
                }
                WorkerMsg::Macros(statuses) => {
                    self.macro_statuses = statuses;
                }
                WorkerMsg::Processes(processes) => self.running_processes = processes,
                WorkerMsg::Stopped => self.worker_stopped = true,
            }
        }
    }
}
