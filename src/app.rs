use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder,
    menu::{CheckMenuItem, MenuBuilder, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    window::Color,
};

use crate::config::{Config, DEFAULT_ACTIVITY_NAME, DEFAULT_APPLICATION_ID};
use crate::discord::{self, ConnectionStatus, Discord, Preview};
use crate::game;
use crate::guides::{self, Guide};
use crate::i18n::{self, Language};
use crate::monitor::Monitor;
use crate::state::{Battle, GameState};

const TRAY_ID: &str = "main-tray";
const MENU_SHOW: &str = "show";
const MENU_TOGGLE_DISCORD: &str = "toggle-discord";
const MENU_QUIT: &str = "quit";

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct AppStatus {
    pub language: Language,
    pub game_running: bool,
    pub waiting_for_log: bool,
    pub location: Option<String>,
    pub battle: Option<String>,
    pub party: Option<String>,
    pub team: Vec<String>,
    pub discord_enabled: bool,
    pub discord_state: String,
    pub discord_message: String,
    pub error: Option<String>,
    pub log_path: String,
    pub log_exists: bool,
    pub config_path: String,
    pub preview: Preview,
    pub preview_is_live: bool,
}

impl AppStatus {
    fn tooltip(&self) -> String {
        let lang = self.language;
        let detail = if !self.discord_enabled {
            if let Some(activity) = self.activity_summary() {
                i18n::tooltip_with_discord_off(lang, &activity)
            } else if self.game_running {
                i18n::tooltip_game_active_discord_off(lang).into()
            } else {
                i18n::tooltip_discord_off(lang).into()
            }
        } else if !self.game_running {
            i18n::tooltip_waiting_for_game(lang).into()
        } else if self.discord_state == "reconnecting" {
            i18n::tooltip_discord_unreachable(lang).into()
        } else if let Some(activity) = self.activity_summary() {
            activity
        } else {
            i18n::tooltip_game_active(lang).into()
        };
        truncate_chars(&format!("PranexPresence — {detail}"), 127)
    }

    fn activity_summary(&self) -> Option<String> {
        if let Some(battle) = &self.battle {
            return Some(battle.clone());
        }
        match (&self.location, &self.party) {
            (Some(loc), Some(party)) => Some(format!("{loc} ({party})")),
            (Some(loc), None) => Some(loc.clone()),
            (None, Some(party)) => Some(party.clone()),
            (None, None) => None,
        }
    }
}

#[derive(Clone, Serialize)]
struct AppDefaults {
    application_id: &'static str,
    activity_name: &'static str,
    version: &'static str,
}

#[derive(Clone, Serialize)]
struct AppStateResponse {
    config: Config,
    status: AppStatus,
    defaults: AppDefaults,
}

struct Shared {
    config: Config,
    config_path: PathBuf,
    revision: u64,
    stop: bool,
    status: AppStatus,
}

impl Shared {
    fn response(&self) -> AppStateResponse {
        AppStateResponse {
            config: self.config.clone(),
            status: self.status.clone(),
            defaults: AppDefaults {
                application_id: DEFAULT_APPLICATION_ID,
                activity_name: DEFAULT_ACTIVITY_NAME,
                version: env!("CARGO_PKG_VERSION"),
            },
        }
    }
}

struct ManagedApp {
    shared: Arc<(Mutex<Shared>, Condvar)>,
    worker: Mutex<Option<JoinHandle<()>>>,
    tray_show_item: Mutex<Option<MenuItem<tauri::Wry>>>,
    tray_discord_toggle: Mutex<Option<CheckMenuItem<tauri::Wry>>>,
    tray_quit_item: Mutex<Option<MenuItem<tauri::Wry>>>,
    allow_exit: AtomicBool,
}

