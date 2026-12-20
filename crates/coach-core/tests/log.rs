use coach_core::log::{parse_line, restore, LogEvent, LogTail, SeenName};
use std::io::Write;

fn append(path: &std::path::Path, text: &str) {
    std::fs::OpenOptions::new().append(true).open(path).unwrap().write_all(text.as_bytes()).unwrap();
}

#[test]
fn parses_area_line() {
    assert_eq!(
        parse_line(r#"2026/12/19 20:01:02 1 a [INFO Client 1] Generating level 12 area "G1_4" with seed 3"#),
        Some(LogEvent::AreaEntered { level: 12, area_id: "G1_4".into() })
    );
}

#[test]
fn parses_english_level_up_and_death() {
    assert_eq!(
        parse_line("2026/12/19 20:01:02 1 a [INFO Client 1] : TestChar (Monk) is now level 7"),
        Some(LogEvent::LevelUp { character: "TestChar".into(), class: "Monk".into(), level: 7 })
    );
    assert_eq!(
        parse_line("2026/12/19 20:01:02 1 a [INFO Client 1] : TestChar has been slain."),
        Some(LogEvent::Death { character: "TestChar".into() })
    );
}

/// The real Kakao line is `이름(직업) 님이 N레벨이 되었습니다.` (KakaoClient.txt, 2026-12-20).
#[test]
fn parses_korean_level_up() {
    assert_eq!(
        parse_line("2026/12/20 14:18:51 410570437 3ef23181 [INFO Client 37420] : TestChar(몽크) 님이 6레벨이 되었습니다."),
        Some(LogEvent::LevelUp { character: "TestChar".into(), class: "몽크".into(), level: 6 })
    );
}

#[test]
fn parses_korean_level_up_with_mixed_name() {
    assert_eq!(
        parse_line("2026/12/20 14:18:51 410570437 3ef23181 [INFO Client 37420] : 가나다_12(몽크) 님이 7레벨이 되었습니다.\r"),
        Some(LogEvent::LevelUp { character: "가나다_12".into(), class: "몽크".into(), level: 7 })
    );
}

#[test]
fn player_chat_is_not_an_event() {
    assert_eq!(parse_line("2026/12/19 20:01:02 1 a [INFO Client 1] #Other: TestChar has been slain."), None);
    assert_eq!(parse_line("2026/12/19 20:01:02 1 a [INFO Client 1] Other: TestChar (Monk) is now level 7"), None);
}

const KAKAO_SAMPLE: &str = include_str!("fixtures/kakao/client-sample.txt");

#[test]
fn parses_korean_sample() {
    let evs: Vec<_> = KAKAO_SAMPLE.lines().filter_map(parse_line).collect();
    assert!(evs.contains(&LogEvent::LevelUp { character: "TestChar".into(), class: "몽크".into(), level: 6 }));
    assert!(evs.contains(&LogEvent::AreaEntered { area_id: "G1_town".into(), level: 15 }));
    assert_eq!(parse_line("[INFO Client 1] #Other: TestChar(몽크) 님이 6레벨이 되었습니다."), None);
}

#[test]
#[ignore = "needs a real Korean death line in tests/fixtures/kakao/client-sample.txt (Task G)"]
fn parses_korean_death_sample() {
    assert!(KAKAO_SAMPLE.lines().filter_map(parse_line).any(|e| matches!(e, LogEvent::Death { .. })));
}

#[test]
fn parses_english_sample() {
    let evs: Vec<_> = include_str!("fixtures/logs/en-sample.txt").lines().filter_map(parse_line).collect();
    assert_eq!(
        evs,
        vec![
            LogEvent::AreaEntered { level: 1, area_id: "G1_1".into() },
            LogEvent::LevelUp { character: "TestChar".into(), class: "Monk".into(), level: 2 },
            LogEvent::AreaEntered { level: 2, area_id: "G1_2".into() },
            LogEvent::Death { character: "TestChar".into() },
            LogEvent::LevelUp { character: "TestChar".into(), class: "Monk".into(), level: 3 },
        ]
    );
}

#[test]
fn tail_returns_only_complete_new_lines() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("Client.txt");
    std::fs::write(&p, "old\n").unwrap();
    let mut t = LogTail::open_at_end(&p).unwrap();
    assert!(t.poll().unwrap().is_empty());
    append(&p, "x\r\ny");
    assert_eq!(t.poll().unwrap(), vec!["x".to_string()]);
    append(&p, "\n");
    assert_eq!(t.poll().unwrap(), vec!["y".to_string()]);
}

#[test]
fn tail_restarts_after_truncation() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("Client.txt");
    std::fs::write(&p, "a".repeat(99) + "\n").unwrap();
    let mut t = LogTail::open_at_end(&p).unwrap();
    std::fs::write(&p, "new line\n").unwrap();
    assert_eq!(t.poll().unwrap(), vec!["new line".to_string()]);
}

