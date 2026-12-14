//! Native CTF preview. Touch radius, dropped-flag timeout, and bot navigation
//! are approximations; this is not the original game's event implementation.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Team { Blue, Red }
impl Team {
    fn index(self) -> usize { match self { Self::Blue => 0, Self::Red => 1 } }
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

#[derive(Clone, Debug)]
pub struct CtfMatch {
    pub bases: [[f32; 3]; 2],
    pub flags: [FlagState; 2],
    pub captures: [i32; 2],
    pub personal_captures: std::collections::BTreeMap<usize, i32>,
    announced_leader: Option<Team>,
    pending_leader: Option<(Option<Team>, f32)>,
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= 48.0 && (a[2] - b[2]).abs() <= 80.0
}

impl CtfMatch {
    pub fn new(blue: [f32; 3], red: [f32; 3]) -> Self {
        Self { bases: [blue, red], flags: [FlagState::Home; 2], captures: [0; 2], personal_captures: Default::default(), announced_leader: None, pending_leader: None }
    }

    pub fn position(&self, team: Team) -> [f32; 3] {
        let i = team.index();
        match self.flags[i] {
            FlagState::Home => self.bases[i],
            FlagState::Carried { last_position, .. } => last_position,
            FlagState::Dropped { position, .. } => position,
        }
    }

    /// Goal selection is intentionally simple; collision-aware navigation is
    /// provided by the native bot movement, not the original AI graph.
    pub fn goal(&self, actor: Actor) -> [f32; 3] {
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
        for i in 0..2 {
            self.flags[i] = match self.flags[i] {
                FlagState::Carried { actor, deaths, last_position } => {
                    match actors.iter().find(|a| a.id == actor) {
                        Some(a) if a.alive && a.deaths == deaths =>
                            FlagState::Carried { actor, deaths, last_position: a.position },
                        _ => FlagState::Dropped { position: last_position, remaining: 30.0 },
                    }
                }
                FlagState::Dropped { position, remaining } if remaining > dt =>
                    FlagState::Dropped { position, remaining: remaining - dt },
                FlagState::Dropped { .. } => FlagState::Home,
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
            let enemy_position = self.position(actor.team.enemy());
            if !matches!(self.flags[enemy], FlagState::Carried { .. }) && near(actor.position, enemy_position) {
                self.flags[enemy] = FlagState::Carried { actor: actor.id, deaths: actor.deaths, last_position: actor.position };
                events.push(CtfAudioEvent::FlagTaken);
            }
            if self.flags[own] == FlagState::Home && near(actor.position, self.bases[own])
                && matches!(self.flags[enemy], FlagState::Carried { actor: id, .. } if id == actor.id)
            {
                self.flags[enemy] = FlagState::Home;
                self.captures[own] = self.captures[own].saturating_add(1);
                let score = self.personal_captures.entry(actor.id).or_default();
                *score = score.saturating_add(1);
                events.push(CtfAudioEvent::FlagCaptured(actor.team));
            }
        }
        let leader = match self.captures[0].cmp(&self.captures[1]) {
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
                    events.push(CtfAudioEvent::Lead(leader));
                }
                Some((pending, remaining)) if pending == leader => {
                    self.pending_leader = Some((leader, remaining - dt));
                }
                _ => self.pending_leader = Some((leader, 2.0)),
            }
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn actor(id: usize, team: Team, x: f32) -> Actor {
        Actor { id, team, position: [x, 0.0, 0.0], alive: true, deaths: 0 }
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
}
