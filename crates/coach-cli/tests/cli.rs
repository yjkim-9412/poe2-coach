use assert_cmd::Command;
use predicates::str::contains;

const EXAMPLE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../coach-core/data/example-plan.json");

fn cli() -> Command {
    Command::cargo_bin("poe2-coach-cli").unwrap()
}

#[test]
fn validate_ok_exits_zero() {
    cli().args(["validate", EXAMPLE_PATH]).assert().success().stdout(contains("문제 없음"));
}

#[test]
fn validate_bad_exits_one_with_path() {
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(EXAMPLE_PATH).unwrap()).unwrap();
    v["stages"][0]["passives"][0]["node"] = "신비한 자세".into();
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.json");
    std::fs::write(&bad, v.to_string()).unwrap();
    cli()
        .arg("validate")
        .arg(&bad)
        .assert()
        .failure()
        .code(1)
        .stdout(contains("stages[0].passives[0].node"));
}

#[test]
fn find_prints_ids() {
    cli()
        .args(["find", "mystic stance"])
        .assert()
        .success()
        .stdout(contains("energy_shield_recovery12\tnotable\tMystic Stance"));
}

#[test]
fn export_writes_prefixed_file() {
    let dir = tempfile::tempdir().unwrap();
    cli().args(["export", EXAMPLE_PATH, "--dir"]).arg(dir.path()).assert().success();
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["AI코치 - 차율라 몽크 번개 레벨링 (예시).build".to_string()]);
}

#[test]
fn export_refuses_a_plan_with_errors() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.json");
    std::fs::write(&bad, "{}").unwrap();
    let out = tempfile::tempdir().unwrap();
    cli().arg("export").arg(&bad).arg("--dir").arg(out.path()).assert().failure().code(1);
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
}
