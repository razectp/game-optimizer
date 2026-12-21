use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::macros::GameMacroProfile;
use crate::tunnel::WireGuardConfig;

use super::catalog::{normalize_process_name, GameCatalog};
use super::gui::GuiPreferences;

/// Runtime settings and game name allowlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    /// GUI preferences persisted alongside optimizer settings.
    pub gui: GuiPreferences,
    /// Process names treated as games (lowercase, without `.exe`).
    pub game_names: BTreeSet<String>,
    /// Non-game names that must never be working-set trimmed (editors/shells/encoders).
    pub never_trim_names: BTreeSet<String>,
    /// Non-game names allowed for working-set trim (browsers only by default).
    pub reclaim_names: BTreeSet<String>,
    /// Whether to raise game process priority to High.
    pub boost_priority: bool,
    /// Whether to disable power throttling / EcoQoS on games.
    pub disable_power_throttling: bool,
    /// Whether to raise Windows memory priority for games (keeps pages resident).
    pub raise_memory_priority: bool,
    /// Whether to keep dynamic priority boosts enabled on games.
    pub enable_priority_boost: bool,
    /// Whether to run GPC CPU-set partitioning on performance cores.
    pub prefer_performance_cores: bool,
    /// Soft working-set floor as percent of current game WS (0 disables).
    pub residency_floor_percent: u8,
    /// Empty the game working set (pages cold memory out; may hitch briefly).
    pub trim_game_memory: bool,
    /// Empty large **browser** working sets (Chrome, Edge, Firefox, …) to free RAM for games.
    pub trim_non_game_memory: bool,
    /// Minimum working set (bytes) before a non-game is a trim candidate.
    pub memory_trim_threshold_bytes: u64,
    /// Cap on how many non-game processes are trimmed per pass.
    pub max_trim_candidates: usize,
    /// Embedded WireGuard VPS tunneling configuration.
    pub wireguard: WireGuardConfig,
    /// Per-game autonomous hotkey / macro profiles keyed by normalized process name.
    pub macros: BTreeMap<String, GameMacroProfile>,
    /// Optional path the config was loaded from.
    pub source_path: Option<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            gui: GuiPreferences::default(),
            game_names: GameCatalog::builtin_names(),
            never_trim_names: GameCatalog::builtin_never_trim_names(),
            reclaim_names: GameCatalog::builtin_reclaim_names(),
            boost_priority: true,
            disable_power_throttling: true,
            raise_memory_priority: true,
            enable_priority_boost: true,
            prefer_performance_cores: true,
            residency_floor_percent: 60,
            trim_game_memory: false,
            trim_non_game_memory: false,
            memory_trim_threshold_bytes: 200 * 1024 * 1024,
            max_trim_candidates: 12,
            wireguard: WireGuardConfig::default(),
            macros: BTreeMap::new(),
            source_path: None,
        }
    }
}

impl AppConfig {
    /// Return the standard configuration path for the current user.
    pub fn user_config_path() -> PathBuf {
        crate::autostart::data_dir().join("config.toml")
    }

    /// Return user-added game names (excluding the builtin catalog).
    pub fn user_custom_games(&self) -> Vec<String> {
        let builtin = GameCatalog::builtin_names();
        self.game_names
            .iter()
            .filter(|n| !builtin.contains(*n))
            .cloned()
            .collect()
    }

    /// Add a game process name (e.g. "Client-Win64-Shipping.exe" or "mir4").
    pub fn add_game_name(&mut self, name: &str) -> bool {
        let normalized = normalize_process_name(name);
        if normalized.is_empty() {
            return false;
        }
        self.game_names.insert(normalized)
    }

    /// Remove a game process name if present.
    pub fn remove_game_name(&mut self, name: &str) -> bool {
        let normalized = normalize_process_name(name);
        self.game_names.remove(&normalized)
    }

    /// Add a process to the reclaim (memory trim allowed) list.
    pub fn add_reclaim_name(&mut self, name: &str) -> bool {
        let normalized = normalize_process_name(name);
        if normalized.is_empty() {
            return false;
        }
        self.reclaim_names.insert(normalized)
    }

    /// Remove a process from the reclaim list.
    pub fn remove_reclaim_name(&mut self, name: &str) -> bool {
        let normalized = normalize_process_name(name);
        self.reclaim_names.remove(&normalized)
    }

    /// Add a process to the never-trim protection list.
    pub fn add_never_trim_name(&mut self, name: &str) -> bool {
        let normalized = normalize_process_name(name);
        if normalized.is_empty() {
            return false;
        }
        self.never_trim_names.insert(normalized)
    }

    /// Remove a process from the never-trim protection list.
    pub fn remove_never_trim_name(&mut self, name: &str) -> bool {
        let normalized = normalize_process_name(name);
        self.never_trim_names.remove(&normalized)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_game_and_trim_management() {
        let mut cfg = AppConfig::default();
        assert!(!cfg
            .user_custom_games()
            .contains(&"mycustomgame".to_string()));

        assert!(cfg.add_game_name("MyCustomGame.exe"));
        assert!(cfg
            .user_custom_games()
            .contains(&"mycustomgame".to_string()));
        assert!(cfg.game_names.contains("mycustomgame"));

        assert!(cfg.remove_game_name("MyCustomGame"));
        assert!(!cfg
            .user_custom_games()
            .contains(&"mycustomgame".to_string()));

        cfg.add_reclaim_name("CustomBrowser.exe");
        assert!(cfg.reclaim_names.contains("custombrowser"));
        cfg.remove_reclaim_name("custombrowser");
        assert!(!cfg.reclaim_names.contains("custombrowser"));

        cfg.add_never_trim_name("CustomProtected.exe");
        assert!(cfg.never_trim_names.contains("customprotected"));
        cfg.remove_never_trim_name("customprotected");
        assert!(!cfg.never_trim_names.contains("customprotected"));
    }

    #[test]
    fn user_config_path_ends_with_config_toml() {
        let path = AppConfig::user_config_path();
        assert!(path.ends_with("config.toml"));
    }
}
