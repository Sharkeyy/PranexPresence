use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

const MAX_GUIDE_BYTES: u64 = 512 * 1024;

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
    pub source: GuideSource,
    pub body: String,
}

const BUILTIN_GUIDES: &[(&str, &str)] = &[(
    "01-all-13-digimon",
    include_str!("../guides/01-all-13-digimon.md"),
)];

pub fn external_dir(config_path: &Path) -> PathBuf {
    config_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("guides"), |parent| parent.join("guides"))
}

pub fn load_all(external: &Path) -> Vec<Guide> {
    let mut by_id: BTreeMap<String, Guide> = BUILTIN_GUIDES
        .iter()
        .map(|(id, raw)| {
            (
                (*id).to_owned(),
                parse_markdown(id, raw, GuideSource::BuiltIn),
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
                parse_markdown(id, &raw, GuideSource::External),
            );
        }
    }

    let mut guides: Vec<Guide> = by_id.into_values().collect();
    guides.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    guides
}

pub fn parse_markdown(id: &str, raw: &str, source: GuideSource) -> Guide {
    let normalized = raw.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (meta, body) = split_frontmatter(&normalized);

    let mut title = None;
    let mut category = None;
    let mut summary = None;
    let mut order = 100u32;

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
                _ => {}
            }
        }
    }

    let body = body.trim().to_owned();
    let title = title
        .or_else(|| first_heading(&body))
        .unwrap_or_else(|| fallback_title(id));
    let category = category.unwrap_or_else(|| "Allgemein".into());
    let summary = summary.unwrap_or_else(|| first_summary_line(&body));

    Guide {
        id: id.to_owned(),
        title,
        category,
        summary,
        order,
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
            "05-bosses",
            "---\ntitle: Boss-Guide\ncategory: Kämpfe\nsummary: Tipps für starke Gegner.\norder: 15\n---\n\n# Boss-Guide\n\nHallo Welt.",
            GuideSource::External,
        );
        assert_eq!(guide.title, "Boss-Guide");
        assert_eq!(guide.category, "Kämpfe");
        assert_eq!(guide.summary, "Tipps für starke Gegner.");
        assert_eq!(guide.order, 15);
        assert_eq!(guide.source, GuideSource::External);
        assert!(guide.body.starts_with("# Boss-Guide"));

        let plain = parse_markdown(
            "99-my_custom_note",
            "# Eigene Notiz\n\nErster Absatz als Kurztext.\n",
            GuideSource::External,
        );
        assert_eq!(plain.title, "Eigene Notiz");
        assert_eq!(plain.category, "Allgemein");
        assert_eq!(plain.summary, "Erster Absatz als Kurztext.");
        assert_eq!(plain.order, 100);
    }

    #[test]
    fn external_guides_extend_and_override_builtins() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        fs::write(
            dir.path().join("01-all-13-digimon.md"),
            "---\ntitle: Eigener Digimon-Guide\ncategory: Custom\norder: 1\n---\n\nÜberschrieben.",
        )?;
        fs::write(
            dir.path().join("50-raids.md"),
            "---\ntitle: Raid-Notizen\ncategory: Multiplayer\norder: 50\n---\n\nRaid-Tipps.",
        )?;
        fs::write(dir.path().join("ignore.txt"), "not markdown")?;

        let guides = load_all(dir.path());
        assert!(guides.len() > BUILTIN_GUIDES.len());
        assert_eq!(guides[0].id, "01-all-13-digimon");
        assert_eq!(guides[0].title, "Eigener Digimon-Guide");
        assert_eq!(guides[0].source, GuideSource::External);
        assert!(guides.iter().any(|g| g.id == "50-raids"));
        assert!(!guides.iter().any(|g| g.id == "ignore"));
        Ok(())
    }
}
