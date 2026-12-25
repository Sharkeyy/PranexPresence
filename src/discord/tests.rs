use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::rc::Rc;

use super::*;
use crate::{parser, state::Outcome};

const SESSION: Session = Session {
    pid: 123,
    started: UNIX_EPOCH,
};

fn exploring() -> GameState {
    let mut state = GameState::default();
    for line in include_str!("../../tests/fixtures/session.txt")
        .lines()
        .take(3)
    {
        state.apply(parser::parse(line).expect("fixture event"));
    }
    state
}

fn default_assets() -> Value {
    json!({
        "large_image": "presence_large",
        "large_text": "PranexWorld DW3 Online"
    })
}

#[test]
fn log_batch_sends_only_final_opponent_and_handles_log_loss() -> io::Result<()> {
    use crate::watcher::Watcher;
    use std::{fs, io::Write};
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("Player.log");
    fs::write(&path, "[cartel] East Sector / Forest Inn\n")?;
    let peer = Peer::default();
    let mut discord = Discord::with_config(DiscordConfig::default(), Language::De, false);
    let mut watcher = Watcher::default();
    let now = Instant::now();
    let mut poll = |seconds| -> io::Result<()> {
        watcher.poll(&path, SESSION.started, |_| {})?;
        discord.tick(
            Some((SESSION, watcher.state())),
            now + Duration::from_secs(seconds),
            |id| peer.connect(id),
        );
        Ok(())
    };
    poll(0)?;
    let mut writer = fs::OpenOptions::new().append(true).open(&path)?;
    writeln!(writer, "[pelea] Pelea desde el campo: dw3:0x001")?;
    writeln!(
        writer,
        "[pelea]   enemigo 0: Tapirmon (M002DEMO) HP 32/32 PM 12/12"
    )?;
    poll(5)?;
    drop(writer);
    fs::remove_file(&path)?;
    poll(10)?;
    let sent = peer.outgoing.borrow();
    assert_eq!(sent.len(), 4);
    for (_, packet) in &sent[1..] {
        assert_eq!(packet["args"]["activity"]["assets"], default_assets());
    }
    let fight = &sent[2].1["args"]["activity"];
    assert_eq!(fight["details"], "Fighting Tapirmon");
    assert_eq!(fight["state"], "East Sector — Forest Inn");
    assert_eq!(
        sent[3].1["args"]["activity"],
        json!({
            "type": 0, "name": "PranexWorld DW3 Online", "timestamps": {"start": 0},
            "assets": default_assets()
        })
    );
    Ok(())
}

#[test]
fn missing_discord_does_not_queue_old_events_or_reconnect_after_exit() {
    let mut discord = Discord::<Peer>::with_config(DiscordConfig::default(), Language::De, false);
    let now = Instant::now();
    let state = exploring();
    let game = Some((SESSION, &state));
    discord.tick(game, now, |_| Err(io::ErrorKind::NotFound.into()));
    discord.tick(game, now + Duration::from_secs(8), |_| unreachable!());
    discord.tick(None, now + Duration::from_secs(9), |_| unreachable!());
    discord.tick(None, now + Duration::from_secs(12), |_| unreachable!());
    assert!(discord.retry_at.is_none());
    assert!(discord.last_sent.is_none());
}

#[test]
fn exploration_battle_and_results_share_one_process_start() {
    let session = Session {
        started: UNIX_EPOCH + Duration::from_secs(1700000000),
        ..SESSION
    };
    let config = DiscordConfig::default();
    let mut state = exploring();
    let normal = activity(&config, session, &state);
    assert_eq!(
        normal,
        json!({
            "type": 0, "name": "PranexWorld DW3 Online",
            "details": "Central Sector — Central Park",
            "assets": default_assets(),
            "timestamps": { "start": 1700000000 }
        })
    );
    let with_team = DiscordConfig {
        show_team: true,
        ..DiscordConfig::default()
    };
    assert_eq!(
        activity(&with_team, session, &state)["state"],
        "Veemon Lv. 3 | Guilmon Lv. 2 | Agumon Lv. 2"
    );
    state.battle = Battle::Active {
        enemy: None,
        coop: None,
    };
    assert_eq!(activity(&config, session, &state)["details"], "In battle");
    state.battle = Battle::Active {
        enemy: Some("Tapirmon".into()),
        coop: None,
    };
    let fight = activity(&config, session, &state);
    assert_eq!(fight["details"], "Fighting Tapirmon");
    assert_eq!(fight["state"], normal["details"]);
    assert_eq!(fight["timestamps"], normal["timestamps"]);
    assert_eq!(fight["assets"], normal["assets"]);
    for result in [Outcome::Victory, Outcome::Defeat] {
        state.battle = Battle::Finished(result);
        assert_eq!(activity(&config, session, &state), normal);
    }
}

