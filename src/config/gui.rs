use serde::{Deserialize, Serialize};

/// User interface preferences persisted in `[gui]`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuiPreferences {
    /// Process watcher interval in seconds (15–120).
    pub watch_interval_secs: u64,
    /// Whether process watching starts enabled.
    pub watch_enabled: bool,
    /// Window width in pixels (minimum 640).
    pub window_width: u32,
    /// Window height in pixels (minimum 420).
    pub window_height: u32,
    /// Whether the window was maximized.
    pub window_maximized: bool,
}

impl Default for GuiPreferences {
    fn default() -> Self {
        Self {
            watch_interval_secs: 45,
            watch_enabled: false,
            window_width: 1040,
            window_height: 680,
            window_maximized: false,
        }
    }
}

impl GuiPreferences {
    /// Clamp persisted preferences to safe operational dimensions and interval.
    pub fn normalized(mut self) -> Self {
        self.watch_interval_secs = self.watch_interval_secs.clamp(15, 120);
        self.window_width = self.window_width.clamp(640, 16384);
        self.window_height = self.window_height.clamp(420, 16384);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gui_defaults_and_normalization() {
        assert_eq!(GuiPreferences::default().watch_interval_secs, 45);
        let normalized = GuiPreferences {
            watch_interval_secs: 1,
            window_width: 1,
            window_height: u32::MAX,
            ..Default::default()
        }
        .normalized();
        assert_eq!(normalized.watch_interval_secs, 15);
        assert_eq!(normalized.window_width, 640);
        assert_eq!(normalized.window_height, 16384);
    }
}
