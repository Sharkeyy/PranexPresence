mod config;
mod discord;
mod game;
mod parser;
mod state;
mod watcher;

use std::env;
use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use config::Config;
use discord::Discord;
use game::Session;
use state::{Battle, GameState, Outcome};
use watcher::{Status, Watcher};

const HELP: &str = "PranexPresence – inoffizielle Discord Rich Presence
  pranex-presence                    Einstellungen aus config.toml nutzen
  pranex-presence --discord          Rich Presence für diese Sitzung aktivieren
  pranex-presence --discord --debug  Zusätzlich die lokale Debug-Ausgabe zeigen
  pranex-presence --check-discord    Verbindung testen, ohne Status zu setzen
  pranex-presence --debug            Spielzustände nur lokal anzeigen
  pranex-presence --replay DATEI     Beispieldatei einmal lokal auswerten
  pranex-presence --help             Diese Hilfe anzeigen

Standardmäßig bleibt Discord aus. Live-Modus mit Strg+C beenden.";

static STOP: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
fn install_stop_handler() -> io::Result<()> {
    use windows_sys::Win32::System::Console::{
        CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler,
    };

    unsafe extern "system" fn on_control(event: u32) -> i32 {
        if matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
            STOP.store(true, Ordering::Relaxed);
            return 1;
        }
        0
    }

    // SAFETY: The handler lives for the process lifetime and only sets an atomic flag.
    if unsafe { SetConsoleCtrlHandler(Some(on_control), 1) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Fehler: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [arg] if arg == "--help" || arg == "-h" => println!("{HELP}"),
        [arg, path] if arg == "--replay" => {
            let mut count = 0;
            watcher::replay(Path::new(path), |state| {
                count += 1;
                println!("[{count}] {}", describe(state));
            })?;
            println!("Wiedergabe beendet. Zustandsänderungen: {count}");
        }
        [arg] if arg == "--check-discord" => discord::check(&Config::load()?.discord)?,
        [] => monitor(Config::load()?)?,
        [arg] if arg == "--debug" || arg == "--discord" => {
            let mut config = Config::load()?;
            config.debug |= arg == "--debug";
            config.discord.enabled = arg == "--discord";
            monitor(config)?;
        }
        [one, two]
            if (one == "--discord" && two == "--debug")
                || (one == "--debug" && two == "--discord") =>
        {
            let mut config = Config::load()?;
            config.debug = true;
            config.discord.enabled = true;
            monitor(config)?;
        }
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, HELP)),
    }
    Ok(())
}

fn describe(state: &GameState) -> String {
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
        Battle::Active { enemy: None } => fields.push("Im Kampf".into()),
        Battle::Active { enemy: Some(enemy) } => fields.push(format!("Kampf gegen {enemy}")),
        Battle::Finished(result) => fields.push(match result {
            Outcome::Victory => "Kampf beendet (Sieg)".into(),
            Outcome::Defeat => "Kampf beendet (Niederlage)".into(),
        }),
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

#[derive(Default)]
struct Monitor {
    session: Option<Session>,
    watcher: Watcher,
    waiting: bool,
}

impl Monitor {
    fn update(
        &mut self,
        current: Option<Session>,
        path: &Path,
        mut report: impl FnMut(&GameState, Duration),
    ) -> io::Result<()> {
        if self.session != current {
            if self.session.is_some() {
                println!("Spiel beendet. Spielzustand zurückgesetzt.");
            }
            *self = Self {
                session: current,
                ..Self::default()
            };
            if current.is_some() {
                println!("Spielclient erkannt.");
            }
        }
        let Some(session) = current else {
            return Ok(());
        };
        let status = self.watcher.poll(path, session.started, |state| {
            report(state, session.started.elapsed().unwrap_or_default());
        })?;
        if status == Status::Waiting && !self.waiting {
            println!("Warte auf die aktuelle Player.log …");
        }
        self.waiting = status == Status::Waiting;
        Ok(())
    }
}

fn monitor(config: Config) -> io::Result<()> {
    #[cfg(windows)]
    install_stop_handler()?;
    let path = config.log_path()?;
    let debug = config.debug;
    let mut discord = config.discord.enabled.then(|| Discord::new(config.discord));
    let mut monitor = Monitor::default();
    let mode = if discord.is_some() {
        "Discord Rich Presence"
    } else {
        "Lokal, ohne Discord"
    };
    println!("PranexPresence | {mode} | Strg+C zum Beenden");
    if !debug {
        println!("Für die lokale Anzeige der Spieldaten --debug ergänzen.");
    }
    println!("Warte auf {} …", game::CLIENT);
    let report = |state: &GameState, elapsed: Duration| {
        if debug {
            let seconds = elapsed.as_secs();
            println!(
                "[{:02}:{:02}:{:02}] {}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60,
                describe(state)
            );
        }
    };
    let mut last_error = None;
    while !STOP.load(Ordering::Relaxed) {
        let current = game::detect();
        let session = current.as_ref().ok().copied().flatten();
        let result = current.and_then(|current| monitor.update(current, &path, report));
        if let Some(discord) = &mut discord {
            // Only publish the final snapshot of this poll. Do not retain stale
            // location or battle information if the log cannot be read.
            let unknown = GameState::default();
            let state = if result.is_ok() {
                monitor.watcher.state()
            } else {
                &unknown
            };
            discord.update(session.map(|s| (s, state)));
        }
        match result {
            Err(error) if error.kind() == io::ErrorKind::Unsupported => {
                if let Some(discord) = &mut discord {
                    discord.clear();
                }
                return Err(error);
            }
            Err(error) => {
                let message =
                    format!("Spielstatus nicht verfügbar ({error}). Neuer Versuch in 1 s.");
                if last_error.as_ref() != Some(&message) {
                    eprintln!("{message}");
                    last_error = Some(message);
                }
            }
            Ok(()) => last_error = None,
        }
        thread::sleep(Duration::from_secs(1));
    }
    if let Some(discord) = &mut discord {
        discord.clear();
    }
    Ok(())
}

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
    let mut monitor = Monitor::default();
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
