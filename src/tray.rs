use std::io;
use std::path::PathBuf;

use crate::config::Config;
use crate::discord::ConnectionStatus;
use crate::state::{Battle, GameState};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct RuntimeStatus {
    game_running: bool,
    waiting_for_log: bool,
    activity: Option<String>,
    discord_enabled: bool,
    discord: ConnectionStatus,
    error: Option<String>,
}

impl RuntimeStatus {
    fn game_line(&self) -> String {
        if !self.game_running {
            return "Spiel: Warte auf Spielclient".into();
        }
        if let Some(activity) = &self.activity {
            return format!("Spiel: {activity}");
        }
        if self.waiting_for_log {
            return "Spiel: Gestartet (warte auf Player.log)".into();
        }
        "Spiel: Aktiv".into()
    }

    fn discord_line(&self) -> String {
        if !self.discord_enabled {
            return "Discord: Aus".into();
        }
        match &self.discord {
            ConnectionStatus::Idle if self.game_running => "Discord: Verbinde …".into(),
            ConnectionStatus::Idle => "Discord: Bereit (warte auf Spiel)".into(),
            ConnectionStatus::Connected => "Discord: Verbunden".into(),
            ConnectionStatus::Reconnecting(_) => "Discord: Neuversuch alle 10 s".into(),
        }
    }

    fn tooltip(&self) -> String {
        let detail = if !self.discord_enabled {
            if let Some(activity) = &self.activity {
                format!("{activity} (Discord aus)")
            } else if self.game_running {
                "Spiel aktiv (Discord aus)".into()
            } else {
                "Discord aus".into()
            }
        } else if !self.game_running {
            "Warte auf Spiel".into()
        } else if matches!(self.discord, ConnectionStatus::Reconnecting(_)) {
            "Discord nicht erreichbar".into()
        } else if let Some(activity) = &self.activity {
            activity.clone()
        } else {
            "Spiel aktiv".into()
        };
        truncate_chars(&format!("PranexPresence — {detail}"), 127)
    }
}

fn summarize_state(state: &GameState) -> Option<String> {
    match &state.battle {
        Battle::Active {
            enemy: Some(enemy),
            coop: Some(_),
        } => return Some(format!("Co-op-Kampf gegen {enemy}")),
        Battle::Active {
            enemy: None,
            coop: Some(players),
        } => return Some(format!("Im Co-op-Kampf ({players})")),
        Battle::Active {
            enemy: Some(enemy),
            coop: None,
        } => return Some(format!("Kampf gegen {enemy}")),
        Battle::Active {
            enemy: None,
            coop: None,
        } => return Some("Im Kampf".into()),
        _ => {}
    }
    let location = state
        .location
        .as_ref()
        .map(|location| match &location.area {
            Some(area) => format!("{area} — {}", location.map),
            None => location.map.clone(),
        });
    match (location, state.party) {
        (Some(loc), Some(party)) => Some(match party.size {
            Some(size) => format!("{loc} (Party {size})"),
            None => format!("{loc} (Party)"),
        }),
        (Some(loc), None) => Some(loc),
        (None, Some(party)) => Some(match party.size {
            Some(size) => format!("In einer Party ({size})"),
            None => "In einer Party".into(),
        }),
        (None, None) => None,
    }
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
pub fn run(config: Config, config_path: PathBuf) -> io::Result<()> {
    windows::run(config, config_path)
}

#[cfg(not(windows))]
pub fn run(_config: Config, _config_path: PathBuf) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "System-Tray benötigt Windows.",
    ))
}

#[cfg(windows)]
pub fn show_info(message: &str) {
    windows::message_box(message, false);
}

