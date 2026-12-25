use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

use crate::state::{Event, Location, Member, Outcome};

// Only accept short, printable game labels. Never forward a raw message or JSON.
static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\p{L}0-9][\p{L}\p{M}0-9 ._'’&()\-]{0,63}$").expect("valid label pattern")
});
static MEMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(.+?) Nv ([1-9][0-9]{0,2})(?: (?:EXP [0-9]+ )?HP [0-9]+/[0-9]+ PM [0-9]+/[0-9]+)?$",
    )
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
        "[puente" => bridge(body),
        "[d-terminal" => d_terminal(body),
        "[menu" => menu(body),
        "[escena" => scene(body),
        "[pelea" => battle(body),
        _ => None,
    }
}

fn parse_roster(roster: &str) -> Option<Vec<Member>> {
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
    (!team.is_empty()).then_some(team)
}

fn field(body: &str) -> Option<Event> {
    if body.starts_with("equipo cambiado en el menú (") && body.contains("):") {
        return Some(Event::TeamChanged);
    }
    let (_, roster) = body.strip_prefix("partida:")?.split_once(" equipo ")?;
    Some(Event::TeamSnapshot(parse_roster(roster)?))
}

fn bridge(body: &str) -> Option<Event> {
    // Post-battle snapshot: `[puente] partida: bits 72, EXP DV 784; Guilmon Nv 7 EXP ...`
    if let Some(rest) = body.strip_prefix("partida:") {
        let (_, roster) = rest.split_once("; ")?;
        return Some(Event::TeamSnapshot(parse_roster(roster)?));
    }
    // Battle-start snapshot: `[puente] Pelea ...; equipo Veemon Nv 15 HP ..., ...`
    if body.starts_with("Pelea ")
        && let Some((_, roster)) = body.split_once("; equipo ")
    {
        return Some(Event::TeamSnapshot(parse_roster(roster)?));
    }
    None
}

fn d_terminal(body: &str) -> Option<Event> {
    let status = body.strip_prefix("estado ")?;
    // Ignore status lines reported for other remote players on the same map.
    if status.contains("(remoto:") {
        return None;
    }
    match status.trim() {
        "Party" => Some(Event::PartyActive),
        "Combate" | "" => None,
        _ => Some(Event::PartyLeft),
    }
}

fn menu(body: &str) -> Option<Event> {
    match body {
        "mensaje: Saliste de la party." => Some(Event::PartyLeft),
        _ => None,
    }
}

fn scene(body: &str) -> Option<Event> {
    let (_, members) = body.split_once(") en grupo: ")?;
    let count = members
        .split(',')
        .filter(|entry| !entry.trim().is_empty())
        .count();
    (2..=16)
        .contains(&count)
        .then_some(Event::PartySize(count as u8))
}

/// Counts party entries of the form `Name (status, map, state), ...` without keeping player names.
fn count_party_entries(roster: &str) -> Option<u8> {
    let mut depth = 0usize;
    let mut count = 0usize;
    for ch in roster.chars() {
        match ch {
            '(' => depth += 1,
            ')' => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
                if depth == 0 {
                    count += 1;
                }
            }
            _ => {}
        }
    }
    (depth == 0 && (2..=16).contains(&count)).then_some(count as u8)
}

