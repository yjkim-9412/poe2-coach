use coach_core::buildfile::{file_name, to_build_file, to_json, write_build, BuildFile, WriteError};
use coach_core::gamedata::GameData;
use coach_core::plan::{load_plan, validate, ResolvedPlan};
use serde_json::json;

const EXAMPLE: &str = include_str!("../data/example-plan.json");

fn resolved_with(edit: impl FnOnce(&mut serde_json::Value)) -> ResolvedPlan {
    let mut v: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
    edit(&mut v);
    let (r, rep) = validate(&load_plan(&v.to_string()).unwrap(), GameData::bundled());
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    r.unwrap()
}

fn resolved_example() -> ResolvedPlan {
    resolved_with(|_| {})
}

fn example_file() -> BuildFile {
    to_build_file(&resolved_example())
}

#[test]
fn target_gets_stage_interval_and_note() {
    let f = example_file();
    let p = f.passives.iter().find(|p| p.id == "energy_shield_recovery12").unwrap();
    assert_eq!(p.level_interval, [1, 30]);
    let text = p.additional_text.as_deref().unwrap();
    assert!(text.contains("목표 1/3"), "{text}");
    assert!(text.contains("에너지 보호막 회복"), "{text}");
}

#[test]
fn node_in_two_stages_gets_one_merged_interval() {
    let f = to_build_file(&resolved_with(|v| {
        v["stages"][1]["passives"].as_array_mut().unwrap().push(json!({ "node": "Mystic Stance", "name_ko": "신비한 자세" }));
    }));
    let all: Vec<_> = f.passives.iter().filter(|p| p.id == "energy_shield_recovery12").collect();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].level_interval, [1, 60]);
}

#[test]
fn skill_interval_starts_at_from_level() {
    let f = example_file();
    let s = f.skills.iter().find(|s| s.id == "Metadata/Items/Gems/SkillGemTempestFlurry").unwrap();
    assert_eq!(s.level_interval, [8, 60]);
    assert!(s.additional_text.as_deref().unwrap().contains("8레벨부터"));
    let t = f.skills.iter().find(|s| s.id == "Metadata/Items/Gems/SkillGemFallingThunder").unwrap();
    assert_eq!(t.level_interval, [1, 30]);
}

#[test]
fn one_slot_entry_per_stage() {
    let f = example_file();
    assert!(f.inventory_slots.iter().any(|s| s.inventory_id == "BodyArmour1" && s.level_interval == [1, 30]));
    assert_eq!(f.inventory_slots.iter().filter(|s| s.inventory_id == "Weapon1").count(), 2);
}

#[test]
fn braces_are_removed_from_text() {
    let f = to_build_file(&resolved_with(|v| v["stages"][0]["passives"][0]["note_ko"] = "a{b}c".into()));
    let p = f.passives.iter().find(|p| p.id == "energy_shield_recovery12").unwrap();
    let text = p.additional_text.as_deref().unwrap();
    assert!(text.ends_with("\nabc"), "{text}");
}

#[test]
fn json_has_no_bom_and_game_keys() {
    let s = to_json(&example_file());
    assert!(!s.starts_with('\u{feff}'));
    assert!(s.contains("\"inventory_slots\""));
    assert!(s.contains("\"level_interval\""));
    let v: serde_json::Value = serde_json::from_str(&s).unwrap();
    assert_eq!(v["author"], "AI 코치");
    assert_eq!(v["ascendancy"], "Monk3");
}

#[test]
fn never_overwrites_a_file_the_user_made() {
    let f = example_file();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(file_name(&f.name)), r#"{"name":"x","author":"me"}"#).unwrap();
    assert!(matches!(write_build(dir.path(), &f), Err(WriteError::NotOurs(_))));
}

#[test]
fn overwrites_our_own_file() {
    let f = example_file();
    let dir = tempfile::tempdir().unwrap();
    let first = write_build(dir.path(), &f).unwrap();
    let second = write_build(dir.path(), &f).unwrap();
    assert_eq!(first, second);
    assert!(first.file_name().unwrap().to_string_lossy().starts_with("AI코치 - "));
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
}
