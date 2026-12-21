//! Persistent tunnel activity log and its timestamp helpers.

use super::*;
use std::path::PathBuf;

/// Minimal persistent log for tunnel activity, next to the user config.
pub(super) fn tunnel_log_path() -> PathBuf {
    AppConfig::user_config_path()
        .parent()
        .map(|dir| dir.join("game-optimizer.log"))
        .unwrap_or_else(|| PathBuf::from("game-optimizer.log"))
}

/// Append one line to the tunnel log. IO failures are intentionally ignored:
/// logging must never take the app down.
pub(super) fn append_tunnel_log(line: &str) {
    use std::io::Write as _;

    let path = tunnel_log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    else {
        return;
    };
    let _ = writeln!(file, "{} {line}", iso_timestamp_now());
}

/// Simple ISO-8601 UTC timestamp (no timezone crate is available).
pub(super) fn iso_timestamp_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        (rem % 3_600) / 60,
        rem % 60
    )
}

/// Convert days since 1970-01-01 to a civil `(year, month, day)`
/// (Howard Hinnant's `civil_from_days` algorithm).
pub(super) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if month <= 2 { year + 1 } else { year },
        month as u32,
        day as u32,
    )
}

pub(super) fn tunnel_log_relevant(line: &str) -> bool {
    line.contains("[Túnel")
        || line.starts_with("Ping VPS:")
        || line.starts_with("Aviso ping VPS:")
        || line.starts_with("Testando ping para o endpoint da VPS")
}

pub(super) fn tunnel_health_label(health: TunnelHealth) -> &'static str {
    match health {
        TunnelHealth::Idle => "Idle",
        TunnelHealth::Connecting => "Connecting",
        TunnelHealth::Healthy => "Healthy",
        TunnelHealth::Degraded => "Degraded",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_date_conversion_matches_known_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }
}
