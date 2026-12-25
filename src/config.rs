use std::{
    env,
    fmt::Write as _,
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::i18n::{self, Language};

const CONFIG_FILE: &str = "config.toml";
const APP_DATA_DIR: &str = "PranexPresence";
pub const DEFAULT_APPLICATION_ID: &str = "1584139893821673604";
pub const DEFAULT_ACTIVITY_NAME: &str = "PranexWorld DW3 Online";
const DEFAULT_LARGE_IMAGE: &str = "presence_large";

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub debug: bool,
    pub language: Option<Language>,
    pub log_path: Option<PathBuf>,
    pub discord: DiscordConfig,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct DiscordConfig {
    pub enabled: bool,
    pub application_id: String,
    pub activity_name: Option<String>,
    pub show_location: bool,
    pub show_team: bool,
    pub show_battle: bool,
    pub show_party: bool,
    pub show_elapsed: bool,
    pub large_image: Option<String>,
    pub small_image: Option<String>,
    pub website_url: Option<String>,
    pub discord_url: Option<String>,
}

impl Default for DiscordConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            application_id: DEFAULT_APPLICATION_ID.into(),
            activity_name: None,
            show_location: true,
            show_team: false,
            show_battle: true,
            show_party: true,
            show_elapsed: true,
            large_image: None,
            small_image: None,
            website_url: None,
            discord_url: None,
        }
    }
}

impl DiscordConfig {
    pub fn activity_name(&self) -> Option<&str> {
        match self.activity_name.as_deref() {
            Some("") => None,
            Some(name) => Some(name),
            None => Some(DEFAULT_ACTIVITY_NAME),
        }
    }

    // Asset keys belong to a single Discord application.
    pub fn large_image_key(&self) -> Option<&str> {
        match self.large_image.as_deref() {
            Some("") => None,
            Some(key) => Some(key),
            None if self.application_id == DEFAULT_APPLICATION_ID => Some(DEFAULT_LARGE_IMAGE),
            None => None,
        }
    }

    pub fn uses_default_large_image(&self) -> bool {
        self.large_image.is_none() && self.application_id == DEFAULT_APPLICATION_ID
    }

    pub fn small_image_key(&self) -> Option<&str> {
        self.small_image.as_deref().filter(|key| !key.is_empty())
    }

    fn validate(&self, lang: Language) -> io::Result<()> {
        let id = &self.application_id;
        if !(17..=20).contains(&id.len())
            || id.starts_with('0')
            || !id.bytes().all(|b| b.is_ascii_digit())
            || id.parse::<u64>().is_err()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                i18n::err_app_id(lang),
            ));
        }
        if let Some(name) = self.activity_name.as_deref().filter(|s| !s.is_empty())
            && (name.trim().chars().count() < 2
                || name.len() > 128
                || name.chars().any(char::is_control))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                i18n::err_activity_name(lang),
            ));
        }
        for key in [self.large_image_key(), self.small_image_key()]
            .into_iter()
            .flatten()
        {
            if !(1..=64).contains(&key.len())
                || !key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    i18n::err_asset_key(lang),
                ));
            }
        }
        for url in [&self.website_url, &self.discord_url].into_iter().flatten() {
            let host = url
                .strip_prefix("https://")
                .and_then(|s| s.split('/').next())
                .unwrap_or_default();
            if url.len() > 512
                || !host.contains('.')
                || host.starts_with('.')
                || host.ends_with('.')
                || !host
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
                || url
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    i18n::err_button_url(lang),
                ));
            }
        }
        Ok(())
    }
}

