//! Macro profile model and per-window runtime execution manager.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::imp;
use super::keys::find_key_spec;
use super::{
    WindowInspectResult, DEFAULT_CYCLE_INTERVAL_MS, DEFAULT_MACRO_HOLD_MS,
    DEFAULT_MACRO_INTERVAL_MS, DEFAULT_TOGGLE_KEY, MAX_MACRO_HOLD_MS, MAX_MACRO_INTERVAL_MS,
    MIN_MACRO_HOLD_MS, MIN_MACRO_INTERVAL_MS,
};

/// Execution mode for a game's macro list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MacroExecutionMode {
    /// Executes step 1, waits its delay, then executes step 2, waits its delay, and repeats in a loop.
    #[default]
    Sequential,
    /// Executes each enabled hotkey on its own independent timer.
    Parallel,
}

/// One repeatable hotkey / action step inside a game macro profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MacroRule {
    /// Friendly label chosen by the user (e.g. `"Trocar Alvo"`, `"Poção HP"`).
    pub label: String,
    /// Canonical key or mouse code from [`SUPPORTED_KEYS`] (e.g. `"F1"`, `"SPACE"`).
    pub key: String,
    /// Wait time after this step (in Sequential mode) or repeat interval (in Parallel mode), in ms.
    pub interval_ms: u64,
    /// Key hold duration in milliseconds before releasing (`10..=5_000`).
    pub hold_ms: u64,
    /// Whether this individual hotkey step is enabled.
    pub enabled: bool,
}

impl Default for MacroRule {
    fn default() -> Self {
        Self {
            label: String::new(),
            key: String::new(),
            interval_ms: DEFAULT_MACRO_INTERVAL_MS,
            hold_ms: DEFAULT_MACRO_HOLD_MS,
            enabled: true,
        }
    }
}

impl MacroRule {
    /// Returns true if this step is enabled and has a valid key selected.
    pub fn is_ready(&self) -> bool {
        self.enabled && find_key_spec(&self.key).is_some()
    }

    /// Clamp timing fields and canonicalize the key identifier without forcing a hardcoded key.
    pub fn normalized(mut self) -> Self {
        self.interval_ms = self
            .interval_ms
            .clamp(MIN_MACRO_INTERVAL_MS, MAX_MACRO_INTERVAL_MS);
        self.hold_ms = self
            .hold_ms
            .clamp(MIN_MACRO_HOLD_MS, MAX_MACRO_HOLD_MS)
            .min(self.interval_ms.saturating_sub(5).max(MIN_MACRO_HOLD_MS));
        if let Some(spec) = find_key_spec(&self.key) {
            self.key = spec.code.to_string();
        } else {
            self.key.clear();
        }
        self.label = self.label.trim().to_string();
        self
    }
}

fn default_toggle_key() -> String {
    DEFAULT_TOGGLE_KEY.to_string()
}

/// Saved macro profile for a game (persisted in `config.toml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameMacroProfile {
    /// Whether macros start active automatically when this game is detected.
    pub auto_start: bool,
    /// Whether steps run one after another (`Sequential`) or independently (`Parallel`).
    pub mode: MacroExecutionMode,
    /// Wait time in milliseconds before repeating the full sequence from Step 1 (in `Sequential` mode).
    pub cycle_interval_ms: u64,
    /// Key code that toggles (starts/stops) the macro ONLY when pressed inside the focused game window.
    /// Empty string (`""`) disables the shortcut.
    #[serde(default = "default_toggle_key")]
    pub toggle_key: String,
    /// Configured hotkey rules for this game.
    pub rules: Vec<MacroRule>,
}

impl Default for GameMacroProfile {
    fn default() -> Self {
        Self {
            auto_start: false,
            mode: MacroExecutionMode::Sequential,
            cycle_interval_ms: DEFAULT_CYCLE_INTERVAL_MS,
            toggle_key: DEFAULT_TOGGLE_KEY.to_string(),
            rules: Vec::new(),
        }
    }
}

impl GameMacroProfile {
    /// Normalize all rules and cycle interval in this profile.
    pub fn normalized(mut self) -> Self {
        if self.cycle_interval_ms == 0 {
            self.cycle_interval_ms = DEFAULT_CYCLE_INTERVAL_MS;
        }
        self.cycle_interval_ms = self
            .cycle_interval_ms
            .clamp(MIN_MACRO_INTERVAL_MS, MAX_MACRO_INTERVAL_MS);
        let tk = self.toggle_key.trim();
        if tk.is_empty() || tk.eq_ignore_ascii_case("NONE") {
            self.toggle_key.clear();
        } else if let Some(spec) = find_key_spec(tk) {
            self.toggle_key = spec.code.to_string();
        } else {
            self.toggle_key = DEFAULT_TOGGLE_KEY.to_string();
        }
        self.rules = self.rules.into_iter().map(MacroRule::normalized).collect();
        self
    }

