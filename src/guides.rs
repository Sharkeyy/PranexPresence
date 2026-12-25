use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n::{self, Language};

const MAX_GUIDE_BYTES: u64 = 512 * 1024;
const PROGRESS_FILE: &str = "guides-progress.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuideSource {
    BuiltIn,
    External,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Guide {
    pub id: String,
    pub title: String,
    pub category: String,
    pub summary: String,
    pub order: u32,
    pub checkable: bool,
    pub completed: bool,
    pub source: GuideSource,
    pub body: String,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
struct Progress {
    #[serde(default)]
    completed: BTreeSet<String>,
}

macro_rules! guide_set {
    ($lang:literal) => {
        &[
            (
                "00-dri-overview",
                include_str!(concat!("../guides/", $lang, "/00-dri-overview.md")),
            ),
            (
                "01-agumon",
                include_str!(concat!("../guides/", $lang, "/01-agumon.md")),
            ),
            (
                "02-guilmon",
                include_str!(concat!("../guides/", $lang, "/02-guilmon.md")),
            ),
            (
                "03-renamon",
                include_str!(concat!("../guides/", $lang, "/03-renamon.md")),
            ),
            (
                "04-patamon",
                include_str!(concat!("../guides/", $lang, "/04-patamon.md")),
            ),
            (
                "05-monmon",
                include_str!(concat!("../guides/", $lang, "/05-monmon.md")),
            ),
            (
                "06-kotemon",
                include_str!(concat!("../guides/", $lang, "/06-kotemon.md")),
            ),
            (
                "07-kumamon",
                include_str!(concat!("../guides/", $lang, "/07-kumamon.md")),
            ),
            (
                "08-veemon",
                include_str!(concat!("../guides/", $lang, "/08-veemon.md")),
            ),
            (
                "09-gabumon",
                include_str!(concat!("../guides/", $lang, "/09-gabumon.md")),
            ),
            (
                "10-terriermon",
                include_str!(concat!("../guides/", $lang, "/10-terriermon.md")),
            ),
            (
                "11-betamon",
                include_str!(concat!("../guides/", $lang, "/11-betamon.md")),
            ),
            (
                "12-biyomon",
                include_str!(concat!("../guides/", $lang, "/12-biyomon.md")),
            ),
            (
                "13-elecmon",
                include_str!(concat!("../guides/", $lang, "/13-elecmon.md")),
            ),
        ]
    };
}

const BUILTIN_EN: &[(&str, &str)] = guide_set!("en");
const BUILTIN_DE: &[(&str, &str)] = guide_set!("de");
const BUILTIN_ES: &[(&str, &str)] = guide_set!("es");
const BUILTIN_PT: &[(&str, &str)] = guide_set!("pt");

fn builtin_for(lang: Language) -> &'static [(&'static str, &'static str)] {
    match lang {
        Language::En => BUILTIN_EN,
        Language::De => BUILTIN_DE,
        Language::Es => BUILTIN_ES,
        Language::Pt => BUILTIN_PT,
    }
}

pub fn external_dir(config_path: &Path) -> PathBuf {
    config_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("guides"), |parent| parent.join("guides"))
}

pub fn progress_path(config_path: &Path) -> PathBuf {
    config_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(
            || PathBuf::from(PROGRESS_FILE),
            |parent| parent.join(PROGRESS_FILE),
        )
}

pub fn load_progress(path: &Path) -> BTreeSet<String> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Progress>(&text).ok())
        .map(|progress| progress.completed)
        .unwrap_or_default()
}

pub fn set_completed(path: &Path, id: &str, completed: bool) -> io::Result<BTreeSet<String>> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 128 || trimmed.chars().any(char::is_control) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid guide ID.",
        ));
    }

    let mut set = load_progress(path);
    if completed {
        set.insert(trimmed.to_owned());
    } else {
        set.remove(trimmed);
    }

    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let payload = serde_json::to_string_pretty(&Progress {
        completed: set.clone(),
    })
    .map_err(io::Error::other)?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, format!("{payload}\n"))?;
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    Ok(set)
}

