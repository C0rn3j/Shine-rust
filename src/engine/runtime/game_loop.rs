//! Frame timer, match rules, server/client frame ticks, input dispatch, display mode, and main loop.

use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct FrameTimer {
    pub total_time: f64,
    pub last_frame_time: f64,
    pub frame_dt: f64,
}

impl Default for FrameTimer {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameTimer {
    pub fn new() -> Self {
        Self { total_time: 0.0, last_frame_time: 0.0, frame_dt: 0.0 }
    }

    /// Models `FUN_1013d430` (`CRealShineApp` frame-interval gate & `dt` clamp):
    /// returns `Some(clamped_dt)` if a frame should run, or `None` if throttled.
    pub fn step(
        &mut self,
        raw_dt: f64,
        dedicated: bool,
        cap_active: bool,
        max_fps: f32,
        override_fps: i32,
    ) -> Option<f64> {
        self.total_time += raw_dt;
        let min_step = if dedicated { 0.02f32 as f64 } else { 0.01f32 as f64 };
        if cap_active && (self.total_time - self.last_frame_time) < min_step {
            return None;
        }
        let mut uncapped_min = false;
        let target_fps = if override_fps != 0 {
            f64::from(override_fps)
        } else if max_fps == 0.0 {
            uncapped_min = true;
            0.0
        } else {
            f64::from(max_fps)
        };
        if !uncapped_min && (self.total_time - self.last_frame_time) < (1.0 / target_fps) {
            return None;
        }
        let mut dt = self.total_time - self.last_frame_time;
        self.last_frame_time = self.total_time;
        if dt > 0.2 {
            dt = 0.2;
        }
        if uncapped_min && dt < 0.01 {
            dt = 0.01;
        }
        self.frame_dt = dt;
        Some(dt)
    }
}


/// Game mode identifier checked by `GameRulesUpdateMatchStateAndLimits` (`0x516a0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode {
    Deathmatch = 2,
    Ctf = 3,
    TeamDeathmatch = 4,
    CaptureHold = 5,
    CaptureHoldAlt = 6,
}

/// Match score and limit state tracked by `GameRulesUpdateMatchStateAndLimits` (`0x516a0`).
#[derive(Debug, Clone, PartialEq)]
pub struct MatchRulesState {
    pub mode: MatchMode,
    pub intermission_ready: bool,
    pub match_end_start_time: f32,
    pub current_time: f32,
    pub round_start_time: f32,
    pub frag_limit: i32,
    pub capture_limit: i32,
    pub hold_limit: i32,
    pub time_limit_minutes: f32,
    pub player_scores: Vec<(i16, i32)>,
    pub best_dm_score: i32,
    pub blue_score: i32,
    pub red_score: i32,
    pub frag_or_capture_limit_hit: bool,
    pub time_limit_hit: bool,
    pub intermission_started: bool,
}

impl Default for MatchRulesState {
    fn default() -> Self {
        Self {
            mode: MatchMode::Deathmatch,
            intermission_ready: false,
            match_end_start_time: 0.0,
            current_time: 0.0,
            round_start_time: 0.0,
            frag_limit: 0,
            capture_limit: 0,
            hold_limit: 0,
            time_limit_minutes: 0.0,
            player_scores: Vec::new(),
            best_dm_score: 0,
            blue_score: 0,
            red_score: 0,
            frag_or_capture_limit_hit: false,
            time_limit_hit: false,
            intermission_started: false,
        }
    }
}

/// Models `GameRulesUpdateMatchStateAndLimits` (`0x516a0`): checks delayed intermission
/// trigger (`>= 10.0s`), aggregates Deathmatch max score or Blue/Red team scores, and
/// evaluates `frag_limit`, `capture_limit`, `hold_limit`, and `time_limit_minutes * 60.0`.
pub fn update_match_state_and_limits(rules: &mut MatchRulesState, server_time: f32) {
    rules.current_time = server_time;
    if rules.intermission_ready {
        return;
    }
    if rules.match_end_start_time != 0.0 {
        if (rules.current_time - rules.match_end_start_time) >= 10.0 {
            rules.match_end_start_time = 0.0;
            rules.intermission_started = true;
        }
        return;
    }
    rules.frag_or_capture_limit_hit = false;
    rules.time_limit_hit = false;
    match rules.mode {
        MatchMode::Deathmatch => {
            let mut max_score = -99999i32;
            for &(_, score) in &rules.player_scores {
                if score > max_score {
                    max_score = score;
                }
            }
            rules.best_dm_score = max_score;
            if rules.frag_limit != 0 && max_score >= rules.frag_limit {
                rules.frag_or_capture_limit_hit = true;
            }
        }
        MatchMode::TeamDeathmatch | MatchMode::Ctf | MatchMode::CaptureHold | MatchMode::CaptureHoldAlt => {
            let mut blue = 0i32;
            let mut red = 0i32;
            for &(team, score) in &rules.player_scores {
                if team == 1 {
                    blue += score;
                } else if team == 2 {
                    red += score;
                }
            }
            rules.blue_score = blue;
            rules.red_score = red;
            let limit = match rules.mode {
                MatchMode::TeamDeathmatch => rules.frag_limit,
                MatchMode::Ctf => rules.capture_limit,
                MatchMode::CaptureHold | MatchMode::CaptureHoldAlt => rules.hold_limit,
                MatchMode::Deathmatch => 0,
            };
            if limit != 0 && (blue >= limit || red >= limit) {
                rules.frag_or_capture_limit_hit = true;
            }
        }
    }
    if rules.time_limit_minutes != 0.0
        && (server_time - rules.round_start_time) >= rules.time_limit_minutes * 60.0
    {
        rules.time_limit_hit = true;
    }
}