impl ManagedApp {
    fn lock_shared(&self) -> Result<MutexGuard<'_, Shared>, String> {
        self.shared
            .0
            .lock()
            .map_err(|_| i18n::err_internal_state(Language::detect_system()).to_owned())
    }

    fn snapshot(&self) -> Result<AppStateResponse, String> {
        Ok(self.lock_shared()?.response())
    }

    fn sync_tray(&self, enabled: bool, lang: Language) {
        if let Ok(guard) = self.tray_discord_toggle.lock()
            && let Some(item) = guard.as_ref()
        {
            let _ = item.set_checked(enabled);
        }
        if let Ok(guard) = self.tray_show_item.lock()
            && let Some(item) = guard.as_ref()
        {
            let _ = item.set_text(i18n::tray_open(lang));
        }
        if let Ok(guard) = self.tray_quit_item.lock()
            && let Some(item) = guard.as_ref()
        {
            let _ = item.set_text(i18n::tray_quit(lang));
        }
    }

    fn commit_config(&self, config: Config, app: &AppHandle) -> Result<AppStateResponse, String> {
        let lang = config.effective_language();
        let response = {
            let mut guard = self.lock_shared()?;
            guard.config = config;
            guard.revision += 1;
            if !guard.status.game_running {
                guard.status = build_status(
                    &guard.config,
                    &guard.config_path,
                    None,
                    false,
                    &GameState::default(),
                    &ConnectionStatus::Idle,
                    None,
                );
            } else {
                guard.status.language = lang;
                guard.status.discord_enabled = guard.config.discord.enabled;
            }
            guard.response()
        };

        self.sync_tray(response.config.discord.enabled, lang);
        self.shared.1.notify_all();
        update_tray_tooltip(app, &response.status);
        let _ = app.emit("state-updated", &response);
        Ok(response)
    }

    fn apply_config(&self, config: Config, app: &AppHandle) -> Result<AppStateResponse, String> {
        let lang = config.effective_language();
        config.validate().map_err(|error| error.to_string())?;
        let path = self.lock_shared()?.config_path.clone();
        config
            .save(&path)
            .map_err(|error| i18n::err_save_config(lang, &path.display().to_string(), &error))?;
        self.commit_config(config, app)
    }

    fn quit(&self, app: &AppHandle) {
        self.allow_exit.store(true, Ordering::Relaxed);
        self.shutdown();
        app.exit(0);
    }

    fn shutdown(&self) {
        if let Ok(mut guard) = self.shared.0.lock() {
            guard.stop = true;
        }
        self.shared.1.notify_all();
        if let Ok(mut slot) = self.worker.lock()
            && let Some(handle) = slot.take()
        {
            let _ = handle.join();
        }
    }
}

fn summarize_battle(battle: &Battle, lang: Language) -> Option<String> {
    match battle {
        Battle::Active {
            enemy: Some(enemy),
            coop: Some(_),
        } => Some(i18n::battle_coop_enemy(lang, enemy)),
        Battle::Active {
            enemy: None,
            coop: Some(players),
        } => Some(i18n::battle_coop_count(lang, *players)),
        Battle::Active {
            enemy: Some(enemy),
            coop: None,
        } => Some(i18n::battle_enemy(lang, enemy)),
        Battle::Active {
            enemy: None,
            coop: None,
        } => Some(i18n::battle_active(lang).into()),
        _ => None,
    }
}

fn build_status(
    config: &Config,
    config_path: &Path,
    started: Option<SystemTime>,
    waiting_for_log: bool,
    state: &GameState,
    discord_conn: &ConnectionStatus,
    error: Option<String>,
) -> AppStatus {
    let language = config.effective_language();
    let game_running = started.is_some();
    let log_path_buf = config.log_path().ok();
    let log_exists = log_path_buf.as_deref().is_some_and(Path::is_file);
    let log_path = log_path_buf
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    let location = state.location.as_ref().map(ToString::to_string);
    let battle = summarize_battle(&state.battle, language);
    let party = state.party.map(|p| match p.size {
        Some(size) => i18n::party_size(language, size),
        None => i18n::party_active(language).into(),
    });
    let team = state.team.iter().map(ToString::to_string).collect();

    let (discord_state, discord_message) = if !config.discord.enabled {
        ("disabled".into(), i18n::discord_disabled(language).into())
    } else {
        match discord_conn {
            ConnectionStatus::Idle if game_running => {
                ("idle".into(), i18n::discord_connecting(language).into())
            }
            ConnectionStatus::Idle => ("idle".into(), i18n::discord_ready(language).into()),
            ConnectionStatus::Connected => {
                ("connected".into(), i18n::discord_connected(language).into())
            }
            ConnectionStatus::Reconnecting(reason) => (
                "reconnecting".into(),
                i18n::discord_reconnecting(language, reason),
            ),
        }
    };

    let preview_is_live = game_running;
    let preview = if preview_is_live {
        discord::preview(&config.discord, started, state)
    } else {
        discord::preview(&config.discord, None, &discord::sample_state())
    };

    AppStatus {
        language,
        game_running,
        waiting_for_log,
        location,
        battle,
        party,
        team,
        discord_enabled: config.discord.enabled,
        discord_state,
        discord_message,
        error,
        log_path,
        log_exists,
        config_path: config_path.to_string_lossy().into_owned(),
        preview,
        preview_is_live,
    }
}