fn battle(body: &str) -> Option<Event> {
    if (body.starts_with("pelea en grupo ") || body.starts_with("pelea sola "))
        && let Some((_, roster)) = body.split_once("; party: ")
    {
        return count_party_entries(roster).map(Event::PartySize);
    }
    if body.starts_with("Modo: ")
        && let Some((_, coop)) = body.split_once(", coop ")
    {
        let players: u8 = coop.split_whitespace().next()?.parse().ok()?;
        return (2..=16)
            .contains(&players)
            .then_some(Event::CoopBattle(players));
    }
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
    use crate::state::{Battle, GameState, Party};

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
    fn team_updates_from_field_and_bridge_snapshots() {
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
            "[puente] partida: bits 72, EXP DV 120; Veemon Nv 4 EXP 90 HP 140/140 PM 95/95, Guilmon Nv 3 EXP 40 HP 110/110 PM 70/70",
        );
        assert_eq!(state.team[0].level, 4);
        assert_eq!(state.team[1].level, 3);
        apply(
            &mut state,
            "[puente] Pelea dw3:0x21D:7: grupo 0x36, arena 0x08; equipo Guilmon Nv 5 HP 180/180 PM 90/90",
        );
        assert_eq!(state.team.len(), 1);
        assert_eq!(state.team[0].name, "Guilmon");
        assert_eq!(state.team[0].level, 5);
        apply(
            &mut state,
            "[campo] equipo cambiado en el menú (Agumon): se guarda",
        );
        assert!(state.team.is_empty());
    }

    #[test]
    fn party_and_coop_battles_track_size_and_ignore_remote_players() {
        let mut state = GameState::default();
        assert_eq!(
            parse("[d-terminal] estado Party (remoto:DemoPlayer (P001PLAY@202))"),
            None
        );
        assert_eq!(parse("[d-terminal] estado Combate"), None);

        assert!(apply(&mut state, "[d-terminal] estado Party"));
        assert_eq!(state.party, Some(Party { size: None }));

        assert!(apply(
            &mut state,
            "[pelea] pelea en grupo en 0x227: entraron PlayerOne, PlayerTwo; no entraron ; party: PlayerOne (en línea, 0x227, libre), PlayerTwo (en línea, 0x227, libre)"
        ));
        assert_eq!(state.party, Some(Party { size: Some(2) }));
        // Repeated `estado Party` must keep the confirmed party size.
        assert!(!apply(&mut state, "[d-terminal] estado Party"));
        assert_eq!(state.party, Some(Party { size: Some(2) }));

        assert!(apply(
            &mut state,
            "[pelea] Pelea desde el campo: dw3:0x227:zona1:0"
        ));
        assert!(apply(
            &mut state,
            "[pelea] Modo: mejorado, coop 2 jugadores (salvaje)"
        ));
        assert!(apply(
            &mut state,
            "[pelea]   enemigo 0: Tapirmon (M002DEMO) HP 25/25 PM 1/1"
        ));
        assert_eq!(
            state.battle,
            Battle::Active {
                enemy: Some("Tapirmon".into()),
                coop: Some(2),
            }
        );
        // Multi-enemy fights clear the single enemy name while keeping co-op active.
        assert!(apply(
            &mut state,
            "[pelea]   enemigo 1: Tapirmon (M002DEMO) HP 25/25 PM 1/1"
        ));
        assert_eq!(
            state.battle,
            Battle::Active {
                enemy: None,
                coop: Some(2),
            }
        );

        assert!(apply(
            &mut state,
            "[escena] abc123 (3941888) en grupo: PlayerOne, PlayerTwo, PlayerThree"
        ));
        assert_eq!(state.party, Some(Party { size: Some(3) }));

        assert!(apply(&mut state, "[menu] mensaje: Saliste de la party."));
        assert_eq!(state.party, None);
        assert!(!apply(&mut state, "[d-terminal] estado Vip"));

        // Leaving via non-Party d-terminal state also clears party (e.g. disband/kick).
        assert!(apply(&mut state, "[d-terminal] estado Party"));
        assert!(apply(&mut state, "[d-terminal] estado Normal"));
        assert_eq!(state.party, None);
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
                enemy: Some("Tapirmon".into()),
                coop: None,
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
        assert_eq!(
            state.battle,
            Battle::Active {
                enemy: None,
                coop: None,
            }
        );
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
            "[d-terminal] modo 3",
            "[d-terminal] estado Party (remoto:Other)",
            "[d-terminal] estado Vip (remoto:Other)",
            "[pelea] Modo: mejorado",
            "[pelea] Modo: mejorado, coop 1 jugador (salvaje)",
            "[pelea] pelea sola en 0x227: entraron Solo; party: Solo (en línea, 0x227, libre)",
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