    /// Count how many rules are marked `enabled` and have a key configured.
    pub fn enabled_rules_count(&self) -> usize {
        self.rules.iter().filter(|r| r.is_ready()).count()
    }
}

/// Build a per-instance profile key so each window/instance stores its own macro profile.
pub fn instance_profile_key(normalized_name: &str, window_title: Option<&str>, pid: u32) -> String {
    let norm = normalized_name.trim().to_ascii_lowercase();
    if let Some(t) = window_title {
        let trimmed = t.trim();
        if !trimmed.is_empty()
            && !trimmed.eq_ignore_ascii_case(normalized_name.trim())
            && !trimmed.eq_ignore_ascii_case(&norm)
            && !trimmed.eq_ignore_ascii_case(&format!("{norm}.exe"))
        {
            return format!("{norm}::{trimmed}");
        }
    }
    format!("{norm}#pid:{pid}")
}

/// Live status snapshot of macro execution for a single game window (`PID`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MacroInstanceStatus {
    /// Target process ID.
    pub pid: u32,
    /// Normalized game name.
    pub normalized_name: String,
    /// Per-instance profile key (`normalized_name::window_title` or `normalized_name#pid:PID`).
    pub profile_key: String,
    /// Detected Win32 window title for this PID, if found.
    pub window_title: Option<String>,
    /// Number of visible windows matched for this PID.
    pub window_count: usize,
    /// Whether autonomous macro sending is currently active for this PID.
    pub active: bool,
    /// Execution mode currently used by this instance.
    pub mode: MacroExecutionMode,
    /// Configured repeat interval for the full sequence in milliseconds.
    pub cycle_interval_ms: u64,
    /// In-window toggle key configured for this game (e.g. `"F8"`).
    pub toggle_key: String,
    /// True if this instance was just toggled (started/stopped) by pressing `toggle_key` in its window.
    pub toggled_by_hotkey: bool,
    /// True when the last step of the sequence has finished and it is waiting for the next cycle trigger.
    pub waiting_for_next_cycle: bool,
    /// Index of the step currently executing in Sequential mode.
    pub current_step_index: Option<usize>,
    /// Active rules configured on this PID.
    pub rules: Vec<MacroRule>,
    /// Per-rule trigger counters (same length as `rules`).
    pub rule_triggers: Vec<u64>,
    /// Total key/mouse actions dispatched to this window.
    pub total_triggers: u64,
}

#[derive(Debug, Clone, Default)]
struct RuleRuntimeState {
    last_fired: Option<Instant>,
    release_due: Option<Instant>,
    held_key: Option<String>,
    triggers: u64,
}

#[derive(Debug, Clone, Default)]
struct SequentialCursor {
    step_idx: usize,
    held_key: Option<String>,
    release_due: Option<Instant>,
    next_step_due: Option<Instant>,
    waiting_for_cycle: bool,
    cycle_wait_started_at: Option<Instant>,
}

#[derive(Debug, Clone)]
struct InstanceState {
    pid: u32,
    normalized_name: String,
    profile_key: String,
    window_title: Option<String>,
    window_count: usize,
    active: bool,
    mode: MacroExecutionMode,
    cycle_interval_ms: u64,
    toggle_key: String,
    toggled_by_hotkey: bool,
    seq: SequentialCursor,
    rules: Vec<MacroRule>,
    runtime: Vec<RuleRuntimeState>,
    total_triggers: u64,
}

/// Manages per-window autonomous macro execution across all active game PIDs.
pub struct MacroManager {
    profiles: BTreeMap<String, GameMacroProfile>,
    instances: HashMap<u32, InstanceState>,
    prev_toggle_key_down: HashMap<String, bool>,
}

impl MacroManager {
    /// Create a new manager initialized with saved profiles from `AppConfig`.
    pub fn new(profiles: BTreeMap<String, GameMacroProfile>) -> Self {
        Self {
            profiles,
            instances: HashMap::new(),
            prev_toggle_key_down: HashMap::new(),
        }
    }

    /// Update saved profiles from configuration changes.
    /// Only updates an existing live instance if `profiles` contains its exact `inst.profile_key`,
    /// never matching across instances by `normalized_name`.
    pub fn update_profiles(&mut self, profiles: BTreeMap<String, GameMacroProfile>) {
        for inst in self.instances.values_mut() {
            if let Some(profile) = profiles.get(&inst.profile_key) {
                let clean = profile.clone().normalized();
                if inst.mode != clean.mode {
                    Self::release_all_held_keys(inst);
                    inst.seq = SequentialCursor::default();
                    inst.mode = clean.mode;
                }
                inst.cycle_interval_ms = clean.cycle_interval_ms;
                inst.toggle_key = clean.toggle_key.clone();
                Self::sync_instance_rules(inst, clean.rules);
            }
        }
        self.profiles = profiles;
        for inst in self.instances.values() {
            self.profiles
                .entry(inst.profile_key.clone())
                .or_insert_with(|| GameMacroProfile {
                    auto_start: inst.active,
                    mode: inst.mode,
                    cycle_interval_ms: inst.cycle_interval_ms,
                    toggle_key: inst.toggle_key.clone(),
                    rules: inst.rules.clone(),
                });
        }
    }

