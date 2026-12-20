use coach_core::gear::{GearSettings, SyncSource};
use coach_core::gear_sync::{is_town, LastSync, NudgeWhy, Nudger, NUDGE_GAP_SECS};
use coach_core::log::LogEvent;

const NOW: i64 = 100_000;

fn level_up(level: u8) -> LogEvent {
    LogEvent::LevelUp { character: "Someone".into(), class: "Monk".into(), level }
}

fn area(id: &str, level: u8) -> LogEvent {
    LogEvent::AreaEntered { level, area_id: id.into() }
}

fn synced(at: i64, level: u8) -> Option<LastSync> {
    Some(LastSync { at, level: Some(level) })
}

#[test]
fn towns_and_hideouts_are_known_by_their_area_ids() {
    for id in ["G1_town", "G3_town", "C_G2_town", "HideoutFelled", "G_Endgame_Town"] {
        assert!(is_town(id), "{id}");
    }
    for id in ["G1_1", "G2_3", "MapSandswept", "Abyss_Intro"] {
        assert!(!is_town(id), "{id}");
    }
}

#[test]
fn five_levels_after_a_sync_ask_for_another() {
    let s = GearSettings::default();
    let mut n = Nudger::default();
    let last = synced(NOW - 60, 45);
    assert!(n.on_event(&level_up(49), NOW, true, &s, last).is_none());
    let nudge = n.on_event(&level_up(50), NOW, true, &s, last).unwrap();
    assert_eq!(nudge.why, NudgeWhy::Level { gained: 5 });
    assert_eq!(nudge.title_ko, "다시 동기화할 때예요");
    assert_eq!(nudge.line_ko, "레벨 50 · 동기화한 뒤 5 올랐어요");
    assert_eq!(nudge.hint_ko, "빌드 코드를 복사하고 보조창에서 '지금 동기화'를 눌러요");
    // Not again at 51; again at 55.
    assert!(n.on_event(&level_up(51), NOW + 10, true, &s, last).is_none());
    assert!(n.on_event(&level_up(55), NOW + 20, true, &s, last).is_some());
    assert_eq!(n.pending().map(|p| p.why), Some(NudgeWhy::Level { gained: 10 }));
}

#[test]
fn entering_a_town_asks_when_the_sync_is_old_enough() {
    let s = GearSettings::default();
    let mut n = Nudger::default();
    // An area's level is not the character's: the line says the character's.
    n.set_level(50);
    assert!(n.on_event(&area("G1_town", 13), NOW, true, &s, synced(NOW - 60, 45)).is_none());
    let nudge = n.on_event(&area("G1_town", 13), NOW, true, &s, synced(NOW - NUDGE_GAP_SECS, 45)).unwrap();
    assert_eq!(nudge.why, NudgeWhy::Town);
    assert_eq!(nudge.line_ko, "레벨 50 · 마을에 들어왔어요");
    // Not again within ten minutes of the last nudge.
    assert!(n.on_event(&area("G2_town", 50), NOW + 60, true, &s, synced(NOW - NUDGE_GAP_SECS, 45)).is_none());
    n.set_level(51);
    let later = n.on_event(&area("HideoutFelled", 1), NOW + NUDGE_GAP_SECS, true, &s, synced(NOW - NUDGE_GAP_SECS, 45));
    assert_eq!(later.unwrap().line_ko, "레벨 51 · 은신처에 들어왔어요");
    assert!(n.on_event(&area("G2_4", 51), NOW + 3 * NUDGE_GAP_SECS, true, &s, synced(0, 45)).is_none());
}

