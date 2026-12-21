//! Configuration and game allowlist loading.
//!
//! The module is split by responsibility: [`AppConfig`] holds runtime settings and
//! allowlist edits, [`GuiPreferences`] the persisted UI state, [`GameCatalog`] the
//! built-in process lists, and [`ConfigFile`] the on-disk TOML shape.

mod app;
mod atomic;
mod catalog;
mod file;
mod gui;
mod storage;

pub use app::AppConfig;
pub(crate) use atomic::atomic_write;
pub use catalog::{game_path_markers, normalize_process_name, GameCatalog};
pub use file::{ConfigFile, GamesSection, SettingsSection};
pub use gui::GuiPreferences;

#[cfg(test)]
mod test_support;
