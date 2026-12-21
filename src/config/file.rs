use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::macros::GameMacroProfile;
use crate::tunnel::WireGuardConfig;

use super::app::AppConfig;
use super::catalog::{normalize_process_name, GameCatalog};
use super::gui::GuiPreferences;

impl AppConfig {
    /// Build runtime settings from the on-disk TOML shape, merging built-in lists.
    pub(super) fn from_file(file: ConfigFile, source_path: Option<PathBuf>) -> Self {
        let mut names = if file.games.snapshot.unwrap_or(false) {
            BTreeSet::new()
        } else {
            GameCatalog::builtin_names()
        };
        for name in file.games.names {
            names.insert(normalize_process_name(&name));
        }
        let mut never_trim = if file.settings.lists_snapshot.unwrap_or(false) {
            BTreeSet::new()
        } else {
            GameCatalog::builtin_never_trim_names()
        };
        for name in file.settings.never_trim_names.unwrap_or_default() {
            never_trim.insert(normalize_process_name(&name));
        }
        let mut reclaim = if file.settings.lists_snapshot.unwrap_or(false) {
            BTreeSet::new()
        } else {
            GameCatalog::builtin_reclaim_names()
        };
        for name in file.settings.reclaim_names.unwrap_or_default() {
            reclaim.insert(normalize_process_name(&name));
        }
        let threshold_mb = file.settings.memory_trim_threshold_mb.unwrap_or(200);
        let mut macros = BTreeMap::new();
        for (k, v) in file.macros {
            let key = normalize_process_name(&k);
            if !key.is_empty() {
                macros.insert(key, v.normalized());
            }
        }
        Self {
            gui: file.gui.unwrap_or_default().normalized(),
            game_names: names,
            never_trim_names: never_trim,
            reclaim_names: reclaim,
            boost_priority: file.settings.boost_priority.unwrap_or(true),
            disable_power_throttling: file.settings.disable_power_throttling.unwrap_or(true),
            raise_memory_priority: file.settings.raise_memory_priority.unwrap_or(true),
            enable_priority_boost: file.settings.enable_priority_boost.unwrap_or(true),
            prefer_performance_cores: file.settings.prefer_performance_cores.unwrap_or(true),
            residency_floor_percent: file.settings.residency_floor_percent.unwrap_or(60).min(90),
            trim_game_memory: file.settings.trim_game_memory.unwrap_or(false),
            trim_non_game_memory: file.settings.trim_non_game_memory.unwrap_or(false),
            memory_trim_threshold_bytes: threshold_mb.saturating_mul(1024 * 1024),
            max_trim_candidates: file.settings.max_trim_candidates.unwrap_or(12),
            wireguard: file.wireguard.unwrap_or_default(),
            macros,
            source_path,
        }
    }
}

/// On-disk TOML shape.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct ConfigFile {
    /// Game allowlist section.
    #[serde(default)]
    pub games: GamesSection,
    /// Optimizer toggles.
    #[serde(default)]
    pub settings: SettingsSection,
    /// WireGuard embedded tunnel section.
    #[serde(default)]
    pub wireguard: Option<WireGuardConfig>,
    /// GUI preferences.
    #[serde(default)]
    pub gui: Option<GuiPreferences>,
    /// Per-game macro / hotkey profiles.
    #[serde(default)]
    pub macros: BTreeMap<String, GameMacroProfile>,
}

/// `[games]` table.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct GamesSection {
    /// Extra process names (with or without `.exe`).
    #[serde(default)]
    pub names: Vec<String>,
    /// When true, `names` is a complete list including removals from built-ins.
    #[serde(default)]
    pub snapshot: Option<bool>,
}

/// `[settings]` table.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct SettingsSection {
    /// When true, the two name arrays below are complete lists.
    #[serde(default)]
    pub lists_snapshot: Option<bool>,
    /// Raise game priority to High.
    pub boost_priority: Option<bool>,
    /// Disable Windows execution-speed power throttling on games.
    pub disable_power_throttling: Option<bool>,
    /// Raise memory priority so the OS prefers keeping game pages in RAM.
    pub raise_memory_priority: Option<bool>,
    /// Keep dynamic thread priority boosts enabled.
    pub enable_priority_boost: Option<bool>,
    /// Prefer performance CPU sets and partition them across same-name instances.
    pub prefer_performance_cores: Option<bool>,
    /// Soft working-set floor percent of current game WS (0–90).
    pub residency_floor_percent: Option<u8>,
    /// Empty game working sets (may cause brief hitching when pages fault back).
    pub trim_game_memory: Option<bool>,
    /// Empty large **browser** working sets (Chrome/Edge/…).
    pub trim_non_game_memory: Option<bool>,
    /// Non-game WS threshold in MiB for trim candidates.
    pub memory_trim_threshold_mb: Option<u64>,
    /// Max non-game processes trimmed per pass.
    pub max_trim_candidates: Option<usize>,
    /// Extra process names never trimmed.
    pub never_trim_names: Option<Vec<String>>,
    /// Extra process names allowed for non-game working-set trim.
    pub reclaim_names: Option<Vec<String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_merges_user_names() {
        let file = ConfigFile {
            games: GamesSection {
                names: vec!["MyGame.EXE".into()],
                ..GamesSection::default()
            },
            settings: SettingsSection::default(),
            wireguard: None,
            gui: None,
            ..ConfigFile::default()
        };
        let cfg = AppConfig::from_file(file, None);
        assert!(cfg.game_names.contains("mygame"));
        assert!(cfg.game_names.contains("cs2"));
        assert!(cfg.raise_memory_priority);
        assert!(cfg.prefer_performance_cores);
        assert!(cfg.reclaim_names.contains("chrome"));
        assert!(cfg.never_trim_names.contains("ffmpeg"));
    }

    #[test]
    fn extra_reclaim_names_merge_from_toml() {
        let file = ConfigFile {
            games: GamesSection::default(),
            settings: SettingsSection {
                reclaim_names: Some(vec!["MyBrowser.EXE".into()]),
                ..SettingsSection::default()
            },
            wireguard: None,
            gui: None,
            ..ConfigFile::default()
        };
        let cfg = AppConfig::from_file(file, None);
        assert!(cfg.reclaim_names.contains("mybrowser"));
        assert!(cfg.reclaim_names.contains("chrome"));
        assert!(!cfg.reclaim_names.contains("ffmpeg"));
    }

    #[test]
    fn config_includes_wireguard() {
        let wg = WireGuardConfig {
            enabled: true,
            endpoint: "1.2.3.4:51820".into(),
            ..WireGuardConfig::default()
        };
        let file = ConfigFile {
            wireguard: Some(wg),
            ..ConfigFile::default()
        };

        let cfg = AppConfig::from_file(file, None);
        assert!(cfg.wireguard.enabled);
        assert_eq!(cfg.wireguard.endpoint, "1.2.3.4:51820");
    }
}