/// Server-side entity slot tracked by `ServerRunObjectFrame` (`0x56d80`).
#[derive(Debug, Clone, PartialEq)]
pub struct ServerObjectEntry {
    pub active: bool,
    pub pending_destroy: bool,
    pub is_primary_owner: bool,
    pub spawn_time: f32,
    pub movetype: i32,
    pub remove_on_ttl: bool,
    pub think_count: u32,
}

/// Models `ServerRunObjectFrame` (`0x56d80`): destroys objects marked `pending_destroy`,
/// clamps `movetype = 0x20` when `server_time - spawn_time > 0.3` (destroying when
/// `remove_on_ttl` is set), and invokes `think` on surviving non-`remove_on_ttl` objects.
/// Returns `(destroyed_count, thought_count)`.
pub fn run_server_object_frame(
    objects: &mut [ServerObjectEntry],
    server_time: f32,
) -> (usize, usize) {
    let mut destroyed = 0usize;
    let mut thought = 0usize;
    for obj in objects.iter_mut() {
        if !obj.active {
            continue;
        }
        if obj.pending_destroy {
            obj.active = false;
            obj.pending_destroy = false;
            destroyed += 1;
            continue;
        }
        if !obj.is_primary_owner {
            continue;
        }
        if server_time - obj.spawn_time > 0.3f32 {
            if obj.movetype > 0x20 {
                obj.movetype = 0x20;
            }
            if obj.remove_on_ttl {
                obj.active = false;
                destroyed += 1;
                continue;
            }
        }
        if !obj.remove_on_ttl {
            obj.think_count = obj.think_count.wrapping_add(1);
            thought += 1;
        }
    }
    (destroyed, thought)
}

/// Outcome of `update_client_server_time_from_snapshots` (`0x1a2a0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotTimeOutcome {
    Inactive,
    WaitingForSignon,
    EnteredGameState,
    Updated { extrapolated_warning: bool },
    InvalidSnapshotPacket,
}

/// Snapshot-time synchronization state for `ClientUpdateServerTimeFromSnapshots` (`0x1a2a0`).
#[derive(Debug, Clone, PartialEq)]
pub struct ClientSnapshotTiming {
    pub new_snapshot_received: bool,
    pub last_packet_valid: bool,
    pub last_packet_flags: u32,
    pub last_packet_server_time: f32,
    pub old_packet_server_time: f32,
    pub snapshot_server_time: f32,
    pub prev_snapshot_time: f32,
    pub server_time_delta: f32,
    pub cl_nudge: f32,
    pub real_time: f32,
    pub time_extrapolated: bool,
}

impl Default for ClientSnapshotTiming {
    fn default() -> Self {
        Self {
            new_snapshot_received: false,
            last_packet_valid: true,
            last_packet_flags: 0,
            last_packet_server_time: 0.0,
            old_packet_server_time: 0.0,
            snapshot_server_time: 0.0,
            prev_snapshot_time: 0.0,
            server_time_delta: 0.0,
            cl_nudge: 0.0,
            real_time: 0.0,
            time_extrapolated: false,
        }
    }
}

