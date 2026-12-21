//! End-user GUI (Portuguese) with system-tray minimize.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, RichText, Sense, Stroke, Vec2,
};
use eframe::{App, Frame, NativeOptions};
#[cfg(windows)]
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
#[cfg(windows)]
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[cfg(target_os = "linux")]
#[path = "gui/linux_tray.rs"]
mod linux_tray;

mod layout;
mod macro_view;
mod theme;
mod tunnel_log;
mod util;
mod views;
mod widgets;
mod worker;

use self::layout::*;
use self::theme::*;
use self::tunnel_log::*;
use self::util::*;
use self::widgets::*;
use self::worker::*;
use crate::autostart;
use crate::config::AppConfig;
use crate::detect::RunningProcessInfo;
use crate::macros::{
    instance_profile_key, key_display_label, GameMacroProfile, MacroExecutionMode,
    MacroInstanceStatus, MacroRule, DEFAULT_CYCLE_INTERVAL_MS, DEFAULT_MACRO_HOLD_MS,
    DEFAULT_MACRO_INTERVAL_MS, MAX_MACRO_INTERVAL_MS, MIN_MACRO_INTERVAL_MS,
};
use crate::optimize::OptimizeReport;
use crate::report::format_mib;
#[cfg(windows)]
use crate::tunnel::TunnelManager as UiTunnelManager;
#[cfg(target_os = "linux")]
use crate::tunnel::{is_scoped_game, GameProcess};
use crate::tunnel::{TunnelHealth, TunnelStatus, WireGuardConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProcessTab {
    RunningProcesses,
    Games,
    MemoryTrim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveModal {
    Tunnel,
    Process,
    Macro,
}

#[cfg(windows)]
enum AppTrayEvent {
    Menu(MenuEvent),
    Tray(TrayIconEvent),
}

/// Launch the native GUI (blocks until quit).
pub fn run(config_path: PathBuf) -> eframe::Result<()> {
    run_with_tray_start(config_path, false)
}

/// Launch the GUI, optionally starting hidden when a Linux tray is available.
pub fn run_with_tray_start(config_path: PathBuf, start_in_tray: bool) -> eframe::Result<()> {
    #[cfg(not(target_os = "linux"))]
    let _ = start_in_tray;
    #[cfg(windows)]
    let icon = tray_rgba_icon();
    let saved_gui = AppConfig::load_or_default(&config_path)
        .map(|config| config.gui.normalized())
        .unwrap_or_default();
    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([
                saved_gui.window_width as f32,
                saved_gui.window_height as f32,
            ])
            .with_min_inner_size([640.0, 420.0])
            .with_maximized(true)
            .with_title("Game Optimizer")
            .with_icon(eframe_icon()),
        ..Default::default()
    };

    #[cfg(windows)]
    let (tray_tx, tray_rx) = mpsc::channel::<AppTrayEvent>();

    eframe::run_native(
        "Game Optimizer",
        options,
        Box::new(move |cc| {
            #[cfg(windows)]
            {
                let ctx_tray = cc.egui_ctx.clone();
                let tx_tray = tray_tx.clone();
                TrayIconEvent::set_event_handler(Some(move |event| {
                    let _ = tx_tray.send(AppTrayEvent::Tray(event));
                    ctx_tray.request_repaint();
                }));

                let ctx_menu = cc.egui_ctx.clone();
                let tx_menu = tray_tx;
                MenuEvent::set_event_handler(Some(move |event| {
                    let _ = tx_menu.send(AppTrayEvent::Menu(event));
                    ctx_menu.request_repaint();
                }));
            }

            install_fonts(&cc.egui_ctx);
            style_visuals(&cc.egui_ctx);
            Ok(Box::new(GuiApp::new(
                config_path,
                #[cfg(windows)]
                icon,
                #[cfg(windows)]
                tray_rx,
                #[cfg(target_os = "linux")]
                start_in_tray,
                cc.egui_ctx.clone(),
            )))
        }),
    )
}

fn application_icon(size: u32) -> image::RgbaImage {
    image::load_from_memory_with_format(
        include_bytes!("../assets/game-optimizer-icon.png"),
        image::ImageFormat::Png,
    )
    .expect("bundled Game Optimizer icon is a valid PNG")
    .resize_exact(size, size, image::imageops::FilterType::Lanczos3)
    .into_rgba8()
}

#[cfg(windows)]
fn tray_rgba_icon() -> Icon {
    let image = application_icon(32);
    Icon::from_rgba(image.into_raw(), 32, 32).expect("tray icon")
}

fn eframe_icon() -> egui::IconData {
    let image = application_icon(64);
    egui::IconData {
        rgba: image.into_raw(),
        width: 64,
        height: 64,
    }
}

struct GuiApp {
    #[allow(dead_code)]
    config_path: PathBuf,
    app_config: AppConfig,
    config_valid: bool,
    report: Option<OptimizeReport>,
    logs: Vec<String>,
    watching: bool,
    watch_interval: u64,
    trim_game_memory: bool,
    autostart: bool,
    #[cfg(windows)]
    start_minimized_hint: bool,
    wireguard_cfg: WireGuardConfig,
    tunnel_status: Option<TunnelStatus>,
    #[cfg(target_os = "linux")]
    game_tunnel_overrides: std::collections::HashMap<GameProcess, bool>,
    active_modal: Option<ActiveModal>,
    process_tab: ProcessTab,
    running_processes: Vec<RunningProcessInfo>,
    process_search_filter: String,
    new_game_input: String,
    new_reclaim_input: String,
    new_never_trim_input: String,
    show_paste_conf: bool,
    paste_conf_text: String,
    pending_import: Option<WireGuardConfig>,
    pending_import_file: Option<String>,
    show_wg_private_key: bool,
    tunnel_modal_notice: Option<(Color32, String)>,
    macro_statuses: Vec<MacroInstanceStatus>,
    macro_target_pid: Option<u32>,
    macro_target_name: String,
    macro_target_normalized: String,
    capturing_macro_key_for: Option<Option<usize>>,
    recording_macro_sequence: bool,
    confirm_clear_macros: bool,
    default_macro_delay_ms: u64,
    /// Must stay owned so the tray icon is not destroyed.
    #[allow(dead_code)]
    #[cfg(windows)]
    tray: Option<TrayIcon>,
    #[cfg(windows)]
    tray_show: MenuItem,
    #[cfg(windows)]
    tray_optimize: MenuItem,
    #[cfg(windows)]
    tray_quit: MenuItem,
    #[cfg(target_os = "linux")]
    linux_tray: Option<linux_tray::LinuxTray>,
    #[cfg(target_os = "linux")]
    was_minimized: bool,
    hidden_to_tray: bool,
    ui_tx: Sender<UiCmd>,
    worker_rx: Receiver<WorkerMsg>,
    worker_handle: Option<thread::JoinHandle<()>>,
    #[cfg(windows)]
    tray_rx: Receiver<AppTrayEvent>,
    geometry_dirty_at: Option<Instant>,
    exiting: bool,
    shutdown_sent: bool,
    worker_stopped: bool,
}

impl GuiApp {
    fn new(
        config_path: PathBuf,
        #[cfg(windows)] icon: Icon,
        #[cfg(windows)] tray_rx: Receiver<AppTrayEvent>,
        #[cfg(target_os = "linux")] start_in_tray: bool,
        ctx: egui::Context,
    ) -> Self {
        let autostart =
            autostart::ensure_default_enabled().unwrap_or_else(|_| autostart::is_enabled());

        let (mut initial_cfg, config_valid, config_error) =
            match AppConfig::load_or_default(&config_path) {
                Ok(config) => (config, true, None),
                Err(err) => (AppConfig::default(), false, Some(err.to_string())),
            };
        initial_cfg.gui = initial_cfg.gui.clone().normalized();
        let wireguard_cfg = initial_cfg.wireguard.clone();
        let trim_game_memory = initial_cfg.trim_game_memory;
        let watch_interval = initial_cfg.gui.watch_interval_secs;
        let watch_enabled = initial_cfg.gui.watch_enabled;

        #[cfg(windows)]
        let (tray, tray_show, tray_optimize, tray_quit) = {
            let menu = Menu::new();
            let tray_show = MenuItem::new("Abrir Game Optimizer", true, None);
            let tray_optimize = MenuItem::new("Otimizar agora", true, None);
            let tray_quit = MenuItem::new("Sair", true, None);
            let _ = menu.append(&tray_show);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&tray_optimize);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&tray_quit);

            let tray = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_menu_on_right_click(true)
                .with_tooltip("Game Optimizer")
                .with_icon(icon)
                .build()
                .ok();

            (tray, tray_show, tray_optimize, tray_quit)
        };

        #[cfg(target_os = "linux")]
        let linux_tray = linux_tray::LinuxTray::start(ctx.clone()).ok();
        #[cfg(target_os = "linux")]
        let hidden_to_tray = start_in_tray && linux_tray.is_some();
        #[cfg(not(target_os = "linux"))]
        let hidden_to_tray = false;
        if hidden_to_tray {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        let (ui_tx, ui_rx) = mpsc::channel::<UiCmd>();
        let (worker_tx, worker_rx) = mpsc::channel::<WorkerMsg>();
        let watch_flag = Arc::new(AtomicBool::new(false));
        let worker_handle = spawn_worker(
            config_path.clone(),
            initial_cfg.clone(),
            config_valid,
            ui_rx,
            worker_tx,
            Arc::clone(&watch_flag),
            ctx,
        );

        let mut app = Self {
            config_path,
            app_config: initial_cfg,
            config_valid,
            report: None,
            logs: vec!["Pronto.".into()],
            watching: false,
            watch_interval,
            trim_game_memory,
            autostart,
            #[cfg(windows)]
            start_minimized_hint: false,
            wireguard_cfg,
            tunnel_status: None,
            #[cfg(target_os = "linux")]
            game_tunnel_overrides: std::collections::HashMap::new(),
            active_modal: None,
            process_tab: ProcessTab::RunningProcesses,
            running_processes: Vec::new(),
            process_search_filter: String::new(),
            new_game_input: String::new(),
            new_reclaim_input: String::new(),
            new_never_trim_input: String::new(),
            show_paste_conf: false,
            paste_conf_text: String::new(),
            pending_import: None,
            pending_import_file: None,
            show_wg_private_key: false,
            tunnel_modal_notice: None,
            macro_statuses: Vec::new(),
            macro_target_pid: None,
            macro_target_name: String::new(),
            macro_target_normalized: String::new(),
            capturing_macro_key_for: None,
            recording_macro_sequence: false,
            confirm_clear_macros: false,
            default_macro_delay_ms: DEFAULT_MACRO_INTERVAL_MS,
            #[cfg(windows)]
            tray,
            #[cfg(windows)]
            tray_show,
            #[cfg(windows)]
            tray_optimize,
            #[cfg(windows)]
            tray_quit,
            #[cfg(target_os = "linux")]
            linux_tray,
            #[cfg(target_os = "linux")]
            was_minimized: false,
            hidden_to_tray,
            ui_tx,
            worker_rx,
            worker_handle: Some(worker_handle),
            #[cfg(windows)]
            tray_rx,
            geometry_dirty_at: None,
            exiting: false,
            shutdown_sent: false,
            worker_stopped: false,
        };
        if let Some(error) = config_error {
            app.push_log(format!("Configuração inválida: {error}. Corrija ou recarregue o perfil; otimizações estão bloqueadas."));
        }
        if config_valid {
            app.refresh_running_processes();
            let _ = app.ui_tx.send(UiCmd::Scan);
        }
        if config_valid && watch_enabled {
            app.app_config.gui.watch_enabled = true;
            let _ = app.ui_tx.send(UiCmd::StartWatch {
                interval: app.watch_interval,
                trim_game: app.trim_game_memory,
            });
        }
        app
    }

    fn refresh_running_processes(&mut self) {
        let _ = self
            .ui_tx
            .send(UiCmd::RefreshProcesses(Box::new(self.app_config.clone())));
    }

    fn add_process_as_game(&mut self, proc: &RunningProcessInfo) {
        let mut added = false;
        if self.app_config.add_game_name(&proc.normalized_name) {
            added = true;
        }
        if cfg!(windows)
            && proc.root_name != proc.normalized_name
            && self.app_config.add_game_name(&proc.root_name)
        {
            added = true;
        }
        if added {
            if cfg!(windows) && proc.root_name != proc.normalized_name {
                self.push_log(format!(
                    "Jogo adicionado: {} (Processo raiz detectado: {}, PID: {})",
                    proc.name, proc.root_name, proc.root_pid
                ));
            } else {
                self.push_log(format!(
                    "Jogo adicionado: {} (PID: {})",
                    proc.name, proc.pid
                ));
            }
            self.save_app_config();
            let _ = self.ui_tx.send(UiCmd::Scan);
            self.refresh_running_processes();
        }
    }

    fn remove_process_as_game(&mut self, proc: &RunningProcessInfo) {
        let mut removed = false;
        if self.app_config.remove_game_name(&proc.normalized_name) {
            removed = true;
        }
        if cfg!(windows)
            && proc.root_name != proc.normalized_name
            && self.app_config.remove_game_name(&proc.root_name)
        {
            removed = true;
        }
        if removed {
            self.push_log(format!("Jogo removido do monitoramento: {}", proc.name));
            self.save_app_config();
            let _ = self.ui_tx.send(UiCmd::Scan);
            self.refresh_running_processes();
        }
    }

    fn save_app_config(&mut self) {
        if !self.config_valid {
            self.push_log("Configuração inválida: alterações não foram gravadas para preservar o perfil existente.");
            return;
        }
        self.app_config.trim_game_memory = self.trim_game_memory;
        self.app_config.gui.watch_interval_secs = self.watch_interval;
        let _ = self
            .ui_tx
            .send(UiCmd::UpdateConfig(Box::new(self.app_config.clone())));
    }

    fn queue_config_snapshot(&mut self) {
        if !self.config_valid {
            return;
        }
        self.app_config.trim_game_memory = self.trim_game_memory;
        self.app_config.gui.watch_interval_secs = self.watch_interval;
        let _ = self
            .ui_tx
            .send(UiCmd::UpdateConfig(Box::new(self.app_config.clone())));
    }

    fn commit_wireguard_config(&mut self) {
        if !self.config_valid {
            self.push_log("Configuração inválida: não é possível salvar o túnel antes de recarregar um perfil válido.");
            return;
        }
        self.app_config.wireguard = self.wireguard_cfg.clone();
        self.app_config.trim_game_memory = self.trim_game_memory;
        self.app_config.gui.watch_interval_secs = self.watch_interval;
        let _ = self
            .ui_tx
            .send(UiCmd::CommitConfig(Box::new(self.app_config.clone())));
    }

    fn import_conf_file(&mut self) {
        if let Some(file_path) = rfd::FileDialog::new()
            .add_filter("Configuração WireGuard (*.conf)", &["conf"])
            .set_title("Selecione o arquivo .conf do WireGuard para Importar / Reimportar")
            .pick_file()
        {
            match std::fs::read_to_string(&file_path) {
                Ok(content) => match WireGuardConfig::parse_conf(&content) {
                    Ok(parsed) => {
                        let file_name = file_path
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        self.pending_import = Some(parsed);
                        self.pending_import_file = Some(file_name.clone());
                        let msg = format!(
                            "Arquivo '{file_name}' lido. Revise o resumo e confirme para importar e ativar."
                        );
                        self.tunnel_modal_notice = Some((ACCENT, msg.clone()));
                        self.push_log(msg);
                    }
                    Err(err) => {
                        let msg = format!("Erro ao processar arquivo .conf: {err}");
                        self.tunnel_modal_notice = Some((WARN, msg.clone()));
                        self.push_log(msg);
                    }
                },
                Err(err) => {
                    let msg = format!("Falha ao ler arquivo: {err}");
                    self.tunnel_modal_notice = Some((WARN, msg.clone()));
                    self.push_log(msg);
                }
            }
        }
    }

    fn confirm_pending_import(&mut self) {
        let Some(mut parsed) = self.pending_import.take() else {
            return;
        };
        let file_name = self.pending_import_file.take().unwrap_or_default();
        parsed.enabled = true;
        self.wireguard_cfg = parsed;
        let msg = if file_name.is_empty() {
            "Configuração WireGuard importada e ativada.".to_string()
        } else {
            format!("Configuração WireGuard importada e ativada de '{file_name}'.")
        };
        self.tunnel_modal_notice = Some((OK, msg.clone()));
        self.push_log(msg);
        self.commit_wireguard_config();
        let _ = self.ui_tx.send(UiCmd::Scan);
    }

    fn cancel_pending_import(&mut self) {
        if self.pending_import.take().is_some() {
            self.push_log("Importação de configuração WireGuard cancelada.");
        }
        self.pending_import_file = None;
    }

    fn reload_config_from_profile(&mut self) {
        let loaded = match AppConfig::load_or_default(&self.config_path) {
            Ok(config) => {
                self.config_valid = true;
                config
            }
            Err(err) => {
                let msg = format!(
                    "Falha ao recarregar configuração: {err}. A última configuração válida foi preservada; nada foi sobrescrito."
                );
                self.tunnel_modal_notice = Some((WARN, msg.clone()));
                self.push_log(msg);
                return;
            }
        };
        self.app_config = loaded;
        self.app_config.gui = self.app_config.gui.clone().normalized();
        self.wireguard_cfg = self.app_config.wireguard.clone();
        self.trim_game_memory = self.app_config.trim_game_memory;
        self.watch_interval = self.app_config.gui.watch_interval_secs;
        self.watching = self.app_config.gui.watch_enabled;
        let msg = format!(
            "Configurações recarregadas do perfil ({}).",
            self.config_path.display()
        );
        self.tunnel_modal_notice = Some((OK, msg.clone()));
        self.push_log(msg);
        let _ = self
            .ui_tx
            .send(UiCmd::ReplaceConfig(Box::new(self.app_config.clone())));
        let _ = self.ui_tx.send(UiCmd::Scan);
    }

    fn pick_game_exe(&mut self) {
        let dialog = rfd::FileDialog::new().set_title("Selecione o executável do Jogo");
        #[cfg(windows)]
        let dialog = dialog.add_filter("Executáveis (*.exe)", &["exe"]);
        if let Some(exe_path) = dialog.pick_file() {
            if let Some(file_name) = exe_path.file_name() {
                let name = file_name.to_string_lossy();
                if self.app_config.add_game_name(&name) {
                    self.push_log(format!("Jogo adicionado: {name}"));
                    self.save_app_config();
                    let _ = self.ui_tx.send(UiCmd::Scan);
                }
            }
        }
    }

    fn push_log(&mut self, line: impl AsRef<str>) {
        self.logs.push(line.as_ref().to_owned());
        if self.logs.len() > 80 {
            let drain = self.logs.len() - 80;
            self.logs.drain(0..drain);
        }
    }

    #[cfg(windows)]
    fn poll_tray(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.tray_rx.try_recv() {
            match event {
                AppTrayEvent::Menu(ev) => {
                    if ev.id == self.tray_show.id() {
                        self.restore_window(ctx);
                    } else if ev.id == self.tray_optimize.id() {
                        if self.config_valid {
                            let _ = self.ui_tx.send(UiCmd::Optimize {
                                trim_game: self.trim_game_memory,
                            });
                        } else {
                            self.push_log(
                                "Otimização bloqueada: recarregue uma configuração válida.",
                            );
                        }
                    } else if ev.id == self.tray_quit.id() {
                        self.exiting = true;
                    }
                }
                AppTrayEvent::Tray(ev) => match ev {
                    TrayIconEvent::Click {
                        button: tray_icon::MouseButton::Left,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: tray_icon::MouseButton::Left,
                        ..
                    } => {
                        self.restore_window(ctx);
                    }
                    _ => {}
                },
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn poll_linux_tray(&mut self, ctx: &egui::Context) -> bool {
        use linux_tray::Action;
        let mut restored = false;
        while let Some(action) = self
            .linux_tray
            .as_ref()
            .and_then(|tray| tray.events.try_recv().ok())
        {
            match action {
                Action::Open if !self.exiting => {
                    self.restore_window(ctx);
                    restored = true;
                }
                Action::Scan if self.config_valid && !self.exiting => {
                    let _ = self.ui_tx.send(UiCmd::Scan);
                }
                Action::Quit => self.exiting = true,
                Action::Online | Action::Offline => {
                    if let Some(tray) = &mut self.linux_tray {
                        tray.online = matches!(action, Action::Online);
                    }
                }
                _ => {}
            }
        }
        if self.hidden_to_tray && !self.exiting && !self.has_tray() {
            self.restore_window(ctx);
            restored = true;
        }
        restored
    }

    fn has_tray(&self) -> bool {
        #[cfg(windows)]
        return self.tray.is_some();
        #[cfg(target_os = "linux")]
        return self
            .linux_tray
            .as_ref()
            .is_some_and(linux_tray::LinuxTray::available);
        #[cfg(not(any(windows, target_os = "linux")))]
        false
    }

    fn hide_to_tray(&mut self, ctx: &egui::Context) {
        self.hidden_to_tray = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }

    #[cfg(any(windows, target_os = "linux"))]
    fn restore_window(&mut self, ctx: &egui::Context) {
        self.hidden_to_tray = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    fn game_count(&self) -> usize {
        self.report.as_ref().map(|r| r.games.len()).unwrap_or(0)
    }

    /// Copy the current viewport geometry into the config snapshot and mark it
    /// dirty for the debounced save. Returns `true` when something changed.
    fn sync_window_geometry(&mut self, viewport: &egui::ViewportInfo) -> bool {
        let (Some(rect), Some(maximized)) = (viewport.inner_rect, viewport.maximized) else {
            return false;
        };
        let size = rect.size();
        let (width, height) = (
            size.x.round().max(0.0) as u32,
            size.y.round().max(0.0) as u32,
        );
        if (maximized || (width >= 640 && height >= 420))
            && ((!maximized
                && (self.app_config.gui.window_width != width
                    || self.app_config.gui.window_height != height))
                || self.app_config.gui.window_maximized != maximized)
        {
            if !maximized {
                self.app_config.gui.window_width = width;
                self.app_config.gui.window_height = height;
            }
            self.app_config.gui.window_maximized = maximized;
            self.geometry_dirty_at = Some(Instant::now());
            return true;
        }
        false
    }
}

impl App for GuiApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut Frame) {
        self.poll_worker();
        if self.worker_stopped {
            self.join_worker_if_finished();
        }
        #[cfg(windows)]
        self.poll_tray(ctx);
        #[cfg(target_os = "linux")]
        let restored = self.poll_linux_tray(ctx);
        if self.exiting && self.worker_stopped {
            if self.worker_handle.is_none() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }

        let viewport = ctx.input(|i| i.viewport().clone());
        #[cfg(target_os = "linux")]
        {
            let minimized = viewport.minimized == Some(true);
            if minimized && !self.was_minimized && !restored && !self.exiting && self.has_tray() {
                self.hide_to_tray(ctx);
            }
            self.was_minimized = minimized;
        }
        self.sync_window_geometry(&viewport);
        if self
            .geometry_dirty_at
            .is_some_and(|at| debounce_elapsed(at, Instant::now(), Duration::from_millis(450)))
        {
            self.geometry_dirty_at = None;
            if self.config_valid {
                self.queue_config_snapshot();
            }
        }

        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested {
            if self.exiting || !self.has_tray() {
                if !self.exiting {
                    self.exiting = true;
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_to_tray(ctx);
            }
            #[cfg(windows)]
            if !self.start_minimized_hint && !self.exiting {
                self.push_log("Na bandeja do sistema. Clique no ícone para reabrir.");
                self.start_minimized_hint = true;
            }
        }

        if self.exiting {
            // Flush the current geometry immediately: the 450 ms debounce may
            // never fire before shutdown, losing the last window size.
            self.sync_window_geometry(&viewport);
            self.geometry_dirty_at = None;
        }

        if self.exiting && !self.shutdown_sent {
            self.queue_config_snapshot();
            if self.ui_tx.send(UiCmd::Shutdown).is_ok() {
                self.shutdown_sent = true;
            } else {
                self.worker_stopped = true;
                ctx.request_repaint();
            }
        }

        let repaint_ms = if self.active_modal == Some(ActiveModal::Macro)
            && self.macro_statuses.iter().any(|s| s.active)
        {
            80
        } else {
            500
        };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        let ctx = ui.ctx().clone();
        paint_bg(ui);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::symmetric(16, 12)),
            )
            .show(ui, |ui| {
                self.draw_header(ui);
                ui.add_space(10.0);
                self.draw_body(ui, &ctx);
            });

        match self.active_modal {
            Some(ActiveModal::Tunnel) => self.draw_tunnel_modal(&ctx),
            Some(ActiveModal::Process) => self.draw_process_modal(&ctx),
            Some(ActiveModal::Macro) => self.draw_macro_modal(&ctx),
            None => {}
        }

        self.draw_import_confirm(&ctx);
    }
}

impl GuiApp {}

#[cfg(test)]
mod gui_state_tests {

    #[test]
    fn preference_snapshot_round_trips_values_and_normalizes_bounds() {
        let preferences = crate::config::GuiPreferences {
            watch_interval_secs: 90,
            watch_enabled: true,
            window_width: 1280,
            window_height: 720,
            window_maximized: true,
        };
        let serialized = toml::to_string(&preferences).unwrap();
        let snapshot: crate::config::GuiPreferences = toml::from_str(&serialized).unwrap();
        assert_eq!(snapshot, preferences);
        let normalized = snapshot.normalized();
        assert_eq!(normalized.window_width, 1280);
        assert_eq!(normalized.watch_interval_secs, 90);
    }

    #[test]
    fn preference_snapshot_clamps_invalid_dimensions_and_interval() {
        let preferences = crate::config::GuiPreferences {
            watch_interval_secs: 1,
            window_width: 1,
            window_height: 1,
            ..Default::default()
        };
        let normalized = preferences.normalized();
        assert_eq!(normalized.watch_interval_secs, 15);
        assert_eq!(
            (normalized.window_width, normalized.window_height),
            (640, 420)
        );
    }
}