#[test]
fn disabled_fields_are_absent_in_all_modes() {
    let mut config = DiscordConfig {
        show_location: false,
        show_team: false,
        show_battle: false,
        show_party: false,
        show_elapsed: false,
        large_image: Some(String::new()),
        ..DiscordConfig::default()
    };
    let mut state = exploring();
    state.party = Some(crate::state::Party { size: Some(2) });
    let minimal = json!({"type": 0, "name": "PranexWorld DW3 Online"});
    assert_eq!(activity(&config, SESSION, &state), minimal);
    state.battle = Battle::Active {
        enemy: Some("Tapirmon".into()),
        coop: Some(2),
    };
    assert_eq!(activity(&config, SESSION, &state), minimal);
    config.show_battle = true;
    assert_eq!(
        activity(&config, SESSION, &state),
        json!({"type": 0, "name": "PranexWorld DW3 Online", "details": "Fighting Tapirmon"})
    );
    config.show_battle = false;
    config.activity_name = Some(String::new());
    assert_eq!(
        activity(&config, SESSION, &state),
        json!({"type": 0, "details": "PranexWorld DW3 Online"})
    );
}

#[test]
fn party_and_coop_status_display_and_toggle() {
    use crate::state::Party;

    let mut config = DiscordConfig::default();
    let mut state = exploring();
    state.party = Some(Party { size: None });
    assert_eq!(activity(&config, SESSION, &state)["state"], "In a Party");

    state.party = Some(Party { size: Some(2) });
    assert_eq!(
        activity(&config, SESSION, &state)["state"],
        "In a Party (2)"
    );

    config.show_team = true;
    assert_eq!(
        activity(&config, SESSION, &state)["state"],
        "In a Party (2) · Veemon Lv. 3 | Guilmon Lv. 2 | Agumon Lv. 2"
    );

    state.battle = Battle::Active {
        enemy: Some("Tapirmon".into()),
        coop: Some(2),
    };
    let coop_single = activity(&config, SESSION, &state);
    assert_eq!(coop_single["details"], "Co-op Fighting Tapirmon");
    assert_eq!(coop_single["state"], "Central Sector — Central Park");

    state.battle = Battle::Active {
        enemy: None,
        coop: Some(2),
    };
    assert_eq!(
        activity(&config, SESSION, &state)["details"],
        "Co-op battle (2 players)"
    );

    config.show_party = false;
    assert_eq!(activity(&config, SESSION, &state)["details"], "In battle");
    state.battle = Battle::Idle;
    assert_eq!(
        activity(&config, SESSION, &state)["state"],
        "Veemon Lv. 3 | Guilmon Lv. 2 | Agumon Lv. 2"
    );
}

#[test]
fn custom_application_id_omits_default_assets() {
    let config = DiscordConfig {
        application_id: "123456789012345678".into(),
        ..DiscordConfig::default()
    };
    assert!(
        activity(&config, SESSION, &exploring())
            .get("assets")
            .is_none()
    );
}

#[test]
fn optional_assets_buttons_and_utf8_limits() {
    let config = DiscordConfig {
        show_team: true,
        large_image: Some("demo_large".into()),
        small_image: Some("demo_small".into()),
        website_url: Some("https://example.org/".into()),
        discord_url: Some("https://discord.gg/example".into()),
        ..DiscordConfig::default()
    };
    let mut state = exploring();
    state.team[0].name = "A".to_owned() + &"ä".repeat(64);
    let rich = activity(&config, SESSION, &state);
    assert_eq!(
        rich["assets"],
        json!({"large_image":"demo_large","small_image":"demo_small"})
    );
    assert_eq!(rich["buttons"].as_array().unwrap().len(), 2);
    assert_eq!(rich["buttons"][0]["url"], "https://example.org/");
    assert_eq!(rich["state"].as_str().unwrap().len(), 127);
}

