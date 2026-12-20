//! Per-character storage: `characters.json` and `characters/<id>/` (spec 6.1, 6.2), and the one-time move of the
//! old single-character records into the first character (spec 6.8), and each character's PoB file (spec 6.6).

use crate::commands::{import_file_tree, AppState, Origin, TreeFailure};
use crate::gear::{self, Gear};
use crate::paths;
use crate::store::{self, CharacterFile, PobLink, Settings};
use coach_core::gamedata::GameData;
use coach_core::gear::{AfterSync, GearSettings, GearStore, SyncOutcome, SyncSource};
use coach_core::log::{restore, Restored, RESTORE_BYTES};
use coach_core::pob_pick::{pick, scan, PobFile};
use coach_core::progress::act_of;
use coach_core::roster::{CharacterRecord, Roster};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;
use std::io;
use std::path::{Path, PathBuf};

const ROSTER_FILE: &str = "characters.json";
const CHARACTER_FILE: &str = "character.json";
/// The first character's id; made on every move, named or not.
const FIRST: &str = "c1";
/// The old files the move takes into the first character.
/// `character.json` is one when the data folder is used as the old layout after a failed move.
const OLD_FILES: [&str; 3] = ["state.json", "gear.json", CHARACTER_FILE];
const OLD_HISTORY: &str = "history";

/// `data_dir/characters/<id>`.
pub fn char_dir(data_dir: &Path, id: &str) -> PathBuf {
    data_dir.join("characters").join(id)
}

/// `None` when the file is missing or does not read.
#[cfg(test)]
pub fn load_roster(data_dir: &Path) -> Option<Roster> {
    serde_json::from_str(&std::fs::read_to_string(data_dir.join(ROSTER_FILE)).ok()?).ok()
}

pub fn save_roster(data_dir: &Path, roster: &Roster) -> io::Result<()> {
    store::save_json(&data_dir.join(ROSTER_FILE), roster)
}

pub fn load_character_file(dir: &Path) -> CharacterFile {
    store::load_json(&dir.join(CHARACTER_FILE))
}

pub fn save_character_file(dir: &Path, file: &CharacterFile) -> io::Result<()> {
    store::save_json(&dir.join(CHARACTER_FILE), file)
}

/// The character folders to look in for a saved AI review: `current`'s first, then every other character's, archived
/// ones too (their records stay).
pub fn review_dirs(data_dir: &Path, roster: &Roster, current: &str) -> Vec<PathBuf> {
    let others = roster.characters.iter().filter(|c| c.id != current).map(|c| char_dir(data_dir, &c.id));
    std::iter::once(char_dir(data_dir, current)).chain(others).collect()
}

/// The newest saved AI review for the question `key`: the same item asked under the same build rules counts whichever
/// character asked it, since the key already holds the build and the stage (spec 6.2). The current character's own
/// records are looked at first.
pub fn find_saved_review(data_dir: &Path, roster: &Roster, current: &str, key: &str) -> Option<serde_json::Value> {
    review_dirs(data_dir, roster, current).iter().find_map(|dir| store::find_item_eval(dir, key))
}

/// Where the records are for this run.
#[derive(Debug, Clone, PartialEq)]
pub enum Records {
    /// `characters/<id>/` folders. `read_only` when `characters.json` could not be read this time: the roster
    /// is built from the folders and must not be written.
    Characters { roster: Roster, read_only: bool },
    /// The move failed before it committed: this run keeps working on the old files in the data folder.
    OldLayout,
}

/// The records to start with. Runs the move when it has not happened, reading the log for the character's name
/// when settings have none. Once the move has committed, the old `character` and `selected_build` keys leave
/// `settings.json`. Only the move itself can fail, and then the run uses the old files (`OldLayout`) and the
/// next start redoes the move; everything else is logged and the run goes on.
pub fn prepare(data_dir: &Path) -> Records {
    prepare_with(data_dir, Ops::REAL)
}

fn prepare_with(data_dir: &Path, ops: Ops) -> Records {
    let mut settings = store::load_settings(data_dir);
    let restored = if (!data_dir.join(ROSTER_FILE).exists() || marker(data_dir).exists()) && settings.log_path.is_file() {
        restore(&settings.log_path, RESTORE_BYTES).ok()
    } else {
        None
    };
    let (roster, read_only) = match start(data_dir, &settings, restored.as_ref(), ops) {
        Ok(started) => started,
        Err(e) => {
            eprintln!("기록을 캐릭터 폴더로 옮기지 못했어요. 이번에는 옛 위치에서 쓰고, 다음에 켤 때 다시 해 볼게요: {e}");
            return Records::OldLayout;
        }
    };
    if !read_only && (settings.character.is_some() || settings.selected_build.is_some()) {
        settings.character = None;
        settings.selected_build = None;
        if let Err(e) = store::save_settings(data_dir, &settings) {
            eprintln!("설정에서 옛 캐릭터 항목을 지우지 못했어요(다음에 켤 때 다시 해요): {e}");
        }
    }
    Records::Characters { roster, read_only }
}

/// The file operations that can fail in ways a test has to cause.
#[derive(Clone, Copy)]
struct Ops {
    read: fn(&Path) -> io::Result<String>,
    save: fn(&Path, &Roster) -> io::Result<()>,
    remove_old: fn(&Path) -> io::Result<()>,
    remove_marker: fn(&Path) -> io::Result<()>,
}

impl Ops {
    const REAL: Ops = Ops { read: |p| std::fs::read_to_string(p), save: save_roster, remove_old: remove_old_files, remove_marker: remove_marker_file };
}

/// The marker of a move in progress. While it exists the move has not committed and the old files are the truth,
/// whatever `characters.json` looks like; removing it is the commit. Without it the character folders are the truth.
fn marker(data_dir: &Path) -> PathBuf {
    data_dir.join("characters").join(".moving")
}

/// See `start`; the roster alone.
#[cfg(test)]
pub fn migrate(data_dir: &Path, legacy: &Settings, restored: Option<&Restored>) -> io::Result<Roster> {
    start(data_dir, legacy, restored, Ops::REAL).map(|(roster, _)| roster)
}