fn update_tray_tooltip(app: &AppHandle, status: &AppStatus) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(status.tooltip()));
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }

    // Create the WebView2 window lazily on demand so closing it releases Chromium RAM in the tray.
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("PranexPresence")
        .inner_size(1060.0, 720.0)
        .min_inner_size(840.0, 580.0)
        .center()
        .resizable(true)
        .background_color(Color(9, 11, 20, 255));

    #[cfg(windows)]
    {
        builder = builder.additional_browser_args(
            "--disable-extensions --disable-background-networking --disable-sync",
        );
    }

    if let Ok(window) = builder.build() {
        if let Some(icon) = app.default_window_icon().cloned() {
            let _ = window.set_icon(icon);
        }
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn worker_loop(shared: Arc<(Mutex<Shared>, Condvar)>, app: AppHandle) {
    let mut monitor = Monitor::new(false);
    let mut discord_client: Option<Discord> = None;

    loop {
        let (config, config_path, revision) = {
            let Ok(guard) = shared.0.lock() else {
                break;
            };
            if guard.stop {
                break;
            }
            (
                guard.config.clone(),
                guard.config_path.clone(),
                guard.revision,
            )
        };

        let lang = config.effective_language();
        if config.discord.enabled {
            match &mut discord_client {
                Some(client) => {
                    client.set_language(lang);
                    client.set_config(config.discord.clone());
                }
                None => discord_client = Some(Discord::new_quiet(config.discord.clone(), lang)),
            }
        } else if let Some(mut client) = discord_client.take() {
            client.clear();
        }

        let path = config.log_path();
        let current = game::detect();
        let session = current.as_ref().ok().copied().flatten();
        let result = match (&path, current) {
            (Ok(log_path), Ok(current)) => monitor.update(current, log_path, |_, _| {}),
            (Err(error), _) => Err(io::Error::new(error.kind(), error.to_string())),
            (_, Err(error)) => Err(error),
        };

        let unknown = GameState::default();
        let live_state = if result.is_ok() {
            monitor.state()
        } else {
            &unknown
        };

        if let Some(client) = &mut discord_client {
            client.update(session.map(|s| (s, live_state)));
        }

        let conn = discord_client
            .as_ref()
            .map_or(&ConnectionStatus::Idle, Discord::status);
        let next_status = build_status(
            &config,
            &config_path,
            session.map(|s| s.started),
            monitor.is_waiting(),
            live_state,
            conn,
            result.err().map(|e| e.to_string()),
        );

        let changed = {
            let Ok(mut guard) = shared.0.lock() else {
                break;
            };
            if guard.status != next_status {
                guard.status = next_status.clone();
                true
            } else {
                false
            }
        };

        if changed {
            update_tray_tooltip(&app, &next_status);
            let _ = app.emit("status-updated", &next_status);
        }

        let Ok(guard) = shared.0.lock() else {
            break;
        };
        let _ = shared
            .1
            .wait_timeout_while(guard, Duration::from_secs(1), |s| {
                !s.stop && s.revision == revision
            });
    }

    if let Some(mut client) = discord_client.take() {
        client.clear();
    }
}

#[tauri::command]
fn get_state(managed: tauri::State<'_, ManagedApp>) -> Result<AppStateResponse, String> {
    managed.snapshot()
}

#[tauri::command]
fn save_config(
    config: Config,
    app: AppHandle,
    managed: tauri::State<'_, ManagedApp>,
) -> Result<AppStateResponse, String> {
    managed.apply_config(config, &app)
}

#[tauri::command]
fn reload_config(
    app: AppHandle,
    managed: tauri::State<'_, ManagedApp>,
) -> Result<AppStateResponse, String> {
    let path = managed.lock_shared()?.config_path.clone();
    let reloaded = Config::load_from(&path).map_err(|error| error.to_string())?;
    managed.commit_config(reloaded, &app)
}

#[tauri::command]
fn reset_config(
    app: AppHandle,
    managed: tauri::State<'_, ManagedApp>,
) -> Result<AppStateResponse, String> {
    managed.apply_config(Config::default(), &app)
}

#[tauri::command]
fn test_discord(managed: tauri::State<'_, ManagedApp>) -> Result<String, String> {
    let (discord_cfg, lang) = {
        let guard = managed.lock_shared()?;
        (
            guard.config.discord.clone(),
            guard.config.effective_language(),
        )
    };
    discord::check_silent(&discord_cfg, lang).map_err(|error| error.to_string())
}

#[tauri::command]
fn list_guides(managed: tauri::State<'_, ManagedApp>) -> Result<Vec<Guide>, String> {
    let (config_path, lang) = {
        let guard = managed.lock_shared()?;
        (guard.config_path.clone(), guard.config.effective_language())
    };
    Ok(guides::load_all(
        &guides::external_dir(&config_path),
        &guides::progress_path(&config_path),
        lang,
    ))
}

#[tauri::command]
fn set_guide_completed(
    id: String,
    completed: bool,
    managed: tauri::State<'_, ManagedApp>,
) -> Result<Vec<Guide>, String> {
    let (config_path, lang) = {
        let guard = managed.lock_shared()?;
        (guard.config_path.clone(), guard.config.effective_language())
    };
    let external = guides::external_dir(&config_path);
    let progress = guides::progress_path(&config_path);
    guides::set_completed(&progress, &id, completed)
        .map_err(|error| i18n::err_save_progress(lang, &error))?;
    Ok(guides::load_all(&external, &progress, lang))
}

#[tauri::command]
fn open_config_file(managed: tauri::State<'_, ManagedApp>) -> Result<(), String> {
    let (config, path, lang) = {
        let guard = managed.lock_shared()?;
        (
            guard.config.clone(),
            guard.config_path.clone(),
            guard.config.effective_language(),
        )
    };
    if !path.exists() {
        config
            .save(&path)
            .map_err(|error| i18n::err_create_config(lang, &path.display().to_string(), &error))?;
    }
    shell_open_file(&path, lang)
}

#[tauri::command]
fn open_guides_dir(managed: tauri::State<'_, ManagedApp>) -> Result<(), String> {
    let (dir, lang) = {
        let guard = managed.lock_shared()?;
        (
            guides::external_dir(&guard.config_path),
            guard.config.effective_language(),
        )
    };
    fs::create_dir_all(&dir)
        .map_err(|error| i18n::err_create_dir(lang, &dir.display().to_string(), &error))?;
    shell_open_path(&dir, lang)
}

#[tauri::command]
fn open_external_url(url: String, managed: tauri::State<'_, ManagedApp>) -> Result<(), String> {
    let lang = managed.lock_shared()?.config.effective_language();
    if !url.starts_with("https://")
        || url.len() > 512
        || url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return Err(i18n::err_https_only(lang).into());
    }
    shell_open_url(&url, lang)
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.state::<ManagedApp>().quit(&app);
}