#[test]
fn live_config_toggle_applies_immediately_and_tracks_connection_status() {
    let first = Peer::default();
    let second = Peer::default();
    let mut discord = Discord::with_config(DiscordConfig::default(), Language::De, false);
    let state = exploring();
    let now = Instant::now();
    assert_eq!(*discord.status(), ConnectionStatus::Idle);

    discord.tick(Some((SESSION, &state)), now, |id| first.connect(id));
    assert_eq!(*discord.status(), ConnectionStatus::Connected);
    assert!(first.outgoing.borrow()[1].1["args"]["activity"]["state"].is_null());

    // Enabling show_team must bypass the 5-second rate limit immediately.
    discord.set_config(DiscordConfig {
        show_team: true,
        ..DiscordConfig::default()
    });
    discord.tick(
        Some((SESSION, &state)),
        now + Duration::from_secs(1),
        |_| unreachable!(),
    );
    assert_eq!(
        first.outgoing.borrow()[2].1["args"]["activity"]["state"],
        "Veemon Lv. 3 | Guilmon Lv. 2 | Agumon Lv. 2"
    );

    // Switching application_id clears the old session and reconnects cleanly.
    discord.set_config(DiscordConfig {
        application_id: "123456789012345678".into(),
        ..DiscordConfig::default()
    });
    assert_eq!(*discord.status(), ConnectionStatus::Idle);
    discord.tick(
        Some((SESSION, &state)),
        now + Duration::from_secs(2),
        |id| second.connect(id),
    );
    assert_eq!(
        second.outgoing.borrow()[0].1["client_id"],
        "123456789012345678"
    );
    assert_eq!(*discord.status(), ConnectionStatus::Connected);
}

// A byte-level in-memory peer. Replies arrive in fragments, just like a pipe.
#[derive(Default, Clone)]
struct Peer {
    incoming: Rc<RefCell<VecDeque<u8>>>,
    outgoing: Rc<RefCell<Vec<(u32, Value)>>>,
    disconnected: Rc<Cell<bool>>,
}

impl Peer {
    fn reply(&self, opcode: u32, body: Value) {
        let bytes = body.to_string().into_bytes();
        let mut incoming = self.incoming.borrow_mut();
        incoming.extend(opcode.to_le_bytes());
        incoming.extend((bytes.len() as u32).to_le_bytes());
        incoming.extend(bytes);
    }

    fn connect(&self, id: &str) -> io::Result<rpc::Client<Self>> {
        self.reply(1, json!({"cmd":"DISPATCH","evt":"READY"}));
        rpc::Client::handshake(self.clone(), id, Language::De)
    }
}

impl rpc::Pipe for Peer {
    fn available(&self) -> io::Result<usize> {
        if self.disconnected.get() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        Ok(self.incoming.borrow().len().min(3))
    }
}

impl Read for Peer {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.incoming.borrow_mut().read(buf)
    }
}

impl Write for Peer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let opcode = u32::from_le_bytes(bytes[..4].try_into().unwrap());
        let size = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        assert_eq!(size as usize, bytes.len() - 8);
        let message: Value = serde_json::from_slice(&bytes[8..])?;
        if opcode == 1 {
            assert_eq!(message["cmd"], "SET_ACTIVITY");
            assert_eq!(message["args"]["pid"], std::process::id());
            self.reply(
                1,
                json!({"cmd":"SET_ACTIVITY","evt":null,"nonce":message["nonce"]}),
            );
        }
        self.outgoing.borrow_mut().push((opcode, message));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn handshake_sends_only_id_and_handles_ping() -> io::Result<()> {
    let peer = Peer::default();
    peer.reply(3, json!({"ping":"example"}));
    let _client = peer.connect("123456789012345678")?;
    let sent = peer.outgoing.borrow();
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0],
        (0, json!({"client_id":"123456789012345678","v":1}))
    );
    assert_eq!(sent[1], (4, json!({"ping":"example"})));
    Ok(())
}