pub fn load_all(external: &Path, progress_file: &Path, lang: Language) -> Vec<Guide> {
    let completed = load_progress(progress_file);
    let default_cat = i18n::guide_default_category(lang);
    let mut by_id: BTreeMap<String, Guide> = builtin_for(lang)
        .iter()
        .map(|(id, raw)| {
            (
                (*id).to_owned(),
                parse_markdown(id, raw, GuideSource::BuiltIn, default_cat),
            )
        })
        .collect();

    if let Ok(entries) = fs::read_dir(external) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file()
                || path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_none_or(|ext| !ext.eq_ignore_ascii_case("md"))
            {
                continue;
            }
            if entry
                .metadata()
                .is_ok_and(|meta| meta.len() > MAX_GUIDE_BYTES)
            {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let id = stem.trim();
            if id.is_empty() {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            by_id.insert(
                id.to_owned(),
                parse_markdown(id, &raw, GuideSource::External, default_cat),
            );
        }
    }

    let mut guides: Vec<Guide> = by_id
        .into_values()
        .map(|mut guide| {
            guide.completed = guide.checkable && completed.contains(&guide.id);
            guide
        })
        .collect();
    guides.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    guides
}

pub fn parse_markdown(id: &str, raw: &str, source: GuideSource, default_category: &str) -> Guide {
    let normalized = raw.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (meta, body) = split_frontmatter(&normalized);

    let mut title = None;
    let mut category = None;
    let mut summary = None;
    let mut order = 100u32;
    let mut checkable = true;

    if let Some(header) = meta {
        for line in header.lines() {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.trim().trim_matches('"').trim_matches('\'').trim();
            if value.is_empty() {
                continue;
            }
            match key.trim().to_ascii_lowercase().as_str() {
                "title" => title = Some(value.to_owned()),
                "category" => category = Some(value.to_owned()),
                "summary" => summary = Some(value.to_owned()),
                "order" => {
                    if let Ok(parsed) = value.parse::<u32>() {
                        order = parsed;
                    }
                }
                "checkable" => {
                    if let Ok(parsed) = value.parse::<bool>() {
                        checkable = parsed;
                    }
                }
                _ => {}
            }
        }
    }

    let body = body.trim().to_owned();
    let title = title
        .or_else(|| first_heading(&body))
        .unwrap_or_else(|| fallback_title(id));
    let category = category.unwrap_or_else(|| default_category.to_owned());
    let summary = summary.unwrap_or_else(|| first_summary_line(&body));

    Guide {
        id: id.to_owned(),
        title,
        category,
        summary,
        order,
        checkable,
        completed: false,
        source,
        body,
    }
}

fn split_frontmatter(text: &str) -> (Option<&str>, &str) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return (None, text);
    };
    let Some((header, body)) = rest.split_once("\n---\n") else {
        return (None, text);
    };
    (Some(header), body)
}

fn first_heading(body: &str) -> Option<String> {
    body.lines()
        .find_map(|line| line.trim().strip_prefix("# ").map(|s| s.trim().to_owned()))
        .filter(|heading| !heading.is_empty())
}

fn first_summary_line(body: &str) -> String {
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with('>')
            || trimmed.starts_with('|')
            || trimmed.starts_with("```")
            || trimmed.starts_with("---")
            || trimmed.starts_with("- ")
        {
            continue;
        }
        return trimmed.chars().take(140).collect();
    }
    String::new()
}