/// Decides which side is the truth and returns the roster, and whether it is read-only (spec 6.8).
/// Only a failing move (before `characters.json` is written) is an error.
fn start(data_dir: &Path, legacy: &Settings, restored: Option<&Restored>, ops: Ops) -> io::Result<(Roster, bool)> {
    let roster_path = data_dir.join(ROSTER_FILE);
    if marker(data_dir).exists() {
        if has_old_files(data_dir) {
            // Not committed: the old files are the truth; `characters.json` may be anything and is overwritten.
            return Ok((do_move(data_dir, legacy, restored, &ops)?, false));
        }
        // Nothing to redo it from: the marker is stale and the folders are the truth. Never wipe them.
        if let Err(e) = (ops.remove_marker)(data_dir) {
            eprintln!("옮기는 중 표시를 지우지 못했어요: {e}");
        }
    }
    match (ops.read)(&roster_path) {
        Ok(text) => match serde_json::from_str::<Roster>(&text) {
            Ok(roster) => {
                leftovers(data_dir, &ops);
                return Ok((settle(data_dir, roster, &ops), false));
            }
            Err(e) => {
                // Never overwritten: kept aside.
                let aside = free_name(data_dir, "characters.json.broken");
                match std::fs::rename(&roster_path, &aside) {
                    Ok(()) => eprintln!("characters.json을 읽지 못해({e}) {}로 옮겨 두었어요.", aside.display()),
                    Err(e) => {
                        eprintln!("읽지 못한 characters.json을 옮기지 못했어요: {e}");
                        return Ok((rebuild_in_memory(data_dir), true));
                    }
                }
            }
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => {
            eprintln!("characters.json을 지금은 읽지 못해요. 이번에는 폴더 목록으로만 쓰고 저장하지 않아요: {e}");
            return Ok((rebuild_in_memory(data_dir), true));
        }
    }
    if let Some(roster) = rebuild_from_folders(data_dir) {
        if let Err(e) = (ops.save)(data_dir, &roster) {
            eprintln!("캐릭터 목록을 저장하지 못했어요(다음에 켤 때 다시 해요): {e}");
        }
        leftovers(data_dir, &ops);
        return Ok((roster, false));
    }
    Ok((do_move(data_dir, legacy, restored, &ops)?, false))
}

fn has_old_files(data_dir: &Path) -> bool {
    OLD_FILES.iter().any(|n| data_dir.join(n).is_file()) || data_dir.join(OLD_HISTORY).is_dir()
}

fn rebuild_in_memory(data_dir: &Path) -> Roster {
    rebuild_from_folders(data_dir).unwrap_or_else(|| Roster {
        current: Some(FIRST.into()),
        characters: vec![CharacterRecord { id: FIRST.into(), ..CharacterRecord::default() }],
        ..Roster::default()
    })
}

/// A parsed roster whose current character is missing gets its first record (the first not archived) as current.
fn settle(data_dir: &Path, mut roster: Roster, ops: &Ops) -> Roster {
    let valid = roster.current.as_deref().is_some_and(|id| roster.characters.iter().any(|c| c.id == id));
    if valid {
        return roster;
    }
    let first = roster.characters.iter().find(|c| !c.archived).or(roster.characters.first()).map(|c| c.id.clone());
    if first.is_some() {
        roster.current = first;
        if let Err(e) = (ops.save)(data_dir, &roster) {
            eprintln!("캐릭터 목록을 저장하지 못했어요: {e}");
        }
    }
    roster
}

fn leftovers(data_dir: &Path, ops: &Ops) {
    if let Err(e) = (ops.remove_old)(data_dir) {
        eprintln!("옮기고 남은 옛 기록 파일을 지우지 못했어요(다음에 켤 때 다시 지워요): {e}");
    }
}

fn remove_marker_file(data_dir: &Path) -> io::Result<()> {
    match std::fs::remove_file(marker(data_dir)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Moves the old records into `characters/c1/`. The marker goes first and removing it is the commit, so a stop
/// before that is redone from the old files; the old files are deleted only after the commit. A marker that cannot
/// be removed is an error: the move is not committed and nothing is deleted.
fn do_move(data_dir: &Path, legacy: &Settings, restored: Option<&Restored>, ops: &Ops) -> io::Result<Roster> {
    std::fs::create_dir_all(data_dir.join("characters"))?;
    std::fs::write(marker(data_dir), "")?;
    let dir = char_dir(data_dir, FIRST);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    std::fs::create_dir_all(&dir)?;
    for name in OLD_FILES {
        let from = data_dir.join(name);
        if from.is_file() {
            std::fs::copy(&from, dir.join(name))?;
        }
    }
    let history = data_dir.join(OLD_HISTORY);
    if history.is_dir() {
        copy_dir(&history, &dir.join(OLD_HISTORY))?;
    }
    if !dir.join(CHARACTER_FILE).is_file() {
        save_character_file(&dir, &CharacterFile { selected_build: legacy.selected_build.clone(), ..CharacterFile::default() })?;
    }
    let roster = first_roster(legacy, restored);
    (ops.save)(data_dir, &roster)?;
    (ops.remove_marker)(data_dir)?;
    leftovers(data_dir, ops);
    Ok(roster)
}

/// `name`, or `name2`, `name3`... when taken.
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    (2..).map(|n| dir.join(format!("{name}{n}"))).find(|p| !p.exists()).expect("some number is free")
}

/// One unnamed record per `characters/c<N>/` folder, the lowest number current. `None` without such folders.
fn rebuild_from_folders(data_dir: &Path) -> Option<Roster> {
    let mut numbers: Vec<u32> = std::fs::read_dir(data_dir.join("characters"))
        .ok()?
        .filter_map(|e| {
            let e = e.ok()?;
            if !e.file_type().ok()?.is_dir() {
                return None;
            }
            e.file_name().to_str()?.strip_prefix('c')?.parse().ok()
        })
        .collect();
    numbers.sort_unstable();
    numbers.dedup();
    let first = numbers.first()?;
    let characters = numbers.iter().map(|n| CharacterRecord { id: format!("c{n}"), ..CharacterRecord::default() }).collect();
    Some(Roster { current: Some(format!("c{first}")), characters, ..Roster::default() })
}

/// The roster with the first character: the settings' name, else the log's last level-up character, else none.
fn first_roster(legacy: &Settings, restored: Option<&Restored>) -> Roster {
    let name = legacy.character.clone().or_else(|| restored.and_then(|r| r.character.clone()));
    let mut record = CharacterRecord { id: FIRST.into(), name: name.clone(), ..CharacterRecord::default() };
    if let Some(r) = restored {
        let seen = name.as_deref().and_then(|n| r.names.iter().find(|s| s.name == n));
        record.class = seen.and_then(|s| s.class.clone());
        record.level = seen.and_then(|s| s.level).unwrap_or(0);
        // The log's latest level and area describe the character the log follows.
        if name.is_none() || name == r.character {
            record.level = r.level.unwrap_or(record.level);
        }
        record.area_id = r.area_id.clone();
        record.act = r.area_id.as_deref().and_then(act_of);
    }
    Roster { current: Some(FIRST.into()), characters: vec![record], ..Roster::default() }
}

/// Deletes every old file it can; the first error is returned.
fn remove_old_files(data_dir: &Path) -> io::Result<()> {
    let mut first_error = None;
    let mut note = |r: io::Result<()>| match r {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            first_error.get_or_insert(e);
        }
        _ => {}
    };
    for name in OLD_FILES {
        note(std::fs::remove_file(data_dir.join(name)));
    }
    note(std::fs::remove_dir_all(data_dir.join(OLD_HISTORY)));
    first_error.map_or(Ok(()), Err)
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

// ---- The character's PoB file (spec 6.6 "캐릭터의 PoB 파일 고르기", "내 패시브 트리") ----

/// Said for an id no character has.
const UNKNOWN: &str = "그런 캐릭터가 없어요.";
/// Said for [맞아요] when no file is asked about.
const NOTHING_TO_CONFIRM: &str = "확인할 PoB 파일이 없어요.";
/// Said for [맞아요] on a file that is no longer the one asked about.
const NOT_SHOWN: &str = "물어본 파일이 그사이 바뀌었어요. 다시 확인해 주세요.";
/// Said for [맞아요] on a file another character already has.
const TAKEN: &str = "이 파일은 다른 캐릭터가 이미 쓰고 있어요.";

/// "이 파일이 맞나요?": a PoB file found for a character, with what the question shows. Paths and file names are
/// shown in the app only; they never go into an AI request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PobProposal {
    pub path: String,
    pub file_name: String,
    /// PoB's class (English).
    pub class_name: String,
    pub level: Option<u8>,
    /// When PoB saved it, Unix seconds.
    pub saved_at: i64,
    /// How many other files would fit too ("비슷한 파일 N개 · 바꾸기").
    pub similar: usize,
}

/// The PoB file part of the 내 장비 sync line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PobLineState {
    /// No file: "PoB 파일 없음 · 빌드 코드로 동기화".
    #[default]
    None,
    /// A found file waits for [맞아요] (its details: `pob_proposal`).
    Asking,
    /// The confirmed file, read whenever PoB saves it.
    Linked,
    /// The confirmed file is gone: "파일을 못 찾았어요". Nothing else is read in its place.
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PobLine {
    pub state: PobLineState,
    /// The file's name, shown in the app only.
    pub file_name: Option<String>,
    pub text_ko: String,
    /// Why the tree in the confirmed file was not kept, until the file changes: it does not fit the selected build,
    /// or it could not be saved.
    pub tree_ko: Option<String>,
}

impl Default for PobLine {
    fn default() -> Self {
        PobLine { state: PobLineState::None, file_name: None, text_ko: NO_FILE.into(), tree_ko: None }
    }
}

const NO_FILE: &str = "PoB 파일 없음 · 빌드 코드로 동기화";

/// What a read of the character's PoB file led to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Imported {
    /// The gear sync's outcome; `None` when it failed (said on the sync bar).
    pub outcome: Option<SyncOutcome>,
    pub after: AfterSync,
    /// The tree in the file was kept for the selected build.
    pub tree: bool,
}

/// The link in effect: the one kept, or, for records from before links (spec 6.8), the file picked in the gear's sync
/// settings — "PoB 파일" with a file is the player's own choice. "빌드 코드", the default, is none.
fn effective_link(file: &CharacterFile, settings: &GearSettings) -> Option<PobLink> {
    if file.pob.is_some() || file.code_chosen {
        return file.pob.clone();
    }
    match (&settings.method, &settings.watch_path) {
        (SyncSource::File, Some(path)) => Some(PobLink::chosen(path.clone())),
        _ => None,
    }
}

/// The sync line's PoB file for a character's records and gear settings.
pub fn pob_line(file: &CharacterFile, settings: &GearSettings) -> PobLine {
    let Some(link) = effective_link(file, settings) else { return PobLine::default() };
    let there = Path::new(&link.path).is_file();
    let (state, text) = match (link.confirmed, there) {
        // A file asked about that is gone is asked about no more; the next search finds another.
        (false, false) => return PobLine::default(),
        (false, true) => (PobLineState::Asking, "이 파일이 맞나요?"),
        (true, true) if link.proposed.is_none() => (PobLineState::Linked, if link.chosen_by_user { "직접 고른 파일" } else { "자동으로 찾음" }),
        (true, _) => (PobLineState::NotFound, "파일을 못 찾았어요"),
    };
    let tree_ko = link.tree_error.as_ref().filter(|_| link.confirmed).map(|e| format!("패시브 트리는 가져오지 못했어요 · {e}"));
    PobLine { state, file_name: Some(file_name(&link.path)), text_ko: text.into(), tree_ko }
}

/// Finds character `id`'s PoB file in the PoB folder and says what to ask about. See [`auto_link_in`].
pub fn auto_link(state: &AppState, id: &str, data: &GameData) -> Option<PobProposal> {
    let files = paths::pob_builds_dir().map(|d| scan(&d)).unwrap_or_default();
    auto_link_in(state, id, &files, data)
}

/// [`auto_link`] with `files`, the PoB folder's builds (spec 6.6). What is found is linked unconfirmed and asked
/// about; nothing is read until [맞아요]. A file another character has is not offered. Nothing is looked for when
/// the player chose a file or "빌드 코드" (moved records with "PoB 파일" and a file count as chosen). While the
/// confirmed file is missing it stays linked ("파일을 못 찾았어요"); another file found is only asked about.
/// `None`: nothing to ask, the class is unknown, or `id` is no character.
///
/// Takes `state` rather than the data folder and roster: the current character's `character.json` lives in memory
/// and is written through it. Writes into a character that is not current take `switch_gate` first.
pub(crate) fn auto_link_in(state: &AppState, id: &str, files: &[PobFile], data: &GameData) -> Option<PobProposal> {
    let _gate = state.switch_gate.lock().unwrap();
    let record = state.record(id)?;
    let at = Folder::of(state, id);
    let file = at.character(state);
    if file.code_chosen {
        return None;
    }
    let taken = taken_by_others(state, id);
    let free: Vec<PobFile> = files.iter().filter(|f| !taken.iter().any(|t| same_path(Path::new(t), &f.path))).cloned().collect();
    let write = |pob: Option<PobLink>| {
        if let Err(e) = at.change(state, |c| c.pob = pob) {
            eprintln!("PoB 파일 연결을 저장하지 못했어요: {e}");
        }
    };
    match file.pob.clone() {
        Some(link) if link.confirmed => {
            if Path::new(&link.path).is_file() {
                if link.proposed.is_some() {
                    write(Some(PobLink { proposed: None, ..link }));
                }
                return None;
            }
            // Missing: it stays linked, and another file is only asked about.
            let others: Vec<PobFile> = free.into_iter().filter(|f| !same_path(&f.path, Path::new(&link.path))).collect();
            let found = best_for(&record, &others, data);
            let proposed = found.as_ref().map(|(f, _)| f.path.display().to_string());
            if proposed != link.proposed {
                write(Some(PobLink { proposed, ..link }));
            }
            found.map(|(f, similar)| proposal(&f, similar))
        }
        Some(link) => {
            if let Some(f) = free.iter().find(|f| same_path(&f.path, Path::new(&link.path))) {
                let similar = best_for(&record, &free, data).map_or(0, |(_, n)| n);
                return Some(proposal(f, similar));
            }
            // Gone, or another character's now: look again.
            let found = best_for(&record, &free, data);
            write(found.as_ref().map(|(f, _)| PobLink::found(f.path.display().to_string())));
            found.map(|(f, similar)| proposal(&f, similar))
        }
        None => {
            if let Some(link) = effective_link(&file, &at.gear_settings()) {
                write(Some(link));
                return None;
            }
            let found = best_for(&record, &free, data)?;
            write(Some(PobLink::found(found.0.path.display().to_string())));
            Some(proposal(&found.0, found.1))
        }
    }
}

/// The file that fits character `record` best, with how many others fit too; `None` without a class.
fn best_for(record: &CharacterRecord, files: &[PobFile], data: &GameData) -> Option<(PobFile, usize)> {
    let class = record.class.as_deref()?;
    let picked = pick(files, class, record.level, &[], data);
    let best = picked.best?;
    files.iter().find(|f| f.path == best).map(|f| (f.clone(), picked.similar))
}

