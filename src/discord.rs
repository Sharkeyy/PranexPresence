mod rpc;
#[cfg(test)]
mod tests;

use std::fs::File;
use std::io;
use std::time::{Duration, Instant, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::config::DiscordConfig;
use crate::game::Session;
use crate::state::{Battle, GameState};

const UPDATE_INTERVAL: Duration = Duration::from_secs(5);
const RETRY_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum ConnectionStatus {
    #[default]
    Idle,
    Connected,
    Reconnecting(String),
}

pub fn check(config: &DiscordConfig) -> io::Result<()> {
    rpc::Client::connect(&config.application_id)?;
    println!(
        "Discord hat die Application ID {} akzeptiert. Kein Status gesetzt.",
        config.application_id
    );
    Ok(())
}

// Keep the Discord payload independent of debug output and raw log lines.
fn activity(config: &DiscordConfig, session: Session, state: &GameState) -> Value {
    let location = state
        .location
        .as_ref()
        .filter(|_| config.show_location)
        .map(|location| match &location.area {
            Some(area) => format!("{area} — {}", location.map),
            None => location.map.clone(),
        });
    let activity_name = config.activity_name();
    let (details, second) = match &state.battle {
        Battle::Active { enemy, coop } if config.show_battle => {
            let fight = match (config.show_party.then_some(*coop).flatten(), enemy) {
                (Some(_), Some(name)) => format!("Co-op Fighting {name}"),
                (Some(players), None) => format!("Co-op battle ({players} players)"),
                (None, Some(name)) => format!("Fighting {name}"),
                (None, None) => "In battle".into(),
            };
            (Some(fight), location)
        }
        _ => {
            // A finished fight immediately returns to the exploration view.
            let party = config.show_party.then_some(state.party).flatten().map(|p| {
                p.size.map_or_else(
                    || "In a Party".into(),
                    |size| format!("In a Party ({size})"),
                )
            });
            let team = (config.show_team && !state.team.is_empty()).then(|| {
                state
                    .team
                    .iter()
                    .map(|member| format!("{} Lv. {}", member.name, member.level))
                    .collect::<Vec<_>>()
                    .join(" | ")
            });
            let second = match (party, team) {
                (Some(party), Some(team)) => Some(format!("{party} · {team}")),
                (Some(party), None) => Some(party),
                (None, Some(team)) => Some(team),
                (None, None) => None,
            };
            let first = location.filter(|s| s.chars().count() >= 2).or_else(|| {
                // Only repeat the game name in details if the activity title is not overridden.
                activity_name
                    .is_none()
                    .then(|| "PranexWorld DW3 Online".into())
            });
            (first, second)
        }
    };
    let mut payload = json!({"type": 0});
    if let Some(name) = activity_name {
        payload["name"] = json!(field(name));
    }
    if let Some(text) = details.as_deref().filter(|s| s.chars().count() >= 2) {
        payload["details"] = json!(field(text));
    }
    if let Some(text) = second.as_deref().filter(|s| s.chars().count() >= 2) {
        payload["state"] = json!(field(text));
    }
    if config.show_elapsed
        && let Ok(start) = session.started.duration_since(UNIX_EPOCH)
    {
        // RPC SET_ACTIVITY uses Unix seconds, independent of the time of connection.
        payload["timestamps"] = json!({"start": start.as_secs()});
    }
    if let Some(key) = config.large_image_key() {
        payload["assets"]["large_image"] = json!(key);
        if config.uses_default_large_image() {
            payload["assets"]["large_text"] = json!("PranexWorld DW3 Online");
        }
    }
    if let Some(key) = config.small_image_key() {
        payload["assets"]["small_image"] = json!(key);
    }
    let mut buttons = Vec::new();
    if let Some(url) = &config.website_url {
        buttons.push(json!({"label": "Website", "url": url}));
    }
    if let Some(url) = &config.discord_url {
        buttons.push(json!({"label": "Discord", "url": url}));
    }
    if !buttons.is_empty() {
        payload["buttons"] = Value::Array(buttons);
    }
    payload
}

fn field(text: &str) -> &str {
    // Stay within 128 bytes without cutting through a multi-byte character.
    let mut end = text.len().min(128);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].trim_end()
}