/// Models `ClientUpdateServerTimeFromSnapshots` (`0x1a2a0`): transitions `game_state` from
/// `3 -> 4` on the first non-flagged snapshot, clamps `snapshot_server_time` monotonically,
/// and flags `time_extrapolated` when `last_packet_server_time - 0.01 <= server_time_delta + client_time`.
pub fn update_client_server_time_from_snapshots(
    client_mode: i32,
    game_state: &mut i32,
    client_time: f32,
    demo_base_time: &mut f32,
    timing: &mut ClientSnapshotTiming,
) -> SnapshotTimeOutcome {
    if client_mode != 2 {
        timing.snapshot_server_time = 0.0;
        return SnapshotTimeOutcome::Inactive;
    }
    if *game_state == 3 {
        if !timing.new_snapshot_received {
            return SnapshotTimeOutcome::WaitingForSignon;
        }
        timing.new_snapshot_received = false;
        if (timing.last_packet_flags & 1) == 0 {
            *game_state = 4;
            timing.prev_snapshot_time = timing.last_packet_server_time;
            *demo_base_time = timing.last_packet_server_time;
            timing.server_time_delta = timing.last_packet_server_time - timing.real_time;
            return SnapshotTimeOutcome::EnteredGameState;
        }
        return SnapshotTimeOutcome::WaitingForSignon;
    }
    if *game_state == 4 {
        if !timing.last_packet_valid {
            return SnapshotTimeOutcome::InvalidSnapshotPacket;
        }
        timing.old_packet_server_time = timing.last_packet_server_time;
        let mut t = (timing.server_time_delta - timing.cl_nudge) + client_time;
        if t < timing.prev_snapshot_time {
            t = timing.prev_snapshot_time;
        }
        timing.snapshot_server_time = t;
        timing.prev_snapshot_time = t;
        let extrapolated_warning =
            timing.last_packet_server_time - 0.01f32 <= timing.server_time_delta + client_time;
        if extrapolated_warning {
            timing.time_extrapolated = true;
        }
        return SnapshotTimeOutcome::Updated { extrapolated_warning };
    }
    SnapshotTimeOutcome::Inactive
}

/// Client game frame state tracked by `ClientGameUpdateFrame` (`0xc460`).
#[derive(Debug, Clone, PartialEq)]
pub struct ClientGameState {
    pub loaded: bool,
    pub active: bool,
    pub snapshot_valid: bool,
    pub disconnect_pending: u32,
    pub stereo_enabled: bool,
    pub stereo_separation: f32,
    pub last_dt: f32,
    pub frame_count: u32,
    pub render_passes: u32,
}

impl Default for ClientGameState {
    fn default() -> Self {
        Self {
            loaded: false,
            active: false,
            snapshot_valid: false,
            disconnect_pending: 0,
            stereo_enabled: false,
            stereo_separation: 0.0,
            last_dt: 0.0,
            frame_count: 0,
            render_passes: 0,
        }
    }
}

/// Models `ClientGameUpdateFrame` (`0xc460`): gates `active` on `loaded && game_state == 4
/// && client_mode == 2 && snapshot_valid`, queues disconnect when `disconnect_pending == 0x1b`,
/// computes stereo render pass count (`1` or `2`), and increments `frame_count`.
pub fn update_client_game_frame(
    state: &mut ClientGameState,
    client_mode: i32,
    game_state: i32,
    dt: f32,
    command_buffer: &mut Vec<u8>,
) {
    state.last_dt = dt;
    let mut active = state.loaded && game_state == 4 && client_mode == 2;
    if active && !state.snapshot_valid {
        active = false;
    }
    state.active = active;
    if !active && client_mode == 2 && state.disconnect_pending == 0x1b {
        state.disconnect_pending = 0;
        if !command_buffer.is_empty() && !command_buffer.ends_with(b"\n") {
            command_buffer.push(b'\n');
        }
        command_buffer.extend_from_slice(b"disconnect\n");
    }
    state.render_passes = if state.stereo_enabled { 2 } else { 1 };
    state.frame_count = state.frame_count.wrapping_add(1);
}

/// Server simulation frame state tracked by `ServerRunFrame` (`0x54430`).
#[derive(Debug, Clone, PartialEq)]
pub struct ServerFrameState {
    pub active_clients: usize,
    pub pause_flag: bool,
    pub menu_open: bool,
    pub frozen: bool,
    pub server_time: f32,
    pub prev_server_time: f32,
    pub server_dt: f32,
    pub tick_count: u32,
    pub last_master_publish: f32,
    pub rules: MatchRulesState,
}

impl Default for ServerFrameState {
    fn default() -> Self {
        Self {
            active_clients: 0,
            pause_flag: false,
            menu_open: false,
            frozen: false,
            server_time: 0.0,
            prev_server_time: 0.0,
            server_dt: 0.0,
            tick_count: 0,
            last_master_publish: 0.0,
            rules: MatchRulesState::default(),
        }
    }
}

