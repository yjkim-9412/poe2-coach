mod common;

use coach_core::agents::EXAMPLE_PLAN as EXAMPLE;
use coach_core::gamedata::GameData;
use coach_core::plan::{load_plan, validate, Report};
use serde_json::json;

/// Edits the example plan, then validates it.
fn with(edit: impl FnOnce(&mut serde_json::Value)) -> Report {
    validate(&common::example_with(edit), GameData::bundled()).1
}

#[test]
fn example_plan_is_valid() {
    let (r, rep) = validate(&load_plan(EXAMPLE).unwrap(), GameData::bundled());
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let r = r.unwrap();
    assert_eq!(r.ascendancy_id, "Monk3");
    assert_eq!(r.stages[0].targets[0].node_id, "energy_shield_recovery12");
}

#[test]
fn korean_node_name_is_an_error_with_hint() {
    let rep = with(|v| v["stages"][0]["passives"][0]["node"] = "신비한 자세".into());
    assert_eq!(rep.errors[0].path, "stages[0].passives[0].node");
    assert!(rep.errors[0].message_ko.contains("영어"));
}

#[test]
fn ambiguous_name_lists_candidates() {
    let rep = with(|v| v["stages"][0]["passives"][0]["node"] = "Avalanche".into());
    assert_eq!(rep.errors[0].candidates.len(), 2);
}

#[test]
fn bom_is_accepted() {
    load_plan(&format!("\u{feff}{EXAMPLE}")).unwrap();
}

#[test]
fn syntax_error_reports_line() {
    assert!(load_plan("{\n  \"name\": ,\n}").unwrap_err().message_ko.contains("2번째 줄"));
}

#[test]
fn level_gap_is_an_error() {
    let rep = with(|v| v["stages"][1]["levels"] = json!([32, 60]));
    assert!(rep.errors.iter().any(|e| e.path == "stages[1].levels"), "{:?}", rep.errors);
}

#[test]
fn active_gem_in_support_slot_is_an_error() {
    let rep = with(|v| v["stages"][0]["skills"][0]["supports"] = json!(["Falling Thunder"]));
    assert!(rep.errors.iter().any(|e| e.path == "stages[0].skills[0].supports[0]"), "{:?}", rep.errors);
}

#[test]
fn stage_without_slots_is_an_error() {
    let rep = with(|v| v["stages"][0]["slots"] = json!([]));
    assert!(rep.errors.iter().any(|e| e.path == "stages[0].slots"), "{:?}", rep.errors);
}

#[test]
fn missing_sources_is_only_a_warning() {
    let rep = with(|v| v["sources"] = json!([]));
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert!(rep.warnings.iter().any(|w| w.path == "sources"));
}

#[test]
fn unknown_gem_name_is_an_error() {
    let rep = with(|v| v["stages"][0]["skills"][0]["gem"] = "No Such Gem".into());
    assert!(rep.errors.iter().any(|e| e.path == "stages[0].skills[0].gem"), "{:?}", rep.errors);
}

#[test]
fn unknown_support_name_is_an_error() {
    let rep = with(|v| v["stages"][0]["skills"][0]["supports"] = json!(["No Such Support"]));
    assert!(rep.errors.iter().any(|e| e.path == "stages[0].skills[0].supports[0]"), "{:?}", rep.errors);
}

#[test]
fn gem_name_shared_with_a_unique_item_skill_resolves() {
    let rep = with(|v| v["stages"][0]["skills"][0]["gem"] = "Spark".into());
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
}

fn error_at<'a>(rep: &'a Report, path: &str) -> &'a coach_core::plan::Issue {
    rep.errors.iter().find(|e| e.path == path).unwrap_or_else(|| panic!("no error at {path}: {:?}", rep.errors))
}

#[test]
fn first_format_files_still_load() {
    let rep = with(|v| {
        v["format"] = "poe2-coach/build-plan@1".into();
        v.as_object_mut().unwrap().remove("key_items");
        for stage in v["stages"].as_array_mut().unwrap() {
            for slot in stage["slots"].as_array_mut().unwrap() {
                slot.as_object_mut().unwrap().remove("wanted_stats");
            }
        }
    });
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
}

#[test]
fn key_items_resolve_to_korean_names() {
    let (r, rep) = validate(&load_plan(EXAMPLE).unwrap(), GameData::bundled());
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert_eq!(r.unwrap().key_items[0].name_ko, "긴 육척봉");
}

#[test]
fn wanted_stats_follow_wanted_mods_rank_for_rank() {
    let rep = with(|v| v["stages"][0]["slots"][0]["wanted_stats"] = json!([{ "stats": [1509134228] }]));
    assert!(error_at(&rep, "stages[0].slots[0].wanted_stats").message_ko.contains("3개"));
}

#[test]
fn unknown_stat_number_is_an_error() {
    let rep = with(|v| v["stages"][0]["slots"][1]["wanted_stats"][0]["stats"] = json!([12345]));
    assert!(error_at(&rep, "stages[0].slots[1].wanted_stats[0].stats[0]").message_ko.contains("find stat"));
}

#[test]
fn stat_on_both_sides_needs_an_affix_and_a_wrong_affix_is_an_error() {
    // Accuracy rolls as a prefix and, in a hybrid, as a suffix.
    let rep = with(|v| v["stages"][0]["slots"][0]["wanted_stats"][0] = json!({ "stats": [803737631] }));
    error_at(&rep, "stages[0].slots[0].wanted_stats[0].affix");
    let rep = with(|v| v["stages"][0]["slots"][0]["wanted_stats"][0] = json!({ "stats": [803737631], "affix": "prefix" }));
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    // Life is only ever a prefix.
    let rep = with(|v| v["stages"][0]["slots"][1]["wanted_stats"][0] = json!({ "stats": [3299347043u32], "affix": "suffix" }));
    assert!(error_at(&rep, "stages[0].slots[1].wanted_stats[0].affix").message_ko.contains("접미"));
}

#[test]
fn key_item_checks() {
    let rep = with(|v| v["key_items"][0]["ref"] = "Long Quarterstaf".into());
    let e = error_at(&rep, "key_items[0].ref");
    assert!(e.candidates.contains(&"Long Quarterstaff".to_string()), "{:?}", e.candidates);

    let rep = with(|v| v["key_items"][0]["kind"] = "unique".into());
    assert!(error_at(&rep, "key_items[0].kind").message_ko.contains("\"base\""));

    let rep = with(|v| v["key_items"][0]["from_stage"] = 3.into());
    error_at(&rep, "key_items[0].from_stage");
}
