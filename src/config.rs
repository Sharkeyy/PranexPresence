use std::{env, fs, io, path::PathBuf};

use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub debug: bool,
    log_path: Option<PathBuf>,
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
        let config: Self = toml::from_str(text.trim_start_matches('\u{feff}')).map_err(|error| {
            let line = error.span().map_or(1, |span| {
                text.as_bytes()[..span.start].iter().filter(|&&b| b == b'\n').count() + 1
            });
            io::Error::new(io::ErrorKind::InvalidData,
                format!("config.toml, Zeile {line}: Bitte debug und log_path mit config.example.toml vergleichen."))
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
