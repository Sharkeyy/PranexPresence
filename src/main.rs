#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod discord;
mod game;
mod guides;
mod i18n;
mod instance;
mod monitor;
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
use monitor::{Monitor, describe};
use state::GameState;

const HELP: &str = "PranexPresence – inoffizielle Discord Rich Presence & Companion
  pranex-presence                    Oberfläche mit System-Tray starten (Standard)
  pranex-presence --tray             Minimiert im System-Tray starten
  pranex-presence --discord          Oberfläche mit aktiviertem Discord starten
  pranex-presence --discord --debug  Konsolenmodus mit Discord und lokaler Ausgabe
  pranex-presence --debug            Konsolenmodus nur mit lokaler Ausgabe (ohne Discord)
  pranex-presence --check-discord    Verbindung testen, ohne Status zu setzen
  pranex-presence --replay DATEI     Beispieldatei einmal lokal auswerten
  pranex-presence --help             Diese Hilfe anzeigen

Beim Schließen des Fensters (X) läuft PranexPresence im System-Tray weiter.";

static STOP: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
fn attach_console_if_needed() {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_UNKNOWN, GetFileType};
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
    };

    // Preserve redirected stdout/stderr pipes (e.g. shell redirection or automated tests).
    // SAFETY: Queries standard handle metadata and optionally attaches to the parent console.
    unsafe {
        let out = GetStdHandle(STD_OUTPUT_HANDLE);
        let has_valid_output =
            !out.is_null() && out != INVALID_HANDLE_VALUE && GetFileType(out) != FILE_TYPE_UNKNOWN;
        if !has_valid_output {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(not(windows))]
fn attach_console_if_needed() {}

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

enum Launch {
    Gui {
        force_discord: bool,
        start_hidden: bool,
    },
    Console {
        debug: bool,
        discord: bool,
    },
    CheckDiscord,
    Replay(std::ffi::OsString),
    Help,
    Invalid,
}

fn parse_launch() -> Launch {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => Launch::Gui {
            force_discord: false,
            start_hidden: false,
        },
        [arg] if arg == "--tray" => Launch::Gui {
            force_discord: false,
            start_hidden: true,
        },
        [arg] if arg == "--discord" => Launch::Gui {
            force_discord: true,
            start_hidden: false,
        },
        [one, two]
            if (one == "--discord" && two == "--tray")
                || (one == "--tray" && two == "--discord") =>
        {
            Launch::Gui {
                force_discord: true,
                start_hidden: true,
            }
        }
        [arg] if arg == "--debug" => Launch::Console {
            debug: true,
            discord: false,
        },
        [one, two]
            if (one == "--discord" && two == "--debug")
                || (one == "--debug" && two == "--discord") =>
        {
            Launch::Console {
                debug: true,
                discord: true,
            }
        }
        [arg] if arg == "--check-discord" => Launch::CheckDiscord,
        [arg, path] if arg == "--replay" => Launch::Replay(path.clone()),
        [arg] if arg == "--help" || arg == "-h" => Launch::Help,
        _ => Launch::Invalid,
    }
}

fn main() -> ExitCode {
    let launch = parse_launch();
    let is_gui = matches!(launch, Launch::Gui { .. });
    if !is_gui {
        attach_console_if_needed();
    }
    match run(launch) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if is_gui {
                app::show_error(&error.to_string());
            } else {
                eprintln!("Fehler: {error}");
            }
            ExitCode::FAILURE
        }
    }
}

fn run(launch: Launch) -> io::Result<()> {
    match launch {
        Launch::Help => println!("{HELP}"),
        Launch::Invalid => return Err(io::Error::new(io::ErrorKind::InvalidInput, HELP)),
        Launch::Replay(path) => {
            let mut count = 0;
            watcher::replay(Path::new(&path), |state| {
                count += 1;
                println!("[{count}] {}", describe(state));
            })?;
            println!("Wiedergabe beendet. Zustandsänderungen: {count}");
        }
        Launch::CheckDiscord => {
            let config = Config::load()?;
            discord::check(&config.discord, config.effective_language())?;
        }
        Launch::Gui {
            force_discord,
            start_hidden,
        } => {
            let Some(_guard) = instance::acquire()? else {
                app::show_info(i18n::err_already_running(i18n::Language::detect_system()));
                return Ok(());
            };
            let (mut config, config_path) = Config::load_with_path()?;
            if force_discord {
                config.discord.enabled = true;
            }
            app::run(config, config_path, start_hidden)?;
        }
        Launch::Console { debug, discord } => {
            let Some(_guard) = instance::acquire()? else {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "PranexPresence läuft bereits. Bitte beende zuerst die laufende Instanz.",
                ));
            };
            let mut config = Config::load()?;
            config.debug |= debug;
            config.discord.enabled = discord;
            run_console(config)?;
        }
    }
    Ok(())
}

fn run_console(config: Config) -> io::Result<()> {
    #[cfg(windows)]
    install_stop_handler()?;
    let path = config.log_path()?;
    let debug = config.debug;
    let lang = config.effective_language();
    let mut discord = config
        .discord
        .enabled
        .then(|| Discord::new(config.discord, lang));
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
                monitor.state()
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