#[cfg(windows)]
pub fn show_error(message: &str) {
    windows::message_box(message, true);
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
mod windows {
    use std::ffi::OsStr;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};
    use std::sync::{Arc, Condvar, Mutex};
    use std::thread;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
        Shell_NotifyIconW, ShellExecuteW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetCursorPos, GetMessageW,
        GetSystemMetrics, GetWindowLongPtrW, HICON, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR,
        LoadIconW, LoadImageW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MF_CHECKED, MF_GRAYED,
        MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, MessageBoxW, PostMessageW,
        PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON,
        SW_SHOWNORMAL, SetForegroundWindow, SetWindowLongPtrW, TPM_BOTTOMALIGN, TPM_NONOTIFY,
        TPM_RETURNCMD, TPM_RIGHTALIGN, TrackPopupMenu, TranslateMessage, WM_APP, WM_CLOSE,
        WM_CONTEXTMENU, WM_ENDSESSION, WM_LBUTTONUP, WM_NULL, WM_QUERYENDSESSION, WM_RBUTTONUP,
        WNDCLASSEXW,
    };

    use super::{RuntimeStatus, summarize_state, truncate_chars};
    use crate::config::Config;
    use crate::discord::{ConnectionStatus, Discord};
    use crate::game;
    use crate::monitor::Monitor;
    use crate::state::GameState;

    const WINDOW_CLASS: &str = "PranexPresenceTrayWindow";
    const TRAY_ICON_ID: u32 = 1;
    const RESOURCE_ICON_ID: usize = 1;
    const WM_TRAY_ICON: u32 = WM_APP + 1;
    const WM_STATUS_UPDATED: u32 = WM_APP + 2;

    const CMD_TOGGLE_DISCORD: usize = 1001;
    const CMD_TOGGLE_LOCATION: usize = 1002;
    const CMD_TOGGLE_BATTLE: usize = 1003;
    const CMD_TOGGLE_PARTY: usize = 1004;
    const CMD_TOGGLE_TEAM: usize = 1005;
    const CMD_TOGGLE_ELAPSED: usize = 1006;
    const CMD_OPEN_CONFIG: usize = 1007;
    const CMD_RELOAD_CONFIG: usize = 1008;
    const CMD_EXIT: usize = 1009;

    struct Shared {
        config: Config,
        config_path: PathBuf,
        revision: u64,
        stop: bool,
        status: RuntimeStatus,
        hwnd: usize,
    }

    struct TrayState {
        shared: Arc<(Mutex<Shared>, Condvar)>,
        icon: HICON,
        owns_icon: bool,
        taskbar_created: u32,
        menu_open: bool,
    }

    fn wide(text: &str) -> Vec<u16> {
        OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub(super) fn message_box(message: &str, is_error: bool) {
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

    fn load_tray_icon(instance: *mut core::ffi::c_void) -> (HICON, bool) {
        // SAFETY: Query standard small-icon metrics and load the embedded app icon resource #1.
        unsafe {
            let cx = GetSystemMetrics(SM_CXSMICON);
            let cy = GetSystemMetrics(SM_CYSMICON);
            let icon = LoadImageW(
                instance,
                RESOURCE_ICON_ID as *const u16,
                IMAGE_ICON,
                cx,
                cy,
                LR_DEFAULTCOLOR,
            ) as HICON;
            if !icon.is_null() {
                return (icon, true);
            }
            (LoadIconW(null_mut(), IDI_APPLICATION), false)
        }
    }

    fn build_nid(hwnd: HWND, icon: HICON, tooltip: &str) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_ICON_ID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_ICON;
        nid.hIcon = icon;
        let max = nid.szTip.len().saturating_sub(1);
        let mut len = 0;
        let mut buf = [0u16; 2];
        for ch in tooltip.chars() {
            let encoded = ch.encode_utf16(&mut buf);
            if len + encoded.len() > max {
                break;
            }
            nid.szTip[len..len + encoded.len()].copy_from_slice(encoded);
            len += encoded.len();
        }
        nid.szTip[len] = 0;
        nid
    }

    fn add_tray_icon(hwnd: HWND, icon: HICON, tooltip: &str) -> bool {
        let nid = build_nid(hwnd, icon, tooltip);
        // SAFETY: nid is initialized with valid size, window handle, icon handle and NUL-terminated tip.
        unsafe { Shell_NotifyIconW(NIM_ADD, &nid) != 0 }
    }

    fn update_tray_tooltip(hwnd: HWND, icon: HICON, tooltip: &str) {
        let nid = build_nid(hwnd, icon, tooltip);
        // SAFETY: nid is initialized with valid size, window handle, icon handle and NUL-terminated tip.
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn remove_tray_icon(hwnd: HWND) {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_ICON_ID;
        // SAFETY: nid identifies the registered icon on hwnd.
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }

    fn current_tooltip(shared: &(Mutex<Shared>, Condvar)) -> String {
        shared
            .0
            .lock()
            .map(|guard| guard.status.tooltip())
            .unwrap_or_else(|_| "PranexPresence".into())
    }

    fn append_item(menu: *mut core::ffi::c_void, flags: u32, id: usize, label: &str) {
        let wide_label = wide(label);
        // SAFETY: menu is a valid HMENU and wide_label is NUL-terminated UTF-16.
        unsafe {
            AppendMenuW(menu, flags, id, wide_label.as_ptr());
        }
    }

    fn check_flag(checked: bool) -> u32 {
        MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED }
    }

    fn show_context_menu(hwnd: HWND, state: &mut TrayState) {
        if state.menu_open {
            return;
        }
        state.menu_open = true;

        let (config, status) = {
            let Ok(guard) = state.shared.0.lock() else {
                state.menu_open = false;
                return;
            };
            (guard.config.clone(), guard.status.clone())
        };

        // SAFETY: Creates temporary popup menus, displays them synchronously with TPM_RETURNCMD,
        // and destroys the root menu (which also frees its submenu) immediately afterward.
        let command = unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                state.menu_open = false;
                return;
            }
            let display_menu = CreatePopupMenu();

            append_item(menu, MF_STRING | MF_GRAYED, 0, "PranexPresence");
            append_item(menu, MF_STRING | MF_GRAYED, 0, &status.game_line());
            append_item(menu, MF_STRING | MF_GRAYED, 0, &status.discord_line());
            if let Some(error) = &status.error {
                let line = format!("Hinweis: {}", truncate_chars(error, 56));
                append_item(menu, MF_STRING | MF_GRAYED, 0, &line);
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());

            append_item(
                menu,
                check_flag(config.discord.enabled),
                CMD_TOGGLE_DISCORD,
                "Discord Rich Presence",
            );

            if !display_menu.is_null() {
                append_item(
                    display_menu,
                    check_flag(config.discord.show_location),
                    CMD_TOGGLE_LOCATION,
                    "Standort anzeigen",
                );
                append_item(
                    display_menu,
                    check_flag(config.discord.show_battle),
                    CMD_TOGGLE_BATTLE,
                    "Kampf anzeigen",
                );
                append_item(
                    display_menu,
                    check_flag(config.discord.show_party),
                    CMD_TOGGLE_PARTY,
                    "Party & Co-op anzeigen",
                );
                append_item(
                    display_menu,
                    check_flag(config.discord.show_team),
                    CMD_TOGGLE_TEAM,
                    "Team anzeigen",
                );
                append_item(
                    display_menu,
                    check_flag(config.discord.show_elapsed),
                    CMD_TOGGLE_ELAPSED,
                    "Spielzeit anzeigen",
                );
                append_item(menu, MF_POPUP, display_menu as usize, "Anzeige");
            }

            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            append_item(menu, MF_STRING, CMD_OPEN_CONFIG, "Konfiguration öffnen");
            append_item(
                menu,
                MF_STRING,
                CMD_RELOAD_CONFIG,
                "Konfiguration neu laden",
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            append_item(menu, MF_STRING, CMD_EXIT, "Beenden");

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let selected = TrackPopupMenu(
                menu,
                TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_NONOTIFY | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            selected as usize
        };

        state.menu_open = false;
        handle_command(hwnd, state, command);
    }

    fn update_and_save_config(
        shared: &(Mutex<Shared>, Condvar),
        mutate: impl FnOnce(&mut Config),
    ) -> Result<(), String> {
        let (snapshot, path) = {
            let Ok(mut guard) = shared.0.lock() else {
                return Ok(());
            };
            mutate(&mut guard.config);
            guard.revision += 1;
            guard.status.discord_enabled = guard.config.discord.enabled;
            let snapshot = guard.config.clone();
            let path = guard.config_path.clone();
            (snapshot, path)
        };
        shared.1.notify_all();
        snapshot.save(&path).map_err(|error| {
            format!(
                "Einstellung aktiv, aber {} konnte nicht gespeichert werden ({error}).",
                path.display()
            )
        })
    }

    fn handle_command(hwnd: HWND, state: &TrayState, command: usize) {
        match command {
            0 => {}
            CMD_TOGGLE_DISCORD => {
                if let Err(msg) = update_and_save_config(&state.shared, |cfg| {
                    cfg.discord.enabled = !cfg.discord.enabled;
                }) {
                    message_box(&msg, true);
                }
                update_tray_tooltip(hwnd, state.icon, &current_tooltip(&state.shared));
            }
            CMD_TOGGLE_LOCATION => {
                if let Err(msg) = update_and_save_config(&state.shared, |cfg| {
                    cfg.discord.show_location = !cfg.discord.show_location;
                }) {
                    message_box(&msg, true);
                }
            }
            CMD_TOGGLE_BATTLE => {
                if let Err(msg) = update_and_save_config(&state.shared, |cfg| {
                    cfg.discord.show_battle = !cfg.discord.show_battle;
                }) {
                    message_box(&msg, true);
                }
            }
            CMD_TOGGLE_PARTY => {
                if let Err(msg) = update_and_save_config(&state.shared, |cfg| {
                    cfg.discord.show_party = !cfg.discord.show_party;
                }) {
                    message_box(&msg, true);
                }
            }
            CMD_TOGGLE_TEAM => {
                if let Err(msg) = update_and_save_config(&state.shared, |cfg| {
                    cfg.discord.show_team = !cfg.discord.show_team;
                }) {
                    message_box(&msg, true);
                }
            }
            CMD_TOGGLE_ELAPSED => {
                if let Err(msg) = update_and_save_config(&state.shared, |cfg| {
                    cfg.discord.show_elapsed = !cfg.discord.show_elapsed;
                }) {
                    message_box(&msg, true);
                }
            }
            CMD_OPEN_CONFIG => {
                let (config, path) = {
                    let Ok(guard) = state.shared.0.lock() else {
                        return;
                    };
                    (guard.config.clone(), guard.config_path.clone())
                };
                if !path.exists()
                    && let Err(error) = config.save(&path)
                {
                    message_box(
                        &format!("{} konnte nicht erstellt werden ({error}).", path.display()),
                        true,
                    );
                    return;
                }
                let verb = wide("open");
                let target = wide(&path.to_string_lossy());
                // SAFETY: verb and target are valid NUL-terminated UTF-16 strings.
                let result = unsafe {
                    ShellExecuteW(
                        hwnd,
                        verb.as_ptr(),
                        target.as_ptr(),
                        null(),
                        null(),
                        SW_SHOWNORMAL,
                    )
                };
                if (result as isize) <= 32 {
                    // Fall back to Notepad when Windows has no .toml file association.
                    let notepad = wide("notepad.exe");
                    let quoted = wide(&format!("\"{}\"", path.to_string_lossy()));
                    // SAFETY: verb, notepad, and quoted are valid NUL-terminated UTF-16 strings.
                    let fallback = unsafe {
                        ShellExecuteW(
                            hwnd,
                            verb.as_ptr(),
                            notepad.as_ptr(),
                            quoted.as_ptr(),
                            null(),
                            SW_SHOWNORMAL,
                        )
                    };
                    if (fallback as isize) <= 32 {
                        message_box(
                            &format!(
                                "Konnte {} nicht automatisch öffnen. Bitte manuell im Editor öffnen.",
                                path.display()
                            ),
                            true,
                        );
                    }
                }
            }
            CMD_RELOAD_CONFIG => {
                let path = {
                    let Ok(guard) = state.shared.0.lock() else {
                        return;
                    };
                    guard.config_path.clone()
                };
                match Config::load_from(&path) {
                    Ok(reloaded) => {
                        if let Ok(mut guard) = state.shared.0.lock() {
                            guard.config = reloaded;
                            guard.revision += 1;
                            guard.status.discord_enabled = guard.config.discord.enabled;
                        }
                        state.shared.1.notify_all();
                        update_tray_tooltip(hwnd, state.icon, &current_tooltip(&state.shared));
                    }
                    Err(error) => {
                        message_box(&format!("Konfiguration ungültig:\n{error}"), true);
                    }
                }
            }
            CMD_EXIT => request_shutdown(hwnd, &state.shared),
            _ => {}
        }
    }

    fn request_shutdown(hwnd: HWND, shared: &(Mutex<Shared>, Condvar)) {
        if let Ok(mut guard) = shared.0.lock() {
            guard.stop = true;
            guard.hwnd = 0;
        }
        shared.1.notify_all();
        remove_tray_icon(hwnd);
        // SAFETY: Posts WM_QUIT to exit the tray message loop cleanly.
        unsafe {
            PostQuitMessage(0);
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // SAFETY: GWLP_USERDATA stores a valid pointer to TrayState for the duration of the loop.
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut TrayState;
        if let Some(state) = unsafe { ptr.as_mut() } {
            if msg == state.taskbar_created && state.taskbar_created != 0 {
                add_tray_icon(hwnd, state.icon, &current_tooltip(&state.shared));
                return 0;
            }
            match msg {
                WM_TRAY_ICON => {
                    let event = (lparam as u32) & 0xFFFF;
                    if matches!(event, WM_RBUTTONUP | WM_LBUTTONUP | WM_CONTEXTMENU) {
                        show_context_menu(hwnd, state);
                    }
                    return 0;
                }
                WM_STATUS_UPDATED => {
                    update_tray_tooltip(hwnd, state.icon, &current_tooltip(&state.shared));
                    return 0;
                }
                WM_QUERYENDSESSION => return 1,
                WM_ENDSESSION => {
                    if wparam != 0 {
                        request_shutdown(hwnd, &state.shared);
                    }
                    return 0;
                }
                WM_CLOSE => {
                    request_shutdown(hwnd, &state.shared);
                    return 0;
                }
                _ => {}
            }
        }
        // SAFETY: Standard Win32 fallback window procedure.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn worker_loop(shared: Arc<(Mutex<Shared>, Condvar)>) {
        let mut monitor = Monitor::new(false);
        let mut discord: Option<Discord> = None;

        loop {
            let (config, revision) = {
                let Ok(guard) = shared.0.lock() else {
                    break;
                };
                if guard.stop {
                    break;
                }
                (guard.config.clone(), guard.revision)
            };

            if config.discord.enabled {
                match &mut discord {
                    Some(client) => client.set_config(config.discord.clone()),
                    None => discord = Some(Discord::new_quiet(config.discord.clone())),
                }
            } else if let Some(mut client) = discord.take() {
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

            if let Some(client) = &mut discord {
                let unknown = GameState::default();
                let state = if result.is_ok() {
                    monitor.state()
                } else {
                    &unknown
                };
                client.update(session.map(|s| (s, state)));
            }

            let next_status = RuntimeStatus {
                game_running: session.is_some(),
                waiting_for_log: monitor.is_waiting(),
                activity: session
                    .filter(|_| result.is_ok())
                    .and_then(|_| summarize_state(monitor.state())),
                discord_enabled: config.discord.enabled,
                discord: discord
                    .as_ref()
                    .map_or(ConnectionStatus::Idle, |client| client.status().clone()),
                error: result.err().map(|error| error.to_string()),
            };

            let notify_hwnd = {
                let Ok(mut guard) = shared.0.lock() else {
                    break;
                };
                if guard.status != next_status {
                    guard.status = next_status;
                    guard.hwnd
                } else {
                    0
                }
            };
            if notify_hwnd != 0 {
                // SAFETY: notify_hwnd is the live tray window handle; PostMessageW is thread-safe.
                unsafe {
                    PostMessageW(notify_hwnd as HWND, WM_STATUS_UPDATED, 0, 0);
                }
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

        if let Some(mut client) = discord.take() {
            client.clear();
        }
    }

    pub(super) fn run(config: Config, config_path: PathBuf) -> io::Result<()> {
        let initial_status = RuntimeStatus {
            discord_enabled: config.discord.enabled,
            ..RuntimeStatus::default()
        };
        let shared = Arc::new((
            Mutex::new(Shared {
                config,
                config_path,
                revision: 0,
                stop: false,
                status: initial_status,
                hwnd: 0,
            }),
            Condvar::new(),
        ));

        // SAFETY: Registers a hidden top-level Win32 message window for tray notifications.
        let instance = unsafe { GetModuleHandleW(null()) };
        let class_name = wide(WINDOW_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            lpszClassName: class_name.as_ptr(),
            ..unsafe { std::mem::zeroed() }
        };
        if unsafe { RegisterClassExW(&wc) } == 0 {
            return Err(io::Error::last_os_error());
        }

        let title = wide("PranexPresence");
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }

        let taskbar_msg = wide("TaskbarCreated");
        let taskbar_created = unsafe { RegisterWindowMessageW(taskbar_msg.as_ptr()) };
        let (icon, owns_icon) = load_tray_icon(instance);

        let state_ptr = Box::into_raw(Box::new(TrayState {
            shared: Arc::clone(&shared),
            icon,
            owns_icon,
            taskbar_created,
            menu_open: false,
        }));
        // SAFETY: state_ptr stays valid until we clear GWLP_USERDATA and reclaim it below.
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        }

        if let Ok(mut guard) = shared.0.lock() {
            guard.hwnd = hwnd as usize;
        }

        if !add_tray_icon(hwnd, icon, &current_tooltip(&shared)) {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                DestroyWindow(hwnd);
                let state = Box::from_raw(state_ptr);
                if state.owns_icon && !state.icon.is_null() {
                    DestroyIcon(state.icon);
                }
            }
            return Err(io::Error::other(
                "System-Tray-Symbol konnte nicht registriert werden.",
            ));
        }

        let worker_shared = Arc::clone(&shared);
        let worker = thread::spawn(move || worker_loop(worker_shared));

        let mut msg: MSG = unsafe { std::mem::zeroed() };
        // SAFETY: Standard Win32 message loop for the tray window.
        while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        if let Ok(mut guard) = shared.0.lock() {
            guard.stop = true;
            guard.hwnd = 0;
        }
        shared.1.notify_all();
        remove_tray_icon(hwnd);
        let _ = worker.join();

        // SAFETY: Window and worker have stopped; reclaim TrayState and owned icon handle.
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            DestroyWindow(hwnd);
            let state = Box::from_raw(state_ptr);
            if state.owns_icon && !state.icon.is_null() {
                DestroyIcon(state.icon);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Location;

    #[test]
    fn runtime_status_formats_menu_lines_and_clamps_tooltip() {
        let mut status = RuntimeStatus::default();
        assert_eq!(status.game_line(), "Spiel: Warte auf Spielclient");
        assert_eq!(status.discord_line(), "Discord: Aus");
        assert_eq!(status.tooltip(), "PranexPresence — Discord aus");

        status.discord_enabled = true;
        assert_eq!(status.discord_line(), "Discord: Bereit (warte auf Spiel)");
        assert_eq!(status.tooltip(), "PranexPresence — Warte auf Spiel");

        status.game_running = true;
        status.discord = ConnectionStatus::Connected;
        status.activity = Some("Central Sector — Central Park".into());
        assert_eq!(status.game_line(), "Spiel: Central Sector — Central Park");
        assert_eq!(status.discord_line(), "Discord: Verbunden");
        assert_eq!(
            status.tooltip(),
            "PranexPresence — Central Sector — Central Park"
        );

        status.activity = Some("ä".repeat(200));
        assert!(status.tooltip().chars().count() <= 127);
        assert!(status.tooltip().ends_with('…'));
    }

    #[test]
    fn summarizes_battle_before_location() {
        let mut state = GameState {
            location: Some(Location {
                area: Some("Central Sector".into()),
                map: "Central Park".into(),
            }),
            ..GameState::default()
        };
        assert_eq!(
            summarize_state(&state).as_deref(),
            Some("Central Sector — Central Park")
        );
        state.battle = Battle::Active {
            enemy: Some("Tapirmon".into()),
            coop: None,
        };
        assert_eq!(
            summarize_state(&state).as_deref(),
            Some("Kampf gegen Tapirmon")
        );
        state.battle = Battle::Active {
            enemy: Some("Tapirmon".into()),
            coop: Some(2),
        };
        assert_eq!(
            summarize_state(&state).as_deref(),
            Some("Co-op-Kampf gegen Tapirmon")
        );
        state.battle = Battle::Idle;
        state.party = Some(crate::state::Party { size: Some(2) });
        assert_eq!(
            summarize_state(&state).as_deref(),
            Some("Central Sector — Central Park (Party 2)")
        );
    }
}
