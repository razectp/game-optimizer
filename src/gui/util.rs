//! Small formatting and timing helpers shared by the GUI.

use super::*;

pub(super) fn debounce_elapsed(changed_at: Instant, now: Instant, delay: Duration) -> bool {
    now.saturating_duration_since(changed_at) >= delay
}

/// Short, human-readable fingerprint for a base64 key.
pub(super) fn short_key_fingerprint(key: &str) -> String {
    let trimmed = key.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.is_empty() {
        return "não definida".to_string();
    }
    if chars.len() <= 12 {
        return trimmed.to_string();
    }
    let head: String = chars[..8].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}…{tail}")
}

pub(super) fn display_exec_name(name: &str) -> String {
    if cfg!(windows) && !name.to_ascii_lowercase().ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn debounce_only_expires_after_delay() {
        let changed = Instant::now();
        assert!(!debounce_elapsed(
            changed,
            changed + Duration::from_millis(299),
            Duration::from_millis(300)
        ));
        assert!(debounce_elapsed(
            changed,
            changed + Duration::from_millis(300),
            Duration::from_millis(300)
        ));
    }

    #[test]
    fn short_key_fingerprint_keeps_short_keys_and_truncates_long_ones() {
        assert_eq!(short_key_fingerprint(""), "não definida");
        assert_eq!(short_key_fingerprint("abc123"), "abc123");
        let long = "abcdefghijklmnopqrstuvwxyz0123456789";
        assert_eq!(short_key_fingerprint(long), "abcdefgh…6789");
    }
}