#[test]
fn rejected_handshakes_and_oversized_packets_are_never_accepted() {
    let peer = Peer::default();
    peer.reply(2, json!({"code":4000,"message":"private response"}));
    let error = rpc::Client::handshake(peer.clone(), "123", Language::De)
        .err()
        .unwrap();
    assert!(error.to_string().contains("Application ID"));
    assert!(!error.to_string().contains("private"));
    peer.incoming
        .borrow_mut()
        .extend([1, 0, 0, 0, 255, 255, 255, 255]);
    assert!(rpc::Client::handshake(peer, "123", Language::De).is_err());
}

#[test]
fn ignores_unrelated_reply_and_reports_set_activity_failure() -> io::Result<()> {
    let peer = Peer::default();
    let mut client = peer.connect("123")?;
    peer.reply(1, json!({"cmd":"SET_ACTIVITY","nonce":"wrong"}));
    peer.reply(
        1,
        json!({"cmd":"SET_ACTIVITY","evt":"ERROR","nonce":"1",
                        "data":{"code":4000,"message":"private response"}}),
    );
    let error = client.set_activity(Some(&json!({"type":0}))).unwrap_err();
    assert!(error.to_string().contains("4000"));
    assert!(!error.to_string().contains("private"));
    Ok(())
}

#[test]
fn coalesces_changes_skips_duplicates_and_clears_immediately_on_exit() {
    let peer = Peer::default();
    let mut discord = Discord::with_config(DiscordConfig::default(), Language::De, false);
    let mut state = exploring();
    let start = Instant::now();
    let mut tick = |game: Option<&GameState>, t| {
        discord.tick(
            game.map(|s| (SESSION, s)),
            start + Duration::from_secs(t),
            |id| peer.connect(id),
        );
    };
    tick(None, 0);
    assert!(peer.outgoing.borrow().is_empty());
    tick(Some(&state), 1);
    tick(Some(&state), 6);
    state.battle = Battle::Active {
        enemy: None,
        coop: None,
    };
    tick(Some(&state), 7);
    state.battle = Battle::Active {
        enemy: Some("Tapirmon".into()),
        coop: None,
    };
    tick(Some(&state), 8);
    tick(Some(&state), 12);
    tick(None, 13);
    tick(None, 14);
    let sent = peer.outgoing.borrow();
    assert_eq!(sent.len(), 5);
    assert_eq!(sent[2].1["args"]["activity"]["details"], "In battle");
    assert_eq!(
        sent[3].1["args"]["activity"]["details"],
        "Fighting Tapirmon"
    );
    assert_eq!(sent[4].1["args"]["activity"], Value::Null);
}

#[test]
fn disconnect_while_idle_retries_and_restores_latest_snapshot() {
    let first = Peer::default();
    let second = Peer::default();
    let mut discord = Discord::with_config(DiscordConfig::default(), Language::De, false);
    let mut state = exploring();
    let now = Instant::now();
    let game = Some((SESSION, &state));
    discord.tick(game, now, |id| first.connect(id));
    first.disconnected.set(true);
    discord.tick(game, now + Duration::from_secs(1), |_| unreachable!());
    discord.tick(game, now + Duration::from_secs(8), |_| unreachable!());
    state.battle = Battle::Active {
        enemy: Some("Tapirmon".into()),
        coop: None,
    };
    discord.tick(
        Some((SESSION, &state)),
        now + Duration::from_secs(11),
        |id| second.connect(id),
    );
    assert_eq!(
        second.outgoing.borrow()[1].1["args"]["activity"]["details"],
        "Fighting Tapirmon"
    );
    let new_session = Session {
        started: UNIX_EPOCH + Duration::from_secs(50),
        ..SESSION
    };
    discord.tick(
        Some((new_session, &GameState::default())),
        now + Duration::from_secs(12),
        |id| second.connect(id),
    );
    let sent = second.outgoing.borrow();
    assert_eq!(sent[2].1["args"]["activity"], Value::Null);
    assert_eq!(sent[4].1["args"]["activity"]["timestamps"]["start"], 50);
    assert_eq!(
        sent[4].1["args"]["activity"]["name"],
        "PranexWorld DW3 Online"
    );
    assert!(sent[4].1["args"]["activity"].get("details").is_none());
}
