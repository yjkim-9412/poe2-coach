//! poe2-coach-cli: checks build plan files for research agents and writes game guides (spec 6.2).

use coach_core::agents::{agent_dir, format_report, write_agent_files};
use coach_core::buildfile::{build_planner_dir, to_build_file, write_build};
use coach_core::gamedata::GameData;
use coach_core::plan::{load_plan, validate, ResolvedPlan};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "사용법:
  poe2-coach-cli validate <파일>              빌드 계획 파일 검사 (오류가 있으면 종료 코드 1)
  poe2-coach-cli find <이름>                  패시브 노드와 젬의 ID 찾기
  poe2-coach-cli export <파일> [--dir <폴더>]  게임 가이드(.build) 쓰기 (기본: 게임 BuildPlanner 폴더)
  poe2-coach-cli init                         %USERPROFILE%\\POE2Coach 폴더에 에이전트 안내 쓰기";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("validate") if args.len() == 2 => cmd_validate(Path::new(&args[1])),
        Some("find") if args.len() >= 2 => cmd_find(&args[1..].join(" ")),
        Some("export") if args.len() == 2 => cmd_export(Path::new(&args[1]), None),
        Some("export") if args.len() == 4 && args[2] == "--dir" => {
            cmd_export(Path::new(&args[1]), Some(PathBuf::from(&args[3])))
        }
        Some("init") if args.len() == 1 => cmd_init(),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            if !msg.is_empty() {
                eprintln!("{msg}");
            }
            ExitCode::from(1)
        }
    }
}

/// Reads and checks a plan. Prints the report. `Ok` only when there are no errors.
fn check(file: &Path) -> Result<ResolvedPlan, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("'{}' 파일을 읽지 못했어요: {e}", file.display()))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("'{}' 파일이 UTF-8이 아니에요.", file.display()))?;
    let plan = match load_plan(&text) {
        Ok(p) => p,
        Err(issue) => {
            println!("오류 1개 (고쳐야 게임 가이드를 만들 수 있어요)\n- 파일: {}", issue.message_ko);
            return Err(String::new());
        }
    };
    let (resolved, report) = validate(&plan, GameData::bundled());
    print!("{}", format_report(&report));
    // The report is already printed; an empty message adds nothing on stderr.
    resolved.ok_or_else(String::new)
}

fn cmd_validate(file: &Path) -> Result<(), String> {
    check(file).map(|_| ())
}

fn cmd_find(query: &str) -> Result<(), String> {
    let hits = GameData::bundled().search(query, 20);
    if hits.is_empty() {
        return Err(format!("'{query}'와(과) 맞는 노드나 젬이 없어요. 영어 이름의 일부로 찾아 보세요."));
    }
    for h in hits {
        println!("{}\t{}\t{}", h.id, h.kind, h.name);
    }
    Ok(())
}

fn cmd_export(file: &Path, dir: Option<PathBuf>) -> Result<(), String> {
    let resolved = check(file)?;
    let dir = dir.or_else(build_planner_dir).ok_or(
        "게임 폴더(문서\\My Games\\Path of Exile 2)를 찾지 못했어요. 게임을 한 번 켜거나 --dir로 폴더를 지정하세요.",
    )?;
    let path = write_build(&dir, &to_build_file(&resolved)).map_err(|e| e.to_string())?;
    println!("게임 가이드를 썼어요: {}", path.display());
    Ok(())
}

fn cmd_init() -> Result<(), String> {
    let dir = agent_dir().ok_or("사용자 폴더를 찾지 못했어요.")?;
    let exe = std::env::current_exe().map_err(|e| format!("검사 프로그램 경로를 알 수 없어요: {e}"))?;
    write_agent_files(&dir, &exe).map_err(|e| format!("'{}' 폴더에 쓰지 못했어요: {e}", dir.display()))?;
    println!("에이전트 안내를 썼어요: {}", dir.display());
    Ok(())
}