fn proposal(f: &PobFile, similar: usize) -> PobProposal {
    let path = f.path.display().to_string();
    PobProposal { file_name: file_name(&path), path, class_name: f.class_name.clone(), level: f.level, saved_at: f.saved_at, similar }
}

/// The files the other characters have: linked (asked about or confirmed) or asked about in place of a missing one.
/// The files other characters have confirmed. Read under `switch_gate`.
fn confirmed_by_others(state: &AppState, id: &str) -> Vec<String> {
    let others = state.character_ids().into_iter().filter(|o| o != id);
    others
        .filter_map(|other| {
            let at = Folder::of(state, &other);
            effective_link(&at.character(state), &at.gear_settings()).filter(|l| l.confirmed).map(|l| l.path)
        })
        .collect()
}

fn taken_by_others(state: &AppState, id: &str) -> Vec<String> {
    let mut taken = Vec::new();
    for other in state.character_ids().into_iter().filter(|o| o != id) {
        let at = Folder::of(state, &other);
        if let Some(link) = effective_link(&at.character(state), &at.gear_settings()) {
            taken.extend(link.proposed.clone());
            taken.push(link.path);
        }
    }
    taken
}

/// A character's folder, and whether it is the current character's (whose `character.json` is in memory). Read
/// under `switch_gate`, so it stays true while it is used.
struct Folder {
    id: String,
    dir: PathBuf,
    current: bool,
}

impl Folder {
    fn of(state: &AppState, id: &str) -> Folder {
        let slot = state.slot.lock().unwrap();
        let current = slot.id == id;
        let dir = if current { slot.dir.clone() } else { char_dir(&state.data_dir, id) };
        Folder { id: id.to_string(), dir, current }
    }

    fn character(&self, state: &AppState) -> CharacterFile {
        if self.current {
            let slot = state.slot.lock().unwrap();
            if slot.id == self.id {
                return slot.character.clone();
            }
        }
        load_character_file(&self.dir)
    }

    /// The gear's sync settings, as saved (the gear in place saves every change).
    fn gear_settings(&self) -> GearSettings {
        GearStore::load(&self.dir).settings
    }

    fn change(&self, state: &AppState, change: impl FnOnce(&mut CharacterFile)) -> Result<(), String> {
        if self.current {
            return state.change_character_of(&self.id, |c| {
                change(c);
                Ok(())
            });
        }
        let mut file = load_character_file(&self.dir);
        change(&mut file);
        save_character_file(&self.dir, &file).map_err(|e| format!("캐릭터 기록을 저장하지 못했어요: {e}"))
    }

    /// "PoB 파일, 바뀌면 바로" with `path`, in the gear in place or in the folder.
    fn watch(&self, gear: &Gear, path: &str) -> Result<(), String> {
        let set = |s: &mut GearSettings| {
            s.method = SyncSource::File;
            s.watch_path = Some(path.to_string());
            s.watch_auto = true;
        };
        if self.current {
            return gear.change_settings(&self.id, set);
        }
        let mut store = GearStore::load(&self.dir);
        set(&mut store.settings);
        store.save(&self.dir).map_err(|e| format!("장비 동기화 설정을 저장하지 못했어요: {e}"))
    }
}

/// [맞아요] on character `id`'s question about `path`, the file the player was shown: it becomes the character's file,
/// synced "PoB 파일, 바뀌면 바로", and is read into the gear and tree at once when `id` is the current character (else
/// when it next becomes current). Refused when `path` is no longer the file asked about (renamed, or another found
/// in its place since it was shown) or another character has it confirmed: only a file the player saw is taken
/// (spec 6.6 "처음 한 번은 확인한다"). `Ok(None)` when `path` is the confirmed file already.
pub(crate) fn confirm(state: &AppState, gear: &Gear, id: &str, path: &str, now: i64) -> Result<Option<Imported>, String> {
    let shown = Path::new(path);
    link(state, gear, id, now, |link| {
        let link = link.ok_or(NOTHING_TO_CONFIRM)?;
        let asked = match (link.confirmed, &link.proposed) {
            (false, _) => &link.path,
            (true, Some(proposed)) => proposed,
            (true, None) if same_path(Path::new(&link.path), shown) => return Ok(None),
            (true, None) => return Err(NOT_SHOWN.into()),
        };
        if !same_path(Path::new(asked), shown) {
            return Err(NOT_SHOWN.into());
        }
        if confirmed_by_others(state, id).iter().any(|p| same_path(Path::new(p), shown)) {
            return Err(TAKEN.into());
        }
        Ok(Some(PobLink { confirmed: true, ..PobLink::found(asked.clone()) }))
    })
}

/// [다른 파일]: `path`, picked by the player, becomes character `id`'s file, which finding files never replaces; read
/// at once when `id` is the current character.
pub(crate) fn choose(state: &AppState, gear: &Gear, id: &str, path: String, now: i64) -> Result<Option<Imported>, String> {
    link(state, gear, id, now, |_| Ok(Some(PobLink::chosen(path))))
}

/// Links character `id` to the file `next` gives for its link (`None`: already linked), then reads it when `id` is
/// current. The write takes `switch_gate`; the read comes after it, as every sync does.
fn link(state: &AppState, gear: &Gear, id: &str, now: i64, next: impl FnOnce(Option<PobLink>) -> Result<Option<PobLink>, String>) -> Result<Option<Imported>, String> {
    let current = {
        let _gate = state.switch_gate.lock().unwrap();
        if !state.has_character(id) {
            return Err(UNKNOWN.into());
        }
        let at = Folder::of(state, id);
        let Some(link) = next(at.character(state).pob)? else { return Ok(None) };
        at.change(state, |c| {
            c.pob = Some(link.clone());
            c.code_chosen = false;
        })?;
        at.watch(gear, &link.path)?;
        at.current
    };
    Ok(if current { import_pob(state, gear, id, true, now) } else { None })
}

/// A file or "빌드 코드" picked in character `id`'s gear sync settings: the player's choice, kept in its records so
/// finding files leaves it alone (spec 6.6 #5). A file picked there is linked confirmed.
pub(crate) fn note_gear_choice(state: &AppState, id: &str, before: &GearSettings, after: &GearSettings) -> Result<(), String> {
    let file = match (&after.method, &after.watch_path) {
        (SyncSource::File, Some(path)) if before.method != SyncSource::File || before.watch_path.as_ref() != Some(path) => Some(path.clone()),
        (SyncSource::Code, _) if before.method != SyncSource::Code => None,
        _ => return Ok(()),
    };
    state.change_character_of(id, |c| {
        match file {
            Some(path) => {
                if !c.pob.as_ref().is_some_and(|l| l.confirmed && l.proposed.is_none() && same_path(Path::new(&l.path), Path::new(&path))) {
                    c.pob = Some(PobLink::chosen(path));
                }
                c.code_chosen = false;
            }
            None => {
                c.pob = None;
                c.code_chosen = true;
            }
        }
        Ok(())
    })
}

/// Reads character `id`'s confirmed PoB file into its gear and tree: only while `id` is the current character, its
/// file is confirmed and its gear syncs from that file. Unless `force`d ("지금 동기화", [맞아요]), only when the
/// file's time differs from the last import's and "바뀌면 바로" is on. A file never confirmed is never read. `None`:
/// nothing was read.
pub(crate) fn import_pob(state: &AppState, gear: &Gear, id: &str, force: bool, now: i64) -> Option<Imported> {
    let file = {
        let slot = state.slot.lock().unwrap();
        (slot.id == id).then(|| slot.character.clone())?
    };
    let (held, settings) = gear.settings();
    let link = effective_link(&file, &settings).filter(|l| l.confirmed && held == id)?;
    let watched = settings.watch_path.as_deref().is_some_and(|p| same_path(Path::new(p), Path::new(&link.path)));
    if settings.method != SyncSource::File || !watched || !(force || settings.watch_auto) {
        return None;
    }
    let path = Path::new(&link.path);
    let time = gear::modified_ms(path);
    if !force && (time.is_none() || time == link.imported) {
        return None;
    }
    let text = gear::read_pob_file(path);
    let (outcome, after) = gear::sync_store(state, gear, id, SyncSource::File, text.clone(), now);
    let Some(saved) = time else { return Some(Imported { outcome, after, tree: false }) };
    // A file that would not read is said on the sync bar; its tree is not read.
    let read = match &text {
        Ok(xml) => file_tree(state, id, xml, saved),
        Err(_) => Ok(false),
    };
    // Read at this time: not again until PoB saves it (reading the same file again cannot help), unless the tree could
    // not be saved, which the next look tries again.
    let stamp = (!matches!(read, Err(TreeFailure::Unsaved(_)))).then_some(saved);
    let problem = tree_problem(&read);
    let done = state.change_character_of(id, |c| {
        match c.pob.as_mut() {
            Some(l) if l.path == link.path => {
                l.imported = stamp.or(l.imported);
                l.tree_error = problem;
            }
            Some(_) => {}
            None => c.pob = Some(PobLink { imported: stamp, tree_error: problem, ..link.clone() }),
        }
        Ok(())
    });
    if let Err(e) = done {
        eprintln!("PoB 파일을 읽은 때를 저장하지 못했어요: {e}");
    }
    Some(Imported { outcome, after, tree: matches!(read, Ok(true)) })
}

/// Keeps the tree of character `id`'s PoB file with its selected build, while `id` is the current character.
fn file_tree(state: &AppState, id: &str, xml: &str, saved: i64) -> Result<bool, TreeFailure> {
    let origin = state.origin();
    if origin.id != id {
        return Err(TreeFailure::Skipped);
    }
    import_file_tree(state, &origin, xml, saved)
}

/// Why a tree read from the file was not kept, for the sync line; logged.
fn tree_problem(read: &Result<bool, TreeFailure>) -> Option<String> {
    match read {
        Ok(_) | Err(TreeFailure::Skipped) => None,
        Err(TreeFailure::Unfit(e) | TreeFailure::Unsaved(e)) => {
            eprintln!("PoB 파일의 패시브 트리를 가져오지 못했어요: {e}");
            Some(e.clone())
        }
    }
}

