use std::{env, fs, io, path::PathBuf};

use serde::Deserialize;

const DEFAULT_APPLICATION_ID: &str = "1584139893821673604";
const DEFAULT_LARGE_IMAGE: &str = "presence_large";

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub debug: bool,
    log_path: Option<PathBuf>,
    pub discord: DiscordConfig,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct DiscordConfig {
    pub enabled: bool,
    pub application_id: String,
    pub show_location: bool,
    pub show_team: bool,
    pub show_battle: bool,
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
            show_location: true,
            show_team: true,
            show_battle: true,
            show_elapsed: true,
            large_image: None,
            small_image: None,
            website_url: None,
            discord_url: None,
        }
    }
}

impl DiscordConfig {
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

    fn validate(&self) -> io::Result<()> {
        let id = &self.application_id;
        if !(17..=20).contains(&id.len())
            || id.starts_with('0')
            || !id.bytes().all(|b| b.is_ascii_digit())
            || id.parse::<u64>().is_err()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "discord.application_id muss eine gültige Discord-ID in Anführungszeichen sein.",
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
                    "Für Discord-Bilder bitte Asset-Schlüssel mit 1–64 Buchstaben, Ziffern, _ oder - angeben.",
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
                    "Discord-Buttons benötigen eine öffentliche HTTPS-Adresse mit bis zu 512 Zeichen.",
                ));
            }
        }
        Ok(())
    }
}

impl Config {
    pub fn load() -> io::Result<Self> {
        match fs::read_to_string("config.toml") {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(io::Error::new(
                error.kind(),
                format!("config.toml: {error}"),
            )),
        }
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
                    format!(
                        "config.toml, Zeile {line}: Bitte mit config.example.toml vergleichen."
                    ),
                )
            })?;
        if config
            .log_path
            .as_ref()
            .is_some_and(|p| p.as_os_str().is_empty())
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "log_path darf nicht leer sein.",
            ));
        }
        config.discord.validate()?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_matches_defaults() -> io::Result<()> {
        let config = Config::parse(include_str!("../config.example.toml"))?;
        assert!(!config.debug);
        assert!(config.log_path.is_none());
        assert_eq!(config.discord, DiscordConfig::default());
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
        assert_eq!(defaults.discord.application_id, "1584139893821673604");
        let settings = Config::parse(
            r#"
            [discord]
            enabled = true
            application_id = "123456789012345678"
            show_team = false
            large_image = "map_1"
            website_url = "https://example.org/"
        "#,
        )?
        .discord;
        assert!(settings.enabled);
        assert_eq!(settings.application_id, "123456789012345678");
        assert_eq!(settings.large_image_key(), Some("map_1"));
        assert!(!settings.show_team);
        assert!(settings.show_battle);
        for setting in [
            "application_id = 'invalid'",
            "application_id = '99999999999999999999'",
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
}
