# Game Optimizer — Specification

## Goal

End-user app for Windows and Linux that improves responsiveness of
**running games only**, without terminating them. Ships a Portuguese GUI
(default), system tray, installer with start-with-session **on by default**,
and a CLI for power users. Works for any detected game (allowlist,
`games.toml`, or common install paths), including multi-instance sessions
of the same title.

## Windows

- Elevated GUI: administrator authorization (UAC) required to run/install;
  canceling the prompt leaves the app closed.
- Game Performance Contract (GPC, below), applied only to matched game PIDs.
- Close/minimize hides to tray; click/double-click/menu restores.
- Installer: administrator authorization required, per-user install under
  `%LOCALAPPDATA%\GameOptimizer`; PowerShell (`install.ps1`) and Inno Setup
  (`GameOptimizer.iss`); registers in Apps & features; `-NoAutostart` skips
  the Run key.
- WireGuard VPS tunnel in userspace: BoringTun engine over a Wintun adapter
  (`wintun.dll` must ship in the package); no code injection into games.

## Linux

- GUI on X11 or Wayland (eframe/OpenGL); runs as the invoking user. On
  desktops with StatusNotifierItem support, close/minimize hides to tray.
- The OS manages process priority; the optimizer detects and lists games
  (including Proton/Wine titles and Steam library installs) without
  applying Windows performance actions.
- Macros (X11 sessions): XTEST input injection, with a Wine bridge that
  sends Win32 messages to the game window inside a Wine/Proton prefix for
  background delivery.
- WireGuard VPS tunnel in the kernel: detected game processes are placed
  in a cgroup v2 group routed via nftables through the app's WireGuard
  interface; a Polkit-authorized helper performs the privileged network
  changes for local active sessions of `sudo` group members.

## Technology: Game Performance Contract (GPC, Windows)

For each detected game identity, GPC builds a per-PID contract that:

1. Raises scheduling priority and disables EcoQoS / execution-speed throttling
2. Raises memory priority (resident bias)
3. Sets a soft working-set floor so Windows is less eager to page the game out
4. On hybrid CPUs, partitions **performance** CPU sets across same-name
   instances so they stop fighting over the same cores; on homogeneous CPUs,
   falls back to disjoint affinity masks
5. Optionally trims large non-game working sets (browsers) and, if requested,
   game working sets (`--trim-game-memory` / GUI toggle)

## Product surface

| Surface | Behavior |
|---------|----------|
| Default launch (no args) / `--gui` | Windows: administrator authorization required. Linux: invoking user; native GUI; close/minimize hides to tray where supported |
| Tray | Click, double-click, or menu restores; maximized state is preserved; Quit exits |
| Autostart | Enabled by default; toggle in GUI (Windows per-user launcher requests normal UAC at sign-in) |
| CLI subcommands | `scan`, `optimize`, `watch`, `games`, `autostart`, `tunnel` (Linux `optimize`/`watch` list detected games) |
| Installer | Windows: PowerShell + Inno Setup (above). Linux: `.deb` package via `install-linux.sh` / `installer/package-linux.sh` (`sudo`, APT dependencies, Polkit for the network component) |
| Temp cleanup | Internal `cache` module only — **not connected to the GUI** and not a delivered feature; if ever exposed it must stay limited to allowlisted user Temp/INetCache roots |

## Non-goals

- Closing, killing, suspending, or injecting into game processes
- Forcing game working-set MiB down by default (pages the game out → more stutter)
- Overclocking, GPU driver changes, or cheat/anti-cheat bypass
- Deleting shader caches, Prefetch, or Windows Update files

## Acceptance criteria

1. Detects games via built-in allowlist + `games.toml` + install-path heuristics (including Steam/Proton paths on Linux).
2. Windows `optimize` / `watch` / GUI apply GPC to matched game PIDs only; optional **browser-only** working-set reclaim (never ffmpeg/encoders/editors). Linux `optimize`/`watch` list detected games without Windows performance actions.
3. Dual same-name instances receive disjoint CPU slices when enough cores exist.
4. Never terminates processes, and never acts on a PID outside the game allowlist for game actions (nor trims a game via the non-game path).
5. GUI scan reports games and reclaim candidates without a noisy activity log.
6. GUI is usable for non-technical users (PT-BR labels); minimize/close → tray; restore from tray returns visibility, focus, and maximized state when it was maximized.
7. Windows end-user installer requires administrator authorization but installs per-user, does not require Rust, registers uninstall; Start with Windows is on by default (`-NoAutostart` to skip). Linux `.deb` install requests `sudo` for dependencies and Polkit-authorized network setup.
8. WireGuard tunnel: Windows userspace (BoringTun/Wintun) or Linux kernel (cgroup v2 + nftables + Polkit helper), scoped to detected game processes; other traffic, IPv6, DNS, and local network keep the normal route per README.
9. `cargo check`, `cargo clippy -- -D warnings`, `cargo fmt --check`, `cargo test` pass.
