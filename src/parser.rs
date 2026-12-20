use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

use crate::state::{Event, Location, Member, Outcome};

// Only accept short, printable game labels. Never forward a raw message or JSON.
static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\p{L}0-9][\p{L}\p{M}0-9 ._'’&()\-]{0,63}$").expect("valid label pattern")
});
static MEMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.+?) Nv ([1-9][0-9]{0,2})(?: EXP [0-9]+ HP [0-9]+/[0-9]+ PM [0-9]+/[0-9]+)?$")
        .expect("valid member pattern")
});
static ENEMY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^enemigo ([0-9]+): (.+?) \([A-Za-z0-9_|-]+\) HP [0-9]+/[0-9]+ PM [0-9]+/[0-9]+$")
        .expect("valid enemy pattern")
});

fn label(text: &str) -> Option<String> {
    let text = text.trim();
    LABEL.is_match(text).then(|| text.to_owned())
}

pub fn parse(line: &str) -> Option<Event> {
    let (tag, body) = line.trim().split_once(']')?;
    let body = body.trim();
    match tag {
        "[cartel" => {
            let (area, map) = body.split_once('/')?;
            Some(Event::MapLoaded(Location {
                area: Some(label(area)?),
                map: label(map)?,
            }))
        }
        "[minimapa" => {
            let (_, map) = body.rsplit_once("lugar \"")?;
            Some(Event::MapLoaded(Location {
                area: None,
                map: label(map.strip_suffix('"')?)?,
            }))
        }
        "[campo" => field(body),
        "[pelea" => battle(body),
        _ => None,
    }
}