#[test]
fn restore_reads_only_the_end() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("Client.txt");
    let filler = "2026/12/19 20:00:00 1 a [INFO Client 1] : OldChar (Witch) is now level 90\n".repeat(5 * 1024 * 1024 / 75);
    std::fs::write(&p, filler).unwrap();
    append(&p, "2026/12/19 20:01:00 1 a [INFO Client 1] Generating level 23 area \"G2_1\" with seed 9\n");
    append(&p, "2026/12/19 20:01:05 1 a [INFO Client 1] : TestChar (Monk) is now level 23\n");
    let r = restore(&p, 1024).unwrap();
    assert_eq!(r.level, Some(23));
    assert_eq!(r.area_id.as_deref(), Some("G2_1"));
    assert_eq!(r.character.as_deref(), Some("TestChar"));
    assert!(r.names.iter().any(|n| n.name == "TestChar"));
}

fn seen(name: &str, class: Option<&str>, level: Option<u8>) -> SeenName {
    SeenName { name: name.into(), class: class.map(Into::into), level }
}

fn level_up(who: &str, class: &str, level: u8) -> String {
    format!("2026/12/19 20:01:00 1 a [INFO Client 1] : {who} ({class}) is now level {level}\n")
}

fn death(who: &str) -> String {
    format!("2026/12/19 20:01:00 1 a [INFO Client 1] : {who} has been slain.\n")
}

#[test]
fn restore_lists_each_name_with_its_latest_level() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("Client.txt");
    let text = level_up("A", "Monk", 10) + &level_up("B", "Witch", 3) + &level_up("A", "Monk", 11) + &death("B");
    std::fs::write(&p, text).unwrap();
    let r = restore(&p, 1024 * 1024).unwrap();
    assert_eq!(r.names, vec![seen("B", Some("Witch"), Some(3)), seen("A", Some("Monk"), Some(11))]);
    assert_eq!(r.last_named.as_deref(), Some("B"));
    assert_eq!(r.character.as_deref(), Some("A"));
    assert_eq!(r.level, Some(11));
}

#[test]
fn restore_name_seen_only_in_a_death_has_no_class_or_level() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("Client.txt");
    std::fs::write(&p, level_up("A", "Monk", 5) + &death("C")).unwrap();
    let r = restore(&p, 1024 * 1024).unwrap();
    assert_eq!(r.names, vec![seen("C", None, None), seen("A", Some("Monk"), Some(5))]);
    assert_eq!(r.last_named.as_deref(), Some("C"));
    assert_eq!(r.character.as_deref(), Some("A"));
}

#[test]
fn an_event_names_its_character_class_and_level() {
    let up = LogEvent::LevelUp { character: "A".into(), class: "Monk".into(), level: 12 };
    assert_eq!((up.character(), up.class(), up.level()), (Some("A"), Some("Monk"), Some(12)));
    let death = LogEvent::Death { character: "B".into() };
    assert_eq!((death.character(), death.class(), death.level()), (Some("B"), None, None));
    let area = LogEvent::AreaEntered { level: 40, area_id: "G1_1".into() };
    assert_eq!((area.character(), area.class(), area.level()), (None, None, None), "an area's level is not a character's");
}

#[test]
fn kakao_passive_uses_id_and_rejects_chat_and_effect_nodes() {
    let line = "2026/12/20 15:31:55 414954625 f4ab5b1d [INFO Client 1] Successfully allocated passive skill id: attack_speed37, name: 몰입 상태";
    assert_eq!(parse_line(line), Some(LogEvent::Passive {
        node_id: "attack_speed37".into(), name: "몰입 상태".into(), allocated: true,
    }));
    assert_eq!(parse_line(&format!("[INFO Client 1] #Other: {line}")), None);
    assert_eq!(parse_line("[WARN Client 1] Failed to create effect graph node (ID: 123)"), None);
    assert_eq!(parse_line(&line.replace("Successfully", "Failed to")), None);
    assert_eq!(parse_line(&line.replace("attack_speed37", "")), None);
    assert!(matches!(parse_line(&line.replace("allocated", "deallocated")), Some(LogEvent::Passive { allocated: false, .. })));
}

#[test]
fn startup_replays_complete_lines_then_finishes_a_partial_passive_once() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("KakaoClient.txt");
    let level = "2026/12/20 14:18:51 410570437 3ef23181 [INFO Client 1] : Demo(몽크) 님이 6레벨이 되었습니다.";
    let node = "2026/12/20 14:21:26 410725906 f4ab5b1d [INFO Client 1] Successfully allocated passive skill id: shadow_monk_notable1, name: 물 같은 흐름";
    std::fs::write(&p, format!("{level}\r\n{node}")).unwrap();
    let mut events = Vec::new();
    let (mut tail, progress) = LogTail::resume(&p, 1024, |_, e| events.extend(e.cloned())).unwrap();
    assert_eq!(progress.level, Some(6));
    assert_eq!(events.len(), 1);
    append(&p, "\r\n");
    assert_eq!(tail.poll().unwrap(), [node]);
    assert!(tail.poll().unwrap().is_empty());
}
