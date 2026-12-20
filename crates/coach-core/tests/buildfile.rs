use coach_core::buildfile::{export_guide, file_name, to_build_file, to_json, write_build, BuildFile, WriteError};
mod common;

use coach_core::gamedata::GameData;
use coach_core::plan::{validate, ResolvedPlan};
use serde_json::json;

fn resolved_with(edit: impl FnOnce(&mut serde_json::Value)) -> ResolvedPlan {
    let (r, rep) = validate(&common::example_with(edit), GameData::bundled());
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
fn resending_the_same_guide_reuses_our_file() {
    let f = example_file();
    let dir = tempfile::tempdir().unwrap();
    let first = write_build(dir.path(), &f).unwrap();
    let second = write_build(dir.path(), &f).unwrap();
    assert_eq!(first, second);
    assert!(first.file_name().unwrap().to_string_lossy().starts_with("AI코치 - "));
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
}

#[test]
fn exported_copy_has_a_distinct_menu_name_and_never_clobbers_edits() {
    let dir = tempfile::tempdir().unwrap();
    let f = example_file();
    let original = dir.path().join(file_name(&f.name));
    let edited = r#"{"author":"Resurrect · 한국어 편집 AI 코치"}"#;
    std::fs::write(&original, edited).unwrap();
    let copy = export_guide(dir.path(), f.clone()).unwrap();
    assert!(copy.copy);
    let written: serde_json::Value = serde_json::from_slice(&std::fs::read(&copy.path).unwrap()).unwrap();
    assert_eq!(written["name"], format!("{} (코치 사본 1)", f.name));
    assert_eq!(copy.path, export_guide(dir.path(), f.clone()).unwrap().path);
    // The author still matches even after a user edits a previously exported copy.
    let changed = r#"{"author":"AI 코치","description":"my edits"}"#;
    std::fs::write(&copy.path, changed).unwrap();
    let next = export_guide(dir.path(), f.clone()).unwrap();
    assert_eq!(next.path, dir.path().join(file_name(&format!("{} (코치 사본 2)", f.name))));
    assert_eq!(std::fs::read_to_string(original).unwrap(), edited);
    assert_eq!(std::fs::read_to_string(copy.path).unwrap(), changed);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 3);
}

#[test]
fn concurrent_sends_protect_non_text_files_and_reuse_one_complete_copy() {
    let dir = tempfile::tempdir().unwrap();
    let f = example_file();
    let original = dir.path().join(file_name(&f.name));
    std::fs::write(&original, [0xff, 0x00]).unwrap();
    std::thread::scope(|scope| {
        let send = || export_guide(dir.path(), f.clone()).unwrap().path;
        let first = scope.spawn(send);
        let second = send();
        assert_eq!(first.join().unwrap(), second);
        assert!(serde_json::from_slice::<serde_json::Value>(&std::fs::read(second).unwrap()).is_ok());
    });
    assert_eq!(std::fs::read(original).unwrap(), [0xff, 0x00]);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}