/// Outcome of `run_server_frame` (`0x54430`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerFrameOutcome {
    pub paused: bool,
    pub simulated_world: bool,
    pub published_master_status: bool,
}

/// Models `ServerRunFrame` (`0x54430`): computes pause state (`active_clients < 2 &&
/// (pause_flag || menu_open)`), advances `server_time` and `tick_count`, runs
/// `update_match_state_and_limits`, and publishes master status every `300.0` seconds.
pub fn run_server_frame(state: &mut ServerFrameState, dt: f32) -> ServerFrameOutcome {
    let paused = state.active_clients < 2 && (state.pause_flag || state.menu_open);
    if !paused {
        state.prev_server_time = state.server_time;
        state.server_time += dt;
        state.server_dt = dt;
        state.tick_count = state.tick_count.wrapping_add(1);
    }
    let simulated_world = !paused && !state.frozen;
    update_match_state_and_limits(&mut state.rules, state.server_time);
    let published_master_status = if state.server_time - state.last_master_publish >= 300.0 {
        state.last_master_publish = state.server_time;
        true
    } else {
        false
    };
    ServerFrameOutcome {
        paused,
        simulated_world,
        published_master_status,
    }
}

/// Active input routing mode (`DAT_10176be4`) for `InputDispatchQueuedEvents` (`0x5ccc0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Gameplay,
    Console,
    Menu,
    CommandMenu,
}

/// Queued input event stored in the 256-entry ring buffer of `InputDispatchQueuedEvents` (`0x5ccc0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueuedInputEvent {
    KeyDown { key: u32, modifiers: u32 },
    KeyUp { key: u32, modifiers: u32 },
    MouseMove { dx: i32, dy: i32 },
    MouseButtonDown { x: i32, y: i32, button: u32, modifiers: u32 },
    MouseButtonUp { x: i32, y: i32, button: u32, modifiers: u32 },
    WheelDown { x: i32, y: i32, wheel: u32 },
    WheelUp { x: i32, y: i32, wheel: u32 },
    Char { ch: u32 },
}

/// Action emitted by `dispatch_queued_input_events` (`0x5ccc0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchedInputAction {
    ConsoleKey(u32),
    ToggleConsole,
    CommandMenuKey { key: u32, modifiers: u32, pressed: bool },
    MenuKey { key: u32, modifiers: u32 },
    MenuChar(u32),
    MenuPointerMove { x: i32, y: i32 },
    MenuPointerPress { x: i32, y: i32, button: u32 },
    MenuPointerRelease { x: i32, y: i32, button: u32 },
    MouseMotionAxes { dx: i32, dy: i32 },
    Binding { slot: usize, pressed: bool },
    AlternateBinding { slot: usize, x: i32, y: i32, pressed: bool },
}

/// 256-slot input event ring buffer modeled after `InputDispatchQueuedEvents` (`0x5ccc0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputEventQueue {
    pub events: Vec<QueuedInputEvent>,
    pub mode: InputMode,
    pub dedicated: bool,
    pub menu_state: i32,
    pub console_toggle_key: Option<u32>,
    pub inhibit_digit_keys: bool,
}

impl Default for InputEventQueue {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            mode: InputMode::Gameplay,
            dedicated: false,
            menu_state: 0,
            console_toggle_key: None,
            inhibit_digit_keys: false,
        }
    }
}

