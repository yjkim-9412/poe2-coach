mod common;

use coach_core::gamedata::GameData;
use coach_core::log::{LogEvent, Restored, SeenName};
use coach_core::plan::{validate, ResolvedPlan};
use coach_core::progress::{act_of, current_stage, next_target, ActKey, Card, Marks, Progress};

/// The example plan: stage 1 is levels 1–30 with 3 targets, Falling Thunder from 1 and Tempest Flurry from 8.
fn example() -> ResolvedPlan {
    let (r, rep) = validate(&common::example_with(|_| {}), GameData::bundled());
    r.unwrap_or_else(|| panic!("{rep}"))
}

fn playing(character: &str, level: u8, area: &str) -> Progress {
    let restored = Restored {
        character: Some(character.into()),
        level: Some(level),
        area_id: Some(area.into()),
        names: vec![SeenName { name: character.into(), class: None, level: None }],
        last_named: None,
    };
    Progress::from_restored(&restored, None)
}

fn level_up(character: &str, level: u8) -> LogEvent {
    LogEvent::LevelUp { character: character.into(), class: "Monk".into(), level }
}

fn area(id: &str) -> LogEvent {
    LogEvent::AreaEntered { level: 1, area_id: id.into() }
}

#[test]
fn next_target_follows_level_share() {
    let plan = example();
    assert_eq!(current_stage(&plan, 11), Some(0));
    // floor((11 - 1) * 3 / 30) = 1
    assert_eq!(next_target(&plan, 11, &Marks::default()), Some(&plan.stages[0].targets[1]));
    assert_eq!(next_target(&plan, 1, &Marks::default()), Some(&plan.stages[0].targets[0]));
}

#[test]
fn marked_target_is_skipped() {
    let plan = example();
    let mut marks = Marks::default();
    marks.targets_done.insert(plan.stages[0].targets[1].node_id.clone());
    assert_eq!(next_target(&plan, 11, &marks), Some(&plan.stages[0].targets[2]));
}

#[test]
fn level_up_card_lists_gems_planned_at_that_level() {
    let plan = example();
    let mut p = playing("TestChar", 7, "G1_4");
    let cards = p.apply(&level_up("TestChar", 8), Some(&plan), &Marks::default());
    let [Card::LevelUp { level: 8, gems, next_target }] = cards.as_slice() else { panic!("{cards:?}") };
    assert_eq!(gems.iter().map(|g| g.name_en.as_str()).collect::<Vec<_>>(), ["Tempest Flurry"]);
    assert!(next_target.is_some());
    assert_eq!(p.level, 8);

    let cards = p.apply(&level_up("TestChar", 9), Some(&plan), &Marks::default());
    let [Card::LevelUp { gems, .. }] = cards.as_slice() else { panic!("{cards:?}") };
    assert!(gems.is_empty());
}

#[test]
fn act_card_only_when_act_changes() {
    let plan = example();
    let marks = Marks::default();
    let mut p = playing("TestChar", 31, "G1_1");
    assert!(p.apply(&area("G1_2"), Some(&plan), &marks).is_empty());
    assert!(p.apply(&area("HideoutFelled"), Some(&plan), &marks).is_empty());
    let cards = p.apply(&area("G2_1"), Some(&plan), &marks);
    let [Card::ActChanged { act: ActKey::Act(2), stage_title, tips }] = cards.as_slice() else { panic!("{cards:?}") };
    assert_eq!(stage_title.as_deref(), Some(plan.stages[1].title_ko.as_str()));
    assert_eq!(tips, &plan.stages[1].tips_ko);
    assert_eq!(p.act, Some(ActKey::Act(2)));
}

#[test]
fn third_death_in_same_area_triggers_once() {
    let marks = Marks::default();
    let mut p = playing("TestChar", 20, "G2_3");
    let death = LogEvent::Death { character: "TestChar".into() };
    assert!(p.apply(&death, None, &marks).is_empty());
    assert!(p.apply(&death, None, &marks).is_empty());
    assert_eq!(p.apply(&death, None, &marks), vec![Card::RepeatedDeath { area_id: "G2_3".into(), count: 3, advice: None }]);
    assert!(p.apply(&death, None, &marks).is_empty());
    // Another area counts on its own.
    p.apply(&area("G2_4"), None, &marks);
    assert!(p.apply(&death, None, &marks).is_empty());
}

