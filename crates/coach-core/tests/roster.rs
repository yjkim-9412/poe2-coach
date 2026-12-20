use coach_core::log::LogEvent;
use coach_core::roster::{decide, CharacterRecord, Decision, Roster};
use coach_core::text::josa_ro;

fn record(id: &str, name: Option<&str>, archived: bool) -> CharacterRecord {
    CharacterRecord { id: id.into(), name: name.map(Into::into), archived, ..Default::default() }
}

/// c1 (current), c2 (other), c3 (archived), "숨김" hidden.
fn roster() -> Roster {
    Roster {
        current: Some("c1".into()),
        characters: vec![
            record("c1", Some("번개몽크"), false),
            record("c2", Some("얼음워리어"), false),
            record("c3", Some("옛날캐"), true),
        ],
        hidden: vec!["숨김".into()],
        ..Default::default()
    }
}

fn level_up(name: &str) -> LogEvent {
    LogEvent::LevelUp { character: name.into(), class: "Monk".into(), level: 10 }
}

fn death(name: &str) -> LogEvent {
    LogEvent::Death { character: name.into() }
}

#[test]
fn current_character_applies() {
    for auto in [true, false] {
        let mut r = roster();
        r.auto_switch = auto;
        assert_eq!(decide(&r, &level_up("번개몽크")), Decision::Apply);
        assert_eq!(decide(&r, &death("번개몽크")), Decision::Apply);
    }
}

#[test]
fn other_registered_switches_when_auto() {
    let r = roster();
    assert_eq!(decide(&r, &level_up("얼음워리어")), Decision::SwitchTo("c2".into()));
    assert_eq!(decide(&r, &death("얼음워리어")), Decision::SwitchTo("c2".into()));
}

#[test]
fn other_registered_updates_only_when_auto_off() {
    let mut r = roster();
    r.auto_switch = false;
    assert_eq!(decide(&r, &level_up("얼음워리어")), Decision::UpdateOnly("c2".into()));
}

#[test]
fn archived_updates_only() {
    for auto in [true, false] {
        let mut r = roster();
        r.auto_switch = auto;
        assert_eq!(decide(&r, &level_up("옛날캐")), Decision::UpdateOnly("c3".into()));
    }
}

#[test]
fn unregistered_is_seen() {
    for auto in [true, false] {
        let mut r = roster();
        r.auto_switch = auto;
        assert_eq!(decide(&r, &level_up("낯선이")), Decision::Seen);
    }
}

#[test]
fn hidden_is_ignored() {
    for auto in [true, false] {
        let mut r = roster();
        r.auto_switch = auto;
        assert_eq!(decide(&r, &level_up("숨김")), Decision::Ignore);
    }
}

#[test]
fn area_line_always_applies() {
    let event = LogEvent::AreaEntered { level: 5, area_id: "G1_1".into() };
    for auto in [true, false] {
        let mut r = roster();
        r.auto_switch = auto;
        assert_eq!(decide(&r, &event), Decision::Apply);
    }
}

/// Spec 6.4 #6: until the first name is registered the app works as before, following the log, and the names it sees
/// are listed for registering.
#[test]
fn unnamed_current_applies_unregistered_names_and_notes_them() {
    let mut r = roster();
    r.characters[0].name = None;
    for auto in [true, false] {
        r.auto_switch = auto;
        assert_eq!(decide(&r, &level_up("처음보는이름")), Decision::ApplyAndNote);
        assert_eq!(decide(&r, &death("처음보는이름")), Decision::ApplyAndNote);
        assert_eq!(decide(&r, &level_up("숨김")), Decision::Ignore, "a hidden name stays ignored");
        assert_eq!(decide(&r, &level_up("옛날캐")), Decision::UpdateOnly("c3".into()));
    }
    r.auto_switch = true;
    assert_eq!(decide(&r, &level_up("얼음워리어")), Decision::SwitchTo("c2".into()), "registered names keep their rule");
    r.characters[0].name = Some("번개몽크".into());
    assert_eq!(decide(&r, &level_up("처음보는이름")), Decision::Seen, "once named, other names are only seen");
}