/// Models `InputDispatchQueuedEvents` (`0x5ccc0`): drains up to 256 queued events and
/// routes them according to `mode` (`Console`, `CommandMenu`, `Menu`, or `Gameplay`)
/// and binding modifier masks (`mod_mask == 0 || (mod_mask & 8) != 0 || (mod_mask & 7) == modifiers`).
pub fn dispatch_queued_input_events(
    queue: &mut InputEventQueue,
    bindings: &[(usize, u32)],
) -> Vec<DispatchedInputAction> {
    if queue.dedicated {
        queue.events.clear();
        return Vec::new();
    }
    if queue.menu_state >= 1 && queue.menu_state != 4 {
        return Vec::new();
    }
    let mut actions = Vec::new();
    let drained: Vec<_> = queue.events.drain(..queue.events.len().min(0x100)).collect();
    for event in drained {
        match queue.mode {
            InputMode::Console => {
                if let QueuedInputEvent::KeyDown { key, .. } = event {
                    if queue.console_toggle_key == Some(key) {
                        actions.push(DispatchedInputAction::ToggleConsole);
                    } else {
                        actions.push(DispatchedInputAction::ConsoleKey(key));
                    }
                }
            }
            InputMode::CommandMenu => match event {
                QueuedInputEvent::KeyDown { key, modifiers } => {
                    actions.push(DispatchedInputAction::CommandMenuKey { key, modifiers, pressed: true });
                }
                QueuedInputEvent::KeyUp { key, modifiers } => {
                    actions.push(DispatchedInputAction::CommandMenuKey { key, modifiers, pressed: false });
                }
                _ => {}
            },
            InputMode::Menu => match event {
                QueuedInputEvent::KeyDown { key, modifiers } => {
                    actions.push(DispatchedInputAction::MenuKey { key, modifiers });
                }
                QueuedInputEvent::Char { ch } => {
                    actions.push(DispatchedInputAction::MenuChar(ch));
                }
                QueuedInputEvent::MouseMove { dx, dy } => {
                    actions.push(DispatchedInputAction::MenuPointerMove { x: dx, y: dy });
                }
                QueuedInputEvent::MouseButtonDown { x, y, button, .. } => {
                    actions.push(DispatchedInputAction::MenuPointerPress { x, y, button });
                }
                QueuedInputEvent::MouseButtonUp { x, y, button, .. } => {
                    actions.push(DispatchedInputAction::MenuPointerRelease { x, y, button });
                }
                QueuedInputEvent::WheelDown { x, y, wheel } => {
                    actions.push(DispatchedInputAction::MenuPointerPress { x, y, button: wheel });
                }
                _ => {}
            },
            InputMode::Gameplay => match event {
                QueuedInputEvent::KeyDown { key, modifiers } => {
                    if !queue.inhibit_digit_keys || !(0x31..=0x39).contains(&key) {
                        let slot = key as usize;
                        for &(b_slot, mod_mask) in bindings {
                            if b_slot == slot && (mod_mask == 0 || (mod_mask & 8) != 0 || (mod_mask & 7) == modifiers) {
                                actions.push(DispatchedInputAction::Binding { slot, pressed: true });
                            }
                        }
                    }
                }
                QueuedInputEvent::KeyUp { key, .. } => {
                    let slot = key as usize;
                    if bindings.iter().any(|&(b_slot, _)| b_slot == slot) {
                        actions.push(DispatchedInputAction::Binding { slot, pressed: false });
                    }
                }
                QueuedInputEvent::MouseMove { dx, dy } => {
                    actions.push(DispatchedInputAction::MouseMotionAxes { dx, dy });
                }
                QueuedInputEvent::MouseButtonDown { button, modifiers, .. } => {
                    let slot = button as usize + 0x403;
                    for &(b_slot, mod_mask) in bindings {
                        if b_slot == slot && (mod_mask == 0 || (mod_mask & 8) != 0 || (mod_mask & 7) == modifiers) {
                            actions.push(DispatchedInputAction::Binding { slot, pressed: true });
                        }
                    }
                }
                QueuedInputEvent::MouseButtonUp { button, .. } => {
                    let slot = button as usize + 0x403;
                    if bindings.iter().any(|&(b_slot, _)| b_slot == slot) {
                        actions.push(DispatchedInputAction::Binding { slot, pressed: false });
                    }
                }
                QueuedInputEvent::WheelDown { x, y, wheel } => {
                    let slot = wheel as usize + 0x406;
                    if bindings.iter().any(|&(b_slot, _)| b_slot == slot) {
                        actions.push(DispatchedInputAction::AlternateBinding { slot, x, y, pressed: true });
                    }
                }
                QueuedInputEvent::WheelUp { x, y, wheel } => {
                    let slot = wheel as usize + 0x406;
                    if bindings.iter().any(|&(b_slot, _)| b_slot == slot) {
                        actions.push(DispatchedInputAction::AlternateBinding { slot, x, y, pressed: false });
                    }
                }
                QueuedInputEvent::Char { .. } => {}
            },
        }
    }
    actions
}

/// Scheduled callback entry for `NetworkRunScheduledCallbacks` (`0x2d20`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScheduledNetCallback {
    pub due_time: f64,
    pub id: u32,
}

/// Models `NetworkRunScheduledCallbacks` (`0x2d20`): fires all callbacks whose
/// `due_time <= now` in order, removes them from `callbacks`, and reports whether
/// `NetworkPollMasterListScheduled` should run (`master_poll_enabled && !server_active`).
pub fn run_scheduled_network_callbacks(
    now: f64,
    callbacks: &mut Vec<ScheduledNetCallback>,
    master_poll_enabled: bool,
    server_active: bool,
) -> (Vec<u32>, bool) {
    let mut fired = Vec::new();
    let mut remaining = Vec::with_capacity(callbacks.len());
    for cb in callbacks.drain(..) {
        if cb.due_time <= now {
            fired.push(cb.id);
        } else {
            remaining.push(cb);
        }
    }
    *callbacks = remaining;
    (fired, master_poll_enabled && !server_active)
}