#[test]
fn nothing_is_said_while_the_game_is_off_before_a_first_sync_or_when_turned_off() {
    let s = GearSettings::default();
    let mut n = Nudger::default();
    assert!(n.on_event(&level_up(60), NOW, false, &s, synced(0, 45)).is_none());
    assert!(n.on_event(&area("G1_town", 60), NOW, false, &s, synced(0, 45)).is_none());
    assert!(n.on_event(&level_up(60), NOW, true, &s, None).is_none());
    assert!(n.on_event(&area("G1_town", 60), NOW, true, &s, None).is_none());
    let off = GearSettings { nudge_level: false, nudge_town: false, ..GearSettings::default() };
    assert!(n.on_event(&level_up(60), NOW, true, &off, synced(0, 45)).is_none());
    assert!(n.on_event(&area("G1_town", 60), NOW, true, &off, synced(0, 45)).is_none());
}

#[test]
fn a_sync_clears_the_reminder() {
    let s = GearSettings::default();
    let mut n = Nudger::default();
    n.on_event(&level_up(50), NOW, true, &s, synced(NOW - 60, 45)).unwrap();
    assert!(n.pending().is_some());
    n.synced();
    assert!(n.pending().is_none());
    // After a sync at 50, the next one is at 55.
    assert!(n.on_event(&level_up(54), NOW + 30, true, &s, synced(NOW + 20, 50)).is_none());
    assert!(n.on_event(&level_up(55), NOW + 40, true, &s, synced(NOW + 20, 50)).is_some());
}

#[test]
fn the_next_reminder_level_is_known() {
    let s = GearSettings::default();
    let mut n = Nudger::default();
    assert_eq!(n.next_level(None), None);
    assert_eq!(n.next_level(synced(NOW, 45)), Some(50));
    n.on_event(&level_up(50), NOW, true, &s, synced(NOW - 60, 45)).unwrap();
    assert_eq!(n.next_level(synced(NOW, 45)), Some(55));
}

#[test]
fn the_hint_follows_the_sync_method() {
    let hint = |settings: GearSettings| {
        let mut n = Nudger::default();
        n.on_event(&level_up(50), NOW, true, &settings, synced(NOW - 60, 45)).unwrap().hint_ko
    };
    let file = GearSettings { method: SyncSource::File, watch_path: Some("a.xml".into()), ..GearSettings::default() };
    assert_eq!(hint(file.clone()), "Path of Building에서 저장하면 앱이 저절로 다시 읽어요");
    assert_eq!(hint(GearSettings { watch_auto: false, ..file }), "Path of Building에서 저장하고 보조창에서 '지금 동기화'를 눌러요");
    assert_eq!(hint(GearSettings { method: SyncSource::Item, ..GearSettings::default() }), "F2로 평가한 아이템을 아이템 평가 탭에서 '내 장비로 저장'해요");
}

/// The app looks for the game window only when a reminder is due: due exactly when one would come with the game
/// running, and asking keeps nothing.
#[test]
fn a_reminder_is_due_exactly_when_one_would_come_with_the_game_running() {
    let s = GearSettings::default();
    let mut n = Nudger::default();
    let cases = [
        (level_up(46), synced(NOW - 60, 45)),
        (area("G2_4", 46), synced(0, 45)),
        (level_up(50), None),
        (area("G1_town", 50), synced(NOW - 60, 45)),
        (area("G1_town", 50), synced(0, 45)),
        (level_up(50), synced(NOW - 60, 45)),
    ];
    for (event, last) in &cases {
        let due = n.is_due(event, NOW, &s, *last);
        assert_eq!(due, n.clone().on_event(event, NOW, true, &s, *last).is_some(), "{event:?}");
    }
    let due = synced(NOW - 60, 45);
    assert!(n.is_due(&level_up(50), NOW, &s, due));
    assert!(n.on_event(&level_up(50), NOW, false, &s, due).is_none(), "due, but the game is off");
    assert!(n.is_due(&level_up(50), NOW, &s, due), "nothing was kept while the game was off");
    assert!(n.on_event(&level_up(50), NOW, true, &s, due).is_some());
    assert!(!n.is_due(&level_up(51), NOW + 10, &s, due), "the next comes five levels on");
}