pub fn run(config: Config, config_path: PathBuf, start_hidden: bool) -> io::Result<()> {
    let initial_status = build_status(
        &config,
        &config_path,
        None,
        false,
        &GameState::default(),
        &ConnectionStatus::Idle,
        None,
    );
    let shared = Arc::new((
        Mutex::new(Shared {
            config,
            config_path,
            revision: 0,
            stop: false,
            status: initial_status,
        }),
        Condvar::new(),
    ));

    let managed = ManagedApp {
        shared: Arc::clone(&shared),
        worker: Mutex::new(None),
        tray_show_item: Mutex::new(None),
        tray_discord_toggle: Mutex::new(None),
        tray_quit_item: Mutex::new(None),
        allow_exit: AtomicBool::new(false),
    };

    let app = tauri::Builder::default()
        .manage(managed)
        .setup(move |app| {
            let handle = app.handle();
            let managed = app.state::<ManagedApp>();
            let (discord_enabled, lang, initial_tooltip) = {
                let guard = managed
                    .shared
                    .0
                    .lock()
                    .map_err(|_| io::Error::other("Internal state locked."))?;
                (
                    guard.config.discord.enabled,
                    guard.config.effective_language(),
                    guard.status.tooltip(),
                )
            };

            let show_item =
                MenuItem::with_id(handle, MENU_SHOW, i18n::tray_open(lang), true, None::<&str>)?;
            let toggle_discord = CheckMenuItem::with_id(
                handle,
                MENU_TOGGLE_DISCORD,
                "Discord Rich Presence",
                true,
                discord_enabled,
                None::<&str>,
            )?;
            let quit_item =
                MenuItem::with_id(handle, MENU_QUIT, i18n::tray_quit(lang), true, None::<&str>)?;

            if let Ok(mut slot) = managed.tray_show_item.lock() {
                *slot = Some(show_item.clone());
            }
            if let Ok(mut slot) = managed.tray_discord_toggle.lock() {
                *slot = Some(toggle_discord.clone());
            }
            if let Ok(mut slot) = managed.tray_quit_item.lock() {
                *slot = Some(quit_item.clone());
            }

            let menu = MenuBuilder::new(handle)
                .item(&show_item)
                .separator()
                .item(&toggle_discord)
                .separator()
                .item(&quit_item)
                .build()?;

            let mut tray_builder = TrayIconBuilder::with_id(TRAY_ID)
                .menu(&menu)
                .tooltip(initial_tooltip)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    MENU_SHOW => show_main_window(app),
                    MENU_TOGGLE_DISCORD => {
                        let managed = app.state::<ManagedApp>();
                        let next_config = {
                            let Ok(guard) = managed.shared.0.lock() else {
                                return;
                            };
                            let mut cfg = guard.config.clone();
                            cfg.discord.enabled = !cfg.discord.enabled;
                            cfg
                        };
                        if let Err(error) = managed.apply_config(next_config, app) {
                            show_error(&error);
                        }
                    }
                    MENU_QUIT => app.state::<ManagedApp>().quit(app),
                    _ => {}
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            tray_builder.build(app)?;

            if !start_hidden {
                show_main_window(handle);
            }

            let worker_shared = Arc::clone(&app.state::<ManagedApp>().shared);
            let worker_app = handle.clone();
            let join = thread::spawn(move || worker_loop(worker_shared, worker_app));
            if let Ok(mut slot) = app.state::<ManagedApp>().worker.lock() {
                *slot = Some(join);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            save_config,
            reload_config,
            reset_config,
            test_discord,
            list_guides,
            set_guide_completed,
            open_config_file,
            open_guides_dir,
            open_external_url,
            quit_app,
        ])
        .build(tauri::generate_context!())
        .map_err(|error| io::Error::other(format!("GUI konnte nicht gestartet werden: {error}")))?;

    app.run(|app_handle, event| match event {
        RunEvent::ExitRequested { api, .. } => {
            // Keep running lightly in the system tray after closing the WebView window.
            let managed = app_handle.state::<ManagedApp>();
            if !managed.allow_exit.load(Ordering::Relaxed) {
                api.prevent_exit();
            }
        }
        RunEvent::Exit => {
            let managed = app_handle.state::<ManagedApp>();
            managed.shutdown();
        }
        _ => {}
    });

    Ok(())
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut iter = text.chars();
    let prefix: String = iter.by_ref().take(max_chars).collect();
    if iter.next().is_some() && max_chars >= 2 {
        let mut shortened: String = prefix.chars().take(max_chars - 1).collect();
        shortened.push('…');
        shortened
    } else {
        prefix
    }
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    OsStr::new(text)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(windows)]
pub fn show_info(message: &str) {
    message_box(message, false);
}

#[cfg(windows)]
pub fn show_error(message: &str) {
    message_box(message, true);
}

#[cfg(not(windows))]
pub fn show_info(message: &str) {
    println!("{message}");
}

#[cfg(not(windows))]
pub fn show_error(message: &str) {
    eprintln!("Fehler: {message}");
}

#[cfg(windows)]
fn message_box(message: &str, is_error: bool) {
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MessageBoxW,
    };

    let title = wide("PranexPresence");
    let body = wide(message);
    let flags = MB_OK
        | if is_error {
            MB_ICONERROR
        } else {
            MB_ICONINFORMATION
        };
    // SAFETY: title and body are valid NUL-terminated UTF-16 strings.
    unsafe {
        MessageBoxW(null_mut(), body.as_ptr(), title.as_ptr(), flags);
    }
}