/// Outcome of `run_client_frame_and_poll_server` (`0x1a8a0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientFrameOutcome {
    Updated { timed_out_warning: bool },
    TimedOutDisconnect,
}

/// Client frame state tracked by `ClientRunFrameAndPollServer` (`0x1a8a0`).
#[derive(Debug, Clone, PartialEq)]
pub struct ClientFrameState {
    pub client_mode: i32,
    pub game_state: i32,
    pub client_time: f32,
    pub last_server_packet_time: f32,
    pub timeout_threshold: f32,
    pub timeout_count: i32,
    pub demo_playback: bool,
    pub demo_frame: i32,
    pub demo_base_time: f32,
    pub demo_time: f32,
    pub frame_count: u32,
}

impl Default for ClientFrameState {
    fn default() -> Self {
        Self {
            client_mode: 0,
            game_state: 0,
            client_time: 0.0,
            last_server_packet_time: 0.0,
            timeout_threshold: 10.0,
            timeout_count: 0,
            demo_playback: false,
            demo_frame: 0,
            demo_base_time: 0.0,
            demo_time: 0.0,
            frame_count: 0,
        }
    }
}

/// Models `ClientRunFrameAndPollServer` (`0x1a8a0`): advances `client_time`, tracks
/// server timeout warnings (disconnecting after more than 5 consecutive timeouts),
/// updates demo playback timestamps (`demo_frame * 0.05 + demo_base_time`), and
/// increments `frame_count`.
pub fn run_client_frame_and_poll_server(
    state: &mut ClientFrameState,
    dt: f32,
) -> ClientFrameOutcome {
    state.client_time += dt;
    let mut timed_out_warning = false;
    if state.client_mode == 2
        && state.game_state >= 3
        && (state.client_time - state.last_server_packet_time) > state.timeout_threshold
    {
        state.timeout_count += 1;
        if state.timeout_count > 5 {
            return ClientFrameOutcome::TimedOutDisconnect;
        }
        timed_out_warning = true;
    } else {
        state.timeout_count = 0;
    }
    if state.demo_playback && state.game_state == 4 {
        state.demo_frame += 1;
        state.demo_time = (state.demo_frame as f32) * 0.05 + state.demo_base_time;
    }
    state.frame_count = state.frame_count.wrapping_add(1);
    ClientFrameOutcome::Updated { timed_out_warning }
}

/// Video display mode state tracked by `VideoApplyChangedDisplayMode` (`0x13dc40`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoDisplayModeState {
    pub width: i32,
    pub height: i32,
    pub bpp: i32,
    pub fullscreen: bool,
    pub fullscreen_dirty: bool,
    pub width_dirty: bool,
    pub height_dirty: bool,
    pub bpp_dirty: bool,
}

impl Default for VideoDisplayModeState {
    fn default() -> Self {
        Self {
            width: 640,
            height: 480,
            bpp: 16,
            fullscreen: false,
            fullscreen_dirty: false,
            width_dirty: false,
            height_dirty: false,
            bpp_dirty: false,
        }
    }
}

/// Models `VideoApplyChangedDisplayMode` (`0x13dc40`): normalizes pending width, height,
/// and color-depth changes (enforcing `512x384` minimum, valid bpp `15|16|24|32`, and
/// standard fullscreen resolutions) and clears the dirty bits. Returns `true` when a
/// mode change was applied.
pub fn apply_changed_display_mode(state: &mut VideoDisplayModeState) -> bool {
    let mut mask = 0u8;
    if state.fullscreen_dirty {
        state.fullscreen_dirty = false;
        mask |= 1;
    }
    if state.width_dirty {
        state.width_dirty = false;
        mask |= 2;
    }
    if state.height_dirty {
        state.height_dirty = false;
        mask |= 4;
    }
    if state.bpp_dirty {
        state.bpp_dirty = false;
        mask |= 8;
    }
    if mask == 0 {
        return false;
    }
    let mut width = state.width;
    let mut height = state.height;
    let mut bpp = state.bpp;
    if (mask & 8) == 0 && width < 0x200 {
        width = 0x200;
        height = 0x180;
    }
    if (mask & 8) != 0 {
        if bpp < 15 {
            bpp = 15;
        } else if bpp > 32 {
            bpp = 32;
        } else if bpp != 15 && bpp != 16 && bpp != 24 && bpp != 32 {
            bpp = 16;
        }
    }
    if state.fullscreen {
        (width, height) = if width < 640 {
            (512, 384)
        } else if width < 800 {
            (640, 480)
        } else if width < 1024 {
            (800, 600)
        } else if width < 1280 {
            (1024, 768)
        } else if width < 1600 {
            (1280, 1024)
        } else {
            (1600, 1200)
        };
    }
    state.width = width;
    state.height = height;
    state.bpp = bpp;
    true
}

