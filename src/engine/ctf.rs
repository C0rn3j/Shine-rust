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

#[derive(Clone, Debug)]
pub struct CtfMatch {
    pub bases: [[f32; 3]; 2],
    pub flags: [FlagState; 2],
    pub captures: [i32; 2],
    pub personal_captures: std::collections::BTreeMap<usize, i32>,
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= 48.0 && (a[2] - b[2]).abs() <= 80.0
}

impl CtfMatch {
    pub fn new(blue: [f32; 3], red: [f32; 3]) -> Self {
        Self { bases: [blue, red], flags: [FlagState::Home; 2], captures: [0; 2], personal_captures: Default::default() }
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

    pub fn step(&mut self, actors: &[Actor], dt: f32) {
        if !dt.is_finite() || dt <= 0.0 { return; }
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
                if near(actor.position, position) { self.flags[own] = FlagState::Home; }
            }
            let enemy_position = self.position(actor.team.enemy());
            if !matches!(self.flags[enemy], FlagState::Carried { .. }) && near(actor.position, enemy_position) {
                self.flags[enemy] = FlagState::Carried { actor: actor.id, deaths: actor.deaths, last_position: actor.position };
            }
            if self.flags[own] == FlagState::Home && near(actor.position, self.bases[own])
                && matches!(self.flags[enemy], FlagState::Carried { actor: id, .. } if id == actor.id)
            {
                self.flags[enemy] = FlagState::Home;
                self.captures[own] = self.captures[own].saturating_add(1);
                let score = self.personal_captures.entry(actor.id).or_default();
                *score = score.saturating_add(1);
            }
        }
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
}
