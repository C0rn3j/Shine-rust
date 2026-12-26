//! Native CTF preview. Touch radius, dropped-flag timeout, and bot navigation
//! are approximations; this is not the original game's event implementation.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Team { Blue, Red }
impl Team {
    pub fn index(self) -> usize { match self { Self::Blue => 0, Self::Red => 1 } }
    fn enemy(self) -> Self { match self { Self::Blue => Self::Red, Self::Red => Self::Blue } }
}

#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub id: usize,
    pub team: Team,
    pub position: [f32; 3],
    pub alive: bool,
    pub deaths: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FlagState {
    Home,
    Carried { actor: usize, deaths: u32, last_position: [f32; 3] },
    Dropped { position: [f32; 3], remaining: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtfAudioEvent {
    FlagTaken,
    FlagReturned(Team),
    FlagCaptured(Team),
    Lead(Option<Team>),
}

impl CtfAudioEvent {
    /// The local-team variants are selected by the original snapshot dispatcher.
    pub fn sound(self, local_team: Team) -> &'static str {
        match self {
            Self::FlagTaken => "teamplay/flagtake.wav",
            Self::FlagReturned(team) if team == local_team => "coment/weretflag.wav",
            Self::FlagReturned(Team::Blue) => "coment/blueretflag.wav",
            Self::FlagReturned(Team::Red) => "coment/redretflag.wav",
            Self::FlagCaptured(team) if team == local_team => "coment/wecapflag.wav",
            Self::FlagCaptured(Team::Blue) => "coment/bluecap.wav",
            Self::FlagCaptured(Team::Red) => "coment/redcap.wav",
            Self::Lead(Some(Team::Blue)) => "coment/blueleads.wav",
            Self::Lead(Some(Team::Red)) => "coment/redleads.wav",
            Self::Lead(None) => "coment/nowin.wav",
        }
    }
}

/// Partial native model of team-score announcements in
/// GameRulesUpdateMatchStateAndLimits. The surrounding scorekeeping remains a preview.
#[derive(Clone, Debug, Default)]
pub struct TeamScoreAudio {
    leader: Option<Team>,
    pub delayed_lead: DelayedLead,
    warned: [bool; 2],
    warning_delay: [Option<f32>; 2],
}

impl TeamScoreAudio {
    /// CTF lead transitions are handled separately by CtfMatch's delayed tracker.
    /// Team Deathmatch announces lead transitions immediately.
    pub fn step(&mut self, scores: [i32; 2], limit: Option<i32>, ctf: bool, dt: f32) -> Vec<&'static str> {
        let mut sounds = Vec::new();
        if !dt.is_finite() || dt <= 0.0 { return sounds; }
        if !ctf {
            let leader = match scores[0].cmp(&scores[1]) {
                std::cmp::Ordering::Greater => Some(Team::Blue),
                std::cmp::Ordering::Less => Some(Team::Red),
                std::cmp::Ordering::Equal => None,
            };
            if leader != self.leader {
                self.leader = leader;
                sounds.push(CtfAudioEvent::Lead(leader).sound(Team::Blue));
            }
        }
        for (i, score) in scores.into_iter().enumerate() {
            let near_limit = limit.is_some_and(|limit| limit > 0 && i64::from(limit) - i64::from(score) == 1);
            if !near_limit || self.warned[i] {
                self.warning_delay[i] = None;
            } else {
                match self.warning_delay[i] {
                    None => self.warning_delay[i] = Some(2.0),
                    Some(remaining) if remaining <= dt => {
                        self.warning_delay[i] = None;
                        self.warned[i] = true;
                        sounds.push(if ctf { "coment/1flag.wav" } else { "coment/1frag.wav" });
                    }
                    Some(remaining) => self.warning_delay[i] = Some(remaining - dt),
                }
            }
        }
        sounds
    }
}

/// Deathmatch preview's single local player and bot score announcements.
/// The original keeps separate once-only flags for clients and bots.
#[derive(Clone, Debug, Default)]
pub struct DeathmatchScoreAudio {
    player_warned: bool,
    bot_warned: bool,
    player_delay: Option<f32>,
}

impl DeathmatchScoreAudio {
    pub fn step(&mut self, player: i32, bots: impl Iterator<Item = i32>,
                limit: Option<i32>, dt: f32) -> Vec<&'static str> {
        let mut sounds = Vec::new();
        if !dt.is_finite() || dt <= 0.0 { return sounds; }
        let Some(limit) = limit.filter(|limit| *limit > 0) else {
            self.player_delay = None;
            return sounds;
        };
        let near = |score| i64::from(limit) - i64::from(score) < 2;
        if !self.player_warned && near(player) {
            match self.player_delay {
                None => self.player_delay = Some(2.0),
                Some(remaining) if remaining < dt => {
                    self.player_delay = None;
                    self.player_warned = true;
                    sounds.push("coment/1frag.wav");
                }
                Some(remaining) => self.player_delay = Some(remaining - dt),
            }
        } else {
            self.player_delay = None;
        }
        if !self.bot_warned && bots.into_iter().any(near) {
            self.bot_warned = true;
            sounds.push("coment/1frag.wav");
        }
        sounds
    }
}