/// Playback transition emitted by `MciUpdateVolumeAndPlayback` (`0x12c940`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MciAction {
    None,
    Pause,
    Resume,
}

/// CD audio playback/volume state tracked by `MciUpdateVolumeAndPlayback` (`0x12c940`).
#[derive(Debug, Clone, PartialEq)]
pub struct MciPlaybackState {
    pub initialized: bool,
    pub last_volume: f32,
    pub mixer_enabled: bool,
    pub min_volume: f32,
}

/// Models `MciUpdateVolumeAndPlayback` (`0x12c940`): pauses or resumes CD playback when
/// `target_volume` crosses zero and updates `last_volume` (clamping to `min_volume` when
/// mixer control is enabled). Returns `(action, mixer_volume_updated)`.
pub fn update_mci_volume_and_playback(
    state: &mut MciPlaybackState,
    target_volume: f32,
) -> (MciAction, Option<f32>) {
    if !state.initialized || target_volume == state.last_volume {
        return (MciAction::None, None);
    }
    let was_zero = state.last_volume == 0.0;
    let action = if target_volume == 0.0 {
        if !was_zero {
            MciAction::Pause
        } else {
            MciAction::None
        }
    } else if was_zero {
        MciAction::Resume
    } else {
        MciAction::None
    };
    let mut applied = target_volume;
    state.last_volume = applied;
    if !state.mixer_enabled {
        return (action, None);
    }
    if applied < state.min_volume {
        applied = state.min_volume;
        state.last_volume = applied;
    }
    (action, Some(applied))
}

/// Per-frame state maintained by `CRealShineApp::Frame` (`0x13d710`).
#[derive(Debug, Clone, PartialEq)]
pub struct EngineFrameState {
    pub timer: FrameTimer,
    pub input_queue: InputEventQueue,
    pub command_buffer: Vec<u8>,
    pub display_mode: VideoDisplayModeState,
    pub net_callbacks: Vec<ScheduledNetCallback>,
    pub server: ServerFrameState,
    pub client: ClientFrameState,
    pub mci: MciPlaybackState,
    pub total_time: f64,
    pub frame_count: u32,
    pub server_active: bool,
    pub dedicated: bool,
}

/// Models one tick of `CRealShineApp::Frame` (`0x13d710`): steps `FrameTimer`, dispatches
/// queued input events, drains pending commands, applies display-mode changes, runs
/// scheduled network callbacks, runs `ServerRunFrame` when active, updates total time,
/// runs `ClientRunFrameAndPollServer` when not dedicated, updates MCI volume, and
/// increments `frame_count`. Returns `true` if a frame executed.
pub fn run_engine_frame<F>(
    state: &mut EngineFrameState,
    elapsed_seconds: f64,
    cap_active: bool,
    max_fps: f32,
    override_fps: i32,
    target_cd_volume: f32,
    command_handler: F,
) -> bool
where
    F: FnMut(&[u8]) -> bool,
{
    let Some(dt) = state.timer.step(elapsed_seconds, state.dedicated, cap_active, max_fps, override_fps) else {
        return false;
    };
    dispatch_queued_input_events(&mut state.input_queue, &[]);
    execute_pending_commands(&mut state.command_buffer, command_handler);
    apply_changed_display_mode(&mut state.display_mode);
    run_scheduled_network_callbacks(state.total_time, &mut state.net_callbacks, false, state.server_active);
    if state.server_active {
        run_server_frame(&mut state.server, dt as f32);
    }
    state.total_time += dt;
    if !state.dedicated {
        run_client_frame_and_poll_server(&mut state.client, dt as f32);
    }
    update_mci_volume_and_playback(&mut state.mci, target_cd_volume);
    state.frame_count = state.frame_count.wrapping_add(1);
    true
}

/// Render layer plan produced by `plan_render_frame_layers` (`0x466a0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLayerPlan {
    pub rendered: bool,
    pub render_view: bool,
    pub warmup_step: Option<u32>,
    pub avi_capture: bool,
    pub draw_interface: bool,
    pub draw_overlay_2d: bool,
    pub draw_console: bool,
    pub draw_menu: bool,
    pub draw_pause_overlay: bool,
}