fn field(body: &str) -> Option<Event> {
    if body.starts_with("equipo cambiado en el menú (") && body.contains("):") {
        return Some(Event::TeamChanged);
    }
    let (_, roster) = body.strip_prefix("partida:")?.split_once(" equipo ")?;
    let team = roster
        .split(',')
        .map(|entry| {
            let captures = MEMBER.captures(entry.trim())?;
            Some(Member {
                name: label(&captures[1])?,
                level: captures[2].parse().ok()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Event::TeamSnapshot(team))
}

fn battle(body: &str) -> Option<Event> {
    if (body.starts_with("salvajes a la zona (") && body.contains("): nivel "))
        || body.starts_with("Pelea desde el campo: dw3:")
    {
        return Some(Event::BattleStarted);
    }
    if let Some(arena) = body.strip_prefix("Arena: 0x")
        && u32::from_str_radix(arena.split_whitespace().next()?, 16).is_ok()
    {
        return Some(Event::ArenaLoaded);
    }
    if let Some(captures) = ENEMY.captures(body) {
        let name = label(&captures[2])?;
        // Do not guess which opponent is active in a multi-enemy fight.
        return Some(Event::Enemy((&captures[1] == "0").then_some(name)));
    }
    if let Some(result) = body.strip_prefix("RESULTADO ") {
        return outcome(result.split_whitespace().next()?);
    }

    // Only the final JSON event is relevant. The frame number is optional.
    if !body.contains("\"resultado\"") {
        return None;
    }
    let (frame, _) = body.split_once('{')?;
    if !frame.trim().bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    #[derive(Deserialize)]
    struct ResultMessage<'a> {
        resultado: &'a str,
        tipo: Option<&'a str>,
    }
    let message: ResultMessage = serde_json::from_str(&body[frame.len()..]).ok()?;
    match message.tipo {
        Some("fin") | None => outcome(message.resultado),
        _ => None,
    }
}

fn outcome(result: &str) -> Option<Event> {
    match result {
        "victoria" => Some(Event::BattleEnded(Outcome::Victory)),
        "derrota" => Some(Event::BattleEnded(Outcome::Defeat)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{Battle, GameState};

    fn apply(state: &mut GameState, line: &str) -> bool {
        state.apply(parse(line).expect("known event"))
    }

    #[test]
    fn minimap_preserves_matching_area_and_forgets_unrelated_one() {
        let mut state = GameState::default();
        apply(&mut state, "[cartel] Asuka City / Smith's Shop");
        assert!(!apply(
            &mut state,
            r#"[minimapa] 0x001 lugar "Smith's Shop""#
        ));
        assert_eq!(
            state.location.as_ref().unwrap().area.as_deref(),
            Some("Asuka City")
        );
        apply(&mut state, r#"[minimapa] 0x002 lugar "Central Park""#);
        assert_eq!(
            state.location,
            Some(Location {
                map: "Central Park".into(),
                area: None
            })
        );
    }

    #[test]
    fn team_is_a_snapshot_not_an_experience_estimate() {
        let mut state = GameState::default();
        apply(
            &mut state,
            "[campo] partida: pack A, bits 5, equipo Veemon Nv 3 EXP 30 HP 120/120 PM 90/90, Guilmon Nv 2 EXP 16 HP 96/96 PM 58/58",
        );
        assert_eq!(state.team.len(), 2);
        assert_eq!(
            state.team[1],
            Member {
                name: "Guilmon".into(),
                level: 2
            }
        );
        assert!(parse("[pelea] premio: slot 0 ExVeemon +500 EXP").is_none());
        assert!(parse("[pelea]   jugador 0: ExVeemon (M001DEMO) HP 42/50 PM 25/25").is_none());
        apply(
            &mut state,
            r#"[pelea] 99 {"resultado":"victoria","exp":[{"slot":0,"exp":500}],"tipo":"fin"}"#,
        );
        assert_eq!(state.team[0].level, 3);
        apply(
            &mut state,
            "[campo] equipo cambiado en el menú (Agumon): se guarda",
        );
        assert!(state.team.is_empty());
    }

    #[test]
    fn redundant_battle_markers_keep_the_enemy_and_count_one_result() {
        let mut state = GameState::default();
        assert!(apply(
            &mut state,
            "[pelea] salvajes a la zona (NZ): nivel 1, premios 3 EXP / 5 bits"
        ));
        assert!(!apply(
            &mut state,
            "[pelea] Pelea desde el campo: dw3:0x001"
        ));
        apply(
            &mut state,
            "[pelea]   enemigo 0: Tapirmon (M002DEMO) HP 25/25 PM 1/1",
        );
        assert!(!apply(&mut state, "[pelea] Arena: 0x01 (DEMO)"));
        assert_eq!(
            state.battle,
            Battle::Active {
                enemy: Some("Tapirmon".into())
            }
        );
        assert!(apply(
            &mut state,
            r#"[pelea] 123 {"tipo":"fin","resultado":"derrota"}"#
        ));
        assert!(!apply(
            &mut state,
            "[pelea] RESULTADO derrota (tiempo de cola 3, 10 VSync)"
        ));
        assert_eq!(state.battle, Battle::Finished(Outcome::Defeat));
        assert!(apply(&mut state, "[pelea] Arena: 0x02 (DEMO)"));
        assert_eq!(state.battle, Battle::Active { enemy: None });
        apply(&mut state, "[cartel] Central Sector / Central Park");
        assert_eq!(state.battle, Battle::Idle);
    }

    #[test]
    fn handles_text_or_json_result_alone() {
        let victory = Some(Event::BattleEnded(Outcome::Victory));
        assert_eq!(parse("[pelea] RESULTADO victoria"), victory);
        assert_eq!(parse(r#"[pelea] {"resultado":"victoria"}"#), victory);
    }

    #[test]
    fn malformed_or_unrelated_messages_do_not_become_status() {
        for line in [
            "",
            "[cartel] /",
            "[cartel] A / B / C",
            "other [cartel] Sector / Park",
            "[cartel] Sector / Map\u{1b}[0m",
            "[minimapa] lugar \"Unclosed",
            "[campo] partida: pack A, bits 1, equipo Veemon Nv 0",
            "[campo] partida: pack A, bits 1, equipo Agumon Nv 1, Bad Nv x",
            "[pelea] enemigo 0: ???",
            "[pelea] Arena: 0x???",
            "[pelea] salvajes a la zona (",
            "[pelea] RESULTADO unknown",
            r#"[pelea] 1 {"resultado":"derrota""#,
            r#"[pelea] 2 {"tipo":"info","resultado":"victoria"}"#,
            r#"[other] {"resultado":"victoria"}"#,
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
    }
}
