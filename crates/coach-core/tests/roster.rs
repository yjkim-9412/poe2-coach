use coach_core::log::LogEvent;
use coach_core::roster::{decide, CharacterRecord, Decision, Roster};
use coach_core::text::{josa_ro, squash};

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

/// No folder stands where a new id would go.
fn free(_: &str) -> bool {
    false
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
    assert_eq!(r.register("A", Some("Monk"), 12, Some("c1"), free), "c1");
    assert_eq!(r.by_name("A").unwrap().level, 12);
    assert_eq!(r.register("B", None, 3, Some("c1"), free), "c2");
    assert_eq!(r.register("B", None, 9, Some("c1"), free), "c2");
    assert_eq!(r.characters.len(), 2);
    assert_eq!(r.by_name("B").unwrap().level, 3);
}

/// A deleted character's folder may still be there (it went to the Recycle Bin and came back, or could not be
/// deleted): its id is never given again, the highest one either, also after the roster is saved and read again.
#[test]
fn deleted_ids_are_not_reused() {
    let mut r = Roster::default();
    assert_eq!(r.register("A", None, 1, None, free), "c1");
    assert_eq!(r.register("B", None, 1, None, free), "c2");
    r.archive("c2").unwrap();
    r.remove("c2").unwrap();
    assert_eq!(r.register("C", None, 1, None, free), "c3", "c2, the highest, was deleted");
    r.archive("c3").unwrap();
    r.remove("c3").unwrap();
    let mut r: Roster = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    assert_eq!(r.register("D", None, 1, None, free), "c4", "kept across a save and a read");
    r.archive("c1").unwrap();
    r.remove("c1").unwrap();
    assert_eq!(r.register("E", None, 1, None, free), "c5");
}

/// A roster from before the high-water mark: the ids in it count.
#[test]
fn a_roster_without_the_mark_counts_its_ids() {
    let mut r: Roster = serde_json::from_str(r#"{"current":"c1","characters":[{"id":"c1","name":"A"},{"id":"c7","name":"B"}]}"#).unwrap();
    assert_eq!(r.last_number, 0);
    assert_eq!(r.register("C", None, 1, Some("c1"), free), "c8");
    assert_eq!(r.last_number, 8);
}

/// A folder `c<N>` already on disk belongs to some character the roster lost: a new character never takes it.
#[test]
fn a_new_id_skips_ids_whose_folder_is_there() {
    let mut r = Roster::default();
    assert_eq!(r.register("A", None, 1, None, free), "c1");
    assert_eq!(r.register("B", None, 1, None, |id: &str| id == "c2" || id == "c3"), "c4");
    assert_eq!(r.register("C", None, 1, None, free), "c5");
}

/// Spec 6.4 #6: only the current character, still unnamed, takes the first registered name. A roster rebuilt from
/// folders has every record unnamed; the others are characters of unknown records, so a later name gets a new id.
#[test]
fn only_the_unnamed_current_character_takes_a_name() {
    let mut r = Roster {
        current: Some("c1".into()),
        characters: vec![record("c1", None, false), record("c2", None, false)],
        last_number: 2,
        ..Default::default()
    };
    assert_eq!(r.register("A", Some("Monk"), 12, Some("c1"), free), "c1");
    assert_eq!(r.register("B", None, 3, Some("c1"), free), "c3");
    assert_eq!(r.characters.iter().find(|c| c.id == "c2").unwrap().name, None, "c2 stays unnamed");
    let mut other = Roster { current: Some("c2".into()), characters: vec![record("c1", None, false), record("c2", Some("X"), false)], ..Default::default() };
    assert_eq!(other.register("A", None, 1, Some("c2"), free), "c3", "c1 is not current: not named");
}

#[test]
fn registering_removes_the_name_from_seen() {
    let mut r = Roster::default();
    r.note_seen("A", Some("Monk"), Some(5), 100);
    r.register("A", Some("Monk"), 5, None, free);
    assert!(r.seen.is_empty());
}

#[test]
fn seen_keeps_twenty_latest_and_skips_hidden_and_registered() {
    let mut r = Roster::default();
    r.register("등록됨", None, 1, None, free);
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

/// Read again, a roster from before the high-water mark keeps its highest id given: once that character is deleted,
/// its id is never given again.
#[test]
fn settling_and_removing_keep_the_highest_listed_number() {
    let mut r: Roster = serde_json::from_str(r#"{"current":"c1","characters":[{"id":"c1","name":"A"},{"id":"c7","name":"B","archived":true}]}"#).unwrap();
    r.settle_last_number();
    assert_eq!(r.last_number, 7);
    let mut unsettled = r.clone();
    unsettled.last_number = 0;
    unsettled.remove("c7").unwrap();
    assert_eq!(unsettled.last_number, 7, "removing keeps the removed id's number");
    assert_eq!(unsettled.register("C", None, 1, Some("c1"), free), "c8");
}

#[test]
fn note_seen_says_whether_the_list_shows_something_new() {
    let mut r = Roster::default();
    assert!(r.note_seen("A", Some("Monk"), Some(5), 1), "a new name");
    assert!(!r.note_seen("A", None, None, 2), "the same name again, last already");
    assert!(!r.note_seen("A", Some("Monk"), Some(5), 3));
    assert!(r.note_seen("A", None, Some(6), 4), "a new level");
    assert!(r.note_seen("B", None, None, 5));
    assert!(r.note_seen("A", None, None, 6), "moved to the end");
    r.register("C", None, 1, None, free);
    assert!(!r.note_seen("C", None, Some(2), 7), "registered");
}

#[test]
fn by_id_finds_a_record() {
    let mut r = roster();
    assert_eq!(r.by_id("c2").map(|c| c.id.as_str()), Some("c2"));
    assert!(r.by_id("c9").is_none());
    r.by_id_mut("c2").unwrap().level = 77;
    assert_eq!(r.by_id("c2").unwrap().level, 77);
    assert_eq!(r.remove("c9"), Err(coach_core::roster::unknown_character()));
}

#[test]
fn squash_drops_blanks_and_case() {
    assert_eq!(squash(" Acolyte of  Chayula "), "acolyteofchayula");
    assert_eq!(squash("양손 검"), "양손검");
    assert_eq!(squash(""), "");
}