/// Client render-layer state tracked by `ClientRenderFrameLayers` (`0x466a0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientRenderLayersState {
    pub renderer_ready: bool,
    pub skip_if_movie: bool,
    pub view_enabled: bool,
    pub hud_enabled: bool,
    pub overlay_2d_enabled: bool,
    pub avi_recording: bool,
    pub warmup_frames: u32,
    pub paused: bool,
}

/// Models `ClientRenderFrameLayers` (`0x466a0`): checks renderer readiness and movie skip
/// flag, selects view (`0x1`), interface (`0x4`), console (`0x2`), menu (`0x8`), and
/// pause-vs-timed overlay passes, and advances the 3-frame view warmup counter.
pub fn plan_render_frame_layers(
    state: &mut ClientRenderLayersState,
    layer_mask: u32,
) -> RenderLayerPlan {
    if !state.renderer_ready || (state.skip_if_movie && (layer_mask & 1) == 0) {
        return RenderLayerPlan {
            rendered: false,
            render_view: false,
            warmup_step: None,
            avi_capture: false,
            draw_interface: false,
            draw_overlay_2d: false,
            draw_console: false,
            draw_menu: false,
            draw_pause_overlay: false,
        };
    }
    state.skip_if_movie = false;
    let render_view = (layer_mask & 1) != 0 && state.view_enabled;
    let mut warmup_step = None;
    let mut avi_capture = false;
    if render_view {
        if state.avi_recording {
            avi_capture = true;
        } else if state.warmup_frames < 3 {
            warmup_step = Some(state.warmup_frames);
            state.warmup_frames += 1;
        }
    }
    let draw_interface = (layer_mask & 4) != 0 && state.view_enabled && state.hud_enabled;
    let draw_overlay_2d = (layer_mask & 4) != 0 && state.view_enabled && state.overlay_2d_enabled;
    RenderLayerPlan {
        rendered: true,
        render_view,
        warmup_step,
        avi_capture,
        draw_interface,
        draw_overlay_2d,
        draw_console: (layer_mask & 2) != 0,
        draw_menu: (layer_mask & 8) != 0,
        draw_pause_overlay: state.paused,
    }
}

/// Main loop state tracked by `CRealShineApp::Run` (`0x130fc0`).
#[derive(Debug, Clone, PartialEq)]
pub struct MainLoopState {
    pub quit_requested: bool,
    pub active: bool,
    pub minimized: bool,
    pub paused: bool,
    pub fullscreen: bool,
    pub last_tick_seconds: f64,
    pub idle_waits: u32,
    pub frames_run: u32,
}

impl Default for MainLoopState {
    fn default() -> Self {
        Self {
            quit_requested: false,
            active: true,
            minimized: false,
            paused: false,
            fullscreen: false,
            last_tick_seconds: 0.0,
            idle_waits: 0,
            frames_run: 0,
        }
    }
}

/// Models `CRealShineApp::Run` (`0x130fc0`): pumps OS events each iteration, yields via
/// `idle_wait` (`0x130fa0`) when dedicated or inactive/minimized, and advances
/// `run_engine_frame` (`0x13d710`) while active or windowed, stopping on `quit_requested`
/// or `max_iterations`.
pub fn run_main_loop<P, C, F>(
    loop_state: &mut MainLoopState,
    engine_state: &mut EngineFrameState,
    max_iterations: Option<usize>,
    mut pump_events: P,
    mut clock_seconds: C,
    mut command_handler: F,
) where
    P: FnMut(&mut MainLoopState, &mut EngineFrameState),
    C: FnMut() -> f64,
    F: FnMut(&[u8]) -> bool,
{
    loop_state.last_tick_seconds = clock_seconds();
    let mut iterations = 0usize;
    while !loop_state.quit_requested {
        if max_iterations.is_some_and(|limit| iterations >= limit) {
            break;
        }
        iterations += 1;
        pump_events(loop_state, engine_state);
        if loop_state.quit_requested {
            break;
        }
        let should_yield = engine_state.dedicated
            || (loop_state.paused && !loop_state.active)
            || loop_state.minimized
            || !loop_state.active;
        if should_yield {
            loop_state.idle_waits = loop_state.idle_waits.wrapping_add(1);
        }
        if engine_state.dedicated || loop_state.active || !loop_state.fullscreen {
            let now = clock_seconds();
            let dt = (now - loop_state.last_tick_seconds).max(0.0);
            loop_state.last_tick_seconds = now;
            if run_engine_frame(engine_state, dt, false, 0.0, 0, 0.0, &mut command_handler) {
                loop_state.frames_run = loop_state.frames_run.wrapping_add(1);
            }
        }
    }
}