#[test]
fn other_characters_are_ignored() {
    let plan = example();
    let marks = Marks::default();
    let mut p = playing("TestChar", 12, "G1_4");
    assert!(p.apply(&level_up("Friend", 40), Some(&plan), &marks).is_empty());
    assert!(p.apply(&LogEvent::Death { character: "Friend".into() }, None, &marks).is_empty());
    assert_eq!(p.level, 12);
    assert_eq!(p.character.as_deref(), Some("TestChar"));
}

#[test]
fn first_level_up_picks_the_character_when_none_is_known() {
    let mut p = Progress::from_restored(&Restored::default(), None);
    assert_eq!(p.level, 0);
    p.apply(&level_up("NewChar", 2), None, &Marks::default());
    assert_eq!(p.character.as_deref(), Some("NewChar"));
    assert_eq!(p.level, 2);
}

#[test]
fn chosen_character_other_than_the_last_one_has_no_level_yet() {
    let restored = Restored {
        character: Some("TestChar".into()),
        level: Some(23),
        area_id: Some("G2_1".into()),
        names: vec![
            SeenName { name: "TestChar".into(), class: None, level: None },
            SeenName { name: "Alt".into(), class: None, level: None },
        ],
        last_named: None,
    };
    let p = Progress::from_restored(&restored, Some("Alt"));
    assert_eq!(p.character.as_deref(), Some("Alt"));
    assert_eq!(p.level, 0);
    assert_eq!(p.act, Some(ActKey::Act(2)));
}

#[test]
fn act_of_area_ids() {
    assert_eq!(act_of("G1_town"), Some(ActKey::Act(1)));
    assert_eq!(act_of("P2_1"), Some(ActKey::Interlude(2)));
    assert_eq!(act_of("MapForest"), Some(ActKey::Endgame));
    assert_eq!(act_of("HideoutFelled"), None);
}

#[test]
fn level_up_card_fields_are_camel_case_all_the_way_down() {
    let plan = example();
    let mut p = playing("TestChar", 7, "G1_4");
    let card = &p.apply(&level_up("TestChar", 8), Some(&plan), &Marks::default())[0];
    let v = serde_json::to_value(card).unwrap();
    assert_eq!(v["kind"], "levelUp");
    assert!(v["nextTarget"]["nameEn"].is_string());
    assert_eq!(v["gems"][0]["fromLevel"], 8);
}

#[test]
fn cards_serialize_for_the_screen() {
    let card = Card::RepeatedDeath { area_id: "G2_3".into(), count: 3, advice: None };
    assert_eq!(serde_json::to_value(&card).unwrap(), serde_json::json!({"kind": "repeatedDeath", "areaId": "G2_3", "count": 3}));
    assert_eq!(serde_json::to_value(ActKey::Act(2)).unwrap(), serde_json::json!({"act": 2}));
}

#[test]
fn item_cards_serialize_for_the_overlay() {
    use coach_core::item::{parse_item, OpenSlots};
    use coach_core::judge::AppEval;
    use coach_core::progress::{AiPart, ItemCard};
    use coach_core::prompts::{Fit, ItemVerdict};
    let verdict: ItemVerdict = serde_json::from_value(serde_json::json!({
        "verdict": "fit", "good_mods": [], "weak_mods": [], "orb": "없음", "orb_reason": "", "summary": "좋아요"
    }))
    .unwrap();
    let app = AppEval {
        strong: None,
        fit: Fit::Maybe,
        key_numbers: Vec::new(),
        line_ko: "줄".into(),
        orb_odds: Vec::new(),
        high_tier_ko: String::new(),
        short_orb: None,
        notes_ko: Vec::new(),
    };
    let card = |ai| {
        Card::ItemResult(Box::new(ItemCard {
            item: parse_item("Item Class: Rings\nRarity: Normal\nRuby Ring\n").unwrap(),
            stage_title: "1~3막".into(),
            app: app.clone(),
            mods: Vec::new(),
            open_slots: OpenSlots { prefix: Some(1), suffix: None, any: None },
            ai,
        }))
    };
    let json = serde_json::to_value(card(AiPart::Answered { verdict, reused: true })).unwrap();
    assert_eq!(json["kind"], "itemResult");
    assert_eq!(json["stageTitle"], "1~3막");
    assert_eq!(json["app"]["fit"], "maybe");
    assert_eq!(json["ai"]["state"], "answered");
    assert_eq!(json["ai"]["reused"], true);
    assert_eq!(json["ai"]["verdict"]["summary"], "좋아요");
    assert_eq!(json["openSlots"]["prefix"], 1);
    assert_eq!(serde_json::to_value(card(AiPart::Off)).unwrap()["ai"], serde_json::json!({ "state": "off" }));
    let failed = serde_json::to_value(card(AiPart::Failed { message_ko: "앗".into() })).unwrap();
    assert_eq!(failed["ai"], serde_json::json!({ "state": "failed", "messageKo": "앗" }));
    assert_eq!(serde_json::to_value(Card::NoItem).unwrap(), serde_json::json!({ "kind": "noItem" }));
    let error = serde_json::to_value(Card::Error { message_ko: "앗".into() }).unwrap();
    assert_eq!(error, serde_json::json!({ "kind": "error", "messageKo": "앗" }));
    let death = Card::RepeatedDeath { area_id: "G2_3".into(), count: 3, advice: Some("저항을 맞추세요.".into()) };
    assert_eq!(serde_json::to_value(death).unwrap()["advice"], "저항을 맞추세요.");
}