#[cfg(windows)]
fn shell_open_file(path: &Path, lang: Language) -> Result<(), String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb = wide("open");
    let target = wide(&path.to_string_lossy());
    // SAFETY: verb and target are valid NUL-terminated UTF-16 strings.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if (result as isize) > 32 {
        return Ok(());
    }
    let notepad = wide("notepad.exe");
    let quoted = wide(&format!("\"{}\"", path.to_string_lossy()));
    // SAFETY: verb, notepad, and quoted are valid NUL-terminated UTF-16 strings.
    let fallback = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            notepad.as_ptr(),
            quoted.as_ptr(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if (fallback as isize) > 32 {
        Ok(())
    } else {
        Err(i18n::err_open_file(lang, &path.display().to_string()))
    }
}

#[cfg(windows)]
fn shell_open_path(path: &Path, lang: Language) -> Result<(), String> {
    shell_open_raw(&path.to_string_lossy(), lang)
}

#[cfg(windows)]
fn shell_open_url(url: &str, lang: Language) -> Result<(), String> {
    shell_open_raw(url, lang)
}

#[cfg(windows)]
fn shell_open_raw(target_str: &str, lang: Language) -> Result<(), String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb = wide("open");
    let target = wide(target_str);
    // SAFETY: verb and target are valid NUL-terminated UTF-16 strings.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if (result as isize) > 32 {
        Ok(())
    } else {
        Err(i18n::err_open_target(lang, target_str))
    }
}

