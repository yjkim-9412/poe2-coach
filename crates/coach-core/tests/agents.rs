use coach_core::agents::{agents_md, write_agent_files, CLAUDE_MD, EXAMPLE_PLAN, PLAN_SCHEMA};
use coach_core::gamedata::GameData;
use coach_core::plan::{load_plan, validate};
use std::path::Path;

#[test]
fn agents_md_names_cli_path_and_format() {
    let s = agents_md(Path::new(r"C:\x\poe2-coach-cli.exe"));
    for k in [r"C:\x\poe2-coach-cli.exe", "poe2-coach/build-plan@2", "validate", "find", "example-plan.json"] {
        assert!(s.contains(k), "{k}");
    }
}

/// Plans carry a PoB2 code so the same build opens in Solved Exile and PoB (spec 6.2.2).
#[test]
fn agents_md_asks_for_a_pob_code_with_a_tree_set_per_stage() {
    let s = agents_md(Path::new(r"C:\x\poe2-coach-cli.exe"));
    for k in ["pob_code", "pob_tree", "Solved Exile", "Copy build code", "pobb.in", "/raw", "트리 세트"] {
        assert!(s.contains(k), "{k}");
    }
    assert!(!s.contains("`pob_code`(Path of Building 2 코드)는 선택입니다"));
}

#[test]
fn claude_md_points_to_agents_md() {
    assert!(CLAUDE_MD.contains("AGENTS.md"));
}

#[test]
fn example_plan_matches_schema() {
    let schema: serde_json::Value = serde_json::from_str(PLAN_SCHEMA).unwrap();
    let v = jsonschema::validator_for(&schema).unwrap();
    let example: serde_json::Value = serde_json::from_str(EXAMPLE_PLAN).unwrap();
    let errors: Vec<String> = v.iter_errors(&example).map(|e| e.to_string()).collect();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn writes_agent_files_and_builds_folder() {
    let dir = tempfile::tempdir().unwrap();
    write_agent_files(dir.path(), Path::new(r"C:\x\poe2-coach-cli.exe")).unwrap();
    for f in ["AGENTS.md", "CLAUDE.md", "build-plan.schema.json", "example-plan.json"] {
        assert!(dir.path().join(f).is_file(), "{f}");
    }
    assert!(dir.path().join("builds").is_dir());
}

#[test]
fn report_without_errors_starts_with_ok() {
    let (_, rep) = validate(&load_plan(EXAMPLE_PLAN).unwrap(), GameData::bundled());
    assert!(rep.to_string().starts_with("문제 없음"));
}
