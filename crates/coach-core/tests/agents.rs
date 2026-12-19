use coach_core::agents::{agents_md, claude_md, format_report, write_agent_files, EXAMPLE_PLAN, PLAN_SCHEMA};
use coach_core::gamedata::GameData;
use coach_core::plan::{load_plan, validate};
use std::path::Path;

#[test]
fn agents_md_names_cli_path_and_format() {
    let s = agents_md(Path::new(r"C:\x\poe2-coach-cli.exe"));
    for k in [r"C:\x\poe2-coach-cli.exe", "poe2-coach/build-plan@1", "validate", "find", "example-plan.json"] {
        assert!(s.contains(k), "{k}");
    }
}

#[test]
fn claude_md_points_to_agents_md() {
    assert!(claude_md().contains("AGENTS.md"));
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
    assert!(format_report(&rep).starts_with("문제 없음"));
}