    /// Return true if any monitored game instance currently has active macros.
    pub fn has_active_instances(&self) -> bool {
        self.instances
            .values()
            .any(|inst| inst.active && inst.rules.iter().any(MacroRule::is_ready))
    }

    /// Return true if any monitored game instance has ready rules (either active or waiting for in-window toggle key).
    pub fn has_configured_instances(&self) -> bool {
        self.instances
            .values()
            .any(|inst| inst.rules.iter().any(MacroRule::is_ready))
    }

    /// Toggle or set whether autonomous execution is active for a specific `pid`.
    pub fn set_instance_active(
        &mut self,
        pid: u32,
        normalized_name: &str,
        active: bool,
    ) -> MacroInstanceStatus {
        self.ensure_instance(pid, normalized_name);
        self.refresh_instance_window_metadata(pid);
        let inst = self
            .instances
            .get_mut(&pid)
            .expect("instance entry ensured");
        if !active && inst.active {
            Self::release_all_held_keys(inst);
            inst.seq = SequentialCursor::default();
            for rt in &mut inst.runtime {
                rt.last_fired = None;
            }
        } else if active && !inst.active {
            inst.seq = SequentialCursor::default();
        }
        inst.active = active;
        Self::status_from_instance(inst, Instant::now())
    }

    /// Update the rules, cycle repeat interval, toggle key, and execution mode for a specific `pid`.
    pub fn set_instance_rules(
        &mut self,
        pid: u32,
        normalized_name: &str,
        mode: MacroExecutionMode,
        cycle_interval_ms: u64,
        toggle_key: String,
        rules: Vec<MacroRule>,
    ) {
        let clean: Vec<MacroRule> = rules.into_iter().map(MacroRule::normalized).collect();
        let clean_cycle = if cycle_interval_ms == 0 {
            DEFAULT_CYCLE_INTERVAL_MS
        } else {
            cycle_interval_ms.clamp(MIN_MACRO_INTERVAL_MS, MAX_MACRO_INTERVAL_MS)
        };
        let clean_toggle =
            if toggle_key.trim().is_empty() || toggle_key.trim().eq_ignore_ascii_case("NONE") {
                String::new()
            } else if let Some(spec) = find_key_spec(toggle_key.trim()) {
                spec.code.to_string()
            } else {
                DEFAULT_TOGGLE_KEY.to_string()
            };

        self.ensure_instance(pid, normalized_name);
        self.refresh_instance_window_metadata(pid);
        let profile_key = {
            let inst = self
                .instances
                .get_mut(&pid)
                .expect("instance entry ensured");
            if inst.mode != mode {
                Self::release_all_held_keys(inst);
                inst.seq = SequentialCursor::default();
                inst.mode = mode;
            }
            inst.cycle_interval_ms = clean_cycle;
            inst.toggle_key = clean_toggle.clone();
            Self::sync_instance_rules(inst, clean.clone());
            inst.profile_key.clone()
        };

        let profile = self.profiles.entry(profile_key).or_default();
        profile.mode = mode;
        profile.cycle_interval_ms = clean_cycle;
        profile.toggle_key = clean_toggle;
        profile.rules = clean;
    }

    /// Prepare background input for a queued Linux macro test.
    #[cfg(target_os = "linux")]
    pub(crate) fn prepare_background_test(&self, pid: u32) {
        imp::prepare_background(pid);
    }

    /// Fire a single test pulse (`WM_KEYDOWN` followed by `WM_KEYUP`) to `pid` right now.
    pub fn test_single_key(&mut self, pid: u32, normalized_name: &str, key_code: &str) -> usize {
        self.ensure_instance(pid, normalized_name);
        self.refresh_instance_window_metadata(pid);
        let sent = imp::send_key_down(pid, key_code);
        if sent > 0 {
            std::thread::sleep(Duration::from_millis(35));
            let _ = imp::send_key_up(pid, key_code);
            if let Some(inst) = self.instances.get_mut(&pid) {
                inst.total_triggers = inst.total_triggers.saturating_add(1);
            }
        }
        sent
    }