#[derive(Clone, Debug)]
pub struct CtfMatch {
    pub assault: bool,
    pub bases: [[f32; 3]; 2],
    pub flags: [FlagState; 2],
    pub captures: [i32; 2],
    pub personal_captures: std::collections::BTreeMap<usize, i32>,
    delayed_lead: DelayedLead,
    /// Stateful `CIdealXData_CTF_TeamInfo` (`0x100c7ed0`/`0x100c83b0`) role table keyed by
    /// `(team_index, actor_id)`. Preserved in Pass 1 of `AICallback_CTF_Commander_Think` (`0x10093ea0`).
    team_roles: std::cell::RefCell<std::collections::BTreeMap<(u8, usize), CtfRole>>,
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= 48.0 && (a[2] - b[2]).abs() <= 80.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtfRole {
    /// Storage dword slot 2 == 0 (`CTF_OB_Carrier`).
    Carrier,
    /// Storage dword slot 2 == 1 (`CTF_OB_BaseDefender`).
    BaseDefender,
    /// Storage dword slot 2 == 2 (`CTF_OB_CarrierDefender`).
    CarrierDefender,
    /// Storage dword slot 2 == 4 (`CTF_OB_FlagReturn`).
    FlagReturn,
}

/// Exact hardcoded role ratio table from `ShineEng.dll` (`0x1017a9e0`), loaded by
/// `CTF_Commander_Init` (`0x100945e0`) via `CIdealObjectBuildIndexedFloatTable`.
///
/// Indexed by `(own_flag_carried, enemy_flag_carried)` state:
/// - `0` (state 1, neither carried): `[0.20, 0.20, 0.45, 0.15]`
/// - `1` (state 2, enemy carried):   `[0.10, 0.20, 0.65, 0.15]`
/// - `2` (state 3, own carried):     `[0.40, 0.10, 0.10, 0.40]`
/// - `3` (state 4, both carried):    `[0.10, 0.20, 0.10, 0.60]`
///
/// Column order: `[Carrier, BaseDefender, CarrierDefender, FlagReturn]`.
pub const OG_CTF_ROLE_RATIOS: [[f32; 4]; 4] = [
    [0.20, 0.20, 0.45, 0.15],
    [0.10, 0.20, 0.65, 0.15],
    [0.40, 0.10, 0.10, 0.40],
    [0.10, 0.20, 0.10, 0.60],
];

impl CtfMatch {
    pub fn new(blue: [f32; 3], red: [f32; 3]) -> Self {
        Self {
            assault: false,
            bases: [blue, red],
            flags: [FlagState::Home; 2],
            captures: [0; 2],
            personal_captures: Default::default(),
            delayed_lead: DelayedLead::default(),
            team_roles: Default::default(),
        }
    }

    /// Assault mode (`CtfHandleFlagPickupOrCapture` 0x10005ef0): Blue attacks Red's flag for +25 team points.
    pub fn new_assault(blue: [f32; 3], red: [f32; 3]) -> Self {
        Self { assault: true, ..Self::new(blue, red) }
    }

    pub fn position(&self, team: Team) -> [f32; 3] {
        let i = team.index();
        match self.flags[i] {
            FlagState::Home => self.bases[i],
            FlagState::Carried { last_position, .. } => last_position,
            FlagState::Dropped { position, .. } => position,
        }
    }

    fn ctf_state_idx(own: FlagState, enemy: FlagState) -> usize {
        // Exact state mapping from `AICallback_CTF_Commander_Think` (`0x10093ea0:105-120`):
        // 0: own Home, enemy not Carried (Home or Dropped)
        // 1: own Home, enemy Carried
        // 2: own not Home (Carried or Dropped), enemy Home
        // 3: own not Home, enemy not Home
        match (
            matches!(own, FlagState::Home),
            matches!(enemy, FlagState::Home),
            matches!(enemy, FlagState::Carried { .. }),
        ) {
            (true, _, false) => 0,
            (true, _, true) => 1,
            (false, true, _) => 2,
            (false, false, _) => 3,
        }
    }

    /// Assigns a CTF role following OG `AICallback_CTF_Commander_Think` (`0x10093ea0`),
    /// its role-priority table at `0x1017aab8`, and its default role ratio table
    /// (`OG_CTF_ROLE_RATIOS`, `0x1017a9e0`).
    pub fn assign_role(&self, actors: &[Actor], actor: Actor) -> CtfRole {
        let own = actor.team.index();
        let enemy = actor.team.enemy().index();
        let state_idx = Self::ctf_state_idx(self.flags[own], self.flags[enemy]);
        self.assign_role_with_ratios(actors, actor, Some(OG_CTF_ROLE_RATIOS[state_idx]))
    }