fn fallback_title(id: &str) -> String {
    id.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '-' | '_'))
        .replace(['-', '_'], " ")
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frontmatter_and_fallbacks() {
        let guide = parse_markdown(
            "00-overview",
            "---\ntitle: Übersicht\ncategory: Übersicht\nsummary: Kurze Info.\norder: 0\ncheckable: false\n---\n\n# Übersicht\n\nHallo Welt.",
            GuideSource::External,
            "Allgemein",
        );
        assert_eq!(guide.title, "Übersicht");
        assert_eq!(guide.category, "Übersicht");
        assert_eq!(guide.summary, "Kurze Info.");
        assert_eq!(guide.order, 0);
        assert!(!guide.checkable);
        assert!(!guide.completed);
        assert_eq!(guide.source, GuideSource::External);

        let plain = parse_markdown(
            "99-my_custom_note",
            "# Eigene Notiz\n\nErster Absatz als Kurztext.\n",
            GuideSource::External,
            "Allgemein",
        );
        assert_eq!(plain.title, "Eigene Notiz");
        assert_eq!(plain.category, "Allgemein");
        assert_eq!(plain.summary, "Erster Absatz als Kurztext.");
        assert_eq!(plain.order, 100);
        assert!(plain.checkable);
    }

    #[test]
    fn all_languages_share_matching_guide_ids_order_and_checkable_flags() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let empty = dir.path().join("guides");
        let progress = dir.path().join(PROGRESS_FILE);
        let baseline = load_all(&empty, &progress, Language::En);
        assert_eq!(baseline.len(), 14);

        for lang in [Language::De, Language::Es, Language::Pt] {
            let localized = load_all(&empty, &progress, lang);
            assert_eq!(localized.len(), baseline.len());
            for (en, loc) in baseline.iter().zip(localized.iter()) {
                assert_eq!(loc.id, en.id);
                assert_eq!(loc.order, en.order);
                assert_eq!(loc.checkable, en.checkable);
                assert!(!loc.title.is_empty());
                assert!(!loc.summary.is_empty());
                assert!(!loc.body.is_empty());
            }
            assert_ne!(localized[0].title, baseline[0].title);
        }
        Ok(())
    }

    #[test]
    fn external_guides_extend_override_and_persist_completion() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let guides_dir = dir.path().join("guides");
        let progress_file = dir.path().join(PROGRESS_FILE);
        fs::create_dir_all(&guides_dir)?;
        fs::write(
            guides_dir.join("01-agumon.md"),
            "---\ntitle: Eigener Agumon-Guide\ncategory: Digimon\norder: 1\n---\n\nÜberschrieben.",
        )?;
        fs::write(
            guides_dir.join("50-raids.md"),
            "---\ntitle: Raid-Notizen\ncategory: Multiplayer\norder: 50\n---\n\nRaid-Tipps.",
        )?;
        fs::write(guides_dir.join("ignore.txt"), "not markdown")?;

        set_completed(&progress_file, "01-agumon", true)?;
        set_completed(&progress_file, "50-raids", true)?;
        set_completed(&progress_file, "00-dri-overview", true)?;

        let guides = load_all(&guides_dir, &progress_file, Language::De);
        assert!(guides.len() > BUILTIN_DE.len());
        let overview = guides.iter().find(|g| g.id == "00-dri-overview").unwrap();
        assert!(!overview.checkable);
        assert!(!overview.completed);
        let agumon = guides.iter().find(|g| g.id == "01-agumon").unwrap();
        assert_eq!(agumon.title, "Eigener Agumon-Guide");
        assert_eq!(agumon.source, GuideSource::External);
        assert!(agumon.completed);
        let raids = guides.iter().find(|g| g.id == "50-raids").unwrap();
        assert!(raids.completed);
        assert!(!guides.iter().any(|g| g.id == "ignore"));

        // Completion state must carry over identically when switching languages.
        let guides_en = load_all(&guides_dir, &progress_file, Language::En);
        assert!(
            guides_en
                .iter()
                .find(|g| g.id == "01-agumon")
                .unwrap()
                .completed
        );

        set_completed(&progress_file, "01-agumon", false)?;
        let reloaded = load_all(&guides_dir, &progress_file, Language::De);
        assert!(
            !reloaded
                .iter()
                .find(|g| g.id == "01-agumon")
                .unwrap()
                .completed
        );
        assert!(
            reloaded
                .iter()
                .find(|g| g.id == "50-raids")
                .unwrap()
                .completed
        );
        Ok(())
    }
}
