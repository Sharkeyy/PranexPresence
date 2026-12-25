use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Location {
    // The label may be a sector or a city. The minimap only supplies a map.
    pub area: Option<String>,
    pub map: String,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.area {
            Some(area) => write!(f, "{area} — {}", self.map),
            None => f.write_str(&self.map),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Member {
    pub name: String,
    pub level: u8,
}

impl fmt::Display for Member {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Lv. {}", self.name, self.level)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Party {
    pub size: Option<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Victory,
    Defeat,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum Battle {
    #[default]
    Unknown,
    Idle,
    Active {
        enemy: Option<String>,
        coop: Option<u8>,
    },
    Finished(Outcome),
}

#[derive(Debug, Eq, PartialEq)]
pub enum Event {
    MapLoaded(Location),
    TeamSnapshot(Vec<Member>),
    TeamChanged,
    PartyActive,
    PartySize(u8),
    PartyLeft,
    BattleStarted,
    CoopBattle(u8),
    Enemy(Option<String>),
    ArenaLoaded,
    BattleEnded(Outcome),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GameState {
    pub location: Option<Location>,
    pub team: Vec<Member>,
    pub party: Option<Party>,
    pub battle: Battle,
}

impl GameState {
    /// Returns true only for a visible change, including the first confirmed result.
    pub fn apply(&mut self, event: Event) -> bool {
        let before = self.clone();
        match event {
            Event::MapLoaded(location) => {
                if location.area.is_none()
                    && self
                        .location
                        .as_ref()
                        .is_some_and(|old| old.map == location.map)
                {
                    return false;
                }
                self.location = Some(location);
                self.battle = Battle::Idle;
            }
            Event::TeamSnapshot(team) => self.team = team,
            // A menu change has names but no reliable levels.
            Event::TeamChanged => self.team.clear(),
            Event::PartyActive => {
                if self.party.is_none() {
                    self.party = Some(Party { size: None });
                }
            }
            Event::PartySize(size) => {
                self.party = Some(Party { size: Some(size) });
            }
            Event::PartyLeft => self.party = None,
            Event::BattleStarted => {
                self.battle = Battle::Active {
                    enemy: None,
                    coop: None,
                };
            }
            Event::CoopBattle(players) => {
                let enemy = match &self.battle {
                    Battle::Active { enemy, .. } => enemy.clone(),
                    _ => None,
                };
                self.battle = Battle::Active {
                    enemy,
                    coop: Some(players),
                };
                let size = self
                    .party
                    .and_then(|party| party.size)
                    .map_or(players, |existing| existing.max(players));
                self.party = Some(Party { size: Some(size) });
            }
            Event::Enemy(enemy) => {
                let coop = match &self.battle {
                    Battle::Active { coop, .. } => *coop,
                    _ => None,
                };
                self.battle = Battle::Active { enemy, coop };
            }
            Event::ArenaLoaded => {
                // In the observed order the arena follows the enemy.
                if !matches!(self.battle, Battle::Active { .. }) {
                    self.battle = Battle::Active {
                        enemy: None,
                        coop: None,
                    };
                }
            }
            Event::BattleEnded(outcome) => self.battle = Battle::Finished(outcome),
        }
        *self != before
    }
}
