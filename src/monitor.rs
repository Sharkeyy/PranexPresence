use std::io;
use std::path::Path;
use std::time::Duration;

use crate::game::Session;
use crate::state::{Battle, GameState, Outcome};
use crate::watcher::{Status, Watcher};

pub struct Monitor {
    session: Option<Session>,
    watcher: Watcher,
    waiting: bool,
    verbose: bool,
}

impl Default for Monitor {
    fn default() -> Self {
        Self::new(true)
    }
}

impl Monitor {
    pub fn new(verbose: bool) -> Self {
        Self {
            session: None,
            watcher: Watcher::default(),
            waiting: false,
            verbose,
        }
    }

    pub fn state(&self) -> &GameState {
        self.watcher.state()
    }

    pub fn is_waiting(&self) -> bool {
        self.waiting
    }

    pub fn update(
        &mut self,
        current: Option<Session>,
        path: &Path,
        mut report: impl FnMut(&GameState, Duration),
    ) -> io::Result<()> {
        if self.session != current {
            if self.verbose && self.session.is_some() {
                println!("Spiel beendet. Spielzustand zurückgesetzt.");
            }
            *self = Self {
                session: current,
                verbose: self.verbose,
                ..Self::new(self.verbose)
            };
            if self.verbose && current.is_some() {
                println!("Spielclient erkannt.");
            }
        }
        let Some(session) = current else {
            return Ok(());
        };
        let status = self.watcher.poll(path, session.started, |state| {
            report(state, session.started.elapsed().unwrap_or_default());
        })?;
        if self.verbose && status == Status::Waiting && !self.waiting {
            println!("Warte auf die aktuelle Player.log …");
        }
        self.waiting = status == Status::Waiting;
        Ok(())
    }
}

pub fn describe(state: &GameState) -> String {
    let mut fields = Vec::new();
    if let Some(location) = &state.location {
        fields.push(match &location.area {
            Some(area) => format!("{area} — {}", location.map),
            None => location.map.clone(),
        });
    }
    match &state.battle {
        Battle::Unknown => {}
        Battle::Idle => fields.push("Kein Kampf".into()),
        Battle::Active {
            enemy: None,
            coop: Some(players),
        } => fields.push(format!("Im Co-op-Kampf ({players} Spieler)")),
        Battle::Active {
            enemy: Some(enemy),
            coop: Some(players),
        } => fields.push(format!("Co-op-Kampf gegen {enemy} ({players} Spieler)")),
        Battle::Active {
            enemy: None,
            coop: None,
        } => fields.push("Im Kampf".into()),
        Battle::Active {
            enemy: Some(enemy),
            coop: None,
        } => fields.push(format!("Kampf gegen {enemy}")),
        Battle::Finished(result) => fields.push(match result {
            Outcome::Victory => "Kampf beendet (Sieg)".into(),
            Outcome::Defeat => "Kampf beendet (Niederlage)".into(),
        }),
    }
    if let Some(party) = state.party {
        fields.push(match party.size {
            Some(size) => format!("Party ({size})"),
            None => "Party".into(),
        });
    }
    if !state.team.is_empty() {
        let members: Vec<_> = state
            .team
            .iter()
            .map(|member| format!("{} Lv. {}", member.name, member.level))
            .collect();
        fields.push(format!("Team (letzter Stand): {}", members.join(", ")));
    }
    if fields.is_empty() {
        return "Noch keine Spieldaten erkannt.".into();
    }
    fields.join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_changes_discard_previous_state_even_when_the_pid_is_reused() -> io::Result<()> {
        use std::{fs, time::UNIX_EPOCH};

        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Player.log");
        fs::write(&path, "[cartel] Area / Park\n[pelea] Arena: 0x02 (DEMO)\n")?;
        let first = Session {
            pid: 1,
            started: UNIX_EPOCH,
        };
        let mut monitor = Monitor::new(false);
        let mut observed = Vec::new();
        let mut report = |state: &GameState, _: Duration| observed.push(state.clone());
        monitor.update(None, &path, &mut report)?;
        monitor.update(Some(first), &path, &mut report)?;
        monitor.update(Some(first), &path, &mut report)?;
        monitor.update(None, &path, &mut report)?;
        assert!(monitor.session.is_none());
        monitor.update(Some(first), &path, &mut report)?;
        let next = Session {
            started: first.started + Duration::from_secs(1),
            ..first
        };
        monitor.update(Some(next), &path, &mut report)?;
        fs::write(&path, "[cartel] Area / Lake\n")?;
        monitor.update(Some(next), &path, &mut report)?;
        assert_eq!(observed.len(), 4);
        assert_eq!(observed[0], observed[1]);
        assert_eq!(observed[1], observed[2]);
        assert_eq!(observed[3].battle, Battle::Idle);
        Ok(())
    }
}