    /// Advance all active macro timers and dispatch due key events to each game window.
    pub fn tick(
        &mut self,
        active_games: &[(u32, String)],
        now: Instant,
    ) -> Vec<MacroInstanceStatus> {
        #[cfg(target_os = "linux")]
        {
            let focus = imp::sync_focus();
            self.tick_with_window_filter(active_games, now, |pid| {
                focus == Some(pid) || imp::prepare_background(pid)
            })
        }
        #[cfg(not(target_os = "linux"))]
        self.tick_with_window_filter(active_games, now, |_| true)
    }

    fn tick_with_window_filter(
        &mut self,
        active_games: &[(u32, String)],
        now: Instant,
        can_send: impl Fn(u32) -> bool,
    ) -> Vec<MacroInstanceStatus> {
        let live_pids: std::collections::HashSet<u32> =
            active_games.iter().map(|(pid, _)| *pid).collect();

        // Release keys and clean up instances whose game process has exited.
        let closed: Vec<u32> = self
            .instances
            .keys()
            .copied()
            .filter(|pid| !live_pids.contains(pid))
            .collect();
        for pid in closed {
            if let Some(mut inst) = self.instances.remove(&pid) {
                Self::release_all_held_keys(&mut inst);
            }
        }

        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        imp::retain_games(&live_pids);

        // Ensure every running game has an isolated per-window instance entry.
        for (pid, norm_name) in active_games {
            self.ensure_instance(*pid, norm_name);
        }

        // Check if the user pressed a configured toggle key (e.g. F8) while focused on a specific game window.
        // Only the focused game window (matching `foreground_window_pid()`) is toggled!
        self.poll_foreground_window_toggle();

        let mut statuses = Vec::with_capacity(active_games.len());
        for (pid, _) in active_games {
            self.refresh_instance_window_metadata(*pid);
            if let Some(inst) = self.instances.get_mut(pid) {
                if inst.active && !can_send(*pid) {
                    Self::release_all_held_keys(inst);
                    statuses.push(Self::status_from_instance(inst, now));
                    inst.toggled_by_hotkey = false;
                    continue;
                }
                if inst.active {
                    match inst.mode {
                        MacroExecutionMode::Sequential => Self::tick_sequential(inst, now),
                        MacroExecutionMode::Parallel => Self::tick_parallel(inst, now),
                    }
                }
                statuses.push(Self::status_from_instance(inst, now));
                inst.toggled_by_hotkey = false;
            }
        }
        statuses
    }

    fn poll_foreground_window_toggle(&mut self) {
        let mut unique_keys: Vec<String> = Vec::new();
        for inst in self.instances.values() {
            let trimmed = inst.toggle_key.trim();
            if !trimmed.is_empty()
                && !unique_keys
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(trimmed))
            {
                unique_keys.push(trimmed.to_ascii_uppercase());
            }
        }
        if unique_keys.is_empty() {
            return;
        }

