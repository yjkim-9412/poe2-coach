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
fn find_stat_prints_numbers_and_sides() {
    cli()
        .args(["find", "stat", "maximum Life"])
        .assert()
        .success()
        .stdout(contains("3299347043\tprefix\t# to maximum Life\t생명력 최대치 #"));
    cli().args(["find", "stat", "냉기 저항"]).assert().success().stdout(contains("4220027924\tsuffix"));
}

#[test]
fn find_item_prints_english_names() {
    cli().args(["find", "item", "긴 육척봉"]).assert().success().stdout(contains("Long Quarterstaff\tbase\t긴 육척봉"));
    cli().args(["find", "item", "no such thing"]).assert().failure().code(1);
}

#[test]
fn export_writes_prefixed_file() {
    let dir = tempfile::tempdir().unwrap();
    cli().args(["export", EXAMPLE_PATH, "--dir"]).arg(dir.path()).assert().success().stdout(contains("게임 가이드를 생성했어요:"));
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

#[test]
fn language_flag_overrides_the_environment_and_both_use_the_catalog() {
    const EN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/i18n/data/example-plan.en.json");
    cli().env("POE2_COACH_LANG", "en").args(["validate", EN]).assert().success().stdout(contains("No issues"));
    cli().env("POE2_COACH_LANG", "en").args(["--lang", "ko", "validate", EXAMPLE_PATH])
        .assert().success().stdout(contains("문제 없음"));
    let catalog: serde_json::Value = serde_json::from_str(include_str!("../../../docs/i18n/locales/backend.en.json")).unwrap();
    cli().args(["--lang", "en"]).assert().code(2).stderr(format!("{}\n", catalog["cli"]["usage"].as_str().unwrap()));
    cli().args(["--lang", "fr"]).assert().code(2).stderr(contains("Unsupported language 'fr'"));
}
