//! poe2-coach-cli: checks build plan files for research agents and writes game guides (spec 6.2).

#[macro_use]
extern crate coach_core;

use coach_core::Lang;
use coach_core::agents::{agent_dir, write_agent_files};
use coach_core::buildfile::{build_planner_dir, export_guide, to_build_file};
use coach_core::gamedata::{GameData, FIND_LIMIT};
use coach_core::mods::ModData;
use coach_core::plan::{check, ResolvedPlan};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "사용법:
  poe2-coach-cli [--lang ko|en] validate <파일>              빌드 계획 파일 검사 (오류가 있으면 종료 코드 1)
  poe2-coach-cli [--lang ko|en] find <이름>                  패시브 노드와 젬의 ID 찾기
  poe2-coach-cli [--lang ko|en] find stat <옵션 문장>        옵션 문장으로 거래 옵션 번호 찾기 (wanted_stats)
  poe2-coach-cli [--lang ko|en] find item <이름>             고유 아이템과 베이스의 영어 이름 찾기 (key_items)
  poe2-coach-cli [--lang ko|en] export <파일> [--dir <폴더>]  게임 가이드(.build) 생성 (기본: 게임 BuildPlanner 폴더)
  poe2-coach-cli [--lang ko|en] init                         %USERPROFILE%\\POE2Coach 폴더에 에이전트 안내 파일 생성";
const USAGE_EN: &str = "Usage:\n  poe2-coach-cli [--lang ko|en] validate <file>              Validate a build plan file (exits 1 on errors)\n  poe2-coach-cli [--lang ko|en] find <name>                  Find passive node and gem IDs\n  poe2-coach-cli [--lang ko|en] find stat <mod text>         Find trade stat hashes for wanted_stats\n  poe2-coach-cli [--lang ko|en] find item <name>             Find English names for uniques and bases (key_items)\n  poe2-coach-cli [--lang ko|en] export <file> [--dir <dir>]  Export in-game guide (.build) (default: game BuildPlanner folder)\n  poe2-coach-cli [--lang ko|en] init                         Generate agent instruction files in %USERPROFILE%\\POE2Coach";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let lang = if let Some(i) = args.iter().position(|a| a == "--lang") {
        args.remove(i);
        if i < args.len() { args.remove(i) } else { String::new() }
    } else {
        std::env::var("POE2_COACH_LANG").unwrap_or_else(|_| "ko".into())
    };
    match lang.as_str() {
        "ko" => Lang::Ko.activate(),
        "en" => Lang::En.activate(),
        _ => {
            eprintln!("Unsupported language '{lang}'. Use 'ko' or 'en'.");
            return ExitCode::from(2);
        }
    }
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
            eprintln!("{}", tr!(USAGE, USAGE_EN));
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
    let bytes = std::fs::read(file).map_err(|e| tr_format!("'{}' 파일을 읽지 못했어요: {e}", "Could not read '{}': {e}", file.display()))?;
    let text = String::from_utf8(bytes).map_err(|_| tr_format!("'{}' 파일이 UTF-8이 아니에요.", "'{}' is not valid UTF-8.", file.display()))?;
    let (resolved, report) = check(&text, GameData::bundled());
    print!("{report}");
    resolved.ok_or_else(String::new)
}

/// `번호\t접두·접미\t영어\t한국어`, one stat per line.
fn cmd_find_stat(query: &str) -> Result<(), String> {
    let hits = ModData::bundled().find_stats(query, FIND_LIMIT);
    if hits.is_empty() {
        return Err(tr_format!("'{query}'에 맞는 옵션이 없어요. 영어나 한국어 옵션 문장의 일부를 입력해 보세요(숫자는 빼도 돼요).", "No stats matched '{query}'. Try part of an English or Korean modifier line (numbers can be omitted)."));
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
        return Err(tr_format!("'{query}'에 맞는 고유 아이템이나 베이스가 없어요. 영어나 한국어 이름의 일부를 입력해 보세요.", "No unique or base item matched '{query}'. Try part of its English or Korean name."));
    }
    for h in hits {
        println!("{}\t{}\t{}", h.en, if h.unique { "unique" } else { "base" }, h.ko);
    }
    Ok(())
}

fn cmd_find(query: &str) -> Result<(), String> {
    let hits = GameData::bundled().search(query, FIND_LIMIT);
    if hits.is_empty() {
        return Err(tr_format!("검색어 '{query}'에 맞는 노드나 젬이 없어요. 영어 이름의 일부를 입력해 보세요.", "No passive node or gem matched '{query}'. Try part of its English name."));
    }
    for h in hits {
        println!("{}\t{}\t{}", h.id, h.kind, h.name);
    }
    Ok(())
}

fn cmd_export(file: &Path, dir: Option<PathBuf>) -> Result<(), String> {
    let resolved = check_file(file)?;
    let dir = dir.or_else(build_planner_dir).ok_or(
        tr!("게임 폴더(문서\\My Games\\Path of Exile 2)를 찾지 못했어요. 게임을 한 번 켜거나 --dir로 폴더를 지정해 주세요.", "Could not find the game folder (Documents\\My Games\\Path of Exile 2). Launch the game once or pass --dir."),
    )?;
    let guide = export_guide(&dir, to_build_file(&resolved)).map_err(|e| e.to_string())?;
    if guide.copy {
        println!("{}", tr_format!("같은 이름의 기존 파일을 보존하고 사본을 사용해요.", "Kept the existing file with the same name and wrote a separate copy."));
    }
    println!("{}", tr_format!("게임 가이드를 생성했어요: {}", "Generated in-game guide: {}", guide.path.display()));
    Ok(())
}

fn cmd_init() -> Result<(), String> {
    let dir = agent_dir().ok_or(tr!("사용자 폴더를 찾지 못했어요.", "Could not determine user home directory."))?;
    let exe = std::env::current_exe().map_err(|e| tr_format!("검사 프로그램 경로를 알 수 없어요: {e}", "Could not determine CLI executable path: {e}"))?;
    write_agent_files(&dir, &exe).map_err(|e| tr_format!("'{}' 폴더에 저장하지 못했어요: {e}", "Could not write files to '{}': {e}", dir.display()))?;
    println!("{}", tr_format!("에이전트 안내 파일을 생성했어요: {}", "Generated agent instruction files in: {}", dir.display()));
    Ok(())
}