impl Config {
    pub fn resolve_path() -> PathBuf {
        let exe_dir = env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf));
        let app_data = default_data_dir();
        resolve_path_from(
            exe_dir.as_deref(),
            Path::new(CONFIG_FILE),
            app_data.as_deref(),
        )
    }

    pub fn load() -> io::Result<Self> {
        let path = Self::resolve_path();
        Self::load_from(&path)
    }

    pub fn load_with_path() -> io::Result<(Self, PathBuf)> {
        let path = Self::resolve_path();
        let config = Self::load_from(&path)?;
        Ok((config, path))
    }

    pub fn load_from(path: &Path) -> io::Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(io::Error::new(
                error.kind(),
                format!("{}: {error}", path.display()),
            )),
        }
    }

    pub fn effective_language(&self) -> Language {
        self.language.unwrap_or_else(Language::detect_system)
    }

    pub fn validate(&self) -> io::Result<()> {
        let lang = self.effective_language();
        if self
            .log_path
            .as_ref()
            .is_some_and(|p| p.as_os_str().is_empty())
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                i18n::err_log_path_empty(lang),
            ));
        }
        self.discord.validate(lang)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.validate()?;
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let temp = path.with_extension("toml.tmp");
        let content = self.to_toml();
        fs::write(&temp, content)?;
        if let Err(error) = fs::rename(&temp, path) {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        Ok(())
    }

    pub fn to_toml(&self) -> String {
        let mut out = String::from("# PranexPresence configuration.\n");
        let _ = writeln!(out, "debug = {}", self.debug);
        if let Some(language) = self.language {
            let _ = writeln!(out, "language = {}", toml_string(language.code()));
        }
        if let Some(path) = &self.log_path {
            let _ = writeln!(out, "log_path = {}", toml_path(&path.to_string_lossy()));
        }
        out.push_str("\n[discord]\n");
        let _ = writeln!(out, "enabled = {}", self.discord.enabled);
        let _ = writeln!(
            out,
            "application_id = {}",
            toml_string(&self.discord.application_id)
        );
        if let Some(name) = &self.discord.activity_name {
            let _ = writeln!(out, "activity_name = {}", toml_string(name));
        }
        let _ = writeln!(out, "show_location = {}", self.discord.show_location);
        let _ = writeln!(out, "show_team = {}", self.discord.show_team);
        let _ = writeln!(out, "show_battle = {}", self.discord.show_battle);
        let _ = writeln!(out, "show_party = {}", self.discord.show_party);
        let _ = writeln!(out, "show_elapsed = {}", self.discord.show_elapsed);
        if let Some(key) = &self.discord.large_image {
            let _ = writeln!(out, "large_image = {}", toml_string(key));
        }
        if let Some(key) = &self.discord.small_image {
            let _ = writeln!(out, "small_image = {}", toml_string(key));
        }
        if let Some(url) = &self.discord.website_url {
            let _ = writeln!(out, "website_url = {}", toml_string(url));
        }
        if let Some(url) = &self.discord.discord_url {
            let _ = writeln!(out, "discord_url = {}", toml_string(url));
        }
        out
    }

    fn parse(text: &str) -> io::Result<Self> {
        let config: Self =
            toml::from_str(text.trim_start_matches('\u{feff}')).map_err(|error| {
                let line = error.span().map_or(1, |span| {
                    text.as_bytes()[..span.start]
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count()
                        + 1
                });
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    i18n::err_config_line(Language::detect_system(), line),
                )
            })?;
        config.validate()?;
        Ok(config)
    }

    pub fn log_path(&self) -> io::Result<PathBuf> {
        if let Some(path) = &self.log_path {
            return Ok(path.clone());
        }
        let profile = env::var_os("USERPROFILE")
            .filter(|p| !p.is_empty())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "USERPROFILE fehlt. Bitte log_path in config.toml setzen.",
                )
            })?;
        Ok(PathBuf::from(profile)
            .join("AppData/LocalLow/PranexWorld/PranexWorld DW3 Online/Player.log"))
    }
}

fn default_data_dir() -> Option<PathBuf> {
    if let Some(appdata) = env::var_os("APPDATA").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(appdata).join(APP_DATA_DIR));
    }
    env::var_os("USERPROFILE")
        .filter(|p| !p.is_empty())
        .map(|profile| {
            PathBuf::from(profile)
                .join("AppData/Roaming")
                .join(APP_DATA_DIR)
        })
}

fn resolve_path_from(
    exe_dir: Option<&Path>,
    cwd_file: &Path,
    app_data_dir: Option<&Path>,
) -> PathBuf {
    // Allow an explicit portable override if the user placed config.toml next to the EXE.
    if let Some(dir) = exe_dir {
        let beside_exe = dir.join(CONFIG_FILE);
        if beside_exe.is_file() {
            return beside_exe;
        }
    }
    if cwd_file.is_file() {
        return cwd_file.to_path_buf();
    }
    if let Some(data_dir) = app_data_dir {
        return data_dir.join(CONFIG_FILE);
    }
    if let Some(dir) = exe_dir {
        return dir.join(CONFIG_FILE);
    }
    cwd_file.to_path_buf()
}