    pub fn assign_role_with_ratios(
        &self,
        actors: &[Actor],
        actor: Actor,
        ratios: Option<[f32; 4]>,
    ) -> CtfRole {
        if self.assault {
            // Exact OG `AICallback_ASS_Commander_Think` (`0x1009cf00`):
            // Blue carrier of Red flag is forced to `Carrier` and excluded from free pool.
            if actor.team == Team::Blue
                && matches!(self.flags[1], FlagState::Carried { actor: id, .. } if id == actor.id)
            {
                return CtfRole::Carrier;
            }
            let mut free_actors: Vec<Actor> = actors
                .iter()
                .copied()
                .filter(|a| a.team == actor.team)
                .filter(|a| {
                    !(a.team == Team::Blue
                        && matches!(self.flags[1], FlagState::Carried { actor: id, .. } if id == a.id))
                })
                .collect();
            free_actors.sort_by_key(|a| a.id);
            let Some(pos) = free_actors.iter().position(|a| a.id == actor.id) else {
                return CtfRole::Carrier;
            };
            let n = free_actors.len();
            let red_home = matches!(self.flags[1], FlagState::Home);
            let (primary, cap1, secondary, cap2) = match (actor.team, red_home) {
                (Team::Blue, true) => (
                    CtfRole::Carrier,
                    (n as f32 * 0.1).ceil() as usize,
                    CtfRole::CarrierDefender,
                    (n as f32 * 0.9).ceil() as usize,
                ),
                (Team::Blue, false) => (CtfRole::CarrierDefender, n, CtfRole::Carrier, 0),
                (Team::Red, true) => (CtfRole::BaseDefender, n, CtfRole::FlagReturn, 0),
                (Team::Red, false) => {
                    if n > 3 {
                        (CtfRole::FlagReturn, n - 1, CtfRole::BaseDefender, 1)
                    } else {
                        (CtfRole::FlagReturn, n, CtfRole::BaseDefender, 0)
                    }
                }
            };
            let team_key = actor.team.index() as u8;
            let mut roles = self.team_roles.borrow_mut();
            roles.retain(|&(t, id), _| t != team_key || free_actors.iter().any(|a| a.id == id));
            let mut rem1 = cap1;
            let mut rem2 = cap2;
            let mut assigned: Vec<(usize, CtfRole)> = Vec::with_capacity(n);
            // Pass 1: sticky preservation of existing stored roles up to (cap1, cap2).
            for a in &free_actors {
                if let Some(&prev) = roles.get(&(team_key, a.id)) {
                    if prev == primary && rem1 > 0 {
                        assigned.push((a.id, primary));
                        rem1 -= 1;
                    } else if prev == secondary && rem2 > 0 {
                        assigned.push((a.id, secondary));
                        rem2 -= 1;
                    }
                }
            }
            // Pass 2: assign remaining unassigned actors to primary then secondary.
            for a in &free_actors {
                if assigned.iter().any(|(id, _)| *id == a.id) {
                    continue;
                }
                let r = if rem1 > 0 {
                    rem1 -= 1;
                    primary
                } else {
                    rem2 = rem2.saturating_sub(1);
                    secondary
                };
                assigned.push((a.id, r));
            }
            for &(id, r) in &assigned {
                roles.insert((team_key, id), r);
            }
            return assigned
                .iter()
                .find(|(id, _)| *id == actor.id)
                .map(|(_, r)| *r)
                .unwrap_or(if pos < cap1 { primary } else { secondary });
        }
        let own = actor.team.index();
        let enemy = actor.team.enemy().index();
        if matches!(self.flags[enemy], FlagState::Carried { actor: id, .. } if id == actor.id) {
            return CtfRole::Carrier;
        }
        let state_idx = Self::ctf_state_idx(self.flags[own], self.flags[enemy]);
        // Exact priority table from ShineEng.dll 0x1017aab8:
        // 0: [Carrier, BaseDefender, CarrierDefender, FlagReturn]
        // 1: [BaseDefender, CarrierDefender, Carrier, FlagReturn]
        // 2: [FlagReturn, Carrier, BaseDefender, CarrierDefender]
        // 3: [FlagReturn, BaseDefender, CarrierDefender, Carrier]
        let order = match state_idx {
            0 => [CtfRole::Carrier, CtfRole::BaseDefender, CtfRole::CarrierDefender, CtfRole::FlagReturn],
            1 => [CtfRole::BaseDefender, CtfRole::CarrierDefender, CtfRole::Carrier, CtfRole::FlagReturn],
            2 => [CtfRole::FlagReturn, CtfRole::Carrier, CtfRole::BaseDefender, CtfRole::CarrierDefender],
            _ => [CtfRole::FlagReturn, CtfRole::BaseDefender, CtfRole::CarrierDefender, CtfRole::Carrier],
        };
        // Exact two-pass OG `AICallback_CTF_Commander_Think` (`0x10093ea0`) + `CTF_TeamInfo`
        // (`0x100c7ed0`/`0x100c83b0`) role assignment:
        // - Pass 1 preserves ALL existing stored roles in `team_roles` (uncapped).
        // - Pass 2 assigns remaining free actors in `order` up to `ceil(free_count * ratio[r])`.
        let mut free_actors: Vec<Actor> = actors
            .iter()
            .copied()
            .filter(|a| a.team == actor.team)
            .filter(|a| !matches!(self.flags[enemy], FlagState::Carried { actor: id, .. } if id == a.id))
            .collect();
        // Exact OG `AICallback_CTF_Main_event_entry` (`0x10093940`) + `AICallback_C_MyTeam`
        // (`0x10092d90`) / `FindNearestTeamItemEntity` (`0x10092b10`) ordering:
        // 1. Commander is the highest-ID AI bot (`id > 0`) on this team (fallback: highest ID in
        //    `free_actors`).
        // 2. Sort `free_actors` by ascending distance squared from Commander (`dz * 2.0` for AI
        //    bots, unweighted `dz` for human `id == 0`), tie-breaking by descending `id`.
        let commander_pos = actors
            .iter()
            .filter(|a| a.team == actor.team && a.id > 0)
            .max_by_key(|a| a.id)
            .or_else(|| free_actors.iter().max_by_key(|a| a.id))
            .map(|a| a.position)
            .unwrap_or(self.bases[own]);
        let team_dist_sq = |a: &Actor| -> f32 {
            let dx = a.position[0] - commander_pos[0];
            let dy = a.position[1] - commander_pos[1];
            let dz = a.position[2] - commander_pos[2];
            let dz_w = if a.id > 0 { dz * 2.0 } else { dz };
            dx * dx + dy * dy + dz_w * dz_w
        };
        free_actors.sort_by(|a, b| {
            team_dist_sq(a)
                .total_cmp(&team_dist_sq(b))
                .then_with(|| b.id.cmp(&a.id))
        });
        let Some(pos) = free_actors.iter().position(|a| a.id == actor.id) else {
            return CtfRole::Carrier;
        };
        if free_actors.len() == 1 {
            self.team_roles.borrow_mut().insert((own as u8, actor.id), order[0]);
            return order[0];
        }
        let role_slot = |r: CtfRole| match r {
            CtfRole::Carrier => 0,
            CtfRole::BaseDefender => 1,
            CtfRole::CarrierDefender => 2,
            CtfRole::FlagReturn => 3,
        };
        let n = free_actors.len() as f32;
        let caps: [usize; 4] = if let Some(ratios) = ratios {
            [
                (n * ratios[0].max(0.0)).ceil() as usize,
                (n * ratios[1].max(0.0)).ceil() as usize,
                (n * ratios[2].max(0.0)).ceil() as usize,
                (n * ratios[3].max(0.0)).ceil() as usize,
            ]
        } else {
            [usize::MAX; 4]
        };
        let mut roles = self.team_roles.borrow_mut();
        // Drop stale entries for actors no longer in `free_actors` on this team.
        let team_key = own as u8;
        roles.retain(|&(t, id), _| t != team_key || free_actors.iter().any(|a| a.id == id));
        let mut assigned: Vec<(usize, CtfRole)> = Vec::with_capacity(free_actors.len());
        let mut counts = [0usize; 4];
        // Pass 1: preserve existing stored roles uncapped (`0x10093ea0:215-273`).
        for &r in &order {
            let slot = role_slot(r);
            for a in &free_actors {
                if assigned.iter().any(|(id, _)| *id == a.id) {
                    continue;
                }
                if roles.get(&(team_key, a.id)) == Some(&r) {
                    assigned.push((a.id, r));
                    counts[slot] += 1;
                }
            }
        }
        // Pass 2: assign remaining unassigned actors in priority order up to role ceilings.
        let own_base = self.bases[own];
        let dist_sq_base = |p: [f32; 3]| {
            (p[0] - own_base[0]).powi(2) + (p[1] - own_base[1]).powi(2) + (p[2] - own_base[2]).powi(2)
        };
        for &r in &order {
            let slot = role_slot(r);
            let mut unassigned: Vec<Actor> = free_actors
                .iter()
                .copied()
                .filter(|a| !assigned.iter().any(|(id, _)| *id == a.id))
                .collect();
            // Intentional Pass 2 tie-breaker: place a human teammate closest to own stand into
            // `BaseDefender` first; Pass 1 then keeps it sticky without any radius check.
            if !crate::engine::bot_logic::legacy_og_bugs_enabled() {
                if r == CtfRole::BaseDefender {
                    unassigned.sort_by_key(|a| {
                        let is_closest_human = a.id == 0
                            && free_actors.iter().all(|o| o.id == 0 || dist_sq_base(a.position) <= dist_sq_base(o.position));
                        !is_closest_human
                    });
                } else if r == CtfRole::Carrier && order.contains(&CtfRole::BaseDefender) {
                    unassigned.sort_by_key(|a| {
                        let is_closest_human = a.id == 0
                            && free_actors.iter().all(|o| o.id == 0 || dist_sq_base(a.position) <= dist_sq_base(o.position));
                        is_closest_human
                    });
                }
            }
            for a in unassigned {
                if counts[slot] >= caps[slot] {
                    break;
                }
                assigned.push((a.id, r));
                counts[slot] += 1;
            }
        }
        // Overflow fallback if all ceilings are saturated.
        let mut overflow_idx = 0usize;
        for a in &free_actors {
            if !assigned.iter().any(|(id, _)| *id == a.id) {
                assigned.push((a.id, order[overflow_idx % order.len()]));
                overflow_idx += 1;
            }
        }
        for &(id, r) in &assigned {
            roles.insert((team_key, id), r);
        }
        assigned
            .iter()
            .find(|(id, _)| *id == actor.id)
            .map(|(_, r)| *r)
            .unwrap_or(order[pos % order.len()])
    }

