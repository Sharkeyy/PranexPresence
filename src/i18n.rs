use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    De,
    Es,
    Pt,
}

impl Language {
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
            Self::Es => "es",
            Self::Pt => "pt",
        }
    }

    pub const fn from_win32_lang_id(lang_id: u16) -> Self {
        match lang_id & 0x03ff {
            0x07 => Self::De,
            0x0a => Self::Es,
            0x16 => Self::Pt,
            _ => Self::En,
        }
    }

    #[cfg(windows)]
    pub fn detect_system() -> Self {
        use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

        // SAFETY: Win32 query with no pointers or side effects.
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        Self::from_win32_lang_id(lang_id)
    }

    #[cfg(not(windows))]
    pub fn detect_system() -> Self {
        Self::En
    }
}

pub const fn tray_open(lang: Language) -> &'static str {
    match lang {
        Language::En => "Open PranexPresence",
        Language::De => "PranexPresence öffnen",
        Language::Es => "Abrir PranexPresence",
        Language::Pt => "Abrir PranexPresence",
    }
}

pub const fn tray_quit(lang: Language) -> &'static str {
    match lang {
        Language::En => "Quit",
        Language::De => "Beenden",
        Language::Es => "Salir",
        Language::Pt => "Sair",
    }
}

pub const fn tooltip_game_active_discord_off(lang: Language) -> &'static str {
    match lang {
        Language::En => "Game active (Discord off)",
        Language::De => "Spiel aktiv (Discord aus)",
        Language::Es => "Juego activo (Discord desactivado)",
        Language::Pt => "Jogo ativo (Discord desativado)",
    }
}

pub const fn tooltip_discord_off(lang: Language) -> &'static str {
    match lang {
        Language::En => "Discord off",
        Language::De => "Discord aus",
        Language::Es => "Discord desactivado",
        Language::Pt => "Discord desativado",
    }
}

pub const fn tooltip_waiting_for_game(lang: Language) -> &'static str {
    match lang {
        Language::En => "Waiting for game",
        Language::De => "Warte auf Spiel",
        Language::Es => "Esperando al juego",
        Language::Pt => "Aguardando o jogo",
    }
}

pub const fn tooltip_discord_unreachable(lang: Language) -> &'static str {
    match lang {
        Language::En => "Discord unreachable",
        Language::De => "Discord nicht erreichbar",
        Language::Es => "Discord no disponible",
        Language::Pt => "Discord inacessível",
    }
}

pub const fn tooltip_game_active(lang: Language) -> &'static str {
    match lang {
        Language::En => "Game active",
        Language::De => "Spiel aktiv",
        Language::Es => "Juego activo",
        Language::Pt => "Jogo ativo",
    }
}

pub fn tooltip_with_discord_off(lang: Language, activity: &str) -> String {
    match lang {
        Language::En => format!("{activity} (Discord off)"),
        Language::De => format!("{activity} (Discord aus)"),
        Language::Es => format!("{activity} (Discord desactivado)"),
        Language::Pt => format!("{activity} (Discord desativado)"),
    }
}

pub fn battle_coop_enemy(lang: Language, enemy: &str) -> String {
    match lang {
        Language::En => format!("Co-op battle vs. {enemy}"),
        Language::De => format!("Co-op-Kampf gegen {enemy}"),
        Language::Es => format!("Combate cooperativo contra {enemy}"),
        Language::Pt => format!("Batalha cooperativa contra {enemy}"),
    }
}

pub fn battle_coop_count(lang: Language, players: u8) -> String {
    match lang {
        Language::En => format!("In co-op battle ({players} players)"),
        Language::De => format!("Im Co-op-Kampf ({players} Spieler)"),
        Language::Es => format!("En combate cooperativo ({players} jugadores)"),
        Language::Pt => format!("Em batalha cooperativa ({players} jogadores)"),
    }
}

pub fn battle_enemy(lang: Language, enemy: &str) -> String {
    match lang {
        Language::En => format!("Fighting {enemy}"),
        Language::De => format!("Kampf gegen {enemy}"),
        Language::Es => format!("Combate contra {enemy}"),
        Language::Pt => format!("Batalha contra {enemy}"),
    }
}