/// Keeps the tree of the current character's confirmed PoB file for its selected build, when that file is newer
/// than the tree kept (a build picked after the file was read). Whether it was kept.
pub(crate) fn tree_from_link(state: &AppState, gear: &Gear) -> bool {
    let (origin, file) = {
        let slot = state.slot.lock().unwrap();
        (Origin { id: slot.id.clone(), dir: slot.dir.clone(), build: slot.character.selected_build.clone() }, slot.character.clone())
    };
    let (held, settings) = gear.settings();
    let Some(link) = effective_link(&file, &settings).filter(|l| l.confirmed && held == origin.id) else { return false };
    let path = Path::new(&link.path);
    let read = match (gear::modified_ms(path), std::fs::read_to_string(path)) {
        (Some(saved), Ok(xml)) => import_file_tree(state, &origin, &xml, saved),
        _ => return false,
    };
    let problem = tree_problem(&read);
    let noted = state.change_character_of(&origin.id, |c| {
        if let Some(l) = c.pob.as_mut().filter(|l| l.path == link.path) {
            l.tree_error = problem;
        }
        Ok(())
    });
    if let Err(e) = noted {
        eprintln!("패시브 트리를 가져오지 못한 까닭을 저장하지 못했어요: {e}");
    }
    matches!(read, Ok(true))
}

/// At start-up (spec 6.6 "다시 찾는 때"): looks for every character's file in one scan of the PoB folder, then reads
/// the current character's confirmed file when it was saved since its last import.
pub fn at_start(app: AppHandle) {
    let state = app.state::<AppState>();
    let files = paths::pob_builds_dir().map(|d| scan(&d)).unwrap_or_default();
    let archived: Vec<String> = state.roster.lock().unwrap().characters.iter().filter(|c| c.archived).map(|c| c.id.clone()).collect();
    for id in state.character_ids().into_iter().filter(|id| !archived.contains(id)) {
        auto_link_in(&state, &id, &files, GameData::bundled());
    }
    gear::emit_changed(&app);
    gear::import_linked(&app, &state.current_id());
    let _ = app.emit("characters-changed", ());
}

