//! Privileged helper protocol between the GUI worker and the tunnel process.

use std::env;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use super::super::linux_game_group::GameProcess;
use super::super::{TunnelHealth, WireGuardConfig};
use super::manager::TunnelManager;
use super::signals::{install_stop_handlers, STOP};
use super::TICK;

const MAX_PROFILE_BYTES: usize = 4096;
const MAX_GAME_PROCESSES: usize = 128;

#[derive(Default)]
pub(super) struct GameSelection {
    pub(super) tunnel: Vec<GameProcess>,
    pub(super) local: Vec<GameProcess>,
}

/// Point of entry for the privileged helper. The parent owns its lifetime via stdin.
pub fn run_gui_tunnel_helper() -> anyhow::Result<()> {
    let result = serve_gui_tunnel();
    if let Err(error) = &result {
        let message = error.to_string().replace(['\r', '\n'], " ");
        let _ = writeln!(io::stdout(), "error\t{message}");
    }
    result
}

fn serve_gui_tunnel() -> anyhow::Result<()> {
    install_stop_handlers()?;
    let mut input = io::stdin().lock();
    let mut length = [0; 4];
    input.read_exact(&mut length)?;
    let length = u32::from_be_bytes(length) as usize;
    anyhow::ensure!(
        length <= MAX_PROFILE_BYTES,
        "Perfil WireGuard grande demais."
    );
    let mut profile = vec![0; length];
    input.read_exact(&mut profile)?;
    // Parse errors may include the input, so keep credentials out of the diagnostics.
    let config: WireGuardConfig = toml::from_str(std::str::from_utf8(&profile)?)
        .map_err(|_| anyhow::anyhow!("Perfil WireGuard inválido."))?;
    drop(input);
    anyhow::ensure!(
        config.enabled && config.is_configured(),
        "Perfil WireGuard incompleto."
    );

    let (monitor_tx, monitor_rx) = mpsc::sync_channel(1);
    thread::spawn(move || read_game_updates(monitor_tx));

    let mut manager = TunnelManager::new(config);
    manager.start().map_err(anyhow::Error::msg)?;
    let mut previous = None;
    let mut games = GameSelection::default();
    while !STOP.load(std::sync::atomic::Ordering::Relaxed) {
        manager.process_games(&games);
        let status = manager.status();
        if previous.as_ref() != Some(&status) {
            let health = match status.health {
                TunnelHealth::Idle => "idle",
                TunnelHealth::Connecting => "connecting",
                TunnelHealth::Healthy => "healthy",
                TunnelHealth::Degraded => "degraded",
            };
            let message = status.message.replace(['\r', '\n'], " ");
            writeln!(io::stdout(), "{health}\t{message}")?;
            previous = Some(status);
        }
        match monitor_rx.recv_timeout(TICK) {
            Ok(current) => games = current,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    manager.shutdown();
    Ok(())
}

fn read_game_updates(sender: mpsc::SyncSender<GameSelection>) {
    let mut input = io::stdin().lock();
    loop {
        let mut count = [0; 2];
        if input.read_exact(&mut count).is_err() {
            return;
        }
        let count = usize::from(u16::from_be_bytes(count));
        if count > MAX_GAME_PROCESSES {
            return;
        }
        let mut games = GameSelection::default();
        for _ in 0..count {
            let mut bytes = [0; 13];
            if input.read_exact(&mut bytes).is_err() {
                return;
            }
            let game = GameProcess {
                pid: u32::from_be_bytes(bytes[..4].try_into().expect("four bytes")),
                start: u64::from_be_bytes(bytes[4..12].try_into().expect("eight bytes")),
            };
            match bytes[12] {
                0 => games.local.push(game),
                1 => games.tunnel.push(game),
                _ => return,
            }
        }
        if sender.send(games).is_err() {
            return;
        }
    }
}

pub(super) enum HelperEvent {
    Status(TunnelHealth, String),
    Error(String),
    Exited(io::Result<ExitStatus>),
}

pub(super) struct HelperProcess {
    pub(super) input: Option<ChildStdin>,
    pub(super) events: Receiver<HelperEvent>,
    pub(super) accepting_games: bool,
    last_games: Vec<(GameProcess, bool)>,
}

impl HelperProcess {
    pub(super) fn spawn(config: &WireGuardConfig) -> anyhow::Result<Self> {
        super::tools::run("systemctl", &["--user", "start", "gameoptimizer.slice"])
            .map_err(anyhow::Error::msg)?;
        let mut config = config.clone();
        // The Linux helper controls socket routing; DNS and legacy routes stay local.
        config.dns = None;
        config.custom_routes.clear();
        let profile = toml::to_string(&config)?;
        anyhow::ensure!(
            profile.len() <= MAX_PROFILE_BYTES,
            "Perfil WireGuard grande demais."
        );
        let executable = env::current_exe()?;
        let mut elevated = if executable == std::path::Path::new(crate::linux_install::APPLICATION)
        {
            let mut pkexec = Command::new("/usr/bin/pkexec");
            pkexec
                .arg("--disable-internal-agent")
                .arg(crate::linux_install::TUNNEL_HELPER);
            pkexec
        } else {
            let mut pkexec = Command::new("/usr/bin/pkexec");
            pkexec
                .arg("--disable-internal-agent")
                .arg(executable)
                .arg("tunnel-helper");
            pkexec
        };
        let mut child = elevated
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| {
                anyhow::anyhow!("Falha ao abrir a autorização gráfica do Linux: {err}")
            })?;
        let mut input = child.stdin.take().expect("stdin configured");
        let output = child.stdout.take().expect("stdout configured");
        let (sender, events) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if let Some((kind, message)) = line.split_once('\t') {
                    let health = match kind {
                        "idle" => TunnelHealth::Idle,
                        "connecting" => TunnelHealth::Connecting,
                        "healthy" => TunnelHealth::Healthy,
                        "degraded" => TunnelHealth::Degraded,
                        "error" => {
                            let _ = sender.send(HelperEvent::Error(message.into()));
                            continue;
                        }
                        _ => continue,
                    };
                    let _ = sender.send(HelperEvent::Status(health, message.into()));
                }
            }
            let _ = sender.send(HelperEvent::Exited(child.wait()));
        });
        input.write_all(&(profile.len() as u32).to_be_bytes())?;
        input.write_all(profile.as_bytes())?;
        Ok(Self {
            input: Some(input),
            events,
            accepting_games: false,
            last_games: Vec::new(),
        })
    }

    pub(super) fn send_games(
        &mut self,
        games: impl Iterator<Item = (GameProcess, bool)>,
    ) -> io::Result<()> {
        let Some(input) = self.input.as_mut().filter(|_| self.accepting_games) else {
            return Ok(());
        };
        let mut games: Vec<_> = games.take(MAX_GAME_PROCESSES).collect();
        games.sort_unstable_by_key(|(game, _)| game.pid);
        if games == self.last_games {
            return Ok(());
        }
        let mut bytes = Vec::with_capacity(2 + games.len() * 13);
        bytes.extend_from_slice(&(games.len() as u16).to_be_bytes());
        for (game, enabled) in &games {
            bytes.extend_from_slice(&game.pid.to_be_bytes());
            bytes.extend_from_slice(&game.start.to_be_bytes());
            bytes.push(u8::from(*enabled));
        }
        input.write_all(&bytes)?;
        self.last_games = games;
        Ok(())
    }
}