pub const fn battle_active(lang: Language) -> &'static str {
    match lang {
        Language::En => "In battle",
        Language::De => "Im Kampf",
        Language::Es => "En combate",
        Language::Pt => "Em batalha",
    }
}

pub fn party_size(lang: Language, size: u8) -> String {
    match lang {
        Language::En => format!("Party ({size} players)"),
        Language::De => format!("Party ({size} Spieler)"),
        Language::Es => format!("Grupo ({size} jugadores)"),
        Language::Pt => format!("Grupo ({size} jogadores)"),
    }
}

pub const fn party_active(lang: Language) -> &'static str {
    match lang {
        Language::En => "In a party",
        Language::De => "In einer Party",
        Language::Es => "En un grupo",
        Language::Pt => "Em um grupo",
    }
}

pub const fn discord_disabled(lang: Language) -> &'static str {
    match lang {
        Language::En => "Disabled",
        Language::De => "Ausgeschaltet",
        Language::Es => "Desactivado",
        Language::Pt => "Desativado",
    }
}

pub const fn discord_connecting(lang: Language) -> &'static str {
    match lang {
        Language::En => "Connecting…",
        Language::De => "Verbinde …",
        Language::Es => "Conectando…",
        Language::Pt => "Conectando…",
    }
}

pub const fn discord_ready(lang: Language) -> &'static str {
    match lang {
        Language::En => "Ready (waiting for game)",
        Language::De => "Bereit (warte auf Spiel)",
        Language::Es => "Listo (esperando al juego)",
        Language::Pt => "Pronto (aguardando o jogo)",
    }
}

pub const fn discord_connected(lang: Language) -> &'static str {
    match lang {
        Language::En => "Connected",
        Language::De => "Verbunden",
        Language::Es => "Conectado",
        Language::Pt => "Conectado",
    }
}

pub fn discord_reconnecting(lang: Language, reason: &str) -> String {
    match lang {
        Language::En => format!("Retrying every 10 s ({reason})"),
        Language::De => format!("Neuversuch alle 10 s ({reason})"),
        Language::Es => format!("Reintentando cada 10 s ({reason})"),
        Language::Pt => format!("Tentando novamente a cada 10 s ({reason})"),
    }
}

pub fn discord_check_ok(lang: Language, app_id: &str) -> String {
    match lang {
        Language::En => format!("Discord desktop app reachable. Application ID {app_id} accepted."),
        Language::De => {
            format!("Discord-Desktop-App erreichbar. Application ID {app_id} wurde akzeptiert.")
        }
        Language::Es => {
            format!("Discord de escritorio disponible. Application ID {app_id} aceptada.")
        }
        Language::Pt => {
            format!("Discord desktop acessível. Application ID {app_id} aceita.")
        }
    }
}

pub const fn err_discord_not_found(lang: Language) -> &'static str {
    match lang {
        Language::En => "Discord desktop app not reachable. Please start Discord and sign in.",
        Language::De => "Discord-Desktop-App nicht erreichbar. Bitte Discord starten und anmelden.",
        Language::Es => {
            "No se puede conectar con Discord de escritorio. Inicia Discord e inicia sesión."
        }
        Language::Pt => {
            "Não foi possível conectar ao Discord desktop. Abra o Discord e faça login."
        }
    }
}

pub const fn err_discord_timeout(lang: Language) -> &'static str {
    match lang {
        Language::En => "Discord is not responding.",
        Language::De => "Discord antwortet nicht.",
        Language::Es => "Discord no responde.",
        Language::Pt => "O Discord não está respondendo.",
    }
}

pub const fn err_discord_app_rejected(lang: Language) -> &'static str {
    match lang {
        Language::En => "Discord rejected the Application ID.",
        Language::De => "Discord hat die Application ID abgelehnt.",
        Language::Es => "Discord rechazó la Application ID.",
        Language::Pt => "O Discord rejeitou a Application ID.",
    }
}

