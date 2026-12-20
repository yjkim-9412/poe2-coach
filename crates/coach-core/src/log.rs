//! The game's log file (`KakaoClient.txt` / `Client.txt`, spec 6.4): recognising lines, following new ones,
//! and restoring where the player is when the app starts.

use regex::Regex;
use serde::Serialize;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// How much of the end of the log `restore` reads at start-up.
pub const RESTORE_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LogEvent {
    AreaEntered { level: u8, area_id: String },
    LevelUp { character: String, class: String, level: u8 },
    Death { character: String },
}

impl LogEvent {
    /// The character a level-up or death line names; an area line names none.
    pub fn character(&self) -> Option<&str> {
        match self {
            LogEvent::LevelUp { character, .. } | LogEvent::Death { character } => Some(character),
            LogEvent::AreaEntered { .. } => None,
        }
    }

    /// The class a level-up line shows.
    pub fn class(&self) -> Option<&str> {
        match self {
            LogEvent::LevelUp { class, .. } => Some(class),
            _ => None,
        }
    }

    /// The character level a level-up line reached (not an area's level).
    pub fn level(&self) -> Option<u8> {
        match self {
            LogEvent::LevelUp { level, .. } => Some(*level),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Area,
    LevelUp,
    Death,
}

/// Every recognised line: (language, kind, pattern). System messages follow "] : "; chat lines never do.
/// The Korean level-up line `이름(직업) 님이 N레벨이 되었습니다.` was confirmed in KakaoClient.txt on 2026-12-20.
/// The Korean death line is not known yet: it is added from the game check (Task G, spec 4.3 #2).
const PATTERNS: &[(&str, Kind, &str)] = &[
    ("any", Kind::Area, r#"\] Generating level (?<level>\d+) area "(?<area>[^"]+)""#),
    ("en", Kind::LevelUp, r"\] : (?<char>\S+) \((?<class>[^)]+)\) is now level (?<level>\d+)$"),
    ("ko", Kind::LevelUp, r"\] : (?<char>[^\s(]+)\((?<class>[^)]+)\) 님이 (?<level>\d+)레벨이 되었습니다\.?$"),
    ("en", Kind::Death, r"\] : (?<char>\S+) has been slain\.$"),
];

static COMPILED: LazyLock<Vec<(Kind, Regex)>> = LazyLock::new(|| {
    PATTERNS.iter().map(|(_, kind, re)| (*kind, Regex::new(re).expect("log pattern compiles"))).collect()
});

pub fn parse_line(line: &str) -> Option<LogEvent> {
    let line = line.trim_end();
    COMPILED.iter().find_map(|(kind, re)| {
        let c = re.captures(line)?;
        let level = || c.name("level")?.as_str().parse::<u8>().ok();
        Some(match kind {
            Kind::Area => LogEvent::AreaEntered { level: level()?, area_id: c["area"].to_string() },
            Kind::LevelUp => LogEvent::LevelUp {
                character: c["char"].to_string(),
                class: c["class"].to_string(),
                level: level()?,
            },
            Kind::Death => LogEvent::Death { character: c["char"].to_string() },
        })
    })
}

/// Follows a growing log file. The file is reopened on every poll, so a log the game deletes and
/// recreates is followed too; std opens files with read, write and delete sharing on Windows.
pub struct LogTail {
    path: PathBuf,
    pos: u64,
    partial: Vec<u8>,
}

impl LogTail {
    pub fn open_at_end(path: &Path) -> io::Result<Self> {
        let pos = std::fs::metadata(path)?.len();
        Ok(LogTail { path: path.to_path_buf(), pos, partial: Vec::new() })
    }

    /// Lines completed since the last poll, without line endings.
    pub fn poll(&mut self) -> io::Result<Vec<String>> {
        let mut file = std::fs::File::open(&self.path)?;
        let len = file.metadata()?.len();
        if len < self.pos {
            // The file was truncated or replaced: start over from its beginning.
            self.pos = 0;
            self.partial.clear();
        }
        if len == self.pos {
            return Ok(Vec::new());
        }
        file.seek(SeekFrom::Start(self.pos))?;
        let read = file.take(len - self.pos).read_to_end(&mut self.partial)?;
        self.pos += read as u64;

        let Some(last_newline) = self.partial.iter().rposition(|&b| b == b'\n') else {
            return Ok(Vec::new());
        };
        let rest = self.partial.split_off(last_newline + 1);
        let complete = std::mem::replace(&mut self.partial, rest);
        Ok(String::from_utf8_lossy(&complete).lines().map(|l| l.trim_end_matches('\r').to_string()).collect())
    }
}

/// A character name in the restored window with the class and level of its latest level-up line.
/// A name that only died in the window has neither.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeenName {
    pub name: String,
    pub class: Option<String>,
    pub level: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Restored {
    pub character: Option<String>,
    pub level: Option<u8>,
    pub area_id: Option<String>,
    /// Names in the window, most recent first, each with its latest class and level.
    pub names: Vec<SeenName>,
    /// Owner of the most recent level-up or death line.
    pub last_named: Option<String>,
}

/// Where the player was, from the last `max_bytes` of the log: the latest level-up and area.
pub fn restore(path: &Path, max_bytes: u64) -> io::Result<Restored> {
    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    let start = len.saturating_sub(max_bytes);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    // The first line is cut in the middle unless the window starts at the beginning of the file.
    let text = if start > 0 { text.split_once('\n').map_or("", |(_, rest)| rest) } else { &text };

    let mut r = Restored::default();
    // Newest first, so the first level-up met for a name is its latest.
    for event in text.lines().rev().filter_map(parse_line) {
        let (who, class, level) = match event {
            LogEvent::AreaEntered { area_id, .. } => {
                r.area_id.get_or_insert(area_id);
                continue;
            }
            LogEvent::LevelUp { character, class, level } => {
                if r.character.is_none() {
                    r.character = Some(character.clone());
                    r.level = Some(level);
                }
                (character, Some(class), Some(level))
            }
            LogEvent::Death { character } => (character, None, None),
        };
        if r.last_named.is_none() {
            r.last_named = Some(who.clone());
        }
        match r.names.iter_mut().find(|n| n.name == who) {
            Some(seen) if seen.level.is_none() => {
                seen.class = class;
                seen.level = level;
            }
            Some(_) => {}
            None => r.names.push(SeenName { name: who, class, level }),
        }
    }
    Ok(r)
}
