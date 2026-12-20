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
    Passive { node_id: String, name: String, allocated: bool },
}

impl LogEvent {
    /// The character a level-up or death line names; an area or passive line names none.
    pub fn character(&self) -> Option<&str> {
        match self {
            LogEvent::LevelUp { character, .. } | LogEvent::Death { character } => Some(character),
            LogEvent::AreaEntered { .. } | LogEvent::Passive { .. } => None,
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
    Passive,
}

/// Every recognised line: (language, kind, pattern). System messages follow "] : "; chat lines never do.
/// The Korean level-up line `이름(직업) 님이 N레벨이 되었습니다.` was confirmed in KakaoClient.txt on 2026-12-20; the
/// older client string is kept as well.
/// The Korean death line is not known yet: it is added from the game check (Task G, spec 4.3 #2).
const PATTERNS: &[(&str, Kind, &str)] = &[
    ("any", Kind::Passive, r"^\[INFO Client [0-9]+\] Successfully (?<action>allocated|unallocated|deallocated|refunded) passive skill id: (?<id>[-A-Za-z0-9_+]{1,128}), name: (?<name>[^[:cntrl:]]{1,160})$"),
    ("any", Kind::Area, r#"\] Generating level (?<level>\d+) area "(?<area>[^"]+)""#),
    ("en", Kind::LevelUp, r"\] : (?<char>\S+) \((?<class>[^)]+)\) is now level (?<level>\d+)$"),
    ("ko", Kind::LevelUp, r"\] : (?<char>[^\s(]+) ?\((?<class>[^)]+)\) 님이 (?<level>\d+)레벨이 되었습니다\.?$"),
    ("ko", Kind::LevelUp, r"\] : (?<char>\S+) \((?<class>[^)]+)\)의 레벨이 (?<level>\d+)이\(가\) 되었습니다$"),
    ("en", Kind::Death, r"\] : (?<char>\S+) has been slain\.$"),
];

static COMPILED: LazyLock<Vec<(Kind, Regex)>> = LazyLock::new(|| {
    PATTERNS.iter().map(|(_, kind, re)| (*kind, Regex::new(re).expect("log pattern compiles"))).collect()
});

pub fn parse_line(line: &str) -> Option<LogEvent> {
    // Use only the first header. A player can paste a system line into chat.
    let line = &line[line.find('[')?..];
    let line = line.trim_end();
    if !line.starts_with("[INFO Client ") && !line.starts_with("[DEBUG Client ") {
        return None;
    }
    let (_, message) = line.split_once("] ")?;
    if !message.starts_with(": ") && !message.starts_with("Generating level ") && !message.starts_with("Successfully ") {
        return None;
    }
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
            Kind::Passive => LogEvent::Passive {
                node_id: c["id"].to_string(),
                name: c["name"].to_string(),
                allocated: &c["action"] == "allocated",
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
    truncated: bool,
}

impl LogTail {
    /// Replay and follow from the same byte, retaining a write that straddles startup.
    pub fn resume(path: &Path, max_bytes: u64, observe: impl FnMut(&str, Option<&LogEvent>)) -> io::Result<(Self, Restored)> {
        let (start, mut bytes) = window(path, max_bytes)?;
        let pos = start + bytes.len() as u64;
        let end = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        let partial = bytes.split_off(end);
        let restored = replay(start, &bytes, observe);
        Ok((Self { path: path.to_path_buf(), pos, partial, truncated: false }, restored))
    }

    pub fn open_at_end(path: &Path) -> io::Result<Self> {
        let pos = std::fs::metadata(path)?.len();
        Ok(LogTail { path: path.to_path_buf(), pos, partial: Vec::new(), truncated: false })
    }

    pub fn truncated(&self) -> bool {
        self.truncated
    }

    /// Lines completed since the last poll, without line endings.
    pub fn poll(&mut self) -> io::Result<Vec<String>> {
        let mut file = std::fs::File::open(&self.path)?;
        let len = file.metadata()?.len();
        self.truncated = len < self.pos;
        if self.truncated {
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
    let (start, bytes) = window(path, max_bytes)?;
    Ok(replay(start, &bytes, |_, _| {}))
}

fn window(path: &Path, max_bytes: u64) -> io::Result<(u64, Vec<u8>)> {
    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    let start = len.saturating_sub(max_bytes);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(len - start).read_to_end(&mut bytes)?;
    Ok((start, bytes))
}

fn replay(start: u64, bytes: &[u8], mut observe: impl FnMut(&str, Option<&LogEvent>)) -> Restored {
    let text = String::from_utf8_lossy(bytes);
    // The first line is cut in the middle unless the window starts at the beginning of the file.
    let text = if start > 0 { text.split_once('\n').map_or("", |(_, rest)| rest) } else { &text };

    let mut r = Restored::default();
    for line in text.lines() {
        let event = parse_line(line);
        observe(line, event.as_ref());
        let Some(event) = event else { continue };
        let (who, class, level) = match event {
            LogEvent::AreaEntered { area_id, .. } => {
                r.area_id = Some(area_id);
                continue;
            }
            LogEvent::LevelUp { character, class, level } => {
                r.character = Some(character.clone());
                r.level = Some(level);
                (character, Some(class), Some(level))
            }
            LogEvent::Death { character } => (character, None, None),
            LogEvent::Passive { .. } => continue,
        };
        r.last_named = Some(who.clone());
        // Oldest first, so a name moves to the front on each line and a level-up line leaves its latest class and level.
        let mut seen = match r.names.iter().position(|n| n.name == who) {
            Some(i) => r.names.remove(i),
            None => SeenName { name: who, class: None, level: None },
        };
        if level.is_some() {
            seen.class = class;
            seen.level = level;
        }
        r.names.insert(0, seen);
    }
    r
}