pub fn err_discord_rpc_code(lang: Language, code: i64) -> String {
    match lang {
        Language::En => format!("Discord reported RPC error {code}."),
        Language::De => format!("Discord meldet RPC-Fehler {code}."),
        Language::Es => format!("Discord devolvió el error RPC {code}."),
        Language::Pt => format!("O Discord retornou o erro RPC {code}."),
    }
}

pub const fn err_discord_closed(lang: Language) -> &'static str {
    match lang {
        Language::En => "Discord closed the connection.",
        Language::De => "Discord hat die Verbindung beendet.",
        Language::Es => "Discord cerró la conexión.",
        Language::Pt => "O Discord encerrou a conexão.",
    }
}

pub const fn err_log_path_empty(lang: Language) -> &'static str {
    match lang {
        Language::En => "log_path cannot be empty.",
        Language::De => "log_path darf nicht leer sein.",
        Language::Es => "log_path no puede estar vacío.",
        Language::Pt => "log_path não pode ficar vazio.",
    }
}

pub const fn err_app_id(lang: Language) -> &'static str {
    match lang {
        Language::En => "discord.application_id must be a valid Discord ID in quotes.",
        Language::De => {
            "discord.application_id muss eine gültige Discord-ID in Anführungszeichen sein."
        }
        Language::Es => "discord.application_id debe ser una ID válida de Discord entre comillas.",
        Language::Pt => "discord.application_id deve ser um ID válido do Discord entre aspas.",
    }
}

pub const fn err_activity_name(lang: Language) -> &'static str {
    match lang {
        Language::En => {
            "discord.activity_name must be 2–128 characters and contain no control characters."
        }
        Language::De => {
            "discord.activity_name muss 2–128 Zeichen lang sein und darf keine Steuerzeichen enthalten."
        }
        Language::Es => {
            "discord.activity_name debe tener entre 2 y 128 caracteres y sin caracteres de control."
        }
        Language::Pt => {
            "discord.activity_name deve ter entre 2 e 128 caracteres e sem caracteres de controle."
        }
    }
}

pub const fn err_asset_key(lang: Language) -> &'static str {
    match lang {
        Language::En => "Discord image keys must be 1–64 letters, digits, _ or -.",
        Language::De => {
            "Für Discord-Bilder bitte Asset-Schlüssel mit 1–64 Buchstaben, Ziffern, _ oder - angeben."
        }
        Language::Es => "Las claves de imagen de Discord deben tener 1–64 letras, números, _ o -.",
        Language::Pt => "As chaves de imagem do Discord devem ter 1–64 letras, números, _ ou -.",
    }
}

pub const fn err_button_url(lang: Language) -> &'static str {
    match lang {
        Language::En => "Discord buttons require a public HTTPS URL up to 512 characters.",
        Language::De => {
            "Discord-Buttons benötigen eine öffentliche HTTPS-Adresse mit bis zu 512 Zeichen."
        }
        Language::Es => {
            "Los botones de Discord requieren una URL HTTPS pública de hasta 512 caracteres."
        }
        Language::Pt => "Os botões do Discord exigem uma URL HTTPS pública de até 512 caracteres.",
    }
}

pub fn err_config_line(lang: Language, line: usize) -> String {
    match lang {
        Language::En => {
            format!("config.toml, line {line}: please compare with config.example.toml.")
        }
        Language::De => {
            format!("config.toml, Zeile {line}: Bitte mit config.example.toml vergleichen.")
        }
        Language::Es => {
            format!("config.toml, línea {line}: compáralo con config.example.toml.")
        }
        Language::Pt => {
            format!("config.toml, linha {line}: compare com config.example.toml.")
        }
    }
}

pub const fn err_internal_state(lang: Language) -> &'static str {
    match lang {
        Language::En => "Internal state unavailable.",
        Language::De => "Interner Zustand nicht verfügbar.",
        Language::Es => "Estado interno no disponible.",
        Language::Pt => "Estado interno indisponível.",
    }
}

pub fn err_save_config(lang: Language, path: &str, error: &std::io::Error) -> String {
    match lang {
        Language::En => format!("Could not save {path}: {error}"),
        Language::De => format!("{path} konnte nicht gespeichert werden: {error}"),
        Language::Es => format!("No se pudo guardar {path}: {error}"),
        Language::Pt => format!("Não foi possível salvar {path}: {error}"),
    }
}

