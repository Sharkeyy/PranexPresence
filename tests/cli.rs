use std::process::Command;

#[test]
fn replay_runs_without_game_config_or_discord() {
    let dir = tempfile::tempdir().expect("create isolated working directory");
    let output = Command::new(env!("CARGO_BIN_EXE_pranex-presence"))
        .current_dir(dir.path())
        .arg("--replay")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/session.txt"
        ))
        .output()
        .expect("run replay");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).expect("UTF-8 console output");
    assert!(text.contains("Central Sector — Central Park"));
    assert!(text.contains("Kampf gegen Tapirmon"));
    assert!(text.contains("Veemon Lv. 4"));
    assert!(text.contains("Kampf gegen Kuwagamon"));
    assert_eq!(text.matches("Kampf beendet (Sieg)").count(), 1);
    assert_eq!(text.matches("Kampf beendet (Niederlage)").count(), 1);
    assert!(text.contains("Zustandsänderungen: 10"));
    for field in ["[pelea]", "EXP", "M002DEMO", "ExVeemon", "resultado"] {
        assert!(!text.contains(field));
    }
}