        let fg_pid = imp::foreground_window_pid();
        for key_code in unique_keys {
            let is_down = imp::is_key_physically_down(&key_code);
            let was_down = self
                .prev_toggle_key_down
                .insert(key_code.clone(), is_down)
                .unwrap_or(false);
            if is_down && !was_down {
                if let Some(pid) = fg_pid {
                    self.toggle_instance_for_focused_pid(pid, &key_code);
                }
            }
        }
    }

    fn toggle_instance_for_focused_pid(&mut self, focused_pid: u32, key_code: &str) -> bool {
        let Some(inst) = self.instances.get_mut(&focused_pid) else {
            return false;
        };
        if !inst.toggle_key.eq_ignore_ascii_case(key_code) {
            return false;
        }
        if inst.active {
            Self::release_all_held_keys(inst);
            inst.seq = SequentialCursor::default();
            for rt in &mut inst.runtime {
                rt.last_fired = None;
            }
            inst.active = false;
            inst.toggled_by_hotkey = true;
            true
        } else if inst.rules.iter().any(MacroRule::is_ready) {
            inst.seq = SequentialCursor::default();
            inst.active = true;
            inst.toggled_by_hotkey = true;
            true
        } else {
            false
        }
    }

    /// Release all held keys on shutdown.
    pub fn shutdown(&mut self) {
        for inst in self.instances.values_mut() {
            Self::release_all_held_keys(inst);
            inst.active = false;
        }
    }

    fn resolve_unique_profile_key(
        instances: &HashMap<u32, InstanceState>,
        pid: u32,
        normalized_name: &str,
        window_title: Option<&str>,
    ) -> String {
        let candidate_key = instance_profile_key(normalized_name, window_title, pid);
        let conflict = instances
            .values()
            .any(|other| other.pid != pid && other.profile_key == candidate_key);
        if conflict {
            format!("{candidate_key}#pid:{pid}")
        } else {
            candidate_key
        }
    }

    fn ensure_instance(&mut self, pid: u32, normalized_name: &str) {
        if self.instances.contains_key(&pid) {
            return;
        }
        let info = imp::query_process_windows(pid);
        let profile_key = Self::resolve_unique_profile_key(
            &self.instances,
            pid,
            normalized_name,
            info.primary_title.as_deref(),
        );
        let norm = normalized_name.trim().to_ascii_lowercase();
        let profile = if let Some(existing) = self.profiles.get(&profile_key) {
            existing.clone().normalized()
        } else {
            let another_same_game_live = self
                .instances
                .values()
                .any(|other| other.pid != pid && other.normalized_name.eq_ignore_ascii_case(&norm));
            if !another_same_game_live {
                if let Some(legacy) = self
                    .profiles
                    .remove(&norm)
                    .or_else(|| self.profiles.remove(normalized_name.trim()))
                {
                    let clean = legacy.normalized();
                    self.profiles.insert(profile_key.clone(), clean.clone());
                    clean
                } else {
                    GameMacroProfile::default()
                }
            } else {
                GameMacroProfile::default()
            }
        };
        let inst = Self::new_instance(pid, normalized_name, profile_key, info, &profile);
        self.instances.insert(pid, inst);
    }

    fn new_instance(
        pid: u32,
        normalized_name: &str,
        profile_key: String,
        window_info: WindowInspectResult,
        profile: &GameMacroProfile,
    ) -> InstanceState {
        let rules: Vec<MacroRule> = profile
            .rules
            .iter()
            .cloned()
            .map(MacroRule::normalized)
            .collect();
        let runtime = vec![RuleRuntimeState::default(); rules.len()];
        InstanceState {
            pid,
            normalized_name: normalized_name.to_string(),
            profile_key,
            window_title: window_info.primary_title,
            window_count: window_info.count,
            active: profile.auto_start && rules.iter().any(MacroRule::is_ready),
            mode: profile.mode,
            cycle_interval_ms: if profile.cycle_interval_ms == 0 {
                DEFAULT_CYCLE_INTERVAL_MS
            } else {
                profile
                    .cycle_interval_ms
                    .clamp(MIN_MACRO_INTERVAL_MS, MAX_MACRO_INTERVAL_MS)
            },
            toggle_key: profile.toggle_key.clone(),
            toggled_by_hotkey: false,
            seq: SequentialCursor::default(),
            rules,
            runtime,
            total_triggers: 0,
        }
    }

    fn refresh_instance_window_metadata(&mut self, pid: u32) {
        let info = imp::query_process_windows(pid);
        let Some((normalized_name, old_key)) = self
            .instances
            .get(&pid)
            .map(|inst| (inst.normalized_name.clone(), inst.profile_key.clone()))
        else {
            return;
        };
        let new_key = Self::resolve_unique_profile_key(
            &self.instances,
            pid,
            &normalized_name,
            info.primary_title.as_deref(),
        );
        if let Some(inst) = self.instances.get_mut(&pid) {
            inst.window_count = info.count;
            inst.window_title = info.primary_title;
            if new_key != old_key {
                inst.profile_key = new_key.clone();
                if inst.rules.is_empty() {
                    if let Some(saved) = self.profiles.get(&new_key).cloned() {
                        let clean = saved.normalized();
                        inst.mode = clean.mode;
                        inst.cycle_interval_ms = clean.cycle_interval_ms;
                        inst.toggle_key = clean.toggle_key;
                        Self::sync_instance_rules(inst, clean.rules);
                        if clean.auto_start && inst.rules.iter().any(MacroRule::is_ready) {
                            inst.active = true;
                        }
                    }
                } else if !self.profiles.contains_key(&new_key) {
                    if let Some(old_prof) = self.profiles.remove(&old_key) {
                        self.profiles.insert(new_key, old_prof);
                    }
                }
            }
        }
    }

    fn sync_instance_rules(inst: &mut InstanceState, new_rules: Vec<MacroRule>) {
        // Release any held keys in parallel or sequential state if rules changed
        Self::release_all_held_keys(inst);
        let mut new_runtime = Vec::with_capacity(new_rules.len());
        for (idx, rule) in new_rules.iter().enumerate() {
            if let Some(prev) = inst.runtime.get(idx) {
                if inst
                    .rules
                    .get(idx)
                    .is_some_and(|old| old.key == rule.key && old.interval_ms == rule.interval_ms)
                {
                    new_runtime.push(prev.clone());
                    continue;
                }
            }
            new_runtime.push(RuleRuntimeState::default());
        }
        inst.rules = new_rules;
        inst.runtime = new_runtime;
        if inst.seq.step_idx >= inst.rules.len() {
            inst.seq.step_idx = 0;
        }
    }

    fn tick_sequential(inst: &mut InstanceState, now: Instant) {
        // 1. If a key is currently held down in the current step, release it when hold_ms expires
        if let Some(due) = inst.seq.release_due {
            if now >= due {
                if let Some(held) = inst.seq.held_key.take() {
                    let _ = imp::send_key_up(inst.pid, &held);
                }
                inst.seq.release_due = None;
            } else {
                return;
            }
        }

        if inst.rules.is_empty() || !inst.rules.iter().any(MacroRule::is_ready) {
            return;
        }

        // 2. Wait until the current step's post-action delay or cycle cooldown (`next_step_due`) has elapsed
        if let Some(next_due) = inst.seq.next_step_due {
            if now < next_due {
                return;
            }
            inst.seq.next_step_due = None;
            inst.seq.waiting_for_cycle = false;
            inst.seq.cycle_wait_started_at = None;
            if !inst.rules.is_empty() {
                inst.seq.step_idx = (inst.seq.step_idx + 1) % inst.rules.len();
            }
        }

        // 3. Find the next ready rule starting from `seq.step_idx`
        let len = inst.rules.len();
        let mut chosen = None;
        for offset in 0..len {
            let candidate = (inst.seq.step_idx + offset) % len;
            if inst.rules[candidate].is_ready() {
                chosen = Some(candidate);
                break;
            }
        }
        let Some(idx) = chosen else {
            return;
        };
        inst.seq.step_idx = idx;

        let rule = &inst.rules[idx];
        let interval_ms = rule.interval_ms.max(MIN_MACRO_INTERVAL_MS);
        let hold_ms = rule
            .hold_ms
            .max(MIN_MACRO_HOLD_MS)
            .min(interval_ms.saturating_sub(5).max(MIN_MACRO_HOLD_MS));
        let sent = imp::send_key_down(inst.pid, &rule.key);
        if sent > 0 {
            inst.seq.held_key = Some(rule.key.clone());
            inst.seq.release_due = Some(now + Duration::from_millis(hold_ms));
            if let Some(rt) = inst.runtime.get_mut(idx) {
                rt.triggers = rt.triggers.saturating_add(1);
                rt.last_fired = Some(now);
            }
            inst.total_triggers = inst.total_triggers.saturating_add(1);
        }

        // Check if there is another ready step after `idx` in the current sequence cycle.
        // If `idx` is the last ready step of the sequence, wait `cycle_interval_ms` before
        // starting the sequence again from the first step.
        let has_more_steps_in_cycle = ((idx + 1)..len).any(|i| inst.rules[i].is_ready());
        let wait_ms = if has_more_steps_in_cycle {
            interval_ms
        } else {
            inst.cycle_interval_ms
                .max(MIN_MACRO_INTERVAL_MS)
                .max(hold_ms + 5)
        };
        inst.seq.waiting_for_cycle = !has_more_steps_in_cycle;
        inst.seq.cycle_wait_started_at = if has_more_steps_in_cycle {
            None
        } else {
            Some(now)
        };
        inst.seq.next_step_due = Some(now + Duration::from_millis(wait_ms));
    }

    fn tick_parallel(inst: &mut InstanceState, now: Instant) {
        for (rule, rt) in inst.rules.iter().zip(inst.runtime.iter_mut()) {
            // 1. Check if a held key is due for release
            if let Some(due) = rt.release_due {
                if now >= due || !rule.is_ready() {
                    if let Some(held) = rt.held_key.take() {
                        let _ = imp::send_key_up(inst.pid, &held);
                    }
                    rt.release_due = None;
                }
            }

            if !rule.is_ready() {
                continue;
            }

            // 2. Check if interval has elapsed to fire next key press
            let should_fire = match rt.last_fired {
                None => true,
                Some(last) => {
                    now.saturating_duration_since(last)
                        >= Duration::from_millis(rule.interval_ms.max(MIN_MACRO_INTERVAL_MS))
                }
            };

            if should_fire && rt.held_key.is_none() {
                let sent = imp::send_key_down(inst.pid, &rule.key);
                rt.last_fired = Some(now);
                if sent > 0 {
                    rt.held_key = Some(rule.key.clone());
                    rt.release_due =
                        Some(now + Duration::from_millis(rule.hold_ms.max(MIN_MACRO_HOLD_MS)));
                    rt.triggers = rt.triggers.saturating_add(1);
                    inst.total_triggers = inst.total_triggers.saturating_add(1);
                }
            }
        }
    }

    fn release_all_held_keys(inst: &mut InstanceState) {
        if let Some(held) = inst.seq.held_key.take() {
            let _ = imp::send_key_up(inst.pid, &held);
        }
        inst.seq.release_due = None;
        for rt in &mut inst.runtime {
            if let Some(held) = rt.held_key.take() {
                let _ = imp::send_key_up(inst.pid, &held);
            }
            rt.release_due = None;
        }
    }

    fn status_from_instance(inst: &InstanceState, now: Instant) -> MacroInstanceStatus {
        let last_step_highlight_done = inst
            .seq
            .cycle_wait_started_at
            .is_some_and(|at| now.saturating_duration_since(at) >= Duration::from_millis(120));
        let waiting_for_next_cycle = inst.active
            && inst.mode == MacroExecutionMode::Sequential
            && inst.seq.waiting_for_cycle
            && inst.seq.held_key.is_none()
            && last_step_highlight_done;
        let current_step_index = if inst.active
            && inst.mode == MacroExecutionMode::Sequential
            && !waiting_for_next_cycle
            && inst.seq.step_idx < inst.rules.len()
            && inst.rules[inst.seq.step_idx].is_ready()
        {
            Some(inst.seq.step_idx)
        } else {
            None
        };
        MacroInstanceStatus {
            pid: inst.pid,
            normalized_name: inst.normalized_name.clone(),
            profile_key: inst.profile_key.clone(),
            window_title: inst.window_title.clone(),
            window_count: inst.window_count,
            active: inst.active,
            mode: inst.mode,
            cycle_interval_ms: inst.cycle_interval_ms,
            toggle_key: inst.toggle_key.clone(),
            toggled_by_hotkey: inst.toggled_by_hotkey,
            waiting_for_next_cycle,
            current_step_index,
            rules: inst.rules.clone(),
            rule_triggers: inst.runtime.iter().map(|rt| rt.triggers).collect(),
            total_triggers: inst.total_triggers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_rule_normalizes_bounds_without_forcing_hardcoded_keys() {
        let rule = MacroRule {
            label: "  Passo 1  ".into(),
            key: "invalid_key".into(),
            interval_ms: 2,
            hold_ms: 99999,
            enabled: true,
        }
        .normalized();
        assert_eq!(rule.label, "Passo 1");
        assert_eq!(rule.key, "");
        assert!(!rule.is_ready());
        assert_eq!(rule.interval_ms, MIN_MACRO_INTERVAL_MS);
        assert!(rule.hold_ms < rule.interval_ms);
    }

    #[test]
    fn sequential_mode_advances_step_one_after_another_then_waits_cycle_interval() {
        let mut profiles = BTreeMap::new();
        profiles.insert(
            "mir4g".to_string(),
            GameMacroProfile {
                auto_start: true,
                mode: MacroExecutionMode::Sequential,
                cycle_interval_ms: 5000,
                toggle_key: String::new(),
                rules: vec![
                    MacroRule {
                        label: "Alvo".into(),
                        key: "TAB".into(),
                        interval_ms: 50,
                        hold_ms: 15,
                        enabled: true,
                    },
                    MacroRule {
                        label: "Desmontar".into(),
                        key: "PAGEDOWN".into(),
                        interval_ms: 50,
                        hold_ms: 15,
                        enabled: true,
                    },
                    MacroRule {
                        label: "Coletar".into(),
                        key: "F".into(),
                        interval_ms: 50,
                        hold_ms: 15,
                        enabled: true,
                    },
                ],
            },
        );

        let mut mgr = MacroManager::new(profiles);
        let t0 = Instant::now();
        let st0 = mgr.tick_with_window_filter(&[(1001, "mir4g".into())], t0, |_| true);
        assert_eq!(st0[0].current_step_index, Some(0));

        // After 55ms, step 0's 50ms delay has elapsed and it advances to step 1
        let st1 = mgr.tick_with_window_filter(
            &[(1001, "mir4g".into())],
            t0 + Duration::from_millis(55),
            |_| true,
        );
        assert_eq!(st1[0].current_step_index, Some(1));

        // After another 55ms (t=110ms), step 1's 50ms delay has elapsed and it advances to step 2 (last step)
        let st2 = mgr.tick_with_window_filter(
            &[(1001, "mir4g".into())],
            t0 + Duration::from_millis(110),
            |_| true,
        );
        assert_eq!(st2[0].current_step_index, Some(2));

        // At t=500ms, step 2 has finished holding, and the sequence is waiting for the 5000ms cycle_interval_ms
        let st_wait = mgr.tick_with_window_filter(
            &[(1001, "mir4g".into())],
            t0 + Duration::from_millis(500),
            |_| true,
        );
        assert!(st_wait[0].waiting_for_next_cycle);
        assert_eq!(st_wait[0].current_step_index, None);

        // After 5000ms from step 2 (t=5120ms), the next cycle triggers from step 0!
        let st3 = mgr.tick_with_window_filter(
            &[(1001, "mir4g".into())],
            t0 + Duration::from_millis(5120),
            |_| true,
        );
        assert!(!st3[0].waiting_for_next_cycle);
        assert_eq!(st3[0].current_step_index, Some(0));
    }

    #[test]
    fn instance_profile_key_uses_distinct_window_title_or_pid_fallback() {
        assert_eq!(
            instance_profile_key("Mir4G", Some("Mir4G[1]"), 101),
            "mir4g::Mir4G[1]"
        );
        assert_eq!(
            instance_profile_key("Mir4G", Some("Mir4G[2]"), 202),
            "mir4g::Mir4G[2]"
        );
        assert_eq!(
            instance_profile_key("mir4g", Some("mir4g"), 101),
            "mir4g#pid:101"
        );
        assert_eq!(
            instance_profile_key("mir4g", Some("Mir4G.exe"), 101),
            "mir4g#pid:101"
        );
        assert_eq!(instance_profile_key("mir4g", None, 101), "mir4g#pid:101");
        assert_eq!(
            instance_profile_key("Albion-Online", None, 303),
            "albion-online#pid:303"
        );
    }

    #[test]
    fn instances_of_same_and_different_games_keep_isolated_rules_state_and_toggle() {
        let mut mgr = MacroManager::new(BTreeMap::new());
        let active_games = vec![
            (101, "mir4g".to_string()),
            (202, "mir4g".to_string()),
            (303, "Albion-Online".to_string()),
        ];
        let t0 = Instant::now();
        let initial = mgr.tick(&active_games, t0);
        assert_eq!(initial.len(), 3);
        assert_ne!(initial[0].profile_key, initial[1].profile_key);
        assert_ne!(initial[0].profile_key, initial[2].profile_key);

        // Configure rules on PID 101 (Mir4G window 1) only
        mgr.set_instance_rules(
            101,
            "mir4g",
            MacroExecutionMode::Sequential,
            3000,
            "F8".to_string(),
            vec![MacroRule {
                label: "Skill 1".into(),
                key: "F1".into(),
                interval_ms: 60,
                hold_ms: 15,
                enabled: true,
            }],
        );

        // Configure different rules on PID 303 (Albion-Online) with toggle key F9
        mgr.set_instance_rules(
            303,
            "Albion-Online",
            MacroExecutionMode::Parallel,
            1500,
            "F9".to_string(),
            vec![MacroRule {
                label: "Mount".into(),
                key: "A".into(),
                interval_ms: 80,
                hold_ms: 20,
                enabled: true,
            }],
        );

        let after_rules = mgr.tick(&active_games, t0 + Duration::from_millis(10));
        let st_101 = after_rules.iter().find(|s| s.pid == 101).unwrap();
        let st_202 = after_rules.iter().find(|s| s.pid == 202).unwrap();
        let st_303 = after_rules.iter().find(|s| s.pid == 303).unwrap();

        // PID 101 has its F1 rule; PID 202 (second Mir4G window) must have 0 rules; PID 303 has its A rule
        assert_eq!(st_101.rules.len(), 1);
        assert_eq!(st_101.rules[0].key, "F1");
        assert_eq!(st_101.toggle_key, "F8");
        assert!(st_202.rules.is_empty());
        assert!(!st_202.active);
        assert_eq!(st_303.rules.len(), 1);
        assert_eq!(st_303.rules[0].key, "A");
        assert_eq!(st_303.toggle_key, "F9");
        assert_eq!(st_303.mode, MacroExecutionMode::Parallel);

        // Calling update_profiles with a legacy shared key or another instance's key must NEVER overwrite PID 202 or PID 101
        let mut updated_map = BTreeMap::new();
        updated_map.insert(
            st_101.profile_key.clone(),
            GameMacroProfile {
                auto_start: false,
                mode: MacroExecutionMode::Sequential,
                cycle_interval_ms: 4200,
                toggle_key: "F8".to_string(),
                rules: st_101.rules.clone(),
            },
        );
        mgr.update_profiles(updated_map);

        let after_update = mgr.tick(&active_games, t0 + Duration::from_millis(20));
        let st_101 = after_update.iter().find(|s| s.pid == 101).unwrap();
        let st_202 = after_update.iter().find(|s| s.pid == 202).unwrap();
        let st_303 = after_update.iter().find(|s| s.pid == 303).unwrap();
        assert_eq!(st_101.cycle_interval_ms, 4200);
        assert!(st_202.rules.is_empty());
        assert_eq!(st_303.rules.len(), 1);
        assert_eq!(st_303.rules[0].key, "A");

        // Pressing F8 while focused on PID 101 toggles ONLY PID 101
        assert!(mgr.toggle_instance_for_focused_pid(101, "F8"));
        let after_toggle = mgr.tick(&active_games, t0 + Duration::from_millis(30));
        let st_101 = after_toggle.iter().find(|s| s.pid == 101).unwrap();
        let st_202 = after_toggle.iter().find(|s| s.pid == 202).unwrap();
        let st_303 = after_toggle.iter().find(|s| s.pid == 303).unwrap();
        assert!(st_101.active);
        assert!(st_101.toggled_by_hotkey);
        assert_eq!(st_101.current_step_index, Some(0));
        assert!(!st_202.active);
        assert!(!st_303.active);
    }
}
