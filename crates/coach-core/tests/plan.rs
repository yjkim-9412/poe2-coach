use coach_core::gamedata::GameData;
use coach_core::plan::{load_plan, validate, Report};
use serde_json::json;

const EXAMPLE: &str = include_str!("../data/example-plan.json");

/// Edits the example plan, then validates it.
fn with(edit: impl FnOnce(&mut serde_json::Value)) -> Report {
    let mut v: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
    edit(&mut v);
    let plan = load_plan(&v.to_string()).unwrap();
    validate(&plan, GameData::bundled()).1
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
