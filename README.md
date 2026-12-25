# <img src="assets/pranex-presence.png" width="48" height="48" alt=""> PranexPresence

PranexPresence is an unofficial Windows companion app by **Sharkey** for
**PranexWorld DW3 Online**. It adds Discord Rich Presence, a dark-mode dashboard
with a live preview, a lightweight system-tray mode, and built-in Digimon guides
with progress tracking — completely independent of the game team and without
modifying the game.

**Windows 10/11 x64** · **Single Portable EXE** · **Read-Only** · **Open Source**

---

## Features

- **Discord Rich Presence (opt-in):** Automatically displays your current sector
  and map, solo & co-op battles, party status, elapsed play time, and optional
  Digimon team levels — with a live Discord card preview inside the app.
- **Built-in Digimon Guides & Checklist:** Includes guides for all 13 DRI
  Digimon in **English, German, Spanish, and Portuguese** with search, category
  and open/done filters, a progress bar, and persistent check-off tracking. Add
  your own Markdown (`.md`) guides anytime.
- **Multi-Language UI (EN / DE / ES / PT):** Automatically detects your Windows
  display language on first launch (falling back to English) and lets you switch
  instantly between English, Deutsch, Español, and Português in the sidebar or
  Settings — including the system tray and all built-in guides.
- **Lightweight System Tray:** Closing the window (`X`) releases the UI memory
  and keeps PranexPresence running quietly in the Windows system tray. Click the
  tray icon to reopen it anytime, or choose **Quit** to clear your Discord
  status and exit completely.
- **Single Clean EXE:** No installer and no extra files next to the executable.
  Settings and guide progress are stored automatically in
  `%APPDATA%\PranexPresence\`.

---

## Quick Start

1. Download **`pranex-presence.exe`** from the
   [Releases page](https://github.com/Sharkeyy/PranexPresence/releases).
2. Make sure the **Discord desktop app** is running and signed in.
3. Double-click **`pranex-presence.exe`** (no installation required).
4. Enable **Discord Rich Presence** using the toggle in the top-right corner of
   the Dashboard.

You can start PranexPresence before or during a game session — it automatically
detects `PranexWorld-DW3.exe` and picks up your current state from the active
game log. If Discord disconnects temporarily, PranexPresence retries every 10
seconds while keeping your original session timer.

> [!IMPORTANT]
> **Windows SmartScreen Notice:** Because `pranex-presence.exe` is an unsigned
> open-source release (no paid code-signing certificate), Windows may show
> *"Windows protected your PC"* on first launch. Click **More info → Run anyway**,
> or inspect the code and build the executable yourself from source below.

---

## What Discord Shows

By default, PranexPresence displays **PranexWorld DW3 Online** as the activity
title with its custom logo (both customizable in Settings). Every field —
location, battle, party & co-op, team, elapsed time, and optional profile
buttons — can be toggled individually.

| Situation | First line (`details`) | Second line (`state`) |
| --- | --- | --- |
| Game running, map not yet loaded | *(empty — title already shows the game)* | Party / Team *(if enabled)* |
| Exploring | `Central Sector — Central Park` | `In a Party` / `In a Party (2)` *(if in a party)* · Team *(optional)* |
| Solo battle | `Fighting Tapirmon` | `Central Sector — Central Park` |
| Co-op battle | `Co-op Fighting Tapirmon` | `Central Sector — Central Park` |

For multi-enemy battles or unidentified opponents, Discord shows `In battle` or
`Co-op battle (N players)`. Team levels are **off by default** and can be
enabled anytime in the Dashboard or Settings.

---

## Guides & Saved Data

All user data is saved automatically under `%APPDATA%\PranexPresence\`:

- `config.toml` — your app and Discord settings
- `guides-progress.json` — your checked-off Digimon guides
- `guides\` — optional folder for your own custom `.md` guides (open it from the
  **Guides** tab via **Open Guides folder**, drop in `.md` files, and click
  **Reload**; matching filenames override built-in guides)

**Optional Portable Mode:** If you prefer keeping all data in a portable folder,
simply place a `config.toml` directly next to `pranex-presence.exe` —
PranexPresence will automatically use that folder instead.

---

## Privacy & Safety

- **Read-only log monitoring:** Opens `Player.log` in read-only mode once per
  second and closes the handle immediately afterward.
- **No game interference:** Does not modify the game or launcher, read game
  memory, inject DLLs, intercept network traffic, require administrator rights,
  or write to the Windows Registry.
- **Privacy-first:** Connects only to your local Discord desktop client via
  Windows IPC. No telemetry, no external servers, no raw log lines, and no other
  players' names are ever stored or sent to Discord.
- **Disclaimer:** PranexPresence is an unofficial fan-made companion developed
  by **Sharkey** and is not affiliated with or endorsed by the PranexWorld team,
  Bandai, or Toei Animation. Because it is unofficial, no anti-cheat guarantee
  can be provided.

---

## For Developers & Advanced Users

### Launch Options (CLI)

| Flag | Behavior |
| --- | --- |
| *(none)* | Open the desktop GUI with system tray (default). |
| `--tray` | Start minimized in the Windows system tray. |
| `--discord` | Start with Discord Rich Presence enabled for this session. |
| `--discord --tray` | Start minimized in the system tray with Discord enabled. |
| `--discord --debug` | Console mode with Discord enabled and live state output. |
| `--debug` | Console-only mode without Discord. |
| `--check-discord` | Test local Discord IPC connectivity without setting a status. |
| `--replay FILE` | Parse a log file once locally (ignores `config.toml`). |
| `--help` | Print command-line help. |

Example replay using the synthetic test fixture:

```powershell
.\pranex-presence.exe --replay tests\fixtures\session.txt
```

### Configuration & Technical Notes

- Every option in the Settings tab maps directly to `config.toml` — see
  [config.example.toml](config.example.toml) for a fully commented reference
  (including custom `log_path`, `application_id`, `activity_name`, Discord asset
  keys, and optional HTTPS buttons).
- Without a custom `log_path`, PranexPresence reads
  `%USERPROFILE%\AppData\LocalLow\PranexWorld\PranexWorld DW3 Online\Player.log`
  and checks the start time of `PranexWorld-DW3.exe` via
  `PROCESS_QUERY_LIMITED_INFORMATION` (`GetProcessTimes`).
- State detection parses Spanish game log tags (`[cartel]`, `[minimapa]`,
  `[campo]`, `[puente]`, `[d-terminal]`, `[menu]`, `[escena]`, `[pelea]`) and
  ignores unknown lines.
- Built with **Rust** + **Tauri v2** (Windows WebView2 with strict
  `default-src 'self'` CSP, zero external scripts/fonts, and vanilla HTML/CSS/JS
  frontend). Logo artwork and Discord Developer Portal assets are documented in
  [assets/README.md](assets/README.md).

### Build from Source

Requires **Rust Stable** (`x86_64-pc-windows-msvc`) and the **Visual Studio
Build Tools** (C++ workload + Windows SDK). **Node.js is not required.**

```powershell
cargo build --release --locked
```

The standalone executable is written to `target\release\pranex-presence.exe`.

### Quality Checks

```powershell
cargo fmt --check
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
```

All tests use synthetic fixtures, temporary files, and an in-memory mock Discord
pipe — running `cargo test` never touches your real Discord status.

---

## License

Licensed under the [MIT License](LICENSE). Copyright © 2026 Sharkey.
