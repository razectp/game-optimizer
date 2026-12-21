use std::fs;
use std::path::{Path, PathBuf};

use super::app::AppConfig;
use super::atomic::atomic_write;
use super::file::{ConfigFile, GamesSection, SettingsSection};

impl AppConfig {
    /// Load the explicitly supplied existing path first, then the user config and legacy paths.
    pub fn load_or_default(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let path = path.as_ref();
        let user_path = Self::user_config_path();
        if path == user_path {
            if user_path.exists() {
                let raw = fs::read_to_string(&user_path)?;
                let file: ConfigFile = toml::from_str(&raw)?;
                return Ok(Self::from_file(file, Some(user_path)));
            }
        } else if path.exists() {
            let raw = fs::read_to_string(path)?;
            let file: ConfigFile = toml::from_str(&raw)?;
            return Ok(Self::from_file(file, Some(path.to_path_buf())));
        } else if user_path.exists() {
            let raw = fs::read_to_string(&user_path)?;
            let file: ConfigFile = toml::from_str(&raw)?;
            return Ok(Self::from_file(file, Some(user_path)));
        }

        let local_sibling = path.with_file_name("games.local.toml");
        let target_path = if local_sibling.exists() {
            Some(local_sibling)
        } else if path.exists() {
            Some(path.to_path_buf())
        } else if let Ok(exe_path) = std::env::current_exe() {
            if let Some(parent) = exe_path.parent() {
                let local_in_exe = parent.join("games.local.toml");
                if local_in_exe.exists() {
                    Some(local_in_exe)
                } else {
                    let candidate = parent.join(path);
                    if candidate.exists() {
                        Some(candidate)
                    } else {
                        None
                    }
                }
            } else {
                None
            }
        } else {
            None
        };

        if let Some(p) = target_path {
            let raw = fs::read_to_string(&p)?;
            let file: ConfigFile = toml::from_str(&raw)?;
            return Ok(Self::from_file(file, Some(p)));
        }

        Ok(Self::default())
    }

    /// Save configuration to the standard path for the current user.
    pub fn save_to_user_dir(&self) -> anyhow::Result<PathBuf> {
        let target = Self::user_config_path();
        self.save_to_path(&target)?;
        Ok(target)
    }

    /// Save current configuration back to a TOML file.
    pub fn save_to_path(&self, path: impl AsRef<Path>) -> anyhow::Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let file = ConfigFile {
            games: GamesSection {
                names: self.game_names.iter().cloned().collect(),
                snapshot: Some(true),
            },
            settings: SettingsSection {
                boost_priority: Some(self.boost_priority),
                disable_power_throttling: Some(self.disable_power_throttling),
                raise_memory_priority: Some(self.raise_memory_priority),
                enable_priority_boost: Some(self.enable_priority_boost),
                prefer_performance_cores: Some(self.prefer_performance_cores),
                residency_floor_percent: Some(self.residency_floor_percent),
                trim_game_memory: Some(self.trim_game_memory),
                trim_non_game_memory: Some(self.trim_non_game_memory),
                memory_trim_threshold_mb: Some(self.memory_trim_threshold_bytes / (1024 * 1024)),
                max_trim_candidates: Some(self.max_trim_candidates),
                never_trim_names: Some(self.never_trim_names.iter().cloned().collect()),
                reclaim_names: Some(self.reclaim_names.iter().cloned().collect()),
                lists_snapshot: Some(true),
            },
            wireguard: Some(self.wireguard.clone()),
            gui: Some(self.gui.clone().normalized()),
            macros: self.macros.clone(),
        };
        let raw = toml::to_string_pretty(&file)?;
        atomic_write(path, raw.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::config::test_support::sandbox;
    use crate::config::GuiPreferences;

    #[test]
    fn old_file_defaults_and_roundtrip_preserves_list_removals_and_additions() {
        let dir = sandbox();
        let path = dir.join("config.toml");
        fs::write(
            &path,
            "[games]\nnames = [\"custom.exe\"]\n[settings]\nboost_priority = false\n",
        )
        .unwrap();
        let mut cfg = AppConfig::load_or_default(&path).unwrap();
        assert_eq!(cfg.gui, GuiPreferences::default());
        assert!(!cfg.boost_priority);
        cfg.remove_game_name("cs2");
        cfg.add_game_name("new-game");
        cfg.remove_reclaim_name("chrome");
        cfg.add_reclaim_name("custom-browser");
        cfg.remove_never_trim_name("ffmpeg");
        cfg.add_never_trim_name("custom-protected");
        cfg.gui.watch_enabled = true;
        cfg.gui.watch_interval_secs = 73;
        cfg.gui.window_width = 1024;
        cfg.gui.window_height = 768;
        cfg.gui.window_maximized = true;
        cfg.wireguard.enabled = true;
        cfg.wireguard.endpoint = "198.51.100.10:51820".into();
        cfg.save_to_path(&path).unwrap();
        let loaded = AppConfig::load_or_default(&path).unwrap();
        assert!(!loaded.game_names.contains("cs2"));
        assert!(loaded.game_names.contains("new-game"));
        assert!(!loaded.reclaim_names.contains("chrome"));
        assert!(loaded.reclaim_names.contains("custom-browser"));
        assert!(!loaded.never_trim_names.contains("ffmpeg"));
        assert!(loaded.never_trim_names.contains("custom-protected"));
        assert!(loaded.gui.watch_enabled);
        assert_eq!(loaded.gui.watch_interval_secs, 73);
        assert_eq!(
            (loaded.gui.window_width, loaded.gui.window_height),
            (1024, 768)
        );
        assert!(loaded.gui.window_maximized);
        assert!(loaded.wireguard.enabled);
        assert_eq!(loaded.wireguard.endpoint, "198.51.100.10:51820");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_creates_file_in_existing_sandbox_directory() {
        let dir = sandbox();
        let path = dir.join("config.toml");
        AppConfig::default().save_to_path(&path).unwrap();
        assert!(path.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn macro_profiles_round_trip_through_toml() {
        let dir = sandbox();
        let path = dir.join("config.toml");
        let mut cfg = AppConfig::default();
        cfg.macros.insert(
            "mir4g".to_string(),
            crate::macros::GameMacroProfile {
                auto_start: true,
                mode: crate::macros::MacroExecutionMode::Sequential,
                cycle_interval_ms: 5000,
                toggle_key: "F8".into(),
                rules: vec![crate::macros::MacroRule {
                    label: "Skill 1".into(),
                    key: "f1".into(),
                    interval_ms: 50,
                    hold_ms: 15,
                    enabled: true,
                }],
            },
        );
        cfg.save_to_path(&path).unwrap();
        let loaded = AppConfig::load_or_default(&path).unwrap();
        let prof = loaded.macros.get("mir4g").expect("mir4g macro profile");
        assert!(prof.auto_start);
        assert_eq!(prof.cycle_interval_ms, 5000);
        assert_eq!(prof.rules.len(), 1);
        assert_eq!(prof.rules[0].key, "F1");
        assert_eq!(prof.rules[0].interval_ms, 50);
        fs::remove_dir_all(dir).unwrap();
    }
}