    /// Role-aware CTF goal selection matching OG `CTF_Commander_Think` (`0x10093ea0`).
    pub fn goal_for_team(&self, actors: &[Actor], actor: Actor) -> [f32; 3] {
        if self.assault {
            return self.goal(actor);
        }
        let own = actor.team.index();
        let enemy = actor.team.enemy().index();
        if matches!(self.flags[enemy], FlagState::Carried { actor: id, .. } if id == actor.id) {
            return self.bases[own];
        }
        match self.assign_role(actors, actor) {
            CtfRole::Carrier => self.position(actor.team.enemy()),
            CtfRole::BaseDefender => self.bases[own],
            CtfRole::CarrierDefender => {
                if let FlagState::Carried { last_position, .. } = self.flags[enemy] {
                    last_position
                } else {
                    self.position(actor.team.enemy())
                }
            }
            CtfRole::FlagReturn => {
                if matches!(self.flags[own], FlagState::Home) {
                    self.position(actor.team.enemy())
                } else {
                    self.position(actor.team)
                }
            }
        }
    }

    /// Goal selection is intentionally simple; collision-aware navigation is
    /// provided by the native bot movement, not the original AI graph.
    pub fn goal(&self, actor: Actor) -> [f32; 3] {
        if self.assault {
            return match actor.team {
                Team::Blue => {
                    if matches!(self.flags[1], FlagState::Carried { actor: id, .. } if id == actor.id) {
                        self.bases[0]
                    } else {
                        self.position(Team::Red)
                    }
                }
                Team::Red => self.position(Team::Red),
            };
        }
        let enemy = actor.team.enemy().index();
        if matches!(self.flags[enemy], FlagState::Carried { actor: id, .. } if id == actor.id) {
            self.bases[actor.team.index()]
        } else if matches!(self.flags[actor.team.index()], FlagState::Dropped { .. }) {
            self.position(actor.team)
        } else {
            self.position(actor.team.enemy())
        }
    }