#[test]
fn first_registration_names_the_unknown_character() {
    let mut r = Roster {
        current: Some("c1".into()),
        characters: vec![record("c1", None, false)],
        ..Default::default()
    };
    assert_eq!(r.register("A", Some("Monk"), 12), "c1");
    assert_eq!(r.by_name("A").unwrap().level, 12);
    assert_eq!(r.register("B", None, 3), "c2");
    assert_eq!(r.register("B", None, 9), "c2");
    assert_eq!(r.characters.len(), 2);
    assert_eq!(r.by_name("B").unwrap().level, 3);
}

#[test]
fn deleted_ids_are_not_reused() {
    let mut r = Roster::default();
    assert_eq!(r.register("A", None, 1), "c1");
    assert_eq!(r.register("B", None, 1), "c2");
    r.archive("c2").unwrap();
    r.remove("c2").unwrap();
    assert_eq!(r.register("C", None, 1), "c2");
    r.archive("c1").unwrap();
    r.remove("c1").unwrap();
    assert_eq!(r.register("D", None, 1), "c3");
}

#[test]
fn registering_removes_the_name_from_seen() {
    let mut r = Roster::default();
    r.note_seen("A", Some("Monk"), Some(5), 100);
    r.register("A", Some("Monk"), 5);
    assert!(r.seen.is_empty());
}

#[test]
fn seen_keeps_twenty_latest_and_skips_hidden_and_registered() {
    let mut r = Roster::default();
    r.register("등록됨", None, 1);
    r.hide("숨김");
    r.note_seen("등록됨", None, Some(1), 0);
    r.note_seen("숨김", None, Some(1), 0);
    assert!(r.seen.is_empty());
    for i in 0..25 {
        r.note_seen(&format!("n{i}"), Some("Monk"), Some(i as u8), i);
    }
    assert_eq!(r.seen.len(), 20);
    assert_eq!(r.seen.first().unwrap().name, "n5");
    assert_eq!(r.seen.last().unwrap().name, "n24");
    // Seeing a name again refreshes it instead of duplicating it.
    r.note_seen("n10", None, Some(40), 99);
    assert_eq!(r.seen.len(), 20);
    let last = r.seen.last().unwrap();
    assert_eq!((last.name.as_str(), last.level, last.at, last.class.as_deref()), ("n10", 40, 99, Some("Monk")));
}

#[test]
fn hiding_removes_the_name_from_seen() {
    let mut r = Roster::default();
    r.note_seen("A", None, None, 1);
    r.hide("A");
    r.hide("A");
    assert!(r.seen.is_empty());
    assert_eq!(r.hidden, vec!["A".to_string()]);
}

#[test]
fn current_cannot_be_archived() {
    let mut r = roster();
    assert_eq!(
        r.archive("c1"),
        Err("지금 하는 캐릭터는 보관할 수 없어요. 다른 캐릭터로 바꾼 뒤 보관해 주세요.")
    );
    assert!(!r.characters[0].archived);
    assert_eq!(r.archive("c2"), Ok(()));
    assert!(r.characters[1].archived);
    r.unarchive("c2");
    assert!(!r.characters[1].archived);
}

#[test]
fn only_archived_can_be_removed() {
    let mut r = roster();
    assert!(r.remove("c2").is_err());
    assert_eq!(r.characters.len(), 3);
    assert_eq!(r.remove("c3"), Ok(()));
    assert_eq!(r.characters.len(), 2);
}

#[test]
fn roster_defaults_and_snake_case_json() {
    let r: Roster = serde_json::from_str("{}").unwrap();
    assert!(r.auto_switch && r.toast_on_switch);
    let r: Roster = serde_json::from_str(r#"{"auto_switch":false,"characters":[{"id":"c1","last_played":5}]}"#).unwrap();
    assert!(!r.auto_switch && r.toast_on_switch);
    assert_eq!(r.characters[0].last_played, Some(5));
}

#[test]
fn josa_ro_follows_the_last_syllable() {
    assert_eq!(josa_ro("번개몽크"), "로");
    assert_eq!(josa_ro("얼음워리어"), "로");
    assert_eq!(josa_ro("늑대"), "로");
    assert_eq!(josa_ro("칼"), "로");
    assert_eq!(josa_ro("검"), "으로");
    assert_eq!(josa_ro("Abc"), "(으)로");
}
