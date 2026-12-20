//! poe2-coach-cli: checks build plan files for research agents and writes game guides (spec 6.2).

use coach_core::agents::{agent_dir, write_agent_files};
use coach_core::buildfile::{build_planner_dir, export_guide, to_build_file};
use coach_core::gamedata::{GameData, FIND_LIMIT};
use coach_core::mods::ModData;
use coach_core::plan::{check, ResolvedPlan};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "사용법:
  poe2-coach-cli validate <파일>              빌드 계획 파일 검사 (오류가 있으면 종료 코드 1)
  poe2-coach-cli find <이름>                  패시브 노드와 젬의 ID 찾기
  poe2-coach-cli find stat <옵션 문장>        옵션 문장으로 거래 옵션 번호 찾기 (wanted_stats)
  poe2-coach-cli find item <이름>             고유 아이템과 베이스의 영어 이름 찾기 (key_items)
  poe2-coach-cli export <파일> [--dir <폴더>]  게임 가이드(.build) 생성 (기본: 게임 BuildPlanner 폴더)
  poe2-coach-cli init                         %USERPROFILE%\\POE2Coach 폴더에 에이전트 안내 파일 생성";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("validate") if args.len() == 2 => check_file(Path::new(&args[1])).map(|_| ()),
        Some("find") if args.len() >= 3 && args[1] == "stat" => cmd_find_stat(&args[2..].join(" ")),
        Some("find") if args.len() >= 3 && args[1] == "item" => cmd_find_item(&args[2..].join(" ")),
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

/// Reads and checks a plan file and prints the report. `Ok` only when there are no errors;
/// the error message is then empty because the report already says what is wrong.
fn check_file(file: &Path) -> Result<ResolvedPlan, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("'{}' 파일을 읽지 못했어요: {e}", file.display()))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("'{}' 파일이 UTF-8이 아니에요.", file.display()))?;
    let (resolved, report) = check(&text, GameData::bundled());
    print!("{report}");
    resolved.ok_or_else(String::new)
}

/// `번호\t접두·접미\t영어\t한국어`, one stat per line.
fn cmd_find_stat(query: &str) -> Result<(), String> {
    let hits = ModData::bundled().find_stats(query, FIND_LIMIT);
    if hits.is_empty() {
        return Err(format!("'{query}'에 맞는 옵션이 없어요. 영어나 한국어 옵션 문장의 일부를 입력해 보세요(숫자는 빼도 돼요)."));
    }
    for h in hits {
        let sides: Vec<&str> = h.sides.iter().map(|a| a.as_str()).collect();
        println!("{}\t{}\t{}\t{}", h.hash, sides.join("+"), h.en, h.ko);
    }
    Ok(())
}

/// `영어 이름\tunique|base\t한국어 이름`, one item per line.
fn cmd_find_item(query: &str) -> Result<(), String> {
    let hits = ModData::bundled().find_items(query, FIND_LIMIT);
    if hits.is_empty() {
        return Err(format!("'{query}'에 맞는 고유 아이템이나 베이스가 없어요. 영어나 한국어 이름의 일부를 입력해 보세요."));
    }
    for h in hits {
        println!("{}\t{}\t{}", h.en, if h.unique { "unique" } else { "base" }, h.ko);
    }
    Ok(())
}

fn cmd_find(query: &str) -> Result<(), String> {
    let hits = GameData::bundled().search(query, FIND_LIMIT);
    if hits.is_empty() {
        return Err(format!("검색어 '{query}'에 맞는 노드나 젬이 없어요. 영어 이름의 일부를 입력해 보세요."));
    }
    for h in hits {
        println!("{}\t{}\t{}", h.id, h.kind, h.name);
    }
    Ok(())
}

fn cmd_export(file: &Path, dir: Option<PathBuf>) -> Result<(), String> {
    let resolved = check_file(file)?;
    let dir = dir.or_else(build_planner_dir).ok_or(
        "게임 폴더(문서\\My Games\\Path of Exile 2)를 찾지 못했어요. 게임을 한 번 켜거나 --dir로 폴더를 지정해 주세요.",
    )?;
    let guide = export_guide(&dir, to_build_file(&resolved)).map_err(|e| e.to_string())?;
    if guide.copy {
        println!("같은 이름의 기존 파일을 보존하고 사본을 사용해요.");
    }
    println!("게임 가이드를 생성했어요: {}", guide.path.display());
    Ok(())
}

fn cmd_init() -> Result<(), String> {
    let dir = agent_dir().ok_or("사용자 폴더를 찾지 못했어요.")?;
    let exe = std::env::current_exe().map_err(|e| format!("검사 프로그램 경로를 알 수 없어요: {e}"))?;
    write_agent_files(&dir, &exe).map_err(|e| format!("'{}' 폴더에 저장하지 못했어요: {e}", dir.display()))?;
    println!("에이전트 안내 파일을 생성했어요: {}", dir.display());
    Ok(())
}