pub fn err_create_config(lang: Language, path: &str, error: &std::io::Error) -> String {
    match lang {
        Language::En => format!("Could not create {path}: {error}"),
        Language::De => format!("{path} konnte nicht erstellt werden: {error}"),
        Language::Es => format!("No se pudo crear {path}: {error}"),
        Language::Pt => format!("Não foi possível criar {path}: {error}"),
    }
}

pub fn err_create_dir(lang: Language, path: &str, error: &std::io::Error) -> String {
    match lang {
        Language::En => format!("Could not create folder {path}: {error}"),
        Language::De => format!("Ordner {path} konnte nicht erstellt werden: {error}"),
        Language::Es => format!("No se pudo crear la carpeta {path}: {error}"),
        Language::Pt => format!("Não foi possível criar a pasta {path}: {error}"),
    }
}

pub fn err_save_progress(lang: Language, error: &std::io::Error) -> String {
    match lang {
        Language::En => format!("Could not save progress: {error}"),
        Language::De => format!("Fortschritt konnte nicht gespeichert werden: {error}"),
        Language::Es => format!("No se pudo guardar el progreso: {error}"),
        Language::Pt => format!("Não foi possível salvar o progresso: {error}"),
    }
}

pub const fn err_https_only(lang: Language) -> &'static str {
    match lang {
        Language::En => "Only valid HTTPS links can be opened.",
        Language::De => "Es werden ausschließlich gültige HTTPS-Links geöffnet.",
        Language::Es => "Solo se pueden abrir enlaces HTTPS válidos.",
        Language::Pt => "Somente links HTTPS válidos podem ser abertos.",
    }
}

pub fn err_open_file(lang: Language, path: &str) -> String {
    match lang {
        Language::En => format!("Could not open {path} automatically."),
        Language::De => format!("{path} konnte nicht automatisch geöffnet werden."),
        Language::Es => format!("No se pudo abrir {path} automáticamente."),
        Language::Pt => format!("Não foi possível abrir {path} automaticamente."),
    }
}

pub fn err_open_target(lang: Language, target: &str) -> String {
    match lang {
        Language::En => format!("Could not open {target}."),
        Language::De => format!("{target} konnte nicht geöffnet werden."),
        Language::Es => format!("No se pudo abrir {target}."),
        Language::Pt => format!("Não foi possível abrir {target}."),
    }
}

pub const fn err_already_running(lang: Language) -> &'static str {
    match lang {
        Language::En => "PranexPresence is already running (check your taskbar or system tray).",
        Language::De => "PranexPresence läuft bereits (prüfe die Taskleiste oder den Infobereich).",
        Language::Es => {
            "PranexPresence ya está en ejecución (revisa la barra de tareas o la bandeja del sistema)."
        }
        Language::Pt => {
            "PranexPresence já está em execução (verifique a barra de tarefas ou a bandeja do sistema)."
        }
    }
}

pub const fn guide_default_category(lang: Language) -> &'static str {
    match lang {
        Language::En => "General",
        Language::De => "Allgemein",
        Language::Es => "General",
        Language::Pt => "Geral",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_windows_language_ids_with_english_fallback() {
        assert_eq!(Language::from_win32_lang_id(0x0407), Language::De); // de-DE
        assert_eq!(Language::from_win32_lang_id(0x0c07), Language::De); // de-AT
        assert_eq!(Language::from_win32_lang_id(0x0c0a), Language::Es); // es-ES
        assert_eq!(Language::from_win32_lang_id(0x080a), Language::Es); // es-MX
        assert_eq!(Language::from_win32_lang_id(0x0416), Language::Pt); // pt-BR
        assert_eq!(Language::from_win32_lang_id(0x0816), Language::Pt); // pt-PT
        assert_eq!(Language::from_win32_lang_id(0x0409), Language::En); // en-US
        assert_eq!(Language::from_win32_lang_id(0x0411), Language::En); // ja-JP -> fallback EN
    }
}