pub struct Discord<P = File> {
    config: DiscordConfig,
    verbose: bool,
    session: Option<Session>,
    client: Option<rpc::Client<P>>,
    last_sent: Option<Value>,
    next_update: Option<Instant>,
    retry_at: Option<Instant>,
    status: ConnectionStatus,
}

impl Discord {
    pub fn new(config: DiscordConfig) -> Self {
        Self::with_config(config, true)
    }

    pub fn new_quiet(config: DiscordConfig) -> Self {
        Self::with_config(config, false)
    }

    pub fn update(&mut self, game: Option<(Session, &GameState)>) {
        self.tick(game, Instant::now(), rpc::Client::connect);
    }
}

impl<P: rpc::Pipe> Discord<P> {
    fn with_config(config: DiscordConfig, verbose: bool) -> Self {
        Self {
            config,
            verbose,
            session: None,
            client: None,
            last_sent: None,
            next_update: None,
            retry_at: None,
            status: ConnectionStatus::Idle,
        }
    }

    pub fn status(&self) -> &ConnectionStatus {
        &self.status
    }

    pub fn set_config(&mut self, config: DiscordConfig) {
        if self.config == config {
            return;
        }
        let app_changed = self.config.application_id != config.application_id;
        self.config = config;
        if app_changed {
            self.clear();
        } else {
            // Apply manual user setting changes immediately on the next tick.
            self.next_update = None;
            self.retry_at = None;
        }
    }

    fn tick(
        &mut self,
        game: Option<(Session, &GameState)>,
        now: Instant,
        connect: impl FnOnce(&str) -> io::Result<rpc::Client<P>>,
    ) {
        let session = game.map(|(session, _)| session);
        if self.session != session {
            self.clear();
            self.session = session;
        }
        let Some((session, state)) = game else { return };
        if self.retry_at.is_some_and(|at| now < at) {
            return;
        }

        let result = self.publish(session, state, now, connect);
        if let Err(error) = result {
            if self.verbose && self.retry_at.is_none() {
                eprintln!(
                    "Discord: {error} Automatischer Neuversuch alle {} s.",
                    RETRY_INTERVAL.as_secs()
                );
            }
            self.client = None;
            self.last_sent = None;
            self.retry_at = Some(now + RETRY_INTERVAL);
            self.status = ConnectionStatus::Reconnecting(error.to_string());
        } else {
            self.retry_at = None;
            self.status = ConnectionStatus::Connected;
        }
    }

    fn publish(
        &mut self,
        session: Session,
        state: &GameState,
        now: Instant,
        connect: impl FnOnce(&str) -> io::Result<rpc::Client<P>>,
    ) -> io::Result<()> {
        let client = match &mut self.client {
            Some(client) => {
                client.poll()?;
                client
            }
            None => self.client.insert(connect(&self.config.application_id)?),
        };
        if self.next_update.is_some_and(|at| now < at) {
            return Ok(());
        }
        let payload = activity(&self.config, session, state);
        if self.last_sent.as_ref() == Some(&payload) {
            return Ok(());
        }
        client.set_activity(Some(&payload))?;
        if self.verbose && self.last_sent.is_none() {
            println!("Discord verbunden. Rich Presence bestätigt.");
        }
        self.last_sent = Some(payload);
        self.next_update = Some(now + UPDATE_INTERVAL);
        Ok(())
    }

    pub fn clear(&mut self) {
        // Clearing must bypass the normal update delay, including on rapid restarts.
        if let Some(mut client) = self.client.take() {
            match client.set_activity(None) {
                Ok(()) if self.verbose => println!("Discord-Status entfernt."),
                Ok(()) => {}
                Err(error) if self.verbose => {
                    eprintln!("Discord-Verbindung geschlossen. Entfernen unbestätigt ({error}).")
                }
                Err(_) => {}
            }
        }
        self.session = None;
        self.last_sent = None;
        self.next_update = None;
        self.retry_at = None;
        self.status = ConnectionStatus::Idle;
    }
}