fn toml_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str(r"\\"),
            '"' => out.push_str(r#"\""#),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            '\t' => out.push_str(r"\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn toml_path(value: &str) -> String {
    if !value.contains('\'') && !value.chars().any(char::is_control) {
        format!("'{value}'")
    } else {
        toml_string(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_matches_defaults() -> io::Result<()> {
        let config = Config::parse(include_str!("../config.example.toml"))?;
        assert!(!config.debug);
        assert!(config.log_path.is_none());
        assert_eq!(config.discord, DiscordConfig::default());
        assert!(!config.discord.show_team);
        Ok(())
    }

    #[test]
    fn image_defaults_are_scoped_to_our_application() -> io::Result<()> {
        for text in [
            "",
            "[discord]\nenabled = true",
            include_str!("../config.example.toml"),
        ] {
            let discord = Config::parse(text)?.discord;
            assert_eq!(discord.large_image_key(), Some("presence_large"));
            assert!(discord.uses_default_large_image());
            assert_eq!(discord.small_image_key(), None);
        }
        let custom = Config::parse("[discord]\napplication_id = '123456789012345678'")?;
        assert_eq!(custom.discord.large_image_key(), None);
        assert!(!custom.discord.uses_default_large_image());
        assert_eq!(custom.discord.small_image_key(), None);
        let disabled = Config::parse("[discord]\nlarge_image = ''")?;
        assert_eq!(disabled.discord.large_image_key(), None);
        assert!(!disabled.discord.uses_default_large_image());
        assert_eq!(disabled.discord.small_image_key(), None);
        Ok(())
    }

    #[test]
    fn small_image_is_optional_and_rejects_urls() -> io::Result<()> {
        let disabled = Config::parse("[discord]\nsmall_image = ''")?;
        assert_eq!(disabled.discord.large_image_key(), Some("presence_large"));
        assert_eq!(disabled.discord.small_image_key(), None);
        let custom = Config::parse("[discord]\nsmall_image = 'custom_icon'")?;
        assert_eq!(custom.discord.small_image_key(), Some("custom_icon"));
        assert!(Config::parse("[discord]\nsmall_image = 'https://example.org/icon.png'").is_err());
        Ok(())
    }

    #[test]
    fn discord_is_opt_in_and_supports_custom_settings() -> io::Result<()> {
        let defaults = Config::parse("")?;
        assert!(!defaults.discord.enabled);
        assert!(!defaults.discord.show_team);
        assert!(defaults.discord.show_party);
        assert_eq!(defaults.discord.application_id, "1584139893821673604");
        assert_eq!(
            defaults.discord.activity_name(),
            Some("PranexWorld DW3 Online")
        );
        let settings = Config::parse(
            r#"
            [discord]
            enabled = true
            application_id = "123456789012345678"
            activity_name = "Digimon World 3 Online"
            show_team = true
            large_image = "map_1"
            website_url = "https://example.org/"
        "#,
        )?
        .discord;
        assert!(settings.enabled);
        assert_eq!(settings.application_id, "123456789012345678");
        assert_eq!(settings.activity_name(), Some("Digimon World 3 Online"));
        assert_eq!(settings.large_image_key(), Some("map_1"));
        assert!(settings.show_team);
        assert!(settings.show_battle);
        let no_override = Config::parse("[discord]\nactivity_name = ''")?;
        assert_eq!(no_override.discord.activity_name(), None);
        for setting in [
            "application_id = 'invalid'",
            "application_id = '99999999999999999999'",
            "activity_name = 'A'",
            "activity_name = '   '",
            "large_image = 'https://example.org/'",
            "discord_url = 'file:///local'",
            "website_url = 'https://name:password@example.org/'",
            "show_teams = true",
        ] {
            assert!(Config::parse(&format!("[discord]\n{setting}")).is_err());
        }
        Ok(())
    }

    #[test]
    fn accepts_literal_paths_and_rejects_bad_settings() -> io::Result<()> {
        let config = Config::parse("debug = true\nlog_path = 'D:\\Test Folder\\Player.log'")?;
        assert!(config.debug);
        assert_eq!(
            config.log_path()?,
            PathBuf::from(r"D:\Test Folder\Player.log")
        );
        assert!(Config::parse("debug = 3").is_err());
        assert!(Config::parse("log_path = ''").is_err());
        assert!(Config::parse("dbg = true").is_err());
        Ok(())
    }

    #[test]
    fn save_and_reload_round_trip_preserves_all_fields() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("config.toml");
        let original = Config {
            debug: true,
            language: Some(Language::Es),
            log_path: Some(PathBuf::from(r"D:\Games\Pranex's Folder\Player.log")),
            discord: DiscordConfig {
                enabled: true,
                application_id: "123456789012345678".into(),
                activity_name: Some("PranexWorld DW3".into()),
                show_location: false,
                show_team: true,
                show_battle: false,
                show_party: false,
                show_elapsed: false,
                large_image: Some(String::new()),
                small_image: Some("badge_1".into()),
                website_url: Some("https://pranexworld.com/".into()),
                discord_url: Some("https://discord.gg/example".into()),
            },
        };
        original.save(&path)?;
        // Second save verifies atomic replacement on Windows.
        original.save(&path)?;
        let loaded = Config::load_from(&path)?;
        assert_eq!(loaded, original);
        Ok(())
    }

    #[test]
    fn resolves_appdata_by_default_with_portable_and_cwd_overrides() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let exe_dir = temp.path().join("bin");
        let cwd_dir = temp.path().join("cwd");
        let data_dir = temp.path().join("appdata").join(APP_DATA_DIR);
        fs::create_dir_all(&exe_dir)?;
        fs::create_dir_all(&cwd_dir)?;
        let exe_cfg = exe_dir.join(CONFIG_FILE);
        let cwd_cfg = cwd_dir.join(CONFIG_FILE);
        let data_cfg = data_dir.join(CONFIG_FILE);

        assert_eq!(
            resolve_path_from(Some(&exe_dir), &cwd_cfg, Some(&data_dir)),
            data_cfg
        );
        fs::write(&cwd_cfg, "debug = false\n")?;
        assert_eq!(
            resolve_path_from(Some(&exe_dir), &cwd_cfg, Some(&data_dir)),
            cwd_cfg
        );
        fs::write(&exe_cfg, "debug = true\n")?;
        assert_eq!(
            resolve_path_from(Some(&exe_dir), &cwd_cfg, Some(&data_dir)),
            exe_cfg
        );
        assert_eq!(resolve_path_from(Some(&exe_dir), &cwd_cfg, None), exe_cfg);
        Ok(())
    }
}