#[test]
fn nearest_stage_covers_unknown_and_past_levels() {
    use coach_core::progress::nearest_stage;
    let plan = example(); // stages 1–30 and 31–60
    assert_eq!(nearest_stage(&plan, 0), Some(0));
    assert_eq!(nearest_stage(&plan, 12), Some(0));
    assert_eq!(nearest_stage(&plan, 31), Some(1));
    assert_eq!(nearest_stage(&plan, 95), Some(1));
}

#[test]
fn a_gem_carried_into_the_next_stage_is_not_announced_again() {
    let plan = example();
    let flurry = &plan.stages[1].skills[0];
    assert_eq!(flurry.name_en, "Tempest Flurry");
    assert_eq!(flurry.from_level, 8, "the gem has been in use since stage 1");
    let mut p = playing("TestChar", 30, "G3_1");
    let cards = p.apply(&level_up("TestChar", 31), Some(&plan), &Marks::default());
    let [Card::LevelUp { gems, .. }] = cards.as_slice() else { panic!("{cards:?}") };
    assert!(gems.is_empty(), "{gems:?}");
}

#[test]
fn log_switch_keeps_the_live_area_and_act() {
    let marks = Marks::default();
    let mut p = playing("TestChar", 12, "G2_3");
    let death = LogEvent::Death { character: "TestChar".into() };
    p.apply(&death, None, &marks);
    p.apply(&death, None, &marks);
    p.switch_character(Some("Alt".into()), 30, None);
    assert_eq!(p.character.as_deref(), Some("Alt"));
    assert_eq!(p.level, 30);
    assert_eq!(p.area_id.as_deref(), Some("G2_3"), "the same game session goes on");
    assert_eq!(p.act, Some(ActKey::Act(2)));
    // The deaths counted for the old character start over.
    let alt_death = LogEvent::Death { character: "Alt".into() };
    assert!(p.apply(&alt_death, None, &marks).is_empty(), "one death of the new character raises nothing");
    // The live act goes on: the next act still raises its card.
    let cards = p.apply(&area("G3_1"), None, &marks);
    assert!(matches!(cards.as_slice(), [Card::ActChanged { act: ActKey::Act(3), .. }]), "{cards:?}");
}

#[test]
fn first_area_after_manual_switch_makes_no_act_card() {
    let plan = example();
    let marks = Marks::default();
    let mut p = playing("TestChar", 12, "G1_4");
    p.switch_character(Some("Alt".into()), 40, Some(ActKey::Act(3)));
    assert_eq!(p.act, Some(ActKey::Act(3)), "the saved act until the next area line");
    assert_eq!(p.level, 40);
    // A hideout has no act: the saved act stays and the next act area is still the first one.
    assert!(p.apply(&area("HideoutFelled"), Some(&plan), &marks).is_empty());
    assert_eq!(p.act, Some(ActKey::Act(3)));
    assert!(p.apply(&area("G1_5"), Some(&plan), &marks).is_empty(), "the saved act is not a real act change");
    assert_eq!(p.act, Some(ActKey::Act(1)));
    let cards = p.apply(&area("G2_1"), Some(&plan), &marks);
    assert!(matches!(cards.as_slice(), [Card::ActChanged { act: ActKey::Act(2), .. }]), "{cards:?}");
}