    pub fn step(&mut self, actors: &[Actor], dt: f32) -> Vec<CtfAudioEvent> {
        let mut events = Vec::new();
        if !dt.is_finite() || dt <= 0.0 { return events; }
        for (i, flag) in self.flags.iter_mut().enumerate() {
            *flag = match *flag {
                FlagState::Carried { actor, deaths, last_position } => {
                    match actors.iter().find(|a| a.id == actor) {
                        Some(a) if a.alive && a.deaths == deaths =>
                            FlagState::Carried { actor, deaths, last_position: a.position },
                        _ => FlagState::Dropped { position: last_position, remaining: 30.0 },
                    }
                }
                FlagState::Dropped { position, remaining } if remaining > dt =>
                    FlagState::Dropped { position, remaining: remaining - dt },
                FlagState::Dropped { .. } => {
                    events.push(CtfAudioEvent::FlagReturned(if i == 0 { Team::Blue } else { Team::Red }));
                    FlagState::Home
                }
                state => state,
            };
        }
        for actor in actors.iter().filter(|a| a.alive) {
            let own = actor.team.index();
            let enemy = actor.team.enemy().index();
            if let FlagState::Dropped { position, .. } = self.flags[own] {
                if near(actor.position, position) {
                    self.flags[own] = FlagState::Home;
                    events.push(CtfAudioEvent::FlagReturned(actor.team));
                }
            }
            if self.assault && actor.team == Team::Red {
                continue;
            }
            let enemy_position = self.position(actor.team.enemy());
            if !matches!(self.flags[enemy], FlagState::Carried { .. }) && near(actor.position, enemy_position) {
                self.flags[enemy] = FlagState::Carried { actor: actor.id, deaths: actor.deaths, last_position: actor.position };
                events.push(CtfAudioEvent::FlagTaken);
            }
            if self.flags[own] == FlagState::Home && near(actor.position, self.bases[own])
                && matches!(self.flags[enemy], FlagState::Carried { actor: id, .. } if id == actor.id)
            {
                self.flags[enemy] = FlagState::Home;
                let pts = if self.assault { 25 } else { 1 };
                self.captures[own] = self.captures[own].saturating_add(pts);
                let score = self.personal_captures.entry(actor.id).or_default();
                *score = score.saturating_add(1);
                events.push(CtfAudioEvent::FlagCaptured(actor.team));
            }
        }
        if let Some(event) = self.delayed_lead.step(self.captures, dt) {
            events.push(event);
        }
        events
    }
}

/// CTF and Domination announce a lead or tie after it holds for two seconds.
#[derive(Clone, Debug, Default)]
pub struct DelayedLead {
    announced_leader: Option<Team>,
    pending_leader: Option<(Option<Team>, f32)>,
}

impl DelayedLead {
    pub fn step(&mut self, scores: [i32; 2], dt: f32) -> Option<CtfAudioEvent> {
        let leader = match scores[0].cmp(&scores[1]) {
            std::cmp::Ordering::Greater => Some(Team::Blue),
            std::cmp::Ordering::Less => Some(Team::Red),
            std::cmp::Ordering::Equal => None,
        };
        if leader == self.announced_leader {
            self.pending_leader = None;
        } else {
            match self.pending_leader {
                Some((pending, remaining)) if pending == leader && remaining <= dt => {
                    self.announced_leader = leader;
                    self.pending_leader = None;
                    return Some(CtfAudioEvent::Lead(leader));
                }
                Some((pending, remaining)) if pending == leader => {
                    self.pending_leader = Some((leader, remaining - dt));
                }
                _ => self.pending_leader = Some((leader, 2.0)),
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn actor(id: usize, team: Team, x: f32) -> Actor {
        Actor { id, team, position: [x, 0.0, 0.0], alive: true, deaths: 0 }
    }

    #[test]
    fn deathmatch_warning_distinguishes_player_and_bots() {
        let mut audio = DeathmatchScoreAudio::default();
        assert!(audio.step(9, [0].into_iter(), Some(10), 0.1).is_empty());
        assert!(audio.step(8, [0].into_iter(), Some(10), 5.0).is_empty());
        assert!(audio.step(9, [0].into_iter(), Some(10), 0.1).is_empty());
        assert_eq!(audio.step(9, [9, 9].into_iter(), Some(10), 2.0), vec!["coment/1frag.wav"]);
        assert_eq!(audio.step(9, [9].into_iter(), Some(10), 0.01), vec!["coment/1frag.wav"]);
        assert!(audio.step(9, [10].into_iter(), Some(10), 3.0).is_empty());

        let mut fresh = DeathmatchScoreAudio::default();
        assert!(fresh.step(9, [9].into_iter(), None, 1.0).is_empty());
        assert!(fresh.step(9, [9].into_iter(), Some(10), f32::NAN).is_empty());
        assert_eq!(fresh.step(0, [10].into_iter(), Some(10), 0.1), vec!["coment/1frag.wav"]);
    }
    #[test]
    fn pickup_capture_drop_return_and_timeout() {
        let mut game = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        let mut blue = actor(0, Team::Blue, 300.0);
        game.step(&[blue], 0.1);
        assert!(matches!(game.flags[1], FlagState::Carried { actor: 0, .. }));
        blue.position[0] = 0.0;
        game.step(&[blue], 0.1);
        assert_eq!(game.captures, [1, 0]);
        assert_eq!(game.personal_captures.get(&0), Some(&1));
        assert_eq!(game.flags[1], FlagState::Home);
        blue.position[0] = 300.0;
        game.step(&[blue], 0.1);
        blue.position[0] = 150.0;
        game.step(&[blue], 0.1);
        blue.deaths = 1;
        blue.position[0] = 0.0;
        game.step(&[blue], 0.1);
        assert!(matches!(game.flags[1], FlagState::Dropped { position, .. } if position[0] == 150.0));
        let red = actor(1, Team::Red, 150.0);
        game.step(&[blue, red], 0.1);
        assert_eq!(game.flags[1], FlagState::Home);
        blue.position[0] = 300.0;
        game.step(&[blue], 0.1);
        blue.deaths += 1;
        blue.position[0] = 0.0;
        game.step(&[blue], 0.1);
        game.step(&[], 31.0);
        assert_eq!(game.flags[1], FlagState::Home);
    }

    #[test]
    fn cannot_capture_when_own_flag_is_away() {
        let mut game = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        let mut red = actor(1, Team::Red, 0.0);
        let mut blue = actor(0, Team::Blue, 300.0);
        game.step(&[red, blue], 0.1);
        blue.position[0] = 0.0;
        red.position[0] = 150.0;
        game.step(&[blue, red], 0.1);
        assert_eq!(game.captures, [0, 0]);
    }

    #[test]
    fn audio_events_follow_actions_and_delayed_score_transitions() {
        use CtfAudioEvent::*;
        let mut game = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        let mut blue = actor(0, Team::Blue, 300.0);
        assert_eq!(game.step(&[blue], 0.1), vec![FlagTaken]);
        assert!(game.step(&[blue], 0.1).is_empty());
        blue.position[0] = 0.0;
        assert_eq!(game.step(&[blue], 0.1), vec![FlagCaptured(Team::Blue)]);
        assert!(game.step(&[], 1.0).is_empty());
        assert_eq!(game.step(&[], 1.0), vec![Lead(Some(Team::Blue))]);
        assert!(game.step(&[], 1.0).is_empty());
        game.captures = [1, 1];
        assert!(game.step(&[], 0.1).is_empty());
        assert_eq!(game.step(&[], 2.0), vec![Lead(None)]);
        game.captures = [1, 2];
        game.step(&[], 0.1);
        game.captures = [1, 1];
        assert!(game.step(&[], 3.0).is_empty());
        game.captures = [1, 2];
        game.step(&[], 0.1);
        assert_eq!(game.step(&[], 2.0), vec![Lead(Some(Team::Red))]);
        assert_eq!(FlagCaptured(Team::Blue).sound(Team::Blue), "coment/wecapflag.wav");
        assert_eq!(FlagCaptured(Team::Red).sound(Team::Blue), "coment/redcap.wav");
        assert_eq!(FlagReturned(Team::Blue).sound(Team::Blue), "coment/weretflag.wav");
        assert_eq!(FlagTaken.sound(Team::Red), "teamplay/flagtake.wav");
    }

    #[test]
    fn audio_preserves_multiple_pickups_and_touch_return() {
        use CtfAudioEvent::*;
        let mut game = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        let mut blue = actor(0, Team::Blue, 300.0);
        let red = actor(1, Team::Red, 0.0);
        assert_eq!(game.step(&[blue, red], 0.1), vec![FlagTaken, FlagTaken]);
        blue.position[0] = 150.0;
        game.step(&[blue, red], 0.1);
        blue.deaths += 1;
        blue.position[0] = 300.0;
        let red = actor(1, Team::Red, 150.0);
        assert_eq!(game.step(&[blue, red], 0.1), vec![FlagReturned(Team::Red)]);
        assert_eq!(FlagReturned(Team::Red).sound(Team::Blue), "coment/redretflag.wav");
        assert!(game.step(&[], f32::NAN).is_empty());
    }

    #[test]
    fn team_score_audio_leads_and_limit_warnings() {
        let mut audio = TeamScoreAudio::default();
        assert!(audio.step([0, 0], Some(3), false, 0.1).is_empty());
        assert_eq!(audio.step([1, 0], Some(3), false, 0.1), vec!["coment/blueleads.wav"]);
        assert_eq!(audio.step([1, 1], Some(3), false, 0.1), vec!["coment/nowin.wav"]);
        assert_eq!(audio.step([1, 2], Some(3), false, 0.1), vec!["coment/redleads.wav"]);
        assert!(audio.step([1, 2], Some(3), false, 1.0).is_empty());
        assert_eq!(audio.step([1, 2], Some(3), false, 1.0), vec!["coment/1frag.wav"]);
        assert!(audio.step([1, 2], Some(3), false, 3.0).is_empty());
        let mut ctf = TeamScoreAudio::default();
        assert!(ctf.step([2, 0], Some(3), true, 0.1).is_empty());
        assert!(ctf.step([1, 0], Some(3), true, 3.0).is_empty());
        assert!(ctf.step([2, 0], Some(3), true, 0.1).is_empty());
        assert_eq!(ctf.step([2, 0], Some(3), true, 2.0), vec!["coment/1flag.wav"]);
        assert!(ctf.step([0, 0], None, true, 100.0).is_empty());
    }

    #[test]
    fn dropped_flag_timeout_emits_return_announcement() {
        let mut game = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        let blue = actor(0, Team::Blue, 300.0);
        game.step(&[blue], 0.1);
        game.step(&[], 0.1);
        assert_eq!(game.step(&[], 30.0), vec![CtfAudioEvent::FlagReturned(Team::Red)]);
        assert!(game.step(&[], 1.0).is_empty());
    }

    #[test]
    fn assault_mode_allows_blue_capture_for_25_points_and_blocks_red_pickup() {
        let mut game = CtfMatch::new_assault([0.0; 3], [300.0, 0.0, 0.0]);
        let red_at_blue = actor(1, Team::Red, 0.0);
        assert!(game.step(&[red_at_blue], 0.1).is_empty());
        assert_eq!(game.flags[0], FlagState::Home);
        assert_eq!(game.assign_role(&[red_at_blue], red_at_blue), CtfRole::BaseDefender);

        let mut blue = actor(0, Team::Blue, 300.0);
        let blue_escort = actor(2, Team::Blue, 250.0);
        assert_eq!(game.step(&[blue], 0.1), vec![CtfAudioEvent::FlagTaken]);
        assert_eq!(game.goal(blue), [0.0; 3]);
        assert_eq!(game.assign_role(&[blue, blue_escort, red_at_blue], blue), CtfRole::Carrier);
        assert_eq!(game.assign_role(&[blue, blue_escort, red_at_blue], blue_escort), CtfRole::CarrierDefender);
        assert_eq!(game.assign_role(&[blue, blue_escort, red_at_blue], red_at_blue), CtfRole::FlagReturn);

        blue.position[0] = 0.0;
        assert_eq!(game.step(&[blue], 0.1), vec![CtfAudioEvent::FlagCaptured(Team::Blue)]);
        assert_eq!(game.captures, [25, 0]);

        // Assault Commander (`0x1009cf00`): quotas and stickiness.
        let mut ag = CtfMatch::new_assault([0.0; 3], [300.0, 0.0, 0.0]);
        let r1 = actor(1, Team::Red, 10.0);
        let r2 = actor(2, Team::Red, 20.0);
        let r3 = actor(3, Team::Red, 30.0);
        let r4 = actor(4, Team::Red, 40.0);
        let b1 = actor(5, Team::Blue, 10.0);
        let b2 = actor(6, Team::Blue, 20.0);
        let b3 = actor(7, Team::Blue, 30.0);
        // Blue Home: ceil(3*0.1)=1 Carrier + ceil(3*0.9)=3 CarrierDefender.
        let blues = [b1, b2, b3];
        assert_eq!(ag.assign_role(&blues, b1), CtfRole::Carrier);
        assert_eq!(ag.assign_role(&blues, b2), CtfRole::CarrierDefender);
        assert_eq!(ag.assign_role(&blues, b3), CtfRole::CarrierDefender);
        // Blue Dropped: all CarrierDefender (cap2 == 0 overrides stickiness).
        ag.flags[1] = FlagState::Dropped { position: [150.0, 0.0, 0.0], remaining: 10.0 };
        assert_eq!(ag.assign_role(&blues, b1), CtfRole::CarrierDefender);
        assert_eq!(ag.assign_role(&blues, b2), CtfRole::CarrierDefender);
        // Red Away N=3: all FlagReturn; N=4: 3 FlagReturn + 1 BaseDefender.
        let reds3 = [r1, r2, r3];
        assert_eq!(ag.assign_role(&reds3, r1), CtfRole::FlagReturn);
        assert_eq!(ag.assign_role(&reds3, r2), CtfRole::FlagReturn);
        assert_eq!(ag.assign_role(&reds3, r3), CtfRole::FlagReturn);
        let reds4 = [r1, r2, r3, r4];
        let mut ag4 = CtfMatch::new_assault([0.0; 3], [300.0, 0.0, 0.0]);
        ag4.flags[1] = FlagState::Dropped { position: [150.0, 0.0, 0.0], remaining: 10.0 };
        let r_roles: Vec<_> = reds4.iter().map(|&a| ag4.assign_role(&reds4, a)).collect();
        assert_eq!(r_roles.iter().filter(|&&r| r == CtfRole::FlagReturn).count(), 3);
        assert_eq!(r_roles.iter().filter(|&&r| r == CtfRole::BaseDefender).count(), 1);
    }

    #[test]
    fn ctf_commander_assigns_roles_matching_og_priority_table() {
        let mut game = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        let b1 = actor(1, Team::Blue, 10.0);
        let b2 = actor(2, Team::Blue, 20.0);
        let r1 = actor(3, Team::Red, 290.0);
        let actors = [b1, b2, r1];

        // State 1 (neither flag carried): Commander is b2 (id=2), C_MyTeam = [b2, b1]
        // -> [Carrier, BaseDefender, ...] assigns b2=Carrier, b1=BaseDefender.
        assert_eq!(game.assign_role(&actors, b2), CtfRole::Carrier);
        assert_eq!(game.assign_role(&actors, b1), CtfRole::BaseDefender);
        assert_eq!(game.goal_for_team(&actors, b2), [300.0, 0.0, 0.0]);
        assert_eq!(game.goal_for_team(&actors, b1), [0.0; 3]);

        // Human teammate (`id == 0`) starting in base takes `BaseDefender` and stays sticky via
        // Pass 1 (`CTF_TeamInfo` `0x100c83b0`). With State 1 `CarrierDefender`/`FlagReturn` no
        // longer filtered (`0x10093ea0`), N=3 caps are [1, 1, 2, 1] -> b2=Carrier, b1=CarrierDefender.
        let game_h = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        let human_in_base = actor(0, Team::Blue, 5.0);
        let with_human = [human_in_base, b1, b2, r1];
        assert_eq!(game_h.assign_role(&with_human, human_in_base), CtfRole::BaseDefender);
        assert_eq!(game_h.assign_role(&with_human, b2), CtfRole::Carrier);
        assert_eq!(game_h.assign_role(&with_human, b1), CtfRole::CarrierDefender);
        // Move human far past b1/b2 — roles stay sticky (no flapping).
        let human_moved = actor(0, Team::Blue, 250.0);
        let moved = [human_moved, b1, b2, r1];
        assert_eq!(game_h.assign_role(&moved, human_moved), CtfRole::BaseDefender);
        assert_eq!(game_h.assign_role(&moved, b2), CtfRole::Carrier);
        assert_eq!(game_h.assign_role(&moved, b1), CtfRole::CarrierDefender);

        // State 2 (enemy flag carried by b1, own flag at home): b1 forced Carrier, b2 BaseDefender.
        let mut b1_carry = b1;
        b1_carry.position[0] = 300.0;
        game.step(&[b1_carry, b2, r1], 0.1);
        b1_carry.position[0] = 150.0;
        game.step(&[b1_carry, b2, r1], 0.1);
        let actors = [b1_carry, b2, r1];
        assert_eq!(game.assign_role(&actors, b1_carry), CtfRole::Carrier);
        assert_eq!(game.goal_for_team(&actors, b1_carry), [0.0; 3]);
        assert_eq!(game.assign_role(&actors, b2), CtfRole::BaseDefender);

        // State 3 (own flag dropped): first free teammate returns it.
        // Park b1_carry away from the drop point (120.0) so it does not auto-return.
        b1_carry.position[0] = 200.0;
        let mut r1_take = r1;
        r1_take.position[0] = 0.0;
        game.step(&[b1_carry, b2, r1_take], 0.1);
        r1_take.position[0] = 120.0;
        game.step(&[b1_carry, b2, r1_take], 0.1);
        r1_take.alive = false;
        r1_take.deaths += 1;
        game.step(&[b1_carry, b2, r1_take], 0.1);
        assert!(matches!(game.flags[0], FlagState::Dropped { .. }));
        let actors = [b1_carry, b2, r1_take];
        assert_eq!(game.assign_role(&actors, b2), CtfRole::FlagReturn);
        assert_eq!(game.goal_for_team(&actors, b2), [120.0, 0.0, 0.0]);

        // Ratio ceilings (`ceil(free_bots * ratio)`): 2 bots, Carrier cap = ceil(2 * 0.6) = 2 -> both Carrier.
        let fresh = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        let pair = [b1, b2];
        assert_eq!(fresh.assign_role_with_ratios(&pair, b1, Some([0.6, 0.4, 0.0, 0.0])), CtfRole::Carrier);
        assert_eq!(fresh.assign_role_with_ratios(&pair, b2, Some([0.6, 0.4, 0.0, 0.0])), CtfRole::Carrier);
        // Pass 1 is uncapped (`0x10093ea0`): reusing `fresh` keeps both sticky as Carrier.
        assert_eq!(fresh.assign_role_with_ratios(&pair, b1, Some([0.4, 0.6, 0.0, 0.0])), CtfRole::Carrier);
        assert_eq!(fresh.assign_role_with_ratios(&pair, b2, Some([0.4, 0.6, 0.0, 0.0])), CtfRole::Carrier);
        // Fresh match with Carrier cap = ceil(2 * 0.4) = 1 -> Commander b2 Carrier, b1 BaseDefender.
        let fresh2 = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        assert_eq!(fresh2.assign_role_with_ratios(&pair, b2, Some([0.4, 0.6, 0.0, 0.0])), CtfRole::Carrier);
        assert_eq!(fresh2.assign_role_with_ratios(&pair, b1, Some([0.4, 0.6, 0.0, 0.0])), CtfRole::BaseDefender);

        // Exact OG 4-free-bot distribution in State 2 (b1 carries enemy flag, own flag home):
        // ratios = [0.10, 0.20, 0.65, 0.15] -> ceil(4*0.20)=1 BaseDef (Commander b5), ceil(4*0.65)=3 CarrierDef.
        let mut s2 = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        let b3 = actor(4, Team::Blue, 30.0);
        let b4 = actor(5, Team::Blue, 40.0);
        let b5 = actor(6, Team::Blue, 50.0);
        let mut carrier = b1;
        carrier.position[0] = 300.0;
        s2.step(&[carrier, b2, b3, b4, b5], 0.1);
        carrier.position[0] = 150.0;
        s2.step(&[carrier, b2, b3, b4, b5], 0.1);
        let squad = [carrier, b2, b3, b4, b5];
        assert_eq!(s2.assign_role(&squad, carrier), CtfRole::Carrier);
        assert_eq!(s2.assign_role(&squad, b5), CtfRole::BaseDefender);
        assert_eq!(s2.assign_role(&squad, b4), CtfRole::CarrierDefender);
        assert_eq!(s2.assign_role(&squad, b3), CtfRole::CarrierDefender);
        assert_eq!(s2.assign_role(&squad, b2), CtfRole::CarrierDefender);
    }

    #[test]
    fn ctf_roles_remain_sticky_while_teammate_respawns() {
        let mut game = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        let b1 = actor(1, Team::Blue, 10.0);
        let mut b2 = actor(2, Team::Blue, 20.0);
        let mut r1 = actor(3, Team::Red, 290.0);

        // Initial assignment: Commander b2 = Carrier, b1 = BaseDefender.
        assert_eq!(game.assign_role(&[b1, b2, r1], b2), CtfRole::Carrier);
        assert_eq!(game.assign_role(&[b1, b2, r1], b1), CtfRole::BaseDefender);

        // While b2 dies and waits to respawn, b2 retains its team slot and b1 stays BaseDefender
        // (`FindNearestTeamItemEntity` `0x10092b10` does not filter dead teammates out).
        b2.alive = false;
        b2.deaths += 1;
        assert_eq!(game.assign_role(&[b1, b2, r1], b1), CtfRole::BaseDefender);
        assert_eq!(game.assign_role(&[b1, b2, r1], b2), CtfRole::Carrier);

        // With uncapped Pass 1 (`0x10093ea0`), stored roles remain sticky while own flag is dropped.
        r1.position[0] = 0.0;
        game.step(&[b1, b2, r1], 0.1);
        r1.position[0] = 120.0;
        game.step(&[b1, b2, r1], 0.1);
        r1.alive = false;
        r1.deaths += 1;
        game.step(&[b1, b2, r1], 0.1);
        assert!(matches!(game.flags[0], FlagState::Dropped { .. }));
        assert_eq!(game.assign_role(&[b1, b2, r1], b1), CtfRole::BaseDefender);
        // On a fresh match in State 3 (own Dropped, enemy Home, `0x10092f70`/`0x10093ea0`),
        // order = [FlagReturn, Carrier, BaseDefender, CarrierDefender] -> Commander b2 FlagReturn, b1 Carrier.
        let mut fresh_drop = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        fresh_drop.flags[0] = FlagState::Dropped { position: [120.0, 0.0, 0.0], remaining: 10.0 };
        assert_eq!(fresh_drop.assign_role(&[b1, b2, r1], b2), CtfRole::FlagReturn);
        assert_eq!(fresh_drop.assign_role(&[b1, b2, r1], b1), CtfRole::Carrier);

        // Once b2 respawns and the flag is back home, both keep their sticky roles.
        b2.alive = true;
        game.flags[0] = FlagState::Home;
        assert_eq!(game.assign_role(&[b1, b2, r1], b2), CtfRole::Carrier);
        assert_eq!(game.assign_role(&[b1, b2, r1], b1), CtfRole::BaseDefender);
    }

    #[test]
    fn legacy_og_bugs_disables_ctf_human_base_defender_tie_breaker() {
        let human_in_base = actor(0, Team::Blue, 5.0);
        let b1 = actor(1, Team::Blue, 100.0);
        let b2 = actor(2, Team::Blue, 200.0);
        let r1 = actor(3, Team::Red, 290.0);
        let actors = [human_in_base, b1, b2, r1];

        let fixed = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        assert_eq!(fixed.assign_role(&actors, human_in_base), CtfRole::BaseDefender);

        let _g = crate::engine::bot_logic::ScopedLegacyOgBugs::enter(true);
        let legacy = CtfMatch::new([0.0; 3], [300.0, 0.0, 0.0]);
        // Commander b2 (d=0) is Carrier, b1 (d=100) is BaseDefender, human (d=195) is CarrierDefender.
        assert_eq!(legacy.assign_role(&actors, b2), CtfRole::Carrier);
        assert_eq!(legacy.assign_role(&actors, b1), CtfRole::BaseDefender);
        assert_eq!(legacy.assign_role(&actors, human_in_base), CtfRole::CarrierDefender);
    }

    #[test]
    fn ctf_commander_is_highest_bot_id_and_orders_c_my_team_by_distance() {
        // 2v2: KC (id=1), LR300 (id=2) -> LR300 is Commander (Carrier), KC is BaseDefender.
        let kc = actor(1, Team::Blue, 0.0);
        let lr300 = actor(2, Team::Blue, 100.0);
        let game = CtfMatch::new([0.0; 3], [500.0, 0.0, 0.0]);
        assert_eq!(game.assign_role(&[kc, lr300], lr300), CtfRole::Carrier);
        assert_eq!(game.assign_role(&[kc, lr300], kc), CtfRole::BaseDefender);

        // Bot Z delta is doubled (dz * 2.0) per FindNearestTeamItemEntity (0x10092b10):
        // bot_z at dz=60 -> (2*60)^2 = 14400 > bot_xy at dx=100 -> 100^2 = 10000,
        // even though Euclidean 60 < 100.
        let cmd = Actor { id: 3, team: Team::Blue, position: [0.0, 0.0, 0.0], alive: true, deaths: 0 };
        let bot_xy = Actor { id: 2, team: Team::Blue, position: [100.0, 0.0, 0.0], alive: true, deaths: 0 };
        let bot_z = Actor { id: 1, team: Team::Blue, position: [0.0, 0.0, 60.0], alive: true, deaths: 0 };
        let game_z = CtfMatch::new([0.0; 3], [500.0, 0.0, 0.0]);
        // State 1 caps for N=3: [1, 1, 2, 1] -> cmd=Carrier, bot_xy=BaseDefender, bot_z=CarrierDefender.
        let squad = [cmd, bot_xy, bot_z];
        assert_eq!(game_z.assign_role(&squad, cmd), CtfRole::Carrier);
        assert_eq!(game_z.assign_role(&squad, bot_xy), CtfRole::BaseDefender);
        assert_eq!(game_z.assign_role(&squad, bot_z), CtfRole::CarrierDefender);
    }
}
