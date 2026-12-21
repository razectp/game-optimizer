//! Tunnel health hysteresis from WireGuard handshakes and gateway probes.

use std::time::{Duration, Instant};

/// Continuous gateway-ping failures must last this long before the tunnel is
/// considered unhealthy, avoiding route flaps on transient ICMP loss.
pub(super) const GATEWAY_PING_FAILURE_WINDOW: Duration = Duration::from_secs(60);

/// Whether continuous gateway-ping failures have lasted the full window.
fn gateway_ping_failure_sustained(first_failure: Option<Instant>, now: Instant) -> bool {
    first_failure.is_some_and(|first| now.duration_since(first) >= GATEWAY_PING_FAILURE_WINDOW)
}

/// Tunnel health from the WireGuard handshake and gateway-ping hysteresis.
/// A fresh handshake is always required; ping loss only degrades the tunnel
/// after `GATEWAY_PING_FAILURE_WINDOW` of continuous failures, and only if
/// ping replies have worked at least once (ICMP may be blocked outright).
pub(super) fn gateway_ping_healthy(
    has_recent_handshake: bool,
    gateway_ping_worked: bool,
    first_gateway_ping_failure: Option<Instant>,
    now: Instant,
) -> bool {
    has_recent_handshake
        && (!gateway_ping_worked
            || !gateway_ping_failure_sustained(first_gateway_ping_failure, now))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gateway_ping_loss_must_be_sustained_for_the_full_window() {
        let start = Instant::now();
        let first_failure = Some(start);
        // Transient ICMP loss well inside the window does not flap the tunnel.
        assert!(gateway_ping_healthy(true, true, first_failure, start));
        assert!(gateway_ping_healthy(
            true,
            true,
            first_failure,
            start + Duration::from_secs(59),
        ));
        // Only a full window of continuous failures degrades it.
        assert!(!gateway_ping_healthy(
            true,
            true,
            first_failure,
            start + GATEWAY_PING_FAILURE_WINDOW,
        ));
    }

    #[test]
    fn gateway_ping_success_and_handshake_gate_health() {
        let start = Instant::now();
        // Success clears the failure record, so the window restarts from None.
        assert!(gateway_ping_healthy(true, true, None, start));
        // A stale handshake is unhealthy regardless of ping state.
        assert!(!gateway_ping_healthy(false, true, None, start));
        assert!(!gateway_ping_healthy(
            false,
            true,
            Some(start),
            start + Duration::from_secs(3600),
        ));
        // If ICMP never worked, sustained loss alone does not degrade a
        // tunnel with a fresh handshake (replies may simply be blocked).
        assert!(gateway_ping_healthy(
            true,
            false,
            Some(start),
            start + Duration::from_secs(3600),
        ));
    }
}