#[cfg(not(windows))]
fn shell_open_file(_path: &Path, _lang: Language) -> Result<(), String> {
    Err("Opening files requires Windows.".into())
}

#[cfg(not(windows))]
fn shell_open_path(_path: &Path, _lang: Language) -> Result<(), String> {
    Err("Opening folders requires Windows.".into())
}

#[cfg(not(windows))]
fn shell_open_url(_url: &str, _lang: Language) -> Result<(), String> {
    Err("Opening links requires Windows.".into())
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use super::*;
    use crate::state::{Location, Party};

    #[test]
    fn app_status_formats_tooltip_and_preview() {
        let config = Config {
            language: Some(Language::De),
            ..Config::default()
        };
        let path = PathBuf::from("config.toml");
        let idle = build_status(
            &config,
            &path,
            None,
            false,
            &GameState::default(),
            &ConnectionStatus::Idle,
            None,
        );
        assert!(!idle.preview_is_live);
        assert_eq!(idle.language, Language::De);
        assert_eq!(idle.preview.title, "PranexWorld DW3 Online");
        assert!(idle.preview.show_elapsed);
        assert_eq!(idle.preview.started_unix, None);
        assert_eq!(idle.tooltip(), "PranexPresence — Discord aus");

        let mut live_cfg = config;
        live_cfg.discord.enabled = true;
        let state = GameState {
            location: Some(Location {
                area: Some("Central Sector".into()),
                map: "Central Park".into(),
            }),
            party: Some(Party { size: Some(2) }),
            battle: Battle::Active {
                enemy: Some("Tapirmon".into()),
                coop: Some(2),
            },
            ..GameState::default()
        };
        let live = build_status(
            &live_cfg,
            &path,
            Some(UNIX_EPOCH + Duration::from_secs(1700000000)),
            false,
            &state,
            &ConnectionStatus::Connected,
            None,
        );
        assert!(live.preview_is_live);
        assert_eq!(live.preview.started_unix, Some(1700000000));
        assert_eq!(
            live.preview.details.as_deref(),
            Some("Co-op Fighting Tapirmon")
        );
        assert_eq!(
            live.preview.state.as_deref(),
            Some("Central Sector — Central Park")
        );
        assert_eq!(
            live.tooltip(),
            "PranexPresence — Co-op-Kampf gegen Tapirmon"
        );

        let en_cfg = Config {
            language: Some(Language::En),
            ..live_cfg
        };
        let live_en = build_status(
            &en_cfg,
            &path,
            Some(UNIX_EPOCH + Duration::from_secs(1700000000)),
            false,
            &state,
            &ConnectionStatus::Connected,
            None,
        );
        assert_eq!(
            live_en.tooltip(),
            "PranexPresence — Co-op battle vs. Tapirmon"
        );
    }
}
