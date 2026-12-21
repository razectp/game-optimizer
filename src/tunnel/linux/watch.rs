//! CLI watcher that keeps the Linux tunnel following detected games.

use std::thread;

use super::manager::TunnelManager;
use super::signals::{install_stop_handlers, STOP};
use super::TICK;

/// Monitor the configured Linux game tunnel until SIGINT or SIGTERM.
pub fn watch_tunnel(config: crate::AppConfig) -> anyhow::Result<()> {
    anyhow::ensure!(
        config.wireguard.enabled && config.wireguard.is_configured(),
        "Habilite e configure o túnel WireGuard no perfil primeiro."
    );
    install_stop_handlers()?;
    let mut manager = TunnelManager::new(config.wireguard.clone());
    manager.start().map_err(anyhow::Error::msg)?;
    println!("Monitorando jogos detectados. Ctrl+C encerra o túnel.");
    let mut previous = String::new();
    while !STOP.load(std::sync::atomic::Ordering::Relaxed) {
        let pids: Vec<_> = crate::detect::snapshot_processes(&config)
            .into_iter()
            .filter(|process| process.class == crate::detect::ProcessClass::Game)
            .map(|process| process.pid)
            .collect();
        manager.process_game_pids(&pids);
        let message = manager.status_text().to_owned();
        if message != previous {
            println!("{message}");
            previous = message;
        }
        thread::sleep(TICK);
    }
    manager.shutdown();
    Ok(())
}