/// The question about character `id`'s PoB file, looking for one first (when the 내 장비 tab, the selection screen or
/// settings open). `None`: nothing to ask. Refused for an unknown id.
#[tauri::command]
pub async fn pob_proposal(app: AppHandle, id: String) -> Result<Option<PobProposal>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        if !state.has_character(&id) {
            return Err(UNKNOWN.to_string());
        }
        Ok(auto_link(&state, &id, GameData::bundled()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// [맞아요]: the file asked about becomes character `id`'s, read at once when it is the current character.
#[tauri::command]
pub fn confirm_pob_file(app: AppHandle, id: String, path: String) -> Result<(), String> {
    let imported = confirm(&app.state::<AppState>(), &app.state::<Gear>(), &id, &path, gear::now())?;
    linked(&app, &id, imported);
    Ok(())
}

/// [다른 파일]: the system's open-file dialog, in the PoB folder. The picked file is the player's choice for character
/// `id`, read at once when it is the current character. Its name comes back; `None` when the dialog is closed.
#[tauri::command]
pub async fn choose_pob_file(app: AppHandle, id: String) -> Result<Option<String>, String> {
    if !app.state::<AppState>().has_character(&id) {
        return Err(UNKNOWN.into());
    }
    let dialog = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let folder = paths::pob_builds_dir();
        let mut pick = dialog.dialog().file().set_title("이 캐릭터의 Path of Building 파일").add_filter("PoB 빌드", &["xml"]);
        if let Some(folder) = &folder {
            pick = pick.set_directory(folder);
        }
        let path = pick.blocking_pick_file().and_then(|p| p.into_path().ok())?;
        let files = folder.map(|d| scan(&d)).unwrap_or_default();
        Some(as_scanned(&path, &files))
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = picked else { return Ok(None) };
    let name = file_name(&path);
    let imported = choose(&app.state::<AppState>(), &app.state::<Gear>(), &id, path, gear::now())?;
    linked(&app, &id, imported);
    Ok(Some(name))
}

/// After a link changed: the gear (read at once, or only its settings and sync line) and the character list.
fn linked(app: &AppHandle, id: &str, imported: Option<Imported>) {
    match imported {
        Some(imported) => {
            gear::announce_import(app, id, imported);
        }
        None => {
            gear::emit_changed(app);
        }
    }
    let _ = app.emit("characters-changed", ());
}

/// `path` as the PoB folder scan names it when it is one of `files`, so the file counts as taken for the others.
fn as_scanned(path: &Path, files: &[PobFile]) -> String {
    files.iter().find(|f| same_path(&f.path, path)).map_or(path, |f| f.path.as_path()).display().to_string()
}

/// Two names of one file: Windows paths ignore case, and either slash separates.
fn same_path(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    key(a) == key(b)
}

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use coach_core::log::SeenName;

    fn old_layout(dir: &Path, settings: &str) {
        std::fs::write(dir.join("settings.json"), settings).unwrap();
        std::fs::write(dir.join("state.json"), r#"{"marks":{}}"#).unwrap();
        std::fs::write(dir.join("gear.json"), "{\"gear\":1}").unwrap();
        std::fs::create_dir_all(dir.join("history")).unwrap();
        std::fs::write(dir.join("history").join("items.jsonl"), "{\"n\":1}\n").unwrap();
        std::fs::write(dir.join("history").join("events-2026-12-20.jsonl"), "{\"e\":1}\n").unwrap();
    }

    fn legacy(dir: &Path) -> Settings {
        store::load_settings(dir)
    }

    fn old_files_gone(dir: &Path) -> bool {
        !dir.join("state.json").exists() && !dir.join("gear.json").exists() && !dir.join("history").exists()
    }

    #[test]
    fn migrates_old_layout_into_c1() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), r#"{"character":"A","selected_build":"b.json"}"#);
        let roster = migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        let c1 = char_dir(dir.path(), "c1");
        assert_eq!(std::fs::read_to_string(c1.join("state.json")).unwrap(), r#"{"marks":{}}"#);
        assert_eq!(std::fs::read_to_string(c1.join("gear.json")).unwrap(), "{\"gear\":1}");
        assert!(c1.join("history").join("items.jsonl").is_file());
        assert!(c1.join("history").join("events-2026-12-20.jsonl").is_file());
        assert_eq!(load_character_file(&c1).selected_build.as_deref(), Some("b.json"));
        assert_eq!(roster.current.as_deref(), Some("c1"));
        assert_eq!(roster.characters.len(), 1);
        assert_eq!(roster.characters[0].id, "c1");
        assert_eq!(roster.characters[0].name.as_deref(), Some("A"));
        assert_eq!(load_roster(dir.path()), Some(roster));
        assert!(old_files_gone(dir.path()));
        assert!(dir.path().join("settings.json").is_file());
    }

    #[test]
    fn migration_uses_the_logs_last_level_up_when_settings_have_no_name() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        let restored = Restored {
            character: Some("Log".into()),
            level: Some(33),
            area_id: Some("G2_town".into()),
            names: vec![SeenName { name: "Log".into(), class: Some("Witch".into()), level: Some(33) }],
            last_named: Some("Log".into()),
        };
        let roster = migrate(dir.path(), &legacy(dir.path()), Some(&restored)).unwrap();
        let c1 = &roster.characters[0];
        assert_eq!(c1.name.as_deref(), Some("Log"));
        assert_eq!(c1.class.as_deref(), Some("Witch"));
        assert_eq!(c1.level, 33);
        assert_eq!(c1.area_id.as_deref(), Some("G2_town"));
    }

    #[test]
    fn migration_without_a_name_makes_an_unnamed_c1() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        let roster = migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(roster.current.as_deref(), Some("c1"));
        assert_eq!(roster.characters.len(), 1);
        assert_eq!(roster.characters[0].id, "c1");
        assert_eq!(roster.characters[0].name, None);
        assert!(char_dir(dir.path(), "c1").join("state.json").is_file());
    }

    #[test]
    fn migration_moves_only_the_files_that_exist() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), "{}").unwrap();
        std::fs::write(dir.path().join("state.json"), "{}").unwrap();
        migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        let c1 = char_dir(dir.path(), "c1");
        assert!(c1.join("state.json").is_file());
        assert!(!c1.join("gear.json").exists());
        assert!(!c1.join("history").exists());
        assert!(c1.join("character.json").is_file());
        assert!(!dir.path().join("state.json").exists());
    }

    #[test]
    fn interrupted_before_roster_is_redone_from_old_files() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), r#"{"character":"A"}"#);
        // A first run copied part of the files, then stopped before `characters.json`.
        let c1 = char_dir(dir.path(), "c1");
        std::fs::create_dir_all(c1.join("history")).unwrap();
        std::fs::write(c1.join("state.json"), "stale").unwrap();
        std::fs::write(c1.join("history").join("junk.jsonl"), "x").unwrap();
        std::fs::write(dir.path().join("characters").join(".moving"), "").unwrap();
        assert!(load_roster(dir.path()).is_none());
        migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(std::fs::read_to_string(c1.join("state.json")).unwrap(), r#"{"marks":{}}"#);
        assert_eq!(std::fs::read_to_string(c1.join("gear.json")).unwrap(), "{\"gear\":1}");
        assert_eq!(std::fs::read_to_string(c1.join("history").join("items.jsonl")).unwrap(), "{\"n\":1}\n");
        assert!(!c1.join("history").join("junk.jsonl").exists());
        assert!(old_files_gone(dir.path()));
    }

    #[test]
    fn leftover_old_files_after_roster_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), r#"{"character":"A"}"#);
        let first = migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        // The run stopped while deleting: old files are back, and `c1` has moved on since.
        std::fs::write(char_dir(dir.path(), "c1").join("state.json"), "newer").unwrap();
        old_layout(dir.path(), r#"{"character":"A"}"#);
        let again = migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(again, first);
        assert!(old_files_gone(dir.path()));
        assert_eq!(std::fs::read_to_string(char_dir(dir.path(), "c1").join("state.json")).unwrap(), "newer");
    }

    #[test]
    fn prepare_migrates_once() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        let Records::Characters { roster, read_only: false } = prepare(dir.path()) else { panic!("characters expected") };
        assert_eq!(roster.current.as_deref(), Some("c1"));
        let Records::Characters { roster: again, .. } = prepare(dir.path()) else { panic!("characters expected") };
        assert_eq!(again, roster);
    }


    fn failing_remover(_: &Path) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "in use"))
    }

    #[test]
    fn a_failed_delete_after_the_commit_point_keeps_the_roster_and_c1() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), r#"{"character":"A"}"#);
        let roster = start(dir.path(), &legacy(dir.path()), None, Ops { remove_old: failing_remover, ..Ops::REAL }).map(|r| r.0).unwrap();
        assert_eq!(roster.current.as_deref(), Some("c1"));
        assert!(char_dir(dir.path(), "c1").join("state.json").is_file());
        assert!(dir.path().join("state.json").exists(), "the old file is left for the next start");
        // Next start: roster exists, the delete fails again, still the roster.
        let again = start(dir.path(), &legacy(dir.path()), None, Ops { remove_old: failing_remover, ..Ops::REAL }).map(|r| r.0).unwrap();
        assert_eq!(again, roster);
        // A start whose delete works clears the leftovers.
        migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert!(old_files_gone(dir.path()));
    }

    #[test]
    fn a_lost_roster_with_no_old_files_is_rebuilt_from_the_folders_and_nothing_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), "{}").unwrap();
        for id in ["c2", "c1"] {
            std::fs::create_dir_all(char_dir(dir.path(), id)).unwrap();
            std::fs::write(char_dir(dir.path(), id).join("state.json"), id).unwrap();
        }
        let roster = migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(roster.current.as_deref(), Some("c1"));
        assert_eq!(roster.characters.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["c1", "c2"]);
        assert!(roster.characters.iter().all(|c| c.name.is_none()));
        assert_eq!(std::fs::read_to_string(char_dir(dir.path(), "c1").join("state.json")).unwrap(), "c1");
        assert_eq!(std::fs::read_to_string(char_dir(dir.path(), "c2").join("state.json")).unwrap(), "c2");
        assert_eq!(load_roster(dir.path()), Some(roster));
    }

    #[test]
    fn an_unreadable_roster_is_kept_aside_and_rebuilt_from_the_folders() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), "{}").unwrap();
        std::fs::create_dir_all(char_dir(dir.path(), "c1")).unwrap();
        std::fs::create_dir_all(char_dir(dir.path(), "c3")).unwrap();
        std::fs::write(dir.path().join("characters.json"), "{ not json").unwrap();
        std::fs::write(dir.path().join("characters.json.broken"), "older").unwrap();
        let roster = migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(roster.characters.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["c1", "c3"]);
        assert_eq!(roster.current.as_deref(), Some("c1"));
        assert_eq!(std::fs::read_to_string(dir.path().join("characters.json.broken")).unwrap(), "older");
        assert_eq!(std::fs::read_to_string(dir.path().join("characters.json.broken2")).unwrap(), "{ not json");
        assert_eq!(load_roster(dir.path()), Some(roster));
    }

    #[test]
    fn old_files_win_over_an_existing_c1_when_a_move_was_marked() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        std::fs::create_dir_all(char_dir(dir.path(), "c1")).unwrap();
        std::fs::write(char_dir(dir.path(), "c1").join("state.json"), "stale").unwrap();
        std::fs::write(dir.path().join("characters").join(".moving"), "").unwrap();
        migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(std::fs::read_to_string(char_dir(dir.path(), "c1").join("state.json")).unwrap(), r#"{"marks":{}}"#);
    }

    #[test]
    fn prepare_drops_the_old_settings_keys_only_after_the_move_committed() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), r#"{"character":"A","selected_build":"b.json"}"#);
        // Before the move: a settings save keeps them.
        store::save_settings(dir.path(), &store::load_settings(dir.path())).unwrap();
        let text = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
        assert!(text.contains("\"character\"") && text.contains("\"selected_build\""), "{text}");
        prepare(dir.path());
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.path().join("settings.json")).unwrap()).unwrap();
        assert!(json.get("character").is_none() && json.get("selected_build").is_none(), "{json}");
        assert_eq!(load_character_file(&char_dir(dir.path(), "c1")).selected_build.as_deref(), Some("b.json"));
    }


    fn folders(dir: &Path, ids: &[&str]) {
        for id in ids {
            std::fs::create_dir_all(char_dir(dir, id)).unwrap();
            std::fs::write(char_dir(dir, id).join("state.json"), format!("new-{id}")).unwrap();
        }
    }

    fn text(path: PathBuf) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn unreadable_roster_with_leftover_old_files_keeps_c1_and_c2() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        folders(dir.path(), &["c1", "c2"]);
        std::fs::write(dir.path().join("characters.json"), "{ not json").unwrap();
        let roster = migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(roster.characters.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["c1", "c2"]);
        assert_eq!(text(char_dir(dir.path(), "c1").join("state.json")), "new-c1");
        assert_eq!(text(char_dir(dir.path(), "c2").join("state.json")), "new-c2");
        assert!(old_files_gone(dir.path()));
        assert!(dir.path().join("characters.json.broken").is_file());
        assert_eq!(load_roster(dir.path()), Some(roster));
    }

    #[test]
    fn a_move_marker_means_the_old_files_are_the_truth() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        folders(dir.path(), &["c1"]);
        std::fs::write(dir.path().join("characters").join(".moving"), "").unwrap();
        migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(text(char_dir(dir.path(), "c1").join("state.json")), r#"{"marks":{}}"#);
        assert!(!dir.path().join("characters").join(".moving").exists());
        assert!(old_files_gone(dir.path()));
    }

    #[test]
    fn a_marker_with_an_unreadable_roster_redoes_the_move() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        folders(dir.path(), &["c1"]);
        std::fs::write(dir.path().join("characters").join(".moving"), "").unwrap();
        std::fs::write(dir.path().join("characters.json"), "garbage").unwrap();
        migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(text(char_dir(dir.path(), "c1").join("state.json")), r#"{"marks":{}}"#);
        assert!(load_roster(dir.path()).is_some(), "the uncommitted roster file is overwritten, not set aside");
    }

    #[test]
    fn a_marker_with_a_readable_roster_and_old_files_redoes_the_move() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        // The commit never happened: marker and old files are back, c1 holds only the move's copies.
        old_layout(dir.path(), "{}");
        std::fs::write(dir.path().join("state.json"), "from-old-layout-session").unwrap();
        std::fs::write(dir.path().join("characters").join(".moving"), "").unwrap();
        migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(text(char_dir(dir.path(), "c1").join("state.json")), "from-old-layout-session");
        assert!(!dir.path().join("characters").join(".moving").exists());
        assert!(old_files_gone(dir.path()));
    }

    #[test]
    fn a_marker_without_old_files_is_dropped_and_c1_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), "{}").unwrap();
        folders(dir.path(), &["c1", "c2"]);
        std::fs::write(dir.path().join("characters").join(".moving"), "").unwrap();
        let roster = migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(roster.characters.len(), 2);
        assert_eq!(text(char_dir(dir.path(), "c1").join("state.json")), "new-c1");
        assert_eq!(text(char_dir(dir.path(), "c2").join("state.json")), "new-c2");
        assert!(!dir.path().join("characters").join(".moving").exists());
    }

    #[test]
    fn a_lost_roster_with_partial_leftovers_and_no_marker_keeps_c1() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), "{}").unwrap();
        folders(dir.path(), &["c1"]);
        std::fs::create_dir_all(dir.path().join("history")).unwrap();
        std::fs::write(dir.path().join("history").join("items.jsonl"), "old").unwrap();
        let roster = migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(roster.current.as_deref(), Some("c1"));
        assert_eq!(text(char_dir(dir.path(), "c1").join("state.json")), "new-c1");
        assert!(!char_dir(dir.path(), "c1").join("history").exists());
        assert!(old_files_gone(dir.path()));
    }

    fn locked(_: &Path) -> io::Result<String> {
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "locked"))
    }

    #[test]
    fn a_locked_roster_is_left_alone_and_the_session_is_read_only() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        folders(dir.path(), &["c1", "c2"]);
        std::fs::write(dir.path().join("characters.json"), "{}").unwrap();
        let (roster, read_only) = start(dir.path(), &legacy(dir.path()), None, Ops { read: locked, ..Ops::REAL }).unwrap();
        assert!(read_only);
        assert_eq!(roster.characters.len(), 2);
        assert_eq!(text(dir.path().join("characters.json")), "{}");
        assert!(!dir.path().join("characters.json.broken").exists());
        assert_eq!(text(char_dir(dir.path(), "c1").join("state.json")), "new-c1");
        assert!(dir.path().join("state.json").exists(), "nothing is cleaned while read-only");
    }

    fn failing_save(_: &Path, _: &Roster) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "no"))
    }

    #[test]
    fn a_failing_save_of_a_rebuilt_roster_still_returns_it() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), "{}").unwrap();
        folders(dir.path(), &["c1", "c2"]);
        let (roster, read_only) = start(dir.path(), &legacy(dir.path()), None, Ops { save: failing_save, ..Ops::REAL }).unwrap();
        assert!(!read_only);
        assert_eq!(roster.characters.len(), 2);
    }

    #[test]
    fn the_move_copies_an_existing_old_character_json() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), r#"{"selected_build":"from-settings.json"}"#);
        std::fs::write(dir.path().join("character.json"), r#"{"selected_build":"picked.json"}"#).unwrap();
        migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(load_character_file(&char_dir(dir.path(), "c1")).selected_build.as_deref(), Some("picked.json"));
        assert!(!dir.path().join("character.json").exists());
    }

    #[test]
    fn a_roster_without_current_gets_its_first_record() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        let mut roster = Roster::default();
        roster.characters.push(CharacterRecord { id: "c1".into(), archived: true, ..CharacterRecord::default() });
        roster.characters.push(CharacterRecord { id: "c2".into(), ..CharacterRecord::default() });
        save_roster(dir.path(), &roster).unwrap();
        let got = migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(got.current.as_deref(), Some("c2"));
        assert_eq!(load_roster(dir.path()).unwrap().current.as_deref(), Some("c2"));
    }

    fn failing_marker(_: &Path) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "locked"))
    }

    fn settings_json(dir: &Path) -> serde_json::Value {
        serde_json::from_str(&text(dir.join("settings.json"))).unwrap()
    }

    #[test]
    fn a_marker_that_cannot_be_removed_is_not_a_commit() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), r#"{"character":"A","selected_build":"b.json"}"#);
        let records = prepare_with(dir.path(), Ops { remove_marker: failing_marker, ..Ops::REAL });
        assert_eq!(records, Records::OldLayout);
        assert!(dir.path().join("state.json").is_file() && dir.path().join("history").is_dir());
        assert_eq!(settings_json(dir.path())["character"], "A");
        assert_eq!(settings_json(dir.path())["selected_build"], "b.json");
        // The old-layout session writes, then the next start commits and takes that along.
        std::fs::write(dir.path().join("state.json"), "between").unwrap();
        let Records::Characters { roster, read_only: false } = prepare(dir.path()) else { panic!("characters expected") };
        assert_eq!(text(char_dir(dir.path(), "c1").join("state.json")), "between");
        assert!(old_files_gone(dir.path()));
        assert!(settings_json(dir.path()).get("character").is_none());
        // The stale-marker sequence: a session writes into c1, then the roster is lost. c1 survives.
        std::fs::write(char_dir(dir.path(), "c1").join("state.json"), "session records").unwrap();
        std::fs::remove_file(dir.path().join("characters.json")).unwrap();
        let again = migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        assert_eq!(again.characters.len(), roster.characters.len());
        assert_eq!(text(char_dir(dir.path(), "c1").join("state.json")), "session records");
    }

    #[test]
    fn saved_review_is_found_in_another_characters_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut roster = Roster::default();
        for (id, name) in [("c1", "번개몽크"), ("c2", "얼음워리어"), ("c3", "TestChar")] {
            roster.characters.push(CharacterRecord { id: id.into(), name: Some(name.into()), ..CharacterRecord::default() });
        }
        roster.characters[2].archived = true;
        roster.current = Some("c1".into());
        let eval = |id: &str, key: &str, n: u32| {
            store::append_item_eval(&char_dir(dir.path(), id), &serde_json::json!({ "key": key, "n": n })).unwrap();
        };
        eval("c2", "asked-by-c2", 2);
        eval("c3", "asked-by-archived-c3", 3);
        eval("c2", "asked-by-both", 20);
        eval("c1", "asked-by-both", 10);
        let found = |key: &str| find_saved_review(dir.path(), &roster, "c1", key).map(|v| v["n"].as_u64().unwrap());
        assert_eq!(found("asked-by-c2"), Some(2), "another character's answer to the same question is used");
        assert_eq!(found("asked-by-archived-c3"), Some(3), "an archived character's records still count");
        assert_eq!(found("asked-by-both"), Some(10), "the current character's own answer comes first");
        assert_eq!(found("never-asked"), None);
        let dirs = review_dirs(dir.path(), &roster, "c2");
        assert_eq!(dirs, vec![char_dir(dir.path(), "c2"), char_dir(dir.path(), "c1"), char_dir(dir.path(), "c3")]);
    }

    #[test]
    fn character_file_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("characters").join("c9");
        let file = CharacterFile { selected_build: Some("x.json".into()), ..CharacterFile::default() };
        save_character_file(&at, &file).unwrap();
        assert_eq!(load_character_file(&at), file);
    }

    /// The character's PoB file (spec 6.6): found, confirmed once, read into the gear and tree.
    mod pob {
        use super::*;
        use crate::commands::{import_tree, AppState};
        use crate::gear::Gear;
        use crate::switch::{switch, Parts, SwitchWhy};
        use coach_core::gear::{GearStore, SyncSource};
        use coach_core::roadmap::{character_tree, CharacterTree};
        use std::time::{Duration, SystemTime};

        /// Monk (Acolyte of Chayula) level 45 with gear, its tree in use one node.
        const MONK_XML: &str = include_str!("../../crates/coach-core/tests/fixtures/pob/gear-monk.xml");
        /// A Monk level 76 code with three tree sets.
        const MONK_CODE: &str = include_str!("../../crates/coach-core/tests/fixtures/pob/monk.txt");
        /// An empty level 1 Monk code, as a paste.
        const PASTE: &str = include_str!("../../crates/coach-core/tests/fixtures/pob/solvedexile-monk-empty.txt");

        /// PoB save times, Unix seconds.
        const T1: u64 = 1_700_000_000;
        const T2: u64 = 1_710_000_000;
        const T3: u64 = 1_760_000_000;

        fn ms(secs: u64) -> i64 {
            secs as i64 * 1000
        }

        /// A PoB file without gear: a Monk of `level`, its tree one node.
        fn monk_xml(level: u8) -> String {
            format!(r#"<PathOfBuilding2><Build level="{level}" className="Monk" ascendClassName="Acolyte of Chayula"/><Tree activeSpec="1"><Spec title="A" nodes="63064"/></Tree></PathOfBuilding2>"#)
        }

        /// Characters `c1`, `c2`… registered with a name, the log's class and a level, each with `a.json` (the
        /// example plan) selected; `c1` is current. A PoB folder of its own, outside the data folder.
        struct World {
            _dir: tempfile::TempDir,
            data: PathBuf,
            pob: PathBuf,
            state: AppState,
            gear: Gear,
        }

        impl World {
            fn new(characters: &[(&str, &str, u8)]) -> World {
                let dir = tempfile::tempdir().unwrap();
                let (data, pob) = (dir.path().join("data"), dir.path().join("pob"));
                std::fs::create_dir_all(&pob).unwrap();
                let mut roster = Roster::default();
                for (i, (name, class, level)) in characters.iter().enumerate() {
                    let id = format!("c{}", i + 1);
                    let file = CharacterFile { selected_build: Some("a.json".into()), ..CharacterFile::default() };
                    save_character_file(&char_dir(&data, &id), &file).unwrap();
                    roster.characters.push(CharacterRecord {
                        id,
                        name: Some(name.to_string()),
                        class: Some(class.to_string()),
                        level: *level,
                        ..CharacterRecord::default()
                    });
                }
                roster.current = Some("c1".into());
                save_roster(&data, &roster).unwrap();
                World::with(dir, data, pob, Records::Characters { roster, read_only: false })
            }

            fn with(dir: tempfile::TempDir, data: PathBuf, pob: PathBuf, records: Records) -> World {
                let state = AppState::new(data.clone(), None, records);
                let builds = data.join("builds");
                std::fs::create_dir_all(&builds).unwrap();
                std::fs::write(builds.join("a.json"), coach_core::agents::EXAMPLE_PLAN).unwrap();
                state.builds.lock().unwrap().scan(&builds, GameData::bundled());
                let gear = Gear::load(&state.current_id(), state.char_dir());
                World { _dir: dir, data, pob, state, gear }
            }

            /// Writes a PoB file saved at `secs`.
            fn write(&self, name: &str, xml: &str, secs: u64) -> String {
                let path = self.pob.join(name);
                std::fs::write(&path, xml).unwrap();
                touch(&path, secs);
                path.display().to_string()
            }

            fn auto(&self, id: &str) -> Option<PobProposal> {
                auto_link_in(&self.state, id, &scan(&self.pob), GameData::bundled())
            }

            fn file(&self, id: &str) -> CharacterFile {
                let slot = self.state.slot.lock().unwrap();
                if slot.id == id { slot.character.clone() } else { load_character_file(&char_dir(&self.data, id)) }
            }

            fn link(&self, id: &str) -> Option<PobLink> {
                self.file(id).pob
            }

            fn line(&self) -> PobLine {
                pob_line(&self.file(&self.state.current_id()), &self.gear.settings().1)
            }

            /// The tree kept with `a.json` in the character's folder.
            fn tree(&self, id: &str) -> Option<CharacterTree> {
                store::load_state(&char_dir(&self.data, id)).marks.get("a.json").and_then(|m| m.character.clone())
            }

            fn disk_gear(&self, id: &str) -> GearStore {
                GearStore::load(&char_dir(&self.data, id))
            }

            fn import(&self, id: &str, force: bool, now: i64) -> Option<Imported> {
                import_pob(&self.state, &self.gear, id, force, now)
            }

            fn switch(&self, id: &str, now: i64) {
                switch(&Parts { state: &self.state, gear: &self.gear }, id, SwitchWhy::Manual, now).unwrap().expect("a switch");
            }
        }

        fn touch(path: impl AsRef<Path>, secs: u64) {
            let file = std::fs::File::options().write(true).open(path).unwrap();
            file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
        }

        fn worn(store: &GearStore) -> usize {
            store.current.as_ref().map_or(0, |s| s.items.len())
        }

        #[test]
        fn unconfirmed_file_is_never_read_into_gear_or_tree() {
            let w = World::new(&[("번개몽크", "몽크", 44)]);
            let path = w.write("monk.xml", MONK_XML, T1);
            let asked = w.auto("c1").expect("a file is found");
            assert_eq!(
                asked,
                PobProposal { path: path.clone(), file_name: "monk.xml".into(), class_name: "Monk".into(), level: Some(45), saved_at: T1 as i64, similar: 0 }
            );
            assert_eq!(w.link("c1"), Some(PobLink::found(path.clone())), "linked, not confirmed, not the player's choice");
            assert_eq!((w.line().state, w.line().text_ko.as_str()), (PobLineState::Asking, "이 파일이 맞나요?"));
            // Neither the watch, a switch, start-up nor "지금 동기화" reads it, saved again or not.
            for force in [false, true] {
                assert_eq!(w.import("c1", force, 2000), None);
            }
            touch(&path, T2);
            assert_eq!(w.import("c1", false, 2001), None);
            let gear = w.gear.store_now();
            assert_eq!((gear.current, gear.last), (None, None), "nothing synced");
            assert_eq!(gear.settings, GearSettings::default(), "the watched file stays as it was");
            assert_eq!(w.disk_gear("c1").settings, GearSettings::default());
            assert_eq!(w.tree("c1"), None, "no tree read");
            // Asked again: the same file, still waiting.
            assert_eq!(w.auto("c1").map(|p| p.path), Some(path));
            assert!(!w.link("c1").unwrap().confirmed);
        }

        #[test]
        fn confirming_imports_gear_and_tree_once() {
            let w = World::new(&[("번개몽크", "몽크", 44)]);
            let path = w.write("monk.xml", MONK_XML, T1);
            w.auto("c1").expect("a file is found");
            let imported = confirm(&w.state, &w.gear, "c1", &path, 2000).unwrap().expect("read at once");
            assert_eq!((imported.outcome, imported.tree), (Some(SyncOutcome::First), true));
            let gear = w.gear.store_now();
            assert_eq!((gear.settings.method, gear.settings.watch_path.as_deref(), gear.settings.watch_auto), (SyncSource::File, Some(path.as_str()), true), "PoB 파일, 바뀌면 바로");
            assert!(worn(&gear) > 0, "the file's gear");
            assert_eq!(w.disk_gear("c1").settings, gear.settings, "saved in the character's folder");
            let tree = w.tree("c1").expect("the file's tree");
            assert_eq!((tree.level, tree.from_file, tree.at), (Some(45), true, Some(ms(T1))));
            let link = w.link("c1").unwrap();
            assert_eq!((link.confirmed, link.chosen_by_user, link.imported), (true, false, Some(ms(T1))));
            assert_eq!((w.line().state, w.line().file_name.as_deref(), w.line().text_ko.as_str()), (PobLineState::Linked, Some("monk.xml"), "자동으로 찾음"));
            assert_eq!(w.auto("c1"), None, "nothing more to ask");
            // Once: the watch, a switch and start-up read it again only after PoB saves it.
            assert_eq!(w.import("c1", false, 3000), None);
            assert_eq!(w.gear.store_now().last.map(|l| l.at), Some(2000));
            touch(&path, T2);
            let again = w.import("c1", false, 4000).expect("saved again");
            assert_eq!(again.outcome, Some(SyncOutcome::Unchanged));
            assert_eq!(w.link("c1").unwrap().imported, Some(ms(T2)));
            assert_eq!(w.import("c1", false, 4001), None);
            assert_eq!(confirm(&w.state, &w.gear, "c1", &path, 5000), Ok(None), "confirming again reads nothing");
            assert_eq!(w.gear.store_now().last.map(|l| l.at), Some(4000));
        }

        #[test]
        fn user_chosen_file_is_not_replaced_by_auto_link() {
            let w = World::new(&[("번개몽크", "몽크", 44)]);
            let mine = w.write("old-monk.xml", &monk_xml(30), T1);
            let better = w.write("monk44.xml", &monk_xml(44), T2);
            choose(&w.state, &w.gear, "c1", mine.clone(), 2000).unwrap().expect("read at once");
            assert_eq!(w.link("c1").map(|l| (l.path, l.confirmed, l.chosen_by_user)), Some((mine.clone(), true, true)));
            assert_eq!(w.tree("c1").map(|t| t.level), Some(Some(30)));
            assert_eq!(w.auto("c1"), None, "nothing is asked: the player chose");
            assert_eq!(w.link("c1").map(|l| l.path), Some(mine.clone()));
            assert_eq!(w.gear.store_now().settings.watch_path, Some(mine.clone()));
            assert_eq!(w.line().text_ko, "직접 고른 파일");
            // The same file picked again in the sync settings, named another way: the same link, read when PoB saves it.
            let before = w.gear.settings().1;
            let same = GearSettings { watch_path: Some(mine.replace('\\', "/")), ..before.clone() };
            note_gear_choice(&w.state, "c1", &before, &same).unwrap();
            w.gear.change_settings("c1", |s| *s = same.clone()).unwrap();
            assert_eq!(w.link("c1").map(|l| (l.path, l.imported)), Some((mine.clone(), Some(ms(T1)))));
            assert_eq!(w.import("c1", false, 2500), None);
            touch(&mine, T3);
            assert!(w.import("c1", false, 2501).is_some(), "read when PoB saves it");
            // "빌드 코드로 동기화" picked in the sync settings is the player's choice too: no file is looked for.
            let before = w.gear.settings().1;
            let code = GearSettings { method: SyncSource::Code, ..before.clone() };
            note_gear_choice(&w.state, "c1", &before, &code).unwrap();
            w.gear.change_settings("c1", |s| *s = code.clone()).unwrap();
            assert_eq!(w.auto("c1"), None);
            let file = w.file("c1");
            assert_eq!((file.pob, file.code_chosen), (None, true));
            assert_eq!(w.line().state, PobLineState::None);
            // A file picked in the sync settings is the player's choice, and so is [다른 파일].
            let picked = GearSettings { method: SyncSource::File, watch_path: Some(better.clone()), ..code.clone() };
            note_gear_choice(&w.state, "c1", &code, &picked).unwrap();
            let file = w.file("c1");
            assert_eq!((file.pob, file.code_chosen), (Some(PobLink::chosen(better.clone())), false));
            assert_eq!(w.auto("c1"), None);
        }

        /// A `gear.json` moved from before characters (spec 6.8): "빌드 코드", the default, is no choice and a file is
        /// asked about; "PoB 파일" with a file is the player's choice.
        #[test]
        fn migrated_code_method_is_not_a_user_choice() {
            for method in [SyncSource::Code, SyncSource::File] {
                let dir = tempfile::tempdir().unwrap();
                let (data, pob) = (dir.path().join("data"), dir.path().join("pob"));
                std::fs::create_dir_all(&pob).unwrap();
                std::fs::write(pob.join("monk.xml"), MONK_XML).unwrap();
                let old = pob.join("old.xml").display().to_string();
                std::fs::write(&old, monk_xml(10)).unwrap();
                std::fs::create_dir_all(&data).unwrap();
                std::fs::write(data.join("settings.json"), r#"{"selected_build":"a.json"}"#).unwrap();
                let watch_path = (method == SyncSource::File).then(|| old.clone());
                GearStore { settings: GearSettings { method, watch_path, ..GearSettings::default() }, ..GearStore::default() }.save(&data).unwrap();
                let mut roster = migrate(&data, &store::load_settings(&data), None).unwrap();
                roster.characters[0].class = Some("몽크".into());
                roster.characters[0].level = 44;
                let w = World::with(dir, data, pob, Records::Characters { roster, read_only: false });
                let asked = w.auto("c1");
                let link = w.link("c1").expect("a link either way");
                match method {
                    SyncSource::Code => {
                        assert_eq!(asked.map(|p| p.file_name), Some("monk.xml".into()), "a file is found and asked about");
                        assert_eq!((link.confirmed, link.chosen_by_user), (false, false));
                    }
                    _ => {
                        assert_eq!(asked, None, "the player's file stays");
                        assert_eq!(link, PobLink::chosen(old.clone()));
                        assert_eq!(w.line().state, PobLineState::Linked);
                    }
                }
            }
        }

        /// Review Focus 5: the confirmed file is renamed, then deleted.
        #[test]
        fn missing_confirmed_file_shows_not_found_and_links_nothing_else() {
            let w = World::new(&[("번개몽크", "몽크", 44)]);
            let path = w.write("monk.xml", MONK_XML, T1);
            w.auto("c1").unwrap();
            confirm(&w.state, &w.gear, "c1", &path, 2000).unwrap().expect("read at once");
            let renamed = w.pob.join("monk-renamed.xml").display().to_string();
            std::fs::rename(&path, &renamed).unwrap();
            let line = w.line();
            assert_eq!((line.state, line.file_name.as_deref(), line.text_ko.as_str()), (PobLineState::NotFound, Some("monk.xml"), "파일을 못 찾았어요"));
            // The new name is asked about again, never linked by itself.
            let asked = w.auto("c1").expect("the renamed file is asked about");
            assert_eq!(asked.path, renamed);
            let link = w.link("c1").unwrap();
            assert_eq!((link.path.as_str(), link.confirmed, link.proposed.as_deref()), (path.as_str(), true, Some(renamed.as_str())));
            assert_eq!(w.gear.store_now().settings.watch_path.as_deref(), Some(path.as_str()), "the gear still watches the missing file");
            assert_eq!(w.line().state, PobLineState::NotFound);
            // Nothing is read in its place: not by the watch, and "지금 동기화" says the file is not found.
            assert_eq!(w.import("c1", false, 3000), None);
            let forced = w.import("c1", true, 3001).expect("tried");
            assert_eq!((forced.outcome, forced.tree), (None, false));
            let gear = w.gear.store_now();
            assert!(matches!(&gear.last.as_ref().unwrap().outcome, SyncOutcome::Failed { reason_ko, .. } if reason_ko == "파일을 못 찾았어요"), "{:?}", gear.last);
            assert!(worn(&gear) > 0, "the gear read before stays");
            assert_eq!(w.tree("c1").map(|t| t.at), Some(Some(ms(T1))));
            // [맞아요] on the new name links it.
            assert_eq!(confirm(&w.state, &w.gear, "c1", &path, 3900), Err(NOT_SHOWN.to_string()), "the missing name is not the one asked about");
            confirm(&w.state, &w.gear, "c1", &renamed, 4000).unwrap().expect("read at once");
            let link = w.link("c1").unwrap();
            assert_eq!((link.path.as_str(), link.confirmed, link.proposed), (renamed.as_str(), true, None));
            assert_eq!(w.gear.store_now().settings.watch_path.as_deref(), Some(renamed.as_str()));
            assert_eq!(w.line().state, PobLineState::Linked);
            // Deleted, with nothing else to ask about: still not found, still the same link.
            std::fs::remove_file(&renamed).unwrap();
            assert_eq!(w.auto("c1"), None);
            assert_eq!(w.link("c1").map(|l| (l.path, l.confirmed, l.proposed)), Some((renamed, true, None)));
            assert_eq!(w.line().state, PobLineState::NotFound);
        }

        #[test]
        fn newer_paste_wins_over_older_file_tree() {
            let w = World::new(&[("번개몽크", "몽크", 44)]);
            let path = w.write("monk.xml", MONK_XML, T1);
            w.auto("c1").unwrap();
            confirm(&w.state, &w.gear, "c1", &path, 2000).unwrap();
            assert_eq!(w.tree("c1").map(|t| (t.level, t.from_file)), Some((Some(45), true)));
            // Pasted after the file was saved: the paste is kept.
            let paste_at = ms(T2) + 5;
            import_tree(&w.state, &w.state.origin(), PASTE, paste_at).unwrap();
            assert_eq!(w.tree("c1").map(|t| (t.level, t.from_file, t.at)), Some((Some(1), false, Some(paste_at))));
            // The file read again with a save older than the paste: its gear is read, its tree is not kept.
            touch(&path, T2);
            let again = w.import("c1", false, 3000).expect("read again");
            assert!(!again.tree);
            assert_eq!(w.tree("c1").map(|t| t.level), Some(Some(1)), "the newer paste stays");
            // Saved in PoB after the paste: the file's tree is the newer one.
            touch(&path, T3);
            let newer = w.import("c1", false, 4000).expect("saved again");
            assert!(newer.tree);
            assert_eq!(w.tree("c1").map(|t| (t.level, t.from_file, t.at)), Some((Some(45), true, Some(ms(T3)))));
        }

        #[test]
        fn tree_from_xml_file_equals_tree_from_code() {
            let w = World::new(&[("번개몽크", "몽크", 76)]);
            let xml = coach_core::pob::xml_of(MONK_CODE).unwrap();
            let path = w.write("monk76.xml", &xml, T1);
            w.auto("c1").expect("a file is found");
            confirm(&w.state, &w.gear, "c1", &path, 2000).unwrap();
            let from_file = w.tree("c1").expect("the file's tree");
            let (_, plan) = w.state.plan_of("a.json".into()).unwrap();
            let from_code = character_tree(MONK_CODE, &plan, GameData::bundled()).unwrap();
            assert!(!from_code.nodes.is_empty());
            assert_eq!(CharacterTree { at: None, from_file: false, ..from_file }, from_code);
        }

        /// [맞아요] on another character's card writes that character's folder only; its file is read when it becomes
        /// current. A save made to a character's file while another is current is read when it is current again.
        #[test]
        fn confirming_another_character_reads_its_file_when_it_becomes_current() {
            let w = World::new(&[("번개몽크", "몽크", 44), ("둘째몽크", "몽크", 20)]);
            let a = w.write("monk45.xml", MONK_XML, T1);
            let b = w.write("monk20.xml", &MONK_XML.replacen(r#"level="45""#, r#"level="20""#, 1), T1);
            assert_eq!(w.auto("c1").map(|p| p.path), Some(a.clone()));
            assert_eq!(w.auto("c2").map(|p| p.path), Some(b.clone()), "A's file is taken");
            confirm(&w.state, &w.gear, "c1", &a, 1000).unwrap().expect("A is current: read at once");
            assert_eq!(confirm(&w.state, &w.gear, "c2", &b, 2000), Ok(None), "B is not current: read later");
            let b_disk = w.disk_gear("c2");
            assert_eq!((b_disk.settings.method, b_disk.settings.watch_path.as_deref(), b_disk.current), (SyncSource::File, Some(b.as_str()), None));
            assert_eq!(w.link("c2").map(|l| (l.confirmed, l.imported)), Some((true, None)));
            assert_eq!(w.tree("c2"), None);
            assert_eq!(w.gear.store_now().settings.watch_path.as_deref(), Some(a.as_str()), "A's gear in place is A's");
            assert_eq!(w.import("c2", false, 2001), None, "not while A is current");
            w.switch("c2", 3000);
            let read = w.import("c2", false, 3001).expect("B became current");
            assert_eq!((read.outcome, read.tree), (Some(SyncOutcome::First), true));
            assert_eq!(w.disk_gear("c2").current.and_then(|s| s.level), Some(20));
            assert_eq!(w.tree("c2").map(|t| t.level), Some(Some(20)));
            assert_eq!(w.import("c2", false, 3002), None, "once");
            // PoB saves A's file while B is current.
            touch(&a, T2);
            assert_eq!(w.import("c1", false, 3003), None);
            w.switch("c1", 4000);
            let back = w.import("c1", false, 4001).expect("A's save is read when A is current again");
            assert_eq!(back.outcome, Some(SyncOutcome::Unchanged));
            assert_eq!(w.link("c1").and_then(|l| l.imported), Some(ms(T2)));
        }

        #[test]
        fn pob_commands_refuse_unknown_ids_and_work_on_the_old_layouts_one_character() {
            let w = World::new(&[("번개몽크", "몽크", 44)]);
            let path = w.write("monk.xml", MONK_XML, T1);
            assert_eq!(confirm(&w.state, &w.gear, "c9", &path, 1000), Err(UNKNOWN.to_string()));
            assert_eq!(choose(&w.state, &w.gear, "c9", path.clone(), 1000), Err(UNKNOWN.to_string()));
            assert_eq!(confirm(&w.state, &w.gear, "c1", &path, 1000), Err(NOTHING_TO_CONFIRM.to_string()), "no file asked about yet");
            let dir = tempfile::tempdir().unwrap();
            let (data, pob) = (dir.path().join("data"), dir.path().join("pob"));
            std::fs::create_dir_all(&data).unwrap();
            std::fs::create_dir_all(&pob).unwrap();
            std::fs::write(data.join("settings.json"), r#"{"selected_build":"a.json"}"#).unwrap();
            let old = World::with(dir, data.clone(), pob, Records::OldLayout);
            let file = old.write("monk.xml", MONK_XML, T1);
            choose(&old.state, &old.gear, "c1", file.clone(), 1000).unwrap().expect("read at once");
            assert_eq!(load_character_file(&data).pob, Some(PobLink { imported: Some(ms(T1)), ..PobLink::chosen(file) }));
            assert!(worn(&GearStore::load(&data)) > 0);
            assert!(!data.join("characters").exists());
            assert_eq!(choose(&old.state, &old.gear, "c2", path, 1001), Err(UNKNOWN.to_string()));
        }

        /// Finding 1: a settings form read for one character saves nothing into another's, so A's file never becomes
        /// B's choice.
        #[test]
        fn stale_settings_save_for_another_character_is_refused() {
            let w = World::new(&[("번개몽크", "몽크", 44), ("둘째몽크", "몽크", 20)]);
            let a = w.write("monk45.xml", MONK_XML, T1);
            choose(&w.state, &w.gear, "c1", a.clone(), 1000).unwrap().expect("read at once");
            let form = w.gear.settings().1;
            w.switch("c2", 2000);
            let toggled = GearSettings { nudge_town: !form.nudge_town, ..form.clone() };
            assert_eq!(crate::gear::save_settings(&w.state, &w.gear, "c1", toggled), Err(crate::commands::SWITCHING.to_string()));
            assert_eq!(w.gear.store_now().settings, GearSettings::default(), "B's gear in place is untouched");
            assert_eq!(w.disk_gear("c2").settings, GearSettings::default());
            let b = w.file("c2");
            assert_eq!((b.pob, b.code_chosen), (None, false), "A's file is not B's choice");
            assert_eq!(w.import("c2", false, 2001), None, "nothing is read into B");
            assert_eq!(w.disk_gear("c2").current, None);
            assert_eq!((w.link("c1").map(|l| l.path), w.disk_gear("c1").settings), (Some(a), form), "A keeps its file");
            // A form read for B saves into B.
            let mine = GearSettings { nudge_town: !GearSettings::default().nudge_town, ..GearSettings::default() };
            crate::gear::save_settings(&w.state, &w.gear, "c2", mine.clone()).unwrap();
            assert_eq!(w.disk_gear("c2").settings, mine);
        }

        /// Finding 2: [맞아요] confirms only the file that was shown.
        #[test]
        fn confirming_a_file_not_shown_is_refused_and_reads_nothing() {
            let w = World::new(&[("번개몽크", "몽크", 44)]);
            let shown = w.write("monk.xml", MONK_XML, T1);
            assert_eq!(w.auto("c1").map(|p| p.path), Some(shown.clone()));
            // Renamed in PoB before the click; another screen asks again and the question follows the new name.
            let moved = w.pob.join("monk-new.xml").display().to_string();
            std::fs::rename(&shown, &moved).unwrap();
            assert_eq!(w.auto("c1").map(|p| p.path), Some(moved.clone()));
            assert_eq!(confirm(&w.state, &w.gear, "c1", &shown, 2000), Err(NOT_SHOWN.to_string()));
            let gear = w.gear.store_now();
            assert_eq!((gear.current, gear.last, gear.settings), (None, None, GearSettings::default()), "nothing read");
            assert_eq!(w.disk_gear("c1").settings, GearSettings::default());
            assert_eq!(w.tree("c1"), None);
            assert_eq!(w.link("c1"), Some(PobLink::found(moved.clone())), "still asking about the new name");
            confirm(&w.state, &w.gear, "c1", &moved, 3000).unwrap().expect("the name asked about now is read at once");
            assert_eq!(confirm(&w.state, &w.gear, "c1", &shown, 4000), Err(NOT_SHOWN.to_string()), "nor once confirmed");
            assert_eq!(confirm(&w.state, &w.gear, "c1", &moved, 4001), Ok(None));
        }

        #[test]
        fn confirming_a_file_another_character_has_confirmed_is_refused() {
            let w = World::new(&[("번개몽크", "몽크", 44), ("둘째몽크", "몽크", 40)]);
            let a = w.write("monk45.xml", MONK_XML, T1);
            assert_eq!(w.auto("c2").map(|p| p.path), Some(a.clone()), "B is asked about it first");
            // Then [다른 파일] on A's card picks the same file.
            choose(&w.state, &w.gear, "c1", a.clone(), 1000).unwrap().expect("read at once");
            assert_eq!(confirm(&w.state, &w.gear, "c2", &a, 2000), Err(TAKEN.to_string()));
            assert_eq!(w.link("c2"), Some(PobLink::found(a.clone())), "B still asks");
            assert_eq!(w.disk_gear("c2").settings, GearSettings::default());
        }

        /// Finding 3: a tree that does not fit the build is kept out, said on the sync line, and read again only when
        /// the file changes.
        #[test]
        fn unfit_file_tree_is_shown_and_not_retried_until_the_file_changes() {
            let w = World::new(&[("번개몽크", "몽크", 44)]);
            let warrior = MONK_XML.replacen(r#"className="Monk" ascendClassName="Acolyte of Chayula""#, r#"className="Warrior" ascendClassName="Titan""#, 1);
            assert_ne!(warrior, MONK_XML);
            let path = w.write("warrior.xml", &warrior, T1);
            let read = choose(&w.state, &w.gear, "c1", path.clone(), 1000).unwrap().expect("read at once");
            assert_eq!((read.outcome, read.tree), (Some(SyncOutcome::First), false), "the gear is read, the tree is not");
            assert_eq!(w.tree("c1"), None);
            let reason = w.line().tree_ko.expect("the reason is on the sync line");
            assert!(reason.contains("Warrior"), "{reason}");
            assert_eq!(w.link("c1").and_then(|l| l.imported), Some(ms(T1)), "the same file is not read again");
            assert_eq!(w.import("c1", false, 1001), None);
            touch(&path, T2);
            assert!(!w.import("c1", false, 1002).expect("read again when the file changes").tree);
            assert!(w.line().tree_ko.is_some(), "still does not fit");
            // Fixed in PoB: the tree is kept and the line is clear.
            std::fs::write(&path, MONK_XML).unwrap();
            touch(&path, T3);
            assert!(w.import("c1", false, 1003).expect("saved again").tree);
            assert_eq!(w.line().tree_ko, None);
            assert_eq!(w.tree("c1").map(|t| t.level), Some(Some(45)));
        }

        #[test]
        fn tree_save_failure_is_not_stamped_and_leaves_memory_unchanged() {
            let w = World::new(&[("번개몽크", "몽크", 44)]);
            let path = w.write("monk.xml", MONK_XML, T1);
            w.auto("c1").unwrap();
            // state.json cannot be written: a folder stands in its place.
            let blocked = char_dir(&w.data, "c1").join("state.json");
            let _ = std::fs::remove_file(&blocked);
            std::fs::create_dir_all(&blocked).unwrap();
            let read = confirm(&w.state, &w.gear, "c1", &path, 2000).unwrap().expect("read at once");
            assert_eq!((read.outcome, read.tree), (Some(SyncOutcome::First), false));
            assert!(w.state.selected_marks().character.is_none(), "the marks in memory are unchanged");
            assert_eq!(w.link("c1").and_then(|l| l.imported), None, "not stamped: tried again");
            assert!(w.line().tree_ko.is_some(), "said on the sync line");
            // The next tick, once it can be saved.
            std::fs::remove_dir(&blocked).unwrap();
            assert!(w.import("c1", false, 2001).expect("tried again").tree);
            assert_eq!(w.tree("c1").map(|t| t.level), Some(Some(45)));
            assert_eq!(w.link("c1").and_then(|l| l.imported), Some(ms(T1)));
            assert_eq!(w.line().tree_ko, None);
        }
    }
}
