//! Per-character storage: `characters.json` and `characters/<id>/` (spec 6.1, 6.2), and the one-time move of the
//! old single-character records into the first character (spec 6.8), and each character's PoB file (spec 6.6).

use crate::chat::ChatState;
use crate::commands::{emit_progress, import_file_tree, AppState, Gate, Origin};
use crate::gear::{self, Gear};
use crate::paths;
use crate::store::{self, CharacterFile, PobLink, Settings, TreeFailure};
use crate::switch::{self, SwitchWhy};
use coach_core::classes::{class_art, localize_class, ClassArt};
use coach_core::Lang;
use coach_core::gamedata::GameData;
use coach_core::gear::{AfterSync, GearSettings, GearStore, SyncOutcome, SyncSource};
use coach_core::gear_view::gear_view;
use coach_core::log::{restore, Restored, RESTORE_BYTES};
use coach_core::pob;
use coach_core::pob_pick::{pick, same_file, scan, PobFile};
use coach_core::progress::{act_of, next_target, ActKey};
use coach_core::roadmap::{roadmap, Roadmap};
use coach_core::roster::{CharacterRecord, Roster, SeenRecord, unknown_character};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;
use std::io;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

const ROSTER_FILE: &str = "characters.json";
const CHARACTER_FILE: &str = "character.json";
/// The first character's id: made on every move, named or not, and the id used before any character is known.
pub(crate) const FIRST: &str = "c1";
/// The old files the move takes into the first character.
/// `character.json` is one when the data folder is used as the old layout after a failed move.
const OLD_FILES: [&str; 3] = ["state.json", "gear.json", CHARACTER_FILE];
const OLD_HISTORY: &str = "history";
/// The app's own records shared by every character (they are keyed by log, character and build themselves), in
/// `data_dir`. Not `history`: that folder in `data_dir` means records still to move.
pub(crate) const SHARED: &str = "shared";
/// What an earlier version kept in `history` that belongs in [`SHARED`].
const SHARED_FILES: [&str; 3] = ["character-gems.json", "passive-nodes.json", "gear-comparison.json"];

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
pub fn prepare_records(data_dir: &Path, settings: &mut Settings) -> Records {
    prepare_with(data_dir, settings, Ops::REAL)
}

#[cfg(test)]
fn prepare(data_dir: &Path) -> Records {
    prepare_records(data_dir, &mut store::load_settings(data_dir))
}

fn prepare_with(data_dir: &Path, settings: &mut Settings, ops: Ops) -> Records {
    let restored = if (!data_dir.join(ROSTER_FILE).exists() || marker(data_dir).exists()) && settings.log_path.is_file() {
        restore(&settings.log_path, RESTORE_BYTES).ok()
    } else {
        None
    };
    let (roster, read_only) = match start(data_dir, settings, restored.as_ref(), ops) {
        Ok(started) => started,
        Err(e) => {
            eprintln!("{}", tr_format!("기록을 캐릭터 폴더로 옮기지 못했어요. 이번에는 옛 위치에서 쓰고, 다음에 켤 때 다시 해 볼게요: {e}", "Could not migrate records to per-character folders; using legacy layout for this run and retrying next launch: {e}"));
            return Records::OldLayout;
        }
    };
    if !read_only && (settings.character.is_some() || settings.selected_build.is_some()) {
        settings.character = None;
        settings.selected_build = None;
        if let Err(e) = store::save_settings(data_dir, settings) {
            eprintln!("{}", tr_format!("설정에서 옛 캐릭터 항목을 지우지 못했어요(다음에 켤 때 다시 해요): {e}", "Could not clear legacy character setting (will retry on next launch): {e}"));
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
            eprintln!("{}", tr_format!("옮기는 중 표시를 지우지 못했어요: {e}", "Could not clear migration marker: {e}"));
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
                    Ok(()) => eprintln!("{}", tr_format!("characters.json을 읽지 못해({e}) {}로 옮겨 두었어요.", "Could not read characters.json ({e}); moved aside to {}.", aside.display())),
                    Err(e) => {
                        eprintln!("{}", tr_format!("읽지 못한 characters.json을 옮기지 못했어요: {e}", "Could not move unreadable characters.json aside: {e}"));
                        return Ok((rebuild_in_memory(data_dir), true));
                    }
                }
            }
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => {
            eprintln!("{}", tr_format!("characters.json을 지금은 읽지 못해요. 이번에는 폴더 목록으로만 쓰고 저장하지 않아요: {e}", "Could not read characters.json right now; using folder list in read-only mode for this session: {e}"));
            return Ok((rebuild_in_memory(data_dir), true));
        }
    }
    if let Some(roster) = rebuild_from_folders(data_dir) {
        if let Err(e) = (ops.save)(data_dir, &roster) {
            eprintln!("{}", tr_format!("캐릭터 목록을 저장하지 못했어요(다음에 켤 때 다시 해요): {e}", "Could not save character roster (will retry on next launch): {e}"));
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
/// Its `last_number` is raised past every listed id, for a roster written before it was kept.
fn settle(data_dir: &Path, mut roster: Roster, ops: &Ops) -> Roster {
    roster.settle_last_number();
    let valid = roster.current.as_deref().is_some_and(|id| roster.by_id(id).is_some());
    if valid {
        return roster;
    }
    let first = roster.characters.iter().find(|c| !c.archived).or(roster.characters.first()).map(|c| c.id.clone());
    if first.is_some() {
        roster.current = first;
        if let Err(e) = (ops.save)(data_dir, &roster) {
            eprintln!("{}", tr_format!("캐릭터 목록을 저장하지 못했어요: {e}", "Could not save character roster: {e}"));
        }
    }
    roster
}

fn leftovers(data_dir: &Path, ops: &Ops) {
    if let Err(e) = (ops.remove_old)(data_dir) {
        eprintln!("{}", tr_format!("옮기고 남은 옛 기록 파일을 지우지 못했어요(다음에 켤 때 다시 지워요): {e}", "Could not remove leftover migrated files (will retry on next launch): {e}"));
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
        for name in SHARED_FILES {
            if history.join(name).is_file() {
                std::fs::create_dir_all(data_dir.join(SHARED))?;
                std::fs::copy(history.join(name), data_dir.join(SHARED).join(name))?;
                std::fs::remove_file(dir.join(OLD_HISTORY).join(name))?;
            }
        }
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
    let last_number = numbers.last().copied().unwrap_or_default();
    Some(Roster { current: Some(format!("c{first}")), characters, last_number, ..Roster::default() })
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
    // `last_number` is past `c1` already, as a roster read back has it.
    Roster { current: Some(FIRST.into()), characters: vec![record], last_number: 1, ..Roster::default() }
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

/// Said for [맞아요] when no file is asked about.
fn nothing_to_confirm() -> &'static str {
    tr!("확인할 PoB 파일이 없어요.", "There is no pending PoB file to confirm.")
}
/// Said for [맞아요] on a file that is no longer the one asked about.
fn proposal_changed() -> &'static str {
    tr!("물어본 파일이 그사이 바뀌었어요. 다시 확인해 주세요.", "The suggested PoB file has changed. Please check again.")
}
/// Said for [맞아요] or [다른 파일] on a file another character already has.
fn file_taken() -> &'static str {
    tr!("이 파일은 다른 캐릭터가 이미 쓰고 있어요.", "This PoB file is already linked to another character.")
}

/// "이 파일이 맞나요?": a PoB file found for a character, with what the question shows. Paths and file names are
/// shown in the app only; they never go into an AI request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PobProposal {
    pub path: String,
    pub file_name: String,
    /// Display name of the class from PoB.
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
        PobLine { state: PobLineState::None, file_name: None, text_ko: no_file().into(), tree_ko: None }
    }
}

fn no_file() -> &'static str {
    tr!("PoB 파일 없음 · 빌드 코드로 동기화", "No PoB file · Syncing via build code")
}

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
        (false, true) => (PobLineState::Asking, tr!("이 파일이 맞나요?", "Is this the right file?")),
        (true, true) if link.proposed.is_none() => (PobLineState::Linked, if link.chosen_by_user { tr!("직접 고른 파일", "Selected manually") } else { tr!("자동으로 찾음", "Auto-detected") }),
        (true, _) => (PobLineState::NotFound, tr!("파일을 못 찾았어요", "File not found")),
    };
    let tree_ko = link.tree_error.as_ref().filter(|_| link.confirmed).and_then(TreeFailure::message).map(|e| {
        let line = tr_format!("패시브 트리는 가져오지 못했어요 · {e}", "Could not import passive tree · {e}");
        line.trim_end_matches(" · ").to_owned()
    });
    PobLine { state, file_name: Some(file_name(&link.path)), text_ko: text.into(), tree_ko }
}

/// Finds character `id`'s PoB file in the PoB folder and says what to ask about. See [`auto_link_in`].
pub fn auto_link(state: &AppState, id: &str, data: &GameData) -> Option<PobProposal> {
    auto_link_in(state, id, &pob_files(), data)
}

/// [`auto_link`] with `files`, the PoB folder's builds (spec 6.6). What is found is linked unconfirmed and asked
/// about; nothing is read until [맞아요]. A file another character has is not offered. Nothing is looked for when
/// the player chose a file or "빌드 코드" (moved records with "PoB 파일" and a file count as chosen). While the
/// confirmed file is missing it stays linked ("파일을 못 찾았어요"); another file found is only asked about.
/// `None`: nothing to ask, the class is unknown, or `id` is no character.
///
/// Takes `state` rather than the data folder and roster: the current character's `character.json` lives in memory
/// and is written through it. It holds the switch gate: the character may not be current.
pub(crate) fn auto_link_in(state: &AppState, id: &str, files: &[PobFile], data: &GameData) -> Option<PobProposal> {
    let gate = state.gate();
    let record = state.record(id)?;
    let at = Folder::of(&gate, state, id);
    let file = at.character(state);
    if file.code_chosen {
        return None;
    }
    // The files the other characters have: linked (asked about or confirmed) or asked about in place of a missing one.
    let taken: Vec<PathBuf> = others_links(&gate, state, id).into_iter().flat_map(|l| l.proposed.into_iter().chain([l.path])).map(PathBuf::from).collect();
    let write = |pob: Option<PobLink>| {
        if let Err(e) = at.change(state, |c| c.pob = pob) {
            eprintln!("{}", tr_format!("PoB 파일 연결을 저장하지 못했어요: {e}", "Could not save PoB file link: {e}"));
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
            let not_it: Vec<PathBuf> = taken.iter().cloned().chain([PathBuf::from(&link.path)]).collect();
            let found = best_for(&record, files, &not_it, data);
            let proposed = found.map(|(f, _)| f.path.display().to_string());
            if proposed != link.proposed {
                write(Some(PobLink { proposed, ..link }));
            }
            found.map(|(f, similar)| proposal(f, similar))
        }
        Some(link) => {
            let free = |f: &PobFile| !taken.iter().any(|t| same_file(t, &f.path));
            if let Some(f) = files.iter().find(|f| same_file(&f.path, Path::new(&link.path)) && free(f)) {
                let similar = best_for(&record, files, &taken, data).map_or(0, |(_, n)| n);
                return Some(proposal(f, similar));
            }
            // Gone, or another character's now: look again.
            let found = best_for(&record, files, &taken, data);
            write(found.map(|(f, _)| PobLink::found(f.path.display().to_string())));
            found.map(|(f, similar)| proposal(f, similar))
        }
        None => {
            if let Some(link) = effective_link(&file, &at.gear_settings()) {
                write(Some(link));
                return None;
            }
            let (f, similar) = best_for(&record, files, &taken, data)?;
            write(Some(PobLink::found(f.path.display().to_string())));
            Some(proposal(f, similar))
        }
    }
}

/// The file not `taken` that fits character `record` best, with how many others fit too; `None` without a class.
fn best_for<'f>(record: &CharacterRecord, files: &'f [PobFile], taken: &[PathBuf], data: &GameData) -> Option<(&'f PobFile, usize)> {
    let picked = pick(files, record.class.as_deref()?, record.level, taken, data);
    Some((picked.best?, picked.similar))
}

fn proposal(f: &PobFile, similar: usize) -> PobProposal {
    let path = f.path.display().to_string();
    PobProposal { file_name: file_name(&path), path, class_name: localize_class(&f.class_name, Lang::current()), level: f.level, saved_at: f.saved_at, similar }
}

/// The links of the characters other than `id`: asked about or confirmed, a confirmed one with another file maybe
/// asked about in its place.
fn others_links(gate: &Gate, state: &AppState, id: &str) -> Vec<PobLink> {
    let others = state.character_ids().into_iter().filter(|o| o != id);
    others
        .filter_map(|other| {
            let at = Folder::of(gate, state, &other);
            effective_link(&at.character(state), &at.gear_settings())
        })
        .collect()
}

/// A character's folder, and whether it is the current character's (whose `character.json` is in memory). Made
/// under the switch gate and kept no longer, so it stays true while it is used.
struct Folder<'g> {
    id: String,
    dir: PathBuf,
    current: bool,
    gate: PhantomData<&'g ()>,
}

impl<'g> Folder<'g> {
    fn of(_gate: &'g Gate, state: &AppState, id: &str) -> Folder<'g> {
        let slot = state.slot.lock().unwrap();
        let current = slot.id == id;
        let dir = if current { slot.dir.clone() } else { char_dir(&state.data_dir, id) };
        Folder { id: id.to_string(), dir, current, gate: PhantomData }
    }

    fn character(&self, state: &AppState) -> CharacterFile {
        if self.current {
            return state.slot.lock().unwrap().character.clone();
        }
        load_character_file(&self.dir)
    }

    /// The gear's sync settings, as saved (the gear in place saves every change); its items are not read.
    fn gear_settings(&self) -> GearSettings {
        GearStore::load_settings(&self.dir)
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
        save_character_file(&self.dir, &file).map_err(|e| tr_format!("캐릭터 기록을 저장하지 못했어요: {e}", "Could not save character records: {e}"))
    }

    /// "PoB 파일, 바뀌면 바로" with `path`, in the gear in place or in the folder.
    fn watch(&self, state: &AppState, path: &str) -> Result<(), String> {
        let set = |s: &mut GearSettings| {
            s.method = SyncSource::File;
            s.watch_path = Some(path.to_string());
            s.watch_auto = true;
        };
        if self.current {
            return state.change_gear_settings(&self.id, set);
        }
        let mut store = GearStore::load(&self.dir);
        set(&mut store.settings);
        store.save(&self.dir).map_err(|e| tr_format!("장비 동기화 설정을 저장하지 못했어요: {e}", "Could not save gear sync settings: {e}"))
    }
}

/// [맞아요] on character `id`'s question about `path`, the file the player was shown: it becomes the character's file,
/// synced "PoB 파일, 바뀌면 바로", and is read into the gear and tree at once when `id` is the current character (else
/// when it next becomes current). Refused when `path` is no longer the file asked about (renamed, or another found
/// in its place since it was shown) or another character has it confirmed: only a file the player saw is taken
/// (spec 6.6 "처음 한 번은 확인한다"). `Ok(None)` when `path` is the confirmed file already.
pub(crate) fn confirm(state: &AppState, gear: &Gear, id: &str, path: &str, now: i64) -> Result<Option<Imported>, String> {
    let shown = Path::new(path);
    link(state, gear, id, now, |gate, link| {
        let link = link.ok_or(nothing_to_confirm())?;
        let asked = match (link.confirmed, &link.proposed) {
            (false, _) => &link.path,
            (true, Some(proposed)) => proposed,
            (true, None) if same_file(Path::new(&link.path), shown) => return Ok(None),
            (true, None) => return Err(proposal_changed().into()),
        };
        if !same_file(Path::new(asked), shown) {
            return Err(proposal_changed().into());
        }
        if confirmed_elsewhere(gate, state, id, shown) {
            return Err(file_taken().into());
        }
        Ok(Some(PobLink { confirmed: true, ..PobLink::found(asked.clone()) }))
    })
}

/// [다른 파일]: `path`, picked by the player, becomes character `id`'s file, which finding files never replaces; read
/// at once when `id` is the current character. Refused, as [맞아요] is, when another character has it confirmed: one
/// file is one character's (spec 6.6 #3), and linking it twice would read one character's gear into the other.
pub(crate) fn choose(state: &AppState, gear: &Gear, id: &str, path: String, now: i64) -> Result<Option<Imported>, String> {
    link(state, gear, id, now, |gate, _| {
        if confirmed_elsewhere(gate, state, id, Path::new(&path)) {
            return Err(file_taken().into());
        }
        Ok(Some(PobLink::chosen(path)))
    })
}

/// Whether a character other than `id` has `path` as its confirmed file.
fn confirmed_elsewhere(gate: &Gate, state: &AppState, id: &str, path: &Path) -> bool {
    others_links(gate, state, id).iter().any(|l| l.confirmed && same_file(Path::new(&l.path), path))
}

/// Links character `id` to the file `next` gives for its link (`None`: already linked), then reads it when `id` is
/// current. The write holds the switch gate; the read comes after it, as every sync does.
fn link(
    state: &AppState,
    gear: &Gear,
    id: &str,
    now: i64,
    next: impl FnOnce(&Gate, Option<PobLink>) -> Result<Option<PobLink>, String>,
) -> Result<Option<Imported>, String> {
    let current = {
        let gate = state.gate();
        if !state.has_character(id) {
            return Err(unknown_character().into());
        }
        let at = Folder::of(&gate, state, id);
        let Some(link) = next(&gate, at.character(state).pob)? else { return Ok(None) };
        at.change(state, |c| {
            c.pob = Some(link.clone());
            c.code_chosen = false;
        })?;
        at.watch(state, &link.path)?;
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
                if !c.pob.as_ref().is_some_and(|l| l.confirmed && l.proposed.is_none() && same_file(Path::new(&l.path), Path::new(&path))) {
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
    let (_, settings, link) = current_link(state, Some(id))?;
    let watched = settings.watch_path.as_deref().is_some_and(|p| same_file(Path::new(p), Path::new(&link.path)));
    if settings.method != SyncSource::File || !watched || !(force || settings.watch_auto) {
        return None;
    }
    let path = Path::new(&link.path);
    let time = coach_core::modified_ms(path);
    if !force && (time.is_none() || time == link.imported) {
        return None;
    }
    let text = gear::read_pob_file(path);
    let (outcome, after) = gear::sync_store(state, gear, id, SyncSource::File, text.as_deref().map_err(Clone::clone), now, !force);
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
    note_read(state, id, &link, true, |l| {
        l.imported = stamp.or(l.imported);
        l.tree_error = problem;
    });
    Some(Imported { outcome, after, tree: matches!(read, Ok(true)) })
}

/// The current character's id, folder and build, its gear's sync settings and its confirmed link, read in one guard.
/// `None` without a confirmed file, or when `id` is given and is not the current character.
fn current_link(state: &AppState, id: Option<&str>) -> Option<(Origin, GearSettings, PobLink)> {
    let slot = state.slot.lock().unwrap();
    if id.is_some_and(|id| id != slot.id) {
        return None;
    }
    let link = effective_link(&slot.character, &slot.gear.settings).filter(|l| l.confirmed)?;
    Some((slot.origin(), slot.gear.settings.clone(), link))
}

/// Writes what a read of `link`'s file led to into character `id`'s link to that file, with `note`. A link kept in the
/// gear settings only goes into the records then when `create`.
fn note_read(state: &AppState, id: &str, link: &PobLink, create: bool, note: impl FnOnce(&mut PobLink)) {
    let done = state.change_character_of(id, |c| {
        match c.pob.as_mut() {
            Some(l) if l.path == link.path => note(l),
            Some(_) => {}
            None if create => {
                let mut l = link.clone();
                note(&mut l);
                c.pob = Some(l);
            }
            None => {}
        }
        Ok(())
    });
    if let Err(e) = done {
        eprintln!("{}", tr_format!("PoB 파일을 읽은 결과를 저장하지 못했어요: {e}", "Could not save PoB import result: {e}"));
    }
}

/// Keeps the tree of character `id`'s PoB file with its selected build, while `id` is the current character: the
/// build selected by then (`select_build` reads the file again for a build picked meanwhile, and its reason not to
/// keep the tree is the one noted).
fn file_tree(state: &AppState, id: &str, xml: &str, saved: i64) -> Result<bool, TreeFailure> {
    let origin = state.origin();
    if origin.id != id {
        return Err(TreeFailure::Skipped);
    }
    import_file_tree(state, &origin, xml, saved)
}

/// Why a tree read from the file was not kept, for the sync line; logged.
fn tree_problem(read: &Result<bool, TreeFailure>) -> Option<TreeFailure> {
    let problem = read.as_ref().err()?;
    let e = problem.message()?;
    eprintln!("{}", tr_format!("PoB 파일의 패시브 트리를 가져오지 못했어요: {e}", "Could not import passive tree from PoB file: {e}"));
    Some(problem.clone())
}

/// Keeps the tree of the current character's confirmed PoB file for its selected build, when that file is newer
/// than the tree kept (a build picked after the file was read). Whether it was kept.
pub(crate) fn tree_from_link(state: &AppState) -> bool {
    let Some((origin, _, link)) = current_link(state, None) else { return false };
    let path = Path::new(&link.path);
    let read = match (coach_core::modified_ms(path), std::fs::read_to_string(path)) {
        (Some(saved), Ok(xml)) => import_file_tree(state, &origin, &xml, saved),
        _ => return false,
    };
    let problem = tree_problem(&read);
    note_read(state, &origin.id, &link, false, |l| l.tree_error = problem);
    matches!(read, Ok(true))
}

/// At start-up (spec 6.6 "다시 찾는 때"): looks for every character's file in one scan of the PoB folder, then reads
/// the current character's confirmed file when it was saved since its last import.
pub fn at_start(app: AppHandle) {
    let state = app.state::<AppState>();
    let files = pob_files();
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
            return Err(unknown_character().to_string());
        }
        Ok(auto_link(&state, &id, GameData::bundled()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// [맞아요]: the file asked about becomes character `id`'s, read at once when it is the current character.
#[tauri::command]
pub fn confirm_pob_file(app: AppHandle, id: String, path: String) -> Result<(), String> {
    let imported = confirm(&app.state::<AppState>(), &app.state::<Gear>(), &id, &path, store::now())?;
    linked(&app, &id, imported);
    Ok(())
}

/// [다른 파일]: the system's open-file dialog, in the PoB folder. The picked file is the player's choice for character
/// `id`, read at once when it is the current character. Its name comes back; `None` when the dialog is closed.
#[tauri::command]
pub async fn choose_pob_file(app: AppHandle, id: String) -> Result<Option<String>, String> {
    if !app.state::<AppState>().has_character(&id) {
        return Err(unknown_character().into());
    }
    let dialog = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let mut pick = dialog.dialog().file().set_title(tr!("이 캐릭터의 Path of Building 파일", "Select Path of Building File for This Character")).add_filter(tr!("PoB 빌드", "PoB Build"), &["xml"]);
        if let Some(folder) = paths::pob_builds_dir() {
            pick = pick.set_directory(folder);
        }
        // Kept as picked: every comparison of PoB files takes another name of the same file as that file.
        pick.blocking_pick_file().and_then(|p| p.into_path().ok()).map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = picked else { return Ok(None) };
    let name = file_name(&path);
    let imported = choose(&app.state::<AppState>(), &app.state::<Gear>(), &id, path, store::now())?;
    linked(&app, &id, imported);
    Ok(Some(name))
}

/// Picks build `file` for character `id` and saves it into that character's records: the ones in memory while it is
/// current, else its folder's `character.json`, under the switch gate (the lock rule, `AppState`). A page rendered for
/// `id` before a switch therefore writes `id`, never the character switched to. Whether `id` is the current character.
/// Refused for an unknown id.
pub(crate) fn select_build_in(state: &AppState, id: &str, file: &str) -> Result<bool, String> {
    let gate = state.gate();
    if !state.has_character(id) {
        return Err(unknown_character().into());
    }
    let at = Folder::of(&gate, state, id);
    at.change(state, |c| c.selected_build = Some(file.to_string()))?;
    Ok(at.current)
}

/// After a link changed: the gear (read at once, or only its settings and sync line) and the character list.
fn linked(app: &AppHandle, id: &str, imported: Option<Imported>) {
    if let Some(imported) = imported {
        gear::announce_import(app, id, imported);
    } else {
        gear::emit_changed(app);
    }
    let _ = app.emit("characters-changed", ());
}

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

/// The PoB folder's builds, scanned now; none without the folder.
fn pob_files() -> Vec<PobFile> {
    paths::pob_builds_dir().map(|d| scan(&d)).unwrap_or_default()
}

// ---- The character list and its commands (spec 6.5, 6.7) ----

/// Said for a roster change in a run whose move to character folders failed (as `switch::old_layout_switch`).
pub(crate) fn old_layout_roster() -> &'static str {
    tr!("기록을 캐릭터 폴더로 옮기지 못해서 지금은 캐릭터 목록을 바꿀 수 없어요. 앱을 다시 켜 주세요.", "Cannot modify the character roster right now because record migration to per-character folders failed. Please restart the app.")
}
/// Said for a roster change while `characters.json` could not be read this run.
pub(crate) fn read_only_roster() -> &'static str {
    tr!("캐릭터 목록 파일을 지금 읽을 수 없어서 바꿀 수 없어요. 앱을 다시 켜 주세요.", "Cannot modify the character roster right now because the roster file could not be read. Please restart the app.")
}
/// Said for registering a name '로그에서 본 이름' does not list.
fn not_seen() -> &'static str {
    tr!("로그에서 본 이름이 아니에요. 목록을 다시 열어 주세요.", "That name was not seen in the game log. Please refresh the list.")
}
/// Said for [직접 적어서 등록] while '로그에서 본 이름' lists names (spec 6.5: the last way, only without them).
fn seen_first() -> &'static str {
    tr!("로그에서 본 이름이 있어요. 그 이름으로 등록해 주세요.", "Register one of the names seen in the game log first.")
}
/// Said for registering a name already registered by hand.
fn already_registered() -> &'static str {
    tr!("이미 등록한 이름이에요.", "This character name is already registered.")
}
/// Said for hiding a registered name: it is archived instead.
fn hide_registered() -> &'static str {
    tr!("등록한 캐릭터는 숨길 수 없어요. 보관해 주세요.", "Registered characters cannot be hidden. Archive them instead.")
}
/// Said for deleting a record whose id names no character folder (`c<digits>`): a hand-edited `characters.json`.
fn bad_id() -> &'static str {
    tr!("이 캐릭터는 기록 폴더 이름이 올바르지 않아 지울 수 없어요.", "Cannot delete this character because its record folder name is invalid.")
}
/// Said for deleting the current character.
fn delete_current() -> &'static str {
    tr!("지금 하는 캐릭터는 지울 수 없어요. 다른 캐릭터로 바꾼 뒤 보관해 주세요.", "Cannot delete the active character. Switch to another character and archive it first.")
}

/// `list_characters`: the character selection screen and settings › 캐릭터 (spec 6.7, 6.5). Names stay in the app.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterView {
    pub current: Option<String>,
    pub auto_switch: bool,
    pub toast_on_switch: bool,
    /// Every registered character, archived ones too (`archived`).
    pub characters: Vec<CharacterCard>,
    /// '로그에서 본 이름', oldest first.
    pub seen: Vec<SeenRecord>,
    pub hidden_count: usize,
}

/// One character's card and comparison column (spec 6.7). The numbers are the ones its tabs show, worked out by the
/// same functions from its records: the ones in memory while it is current, else its folder's.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterCard {
    pub id: String,
    /// `None` until a name is registered (spec 6.4 #6).
    pub name: Option<String>,
    /// As the log wrote it.
    pub class: Option<String>,
    /// The class picture: the log's class, the ascendancy of its confirmed PoB file.
    pub art: Option<ClassArt>,
    /// 0 while unknown.
    pub level: u8,
    pub act: Option<ActKey>,
    /// The selected build's name; `None` without one.
    pub build_title: Option<String>,
    /// The target the level-up card names at this level.
    pub next_target: Option<String>,
    /// Unix seconds.
    pub last_played: Option<i64>,
    pub archived: bool,
    /// The selected build's file: settings › 캐릭터 picks with it.
    pub build_file: Option<String>,
    /// The PoB file part of settings › 캐릭터 (as the 내 장비 sync line has it). Shown in the app only.
    pub pob: PobLine,
    /// [taken, all] targets: the roadmap tab's "목표 노드". `None` without a build.
    pub roadmap: Option<[usize; 2]>,
    /// [equipped, all] gems: the gem view's "젬". `None` without a build.
    pub gems: Option<[usize; 2]>,
    /// [fit, slots]: 내 장비 slots judged "△ 쓸 만해요" or better by the last sync and the build. `None` without both.
    pub gear_fit: Option<[usize; 2]>,
    /// Deaths at the levels of the build's stage for the level. `None` without a stage.
    pub deaths_this_stage: Option<usize>,
    pub gear_method: SyncSource,
}

/// The list as the screens show it. In an old-layout run, the one character there is.
pub(crate) fn roster_view(state: &AppState) -> RosterView {
    let roster = state.roster.lock().unwrap().clone();
    let records = if state.old_layout() {
        let id = state.current_id();
        let name = state.progress_for(&id).character;
        vec![CharacterRecord { id, name, ..CharacterRecord::default() }]
    } else {
        roster.characters
    };
    RosterView {
        current: if state.old_layout() { Some(state.current_id()) } else { roster.current },
        auto_switch: roster.auto_switch,
        toast_on_switch: roster.toast_on_switch,
        characters: records.into_iter().map(|r| card(state, r)).collect(),
        seen: roster.seen.into_iter().map(|mut seen| {
            seen.class = seen.class.as_deref().map(|name| localize_class(name, Lang::current()));
            seen
        }).collect(),
        hidden_count: roster.hidden.len(),
    }
}

/// Character `record`'s card, its numbers worked out by the functions its tabs use: `roadmap` (the roadmap tab and
/// the gem view), `gear_view` (내 장비). Its records are the ones in memory while it is current, else its folder's,
/// read with no lock held.
fn card(state: &AppState, record: CharacterRecord) -> CharacterCard {
    let id = record.id.clone();
    let dir = if state.old_layout() { state.data_dir.clone() } else { char_dir(&state.data_dir, &id) };
    let in_place = {
        let slot = state.slot.lock().unwrap();
        (slot.id == id).then(|| (slot.character.clone(), slot.stored.clone(), slot.gear.clone()))
    };
    let (file, stored, gear_store) =
        in_place.unwrap_or_else(|| (load_character_file(&dir), store::load_state(&dir), GearStore::load(&dir)));
    let progress = state.progress_for(&id);
    let build = file.selected_build.clone();
    let plan = build.clone().and_then(|b| state.plan_of(b)).map(|(_, plan)| plan);
    let marks = build.as_ref().and_then(|b| stored.marks.get(b)).cloned().unwrap_or_default();
    let road = plan.as_ref().map(|p| roadmap(p, &marks, progress.level));
    let stage = plan.as_ref().zip(road.as_ref().and_then(|r| r.current_stage)).and_then(|(p, i)| p.stages.get(i));
    let next = plan.as_ref().and_then(|p| next_target(p, progress.level, &marks));
    let ascendancy = record.class.as_ref().and_then(|_| confirmed_ascendancy(&file, &gear_store.settings));
    CharacterCard {
        art: record.class.as_deref().and_then(|class| class_art(class, ascendancy.as_deref(), GameData::bundled())),
        name: record.name,
        class: record.class.as_deref().map(|name| localize_class(name, Lang::current())),
        level: progress.level,
        act: progress.act,
        build_title: build.clone().map(|b| state.builds.lock().unwrap().name(&b).unwrap_or(b)),
        build_file: build,
        next_target: next.map(|t| Lang::current().display(t.name_ko.as_deref(), &t.name_en).to_owned()),
        last_played: record.last_played,
        archived: record.archived,
        pob: pob_line(&file, &gear_store.settings),
        roadmap: road.as_ref().map(Roadmap::targets_taken),
        gems: road.as_ref().map(|r| r.gems),
        gear_fit: plan.as_ref().and_then(|p| gear_view(&gear_store, Some(p))).map(|v| v.fit_count()),
        deaths_this_stage: stage.map(|s| file.deaths_in(s.levels[0], s.levels[1])),
        gear_method: gear_store.settings.method,
        id,
    }
}

/// The ascendancy in the character's confirmed PoB file (ledger P2); a file only asked about is never read.
fn confirmed_ascendancy(file: &CharacterFile, settings: &GearSettings) -> Option<String> {
    let link = effective_link(file, settings).filter(|l| l.confirmed)?;
    pob::decode(&std::fs::read_to_string(&link.path).ok()?).ok()?.ascendancy_name
}

/// [+ 등록] on a name in '로그에서 본 이름' (spec 6.5). See [`register_seen`].
#[tauri::command]
pub async fn register_character(app: AppHandle, name: String) -> Result<String, String> {
    blocking(app, move |app| {
        let id = register_seen(&app.state::<AppState>(), &name, store::now(), &pob_files());
        registered(app);
        id
    })
    .await
}

/// [직접 적어서 등록]: only while '로그에서 본 이름' lists nothing (spec 6.5). See [`register_manual_in`].
#[tauri::command]
pub async fn register_manual(app: AppHandle, name: String, class: String, level: u8) -> Result<String, String> {
    blocking(app, move |app| {
        let id = register_manual_in(&app.state::<AppState>(), &name, &class, level, store::now(), &pob_files());
        registered(app);
        id
    })
    .await
}

/// The character selection screen and settings › 캐릭터.
#[tauri::command]
pub async fn list_characters(app: AppHandle) -> Result<RosterView, String> {
    blocking(app, |app| Ok(roster_view(&app.state::<AppState>()))).await
}

/// [이 캐릭터로 시작], [이 캐릭터로], [되돌리기]: a switch by hand. No switch notices (spec 6.3); the character's saved
/// act is used until the next area line.
#[tauri::command]
pub async fn switch_character(app: AppHandle, id: String) -> Result<(), String> {
    blocking(app, move |app| switch::switch_to(app, &id, SwitchWhy::Manual)).await
}

/// What the app started with (spec 6.4): the start-up line or switch, for a companion window that opened after it was
/// sent. Cleared as it is read.
#[tauri::command]
pub fn take_startup_notice(state: tauri::State<'_, AppState>) -> switch::Startup {
    switch::take_startup(&state)
}

/// [숨기기] on a name in '로그에서 본 이름'.
#[tauri::command]
pub async fn hide_name(app: AppHandle, name: String) -> Result<(), String> {
    roster_change(app, move |state| hide_name_in(state, &name, store::now())).await
}

/// "숨긴 이름 N개 · 다시 보기": hidden names are listed again when the log next shows them.
#[tauri::command]
pub async fn show_hidden_names(app: AppHandle) -> Result<(), String> {
    roster_change(app, |state| show_hidden_in(state, store::now())).await
}

/// [보관]: off the list and never switched to; the records stay. Not the current character.
#[tauri::command]
pub async fn archive_character(app: AppHandle, id: String) -> Result<(), String> {
    roster_change(app, move |state| archive_in(state, &id, store::now())).await
}

/// [되살리기].
#[tauri::command]
pub async fn unarchive_character(app: AppHandle, id: String) -> Result<(), String> {
    roster_change(app, move |state| unarchive_in(state, &id, store::now())).await
}

/// [기록 지우기] on an archived character, after the screen's "되돌릴 수 없어요" confirmation. See [`delete_in`].
#[tauri::command]
pub async fn delete_character(app: AppHandle, id: String) -> Result<(), String> {
    blocking(app, move |app| {
        let forget = || {
            app.state::<ChatState>().forget(&id);
            app.state::<Gear>().forget(&id);
        };
        let deleted = delete_in(&app.state::<AppState>(), &id, store::now(), &to_recycle_bin, &|dir| std::fs::remove_dir_all(dir), &forget);
        if deleted.is_ok() || !app.state::<AppState>().has_character(&id) {
            changed(app);
        }
        deleted
    })
    .await
}

/// 자동 전환 (spec 6.3).
#[tauri::command]
pub async fn set_auto_switch(app: AppHandle, on: bool) -> Result<(), String> {
    roster_change(app, move |state| set_roster_flag(state, store::now(), |r| r.auto_switch = on)).await
}

/// 자동으로 바뀔 때 게임 위에 알리기 (spec 6.3).
#[tauri::command]
pub async fn set_toast_on_switch(app: AppHandle, on: bool) -> Result<(), String> {
    roster_change(app, move |state| set_roster_flag(state, store::now(), |r| r.toast_on_switch = on)).await
}

/// Runs `work` off the main thread: these read and write files.
pub(crate) async fn blocking<T: Send + 'static>(app: AppHandle, work: impl FnOnce(&AppHandle) -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || work(&app)).await.map_err(|e| e.to_string())?
}

/// Runs roster change `work` off the main thread, then has the list read again. A change that could not be written is
/// not kept ([`switch::change_now`]).
async fn roster_change(app: AppHandle, work: impl FnOnce(&AppState) -> Result<(), String> + Send + 'static) -> Result<(), String> {
    blocking(app, |app| {
        let out = work(&app.state::<AppState>());
        changed(app);
        out
    })
    .await
}

fn changed(app: &AppHandle) {
    let _ = app.emit("characters-changed", ());
}

/// After a registration, kept or not (one whose roster could not be written is not kept): the list, the progress (a
/// first name for the current character), and the gear's sync line (a PoB file asked about).
fn registered(app: &AppHandle) {
    changed(app);
    emit_progress(app);
    gear::emit_changed(app);
}

/// Registers `name`, listed in '로그에서 본 이름', with the class and level the log showed (spec 6.5), then looks for its
/// PoB file in `files` (spec 6.6). The current character stays; while it has no name yet it takes this one with its
/// records (spec 6.4 #6), and the progress follows that name. A name registered already gives its id. The id.
pub(crate) fn register_seen(state: &AppState, name: &str, now: i64, files: &[PobFile]) -> Result<String, String> {
    register(state, name, now, files, Registered::Id, |roster| {
        let seen = roster.seen.iter().find(|s| s.name == name).ok_or(not_seen())?;
        Ok((seen.class.clone(), seen.level))
    })
}

/// [직접 적어서 등록]: `name`, `class` and `level` written by the player, only while '로그에서 본 이름' lists nothing
/// (spec 6.5). Otherwise as [`register_seen`]; a name registered already is refused.
pub(crate) fn register_manual_in(state: &AppState, name: &str, class: &str, level: u8, now: i64, files: &[PobFile]) -> Result<String, String> {
    let (name, class) = (name.trim(), class.trim());
    if name.is_empty() || class.is_empty() || !(1..=100).contains(&level) {
        return Err(tr!("이름과 직업을 적고 레벨은 1부터 100 사이로 적어 주세요.", "Enter a name, class, and a level between 1 and 100.").into());
    }
    register(state, name, now, files, Registered::Refused, |roster| {
        if !roster.seen.is_empty() {
            return Err(seen_first().into());
        }
        roster.hidden.retain(|h| h != name);
        Ok((Some(class.to_string()), level))
    })
}

/// What registering a name registered already gives.
enum Registered {
    /// Its id, changing nothing.
    Id,
    /// [`already_registered`].
    Refused,
}

/// Registers `name` with the class and level `checked` gives, under the switch gate (the lock rule, `AppState`): the
/// roster, written now, then the progress when the current character takes its first name. A new id is never one given
/// before nor one whose folder is there (a deleted character's that stayed); the folder is made by its first save.
/// Then, without the gate, its PoB file is looked for. Nothing changes when the roster cannot be written.
fn register(
    state: &AppState,
    name: &str,
    now: i64,
    files: &[PobFile],
    again: Registered,
    checked: impl FnOnce(&mut Roster) -> Result<(Option<String>, u8), String>,
) -> Result<String, String> {
    let id = {
        let _gate = state.gate();
        // Only registering changes names, always under the gate: what is read here holds to the write.
        let known = state.roster.lock().unwrap().by_name(name).map(|c| c.id.clone());
        match (known, again) {
            (Some(id), Registered::Id) => return Ok(id),
            (Some(_), Registered::Refused) => return Err(already_registered().into()),
            (None, _) => {}
        }
        let current = state.current_id();
        let (id, level) = switch::change_now(state, now, |roster| {
            let (class, level) = checked(roster)?;
            let has_folder = |id: &str| char_dir(&state.data_dir, id).exists();
            let id = roster.register(name, class.as_deref(), level, Some(&current), has_folder);
            let level = roster.by_id(&id).map_or(level, |c| c.level);
            Ok((id, level))
        })?;
        {
            let mut t = state.tracking.lock().unwrap();
            if t.id == id && t.progress.character.as_deref() != Some(name) {
                t.progress.character = Some(name.to_string());
                t.progress.level = level;
            }
        }
        id
    };
    auto_link_in(state, &id, files, GameData::bundled());
    Ok(id)
}

pub(crate) fn hide_name_in(state: &AppState, name: &str, now: i64) -> Result<(), String> {
    switch::change_now(state, now, |roster| {
        if roster.by_name(name).is_some() {
            return Err(hide_registered().into());
        }
        roster.hide(name);
        Ok(())
    })
}

/// The hidden names are listed again when the log next shows them.
pub(crate) fn show_hidden_in(state: &AppState, now: i64) -> Result<(), String> {
    set_roster_flag(state, now, |roster| roster.hidden.clear())
}

/// Under the switch gate, so the character cannot become current meanwhile (spec 6.5).
pub(crate) fn archive_in(state: &AppState, id: &str, now: i64) -> Result<(), String> {
    let _gate = state.gate();
    switch::change_now(state, now, |roster| {
        if roster.by_id(id).is_none() {
            return Err(unknown_character().into());
        }
        roster.archive(id).map_err(String::from)
    })
}

pub(crate) fn unarchive_in(state: &AppState, id: &str, now: i64) -> Result<(), String> {
    switch::change_now(state, now, |roster| {
        if roster.by_id(id).is_none() {
            return Err(unknown_character().into());
        }
        roster.unarchive(id);
        Ok(())
    })
}

/// Changes the roster with `change` and writes it now; nothing changes when it cannot be written.
pub(crate) fn set_roster_flag(state: &AppState, now: i64, change: impl FnOnce(&mut Roster)) -> Result<(), String> {
    switch::change_now(state, now, |roster| {
        change(roster);
        Ok(())
    })
}

/// Whether `id` names a character folder: `c` and digits, nothing that leads elsewhere.
fn is_char_id(id: &str) -> bool {
    id.strip_prefix('c').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Deletes archived character `id` (spec 6.5): the roster is written without it first (when it cannot be, nothing
/// changes), `forget` drops what is kept of it in memory, then its folder goes to the Recycle Bin with `trash`, else
/// away with `remove`. All under the switch gate. A folder that stays is never given to another character: ids are
/// never given again (`Roster::register`).
pub(crate) fn delete_in(
    state: &AppState,
    id: &str,
    now: i64,
    trash: &dyn Fn(&Path) -> io::Result<()>,
    remove: &dyn Fn(&Path) -> io::Result<()>,
    forget: &dyn Fn(),
) -> Result<(), String> {
    if !is_char_id(id) {
        return Err(bad_id().into());
    }
    let _gate = state.gate();
    switch::change_now(state, now, |roster| {
        if roster.by_id(id).is_none() {
            return Err(unknown_character().into());
        }
        if roster.current.as_deref() == Some(id) {
            return Err(delete_current().into());
        }
        roster.remove(id).map_err(String::from)
    })?;
    forget();
    let dir = char_dir(&state.data_dir, id);
    if !dir.exists() {
        return Ok(());
    }
    let trashed = trash(&dir).and_then(|()| if dir.exists() { Err(io::Error::other("the folder is still there")) } else { Ok(()) });
    trashed.or_else(|_| remove(&dir)).map_err(|e| tr_format!("캐릭터 목록에서는 뺐지만 기록 폴더를 지우지 못했어요: {e}", "Removed from the roster, but could not delete the record folder: {e}"))
}

/// Sends `dir` to the Recycle Bin, with no dialog.
#[cfg(windows)]
fn to_recycle_bin(dir: &Path) -> io::Result<()> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, SHFILEOPSTRUCTW,
    };
    let from = double_nul(dir);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0 | FOF_NOERRORUI.0) as u16,
        ..SHFILEOPSTRUCTW::default()
    };
    // `from` outlives the call; the struct holds no other pointers.
    match unsafe { SHFileOperationW(&mut op) } {
        0 if !op.fAnyOperationsAborted.as_bool() => Ok(()),
        0 => Err(io::Error::other("the Recycle Bin call was cancelled")),
        code => Err(io::Error::other(format!("the Recycle Bin call failed ({code:#x})"))),
    }
}

#[cfg(not(windows))]
fn to_recycle_bin(_dir: &Path) -> io::Result<()> {
    Err(io::Error::other("no Recycle Bin here"))
}

/// `path` as `SHFileOperationW` takes it: UTF-16, ending in two NULs (a list of one path).
#[cfg(windows)]
fn double_nul(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain([0, 0]).collect()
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

    /// The app-wide files main kept in `history` (gem confirmations, log passives, the comparison baseline) go to
    /// `shared`, not into the first character's folder, and nothing is left in `history` to move again.
    #[test]
    fn shared_files_move_to_the_shared_folder() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        for name in SHARED_FILES {
            std::fs::write(dir.path().join("history").join(name), name).unwrap();
        }
        migrate(dir.path(), &legacy(dir.path()), None).unwrap();
        let c1 = char_dir(dir.path(), "c1");
        for name in SHARED_FILES {
            assert_eq!(std::fs::read_to_string(dir.path().join(SHARED).join(name)).unwrap(), name);
            assert!(!c1.join("history").join(name).exists(), "{name} is not one character's");
        }
        assert!(c1.join("history").join("items.jsonl").is_file());
        assert!(old_files_gone(dir.path()));
        assert!(!has_old_files(dir.path()));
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

    /// A roster written before `last_number` was kept is read with it past every listed id, so an id deleted later is
    /// never given again.
    #[test]
    fn a_roster_read_back_counts_its_listed_ids() {
        let dir = tempfile::tempdir().unwrap();
        let text = r#"{"current":"c1","characters":[{"id":"c1","name":"A"},{"id":"c7","name":"B","archived":true}]}"#;
        std::fs::write(dir.path().join("characters.json"), text).unwrap();
        let Records::Characters { roster, read_only: false } = prepare(dir.path()) else { panic!("characters expected") };
        assert_eq!(roster.last_number, 7);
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
        assert_eq!(roster.last_number, 2, "the highest folder: no new character takes one of them");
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
        let records = prepare_with(dir.path(), &mut store::load_settings(dir.path()), Ops { remove_marker: failing_marker, ..Ops::REAL });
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
        let app = |roster: Roster| AppState::new(dir.path().to_path_buf(), None, Records::Characters { roster, read_only: false });
        let state = app(roster.clone());
        let eval = |id: &str, key: &str, n: u32| {
            store::append_item_eval(&char_dir(dir.path(), id), &serde_json::json!({ "key": key, "n": n })).unwrap();
        };
        eval("c2", "asked-by-c2", 2);
        eval("c3", "asked-by-archived-c3", 3);
        eval("c2", "asked-by-both", 20);
        eval("c1", "asked-by-both", 10);
        let found = |key: &str| state.saved_review(key).map(|v| v["n"].as_u64().unwrap());
        assert_eq!(found("asked-by-c2"), Some(2), "another character's answer to the same question is used");
        assert_eq!(found("asked-by-archived-c3"), Some(3), "an archived character's records still count");
        assert_eq!(found("asked-by-both"), Some(10), "the current character's own answer comes first");
        assert_eq!(found("never-asked"), None);
        let dirs = app(Roster { current: Some("c2".into()), ..roster }).review_dirs();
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
                let gear = Gear::default();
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
                pob_line(&self.file(&self.state.current_id()), &self.state.gear_settings().1)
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
        fn localized_proposals_and_roster_errors_keep_the_same_link() {
            let w = World::new(&[("Ash", "몽크", 44)]);
            let path = w.write("monk.xml", MONK_XML, T1);
            assert_eq!(w.auto("c1").unwrap().class_name, "몽크");
            Lang::En.with(|| {
                assert_eq!(w.auto("c1").unwrap().class_name, "Monk");
                assert_eq!(w.line().text_ko, "Is this the right file?");
                assert_eq!(confirm(&w.state, &w.gear, "c1", "changed.xml", 1000),
                    Err("The suggested PoB file has changed. Please check again.".into()));
                assert_eq!(register_seen(&w.state, "Missing", 1000, &[]),
                    Err("That name was not seen in the game log. Please refresh the list.".into()));
                assert_eq!(register_manual_in(&w.state, "Ash", "", 10, 1000, &[]),
                    Err("Enter a name, class, and a level between 1 and 100.".into()));
                assert_eq!(w.link("c1"), Some(PobLink::found(path)));
            });
            assert_eq!(w.line().text_ko, "이 파일이 맞나요?");
        }

        #[test]
        fn unconfirmed_file_is_never_read_into_gear_or_tree() {
            let w = World::new(&[("번개몽크", "몽크", 44)]);
            let path = w.write("monk.xml", MONK_XML, T1);
            let asked = w.auto("c1").expect("a file is found");
            assert_eq!(
                asked,
                PobProposal { path: path.clone(), file_name: "monk.xml".into(), class_name: "몽크".into(), level: Some(45), saved_at: T1 as i64, similar: 0 }
            );
            assert_eq!(w.link("c1"), Some(PobLink::found(path.clone())), "linked, not confirmed, not the player's choice");
            assert_eq!((w.line().state, w.line().text_ko.as_str()), (PobLineState::Asking, "이 파일이 맞나요?"));
            // Neither the watch, a switch, start-up nor "지금 동기화" reads it, saved again or not.
            for force in [false, true] {
                assert_eq!(w.import("c1", force, 2000), None);
            }
            touch(&path, T2);
            assert_eq!(w.import("c1", false, 2001), None);
            let gear = w.state.gear_now();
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
            let gear = w.state.gear_now();
            assert_eq!((gear.settings.method, gear.settings.watch_path.as_deref(), gear.settings.watch_auto), (SyncSource::File, Some(path.as_str()), true), "PoB 파일, 바뀌면 바로");
            assert!(worn(&gear) > 0, "the file's gear");
            assert_eq!(w.disk_gear("c1").settings, gear.settings, "saved in the character's folder");
            let tree = w.tree("c1").expect("the file's tree");
            assert_eq!((tree.level, tree.at), (Some(45), Some(ms(T1))));
            let link = w.link("c1").unwrap();
            assert_eq!((link.confirmed, link.chosen_by_user, link.imported), (true, false, Some(ms(T1))));
            assert_eq!((w.line().state, w.line().file_name.as_deref(), w.line().text_ko.as_str()), (PobLineState::Linked, Some("monk.xml"), "자동으로 찾음"));
            assert_eq!(w.auto("c1"), None, "nothing more to ask");
            // Once: the watch, a switch and start-up read it again only after PoB saves it.
            assert_eq!(w.import("c1", false, 3000), None);
            assert_eq!(w.state.gear_now().last.map(|l| l.at), Some(2000));
            touch(&path, T2);
            let again = w.import("c1", false, 4000).expect("saved again");
            assert_eq!(again.outcome, Some(SyncOutcome::Unchanged));
            assert_eq!(w.link("c1").unwrap().imported, Some(ms(T2)));
            assert_eq!(w.import("c1", false, 4001), None);
            assert_eq!(confirm(&w.state, &w.gear, "c1", &path, 5000), Ok(None), "confirming again reads nothing");
            assert_eq!(w.state.gear_now().last.map(|l| l.at), Some(4000));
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
            assert_eq!(w.state.gear_now().settings.watch_path, Some(mine.clone()));
            assert_eq!(w.line().text_ko, "직접 고른 파일");
            // The same file picked again in the sync settings, named another way: the same link, read when PoB saves it.
            let before = w.state.gear_settings().1;
            let same = GearSettings { watch_path: Some(mine.replace('\\', "/")), ..before.clone() };
            note_gear_choice(&w.state, "c1", &before, &same).unwrap();
            w.state.change_gear_settings("c1", |s| *s = same.clone()).unwrap();
            assert_eq!(w.link("c1").map(|l| (l.path, l.imported)), Some((mine.clone(), Some(ms(T1)))));
            assert_eq!(w.import("c1", false, 2500), None);
            touch(&mine, T3);
            assert!(w.import("c1", false, 2501).is_some(), "read when PoB saves it");
            // "빌드 코드로 동기화" picked in the sync settings is the player's choice too: no file is looked for.
            let before = w.state.gear_settings().1;
            let code = GearSettings { method: SyncSource::Code, ..before.clone() };
            note_gear_choice(&w.state, "c1", &before, &code).unwrap();
            w.state.change_gear_settings("c1", |s| *s = code.clone()).unwrap();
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
                let mut gear = GearStore::default();
                gear.settings = GearSettings { method, watch_path, ..GearSettings::default() };
                gear.save(&data).unwrap();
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
            assert_eq!(w.state.gear_now().settings.watch_path.as_deref(), Some(path.as_str()), "the gear still watches the missing file");
            assert_eq!(w.line().state, PobLineState::NotFound);
            // Nothing is read in its place: not by the watch, and "지금 동기화" says the file is not found.
            assert_eq!(w.import("c1", false, 3000), None);
            let forced = w.import("c1", true, 3001).expect("tried");
            assert_eq!((forced.outcome, forced.tree), (None, false));
            let gear = w.state.gear_now();
            assert!(matches!(&gear.last.as_ref().unwrap().outcome, SyncOutcome::Failed { reason_ko, .. } if reason_ko == "파일을 못 찾았어요"), "{:?}", gear.last);
            assert!(worn(&gear) > 0, "the gear read before stays");
            assert_eq!(w.tree("c1").map(|t| t.at), Some(Some(ms(T1))));
            // [맞아요] on the new name links it.
            assert_eq!(confirm(&w.state, &w.gear, "c1", &path, 3900), Err(proposal_changed().to_string()), "the missing name is not the one asked about");
            confirm(&w.state, &w.gear, "c1", &renamed, 4000).unwrap().expect("read at once");
            let link = w.link("c1").unwrap();
            assert_eq!((link.path.as_str(), link.confirmed, link.proposed), (renamed.as_str(), true, None));
            assert_eq!(w.state.gear_now().settings.watch_path.as_deref(), Some(renamed.as_str()));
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
            assert_eq!(w.tree("c1").map(|t| (t.level, t.at)), Some((Some(45), Some(ms(T1)))), "the file's tree");
            // Pasted after the file was saved: the paste is kept.
            let paste_at = ms(T2) + 5;
            import_tree(&w.state, &w.state.origin(), PASTE, paste_at).unwrap();
            assert_eq!(w.tree("c1").map(|t| (t.level, t.at)), Some((Some(1), Some(paste_at))));
            // The file read again with a save older than the paste: its gear is read, its tree is not kept.
            touch(&path, T2);
            let again = w.import("c1", false, 3000).expect("read again");
            assert!(!again.tree);
            assert_eq!(w.tree("c1").map(|t| t.level), Some(Some(1)), "the newer paste stays");
            // Saved in PoB after the paste: the file's tree is the newer one.
            touch(&path, T3);
            let newer = w.import("c1", false, 4000).expect("saved again");
            assert!(newer.tree);
            assert_eq!(w.tree("c1").map(|t| (t.level, t.at)), Some((Some(45), Some(ms(T3)))));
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
            assert_eq!(CharacterTree { at: None, ..from_file }, from_code);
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
            assert_eq!(w.state.gear_now().settings.watch_path.as_deref(), Some(a.as_str()), "A's gear in place is A's");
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
            assert_eq!(confirm(&w.state, &w.gear, "c9", &path, 1000), Err(unknown_character().to_string()));
            assert_eq!(choose(&w.state, &w.gear, "c9", path.clone(), 1000), Err(unknown_character().to_string()));
            assert_eq!(confirm(&w.state, &w.gear, "c1", &path, 1000), Err(nothing_to_confirm().to_string()), "no file asked about yet");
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
            assert_eq!(choose(&old.state, &old.gear, "c2", path, 1001), Err(unknown_character().to_string()));
        }

        /// Finding 1: a settings form read for one character saves nothing into another's, so A's file never becomes
        /// B's choice.
        #[test]
        fn stale_settings_save_for_another_character_is_refused() {
            let w = World::new(&[("번개몽크", "몽크", 44), ("둘째몽크", "몽크", 20)]);
            let a = w.write("monk45.xml", MONK_XML, T1);
            choose(&w.state, &w.gear, "c1", a.clone(), 1000).unwrap().expect("read at once");
            let form = w.state.gear_settings().1;
            w.switch("c2", 2000);
            let toggled = GearSettings { nudge_town: !form.nudge_town, ..form.clone() };
            assert_eq!(crate::gear::save_settings(&w.state, "c1", toggled), Err(crate::commands::switching().to_string()));
            assert_eq!(w.state.gear_now().settings, GearSettings::default(), "B's gear in place is untouched");
            assert_eq!(w.disk_gear("c2").settings, GearSettings::default());
            let b = w.file("c2");
            assert_eq!((b.pob, b.code_chosen), (None, false), "A's file is not B's choice");
            assert_eq!(w.import("c2", false, 2001), None, "nothing is read into B");
            assert_eq!(w.disk_gear("c2").current, None);
            assert_eq!((w.link("c1").map(|l| l.path), w.disk_gear("c1").settings), (Some(a), form), "A keeps its file");
            // A form read for B saves into B.
            let mine = GearSettings { nudge_town: !GearSettings::default().nudge_town, ..GearSettings::default() };
            crate::gear::save_settings(&w.state, "c2", mine.clone()).unwrap();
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
            assert_eq!(confirm(&w.state, &w.gear, "c1", &shown, 2000), Err(proposal_changed().to_string()));
            let gear = w.state.gear_now();
            assert_eq!((gear.current, gear.last, gear.settings), (None, None, GearSettings::default()), "nothing read");
            assert_eq!(w.disk_gear("c1").settings, GearSettings::default());
            assert_eq!(w.tree("c1"), None);
            assert_eq!(w.link("c1"), Some(PobLink::found(moved.clone())), "still asking about the new name");
            confirm(&w.state, &w.gear, "c1", &moved, 3000).unwrap().expect("the name asked about now is read at once");
            assert_eq!(confirm(&w.state, &w.gear, "c1", &shown, 4000), Err(proposal_changed().to_string()), "nor once confirmed");
            assert_eq!(confirm(&w.state, &w.gear, "c1", &moved, 4001), Ok(None));
        }

        #[test]
        fn confirming_a_file_another_character_has_confirmed_is_refused() {
            let w = World::new(&[("번개몽크", "몽크", 44), ("둘째몽크", "몽크", 40)]);
            let a = w.write("monk45.xml", MONK_XML, T1);
            assert_eq!(w.auto("c2").map(|p| p.path), Some(a.clone()), "B is asked about it first");
            // Then [다른 파일] on A's card picks the same file.
            choose(&w.state, &w.gear, "c1", a.clone(), 1000).unwrap().expect("read at once");
            assert_eq!(confirm(&w.state, &w.gear, "c2", &a, 2000), Err(file_taken().to_string()));
            assert_eq!(w.link("c2"), Some(PobLink::found(a.clone())), "B still asks");
            assert_eq!(w.disk_gear("c2").settings, GearSettings::default());
        }

        /// [다른 파일] on a file another character has confirmed is refused as [맞아요] is (spec 6.6 #3: one file, one
        /// character): nothing is linked or read into the character it was picked for.
        #[test]
        fn choosing_a_file_another_character_has_confirmed_is_refused() {
            let w = World::new(&[("번개몽크", "몽크", 44), ("둘째몽크", "몽크", 40)]);
            let a = w.write("monk45.xml", MONK_XML, T1);
            choose(&w.state, &w.gear, "c1", a.clone(), 1000).unwrap().expect("read at once");
            let before = w.link("c2");
            assert_eq!(choose(&w.state, &w.gear, "c2", a.clone(), 2000), Err(file_taken().to_string()));
            assert_eq!(w.link("c2"), before, "B's link stays");
            assert_eq!(w.disk_gear("c2").settings, GearSettings::default(), "B does not watch it");
            assert_eq!(w.link("c1").map(|l| l.path), Some(a.clone()), "A keeps it");
            // A file only asked about elsewhere can still be picked.
            let b = w.write("monk40.xml", MONK_XML, T1);
            assert_eq!(w.auto("c1"), None, "A has its file");
            choose(&w.state, &w.gear, "c2", b.clone(), 3000).expect("a free file is linked");
            assert_eq!(w.link("c2").map(|l| l.path), Some(b));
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
            assert!(reason.contains("워리어"), "{reason}");
            Lang::En.with(|| {
                let reason = w.line().tree_ko.unwrap();
                assert!(reason.starts_with("Could not import passive tree · This code's class (Warrior)"), "{reason}");
            });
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

        /// The character list and its commands (spec 6.5, 6.7). Here because a card's picture reads the confirmed PoB
        /// file.
        mod list {
            use super::*;
            use crate::commands::mark;
            use crate::store::DeathMark;
            use coach_core::classes::class_art;
            use coach_core::gear::read_gear;
            use coach_core::gear_view::gear_view;
            use coach_core::progress::{next_target, Marks};

            const NOW: i64 = 1_800_000_000;
            const PLAN_NAME: &str = "차율라 몽크 번개 레벨링 (예시)";

            fn view(w: &World) -> RosterView {
                roster_view(&w.state)
            }

            fn card(w: &World, id: &str) -> CharacterCard {
                view(w).characters.into_iter().find(|c| c.id == id).expect("a card")
            }

            fn disk(w: &World) -> Roster {
                load_roster(&w.data).unwrap()
            }

            fn disk_ids(w: &World) -> Vec<String> {
                disk(w).characters.into_iter().map(|c| c.id).collect()
            }

            fn synced() -> GearStore {
                let mut store = GearStore::default();
                store.apply(read_gear(MONK_XML).unwrap(), SyncSource::Code, 1_000, None);
                store
            }

            type Numbers = (Option<[usize; 2]>, Option<[usize; 2]>, Option<[usize; 2]>);

            /// The current character's numbers as its tabs show them: `get_roadmap` (the roadmap tab's "목표 노드", and the
            /// gem view's "젬", which shows `Roadmap.gems` as it is), and the 내 장비 tab's `gear_view` of the gear in
            /// place with the selected build.
            fn tabs(w: &World) -> Numbers {
                let road = w.state.roadmap_now();
                let plan = w.state.selected_plan().map(|(_, p)| p);
                let gear = gear_view(&w.state.gear_now(), plan.as_deref()).map(|v| v.fit_count());
                (road.as_ref().map(|r| r.targets_taken()), road.map(|r| r.gems), gear)
            }

            fn numbers(c: &CharacterCard) -> Numbers {
                (c.roadmap, c.gems, c.gear_fit)
            }

            fn target_name(w: &World, level: u8, marks: &Marks) -> Option<String> {
                let plan = w.state.plan_of("a.json".into()).unwrap().1;
                next_target(&plan, level, marks).map(|t| t.name_ko.clone().unwrap_or_else(|| t.name_en.clone()))
            }

            fn never(_: &Path) -> io::Result<()> {
                panic!("no folder is deleted")
            }

            fn no_bin(_: &Path) -> io::Result<()> {
                Err(io::Error::other("no Recycle Bin"))
            }

            fn in_use(_: &Path) -> io::Result<()> {
                Err(io::Error::other("in use"))
            }

            fn remove(dir: &Path) -> io::Result<()> {
                std::fs::remove_dir_all(dir)
            }

            /// Spec 6.7: a card's 패시브 로드맵, 스킬 젬 and 빌드에 맞는 장비 are the numbers its tabs show, from its own
            /// records: the current character's in memory, another's in its folder. Switching shows the same numbers.
            #[test]
            fn card_numbers_match_the_tabs() {
                let w = World::new(&[("번개몽크", "Monk", 5), ("얼음워리어", "Monk", 7), ("TestChar", "Monk", 9)]);
                let plan = w.state.plan_of("a.json".into()).unwrap().1;
                let first = plan.stages[0].targets[0].node_id.clone();
                let rod = plan.stages[1].targets[0].node_id.clone();
                let tempest = plan.stages[0].skills[1].game_id.clone();
                // A, current: level 5 from the log, a target and a gem checked, gear synced, deaths in two stages.
                w.state.tracking.lock().unwrap().progress.switch_character(Some("번개몽크".into()), 5, None);
                mark(&w.state, "c1", |m| {
                    m.targets_done.insert(rod.clone());
                    m.gems_done.insert(tempest.clone());
                })
                .unwrap();
                w.state.set_gear(synced());
                synced().save(&char_dir(&w.data, "c1")).unwrap();
                w.state
                    .change_character_of("c1", |f| {
                        f.deaths = vec![DeathMark { level: 5, at: 1 }, DeathMark { level: 35, at: 2 }];
                        Ok(())
                    })
                    .unwrap();
                // B, not current: its folder alone.
                let b = char_dir(&w.data, "c2");
                let b_marks = Marks { targets_done: [first.clone(), rod.clone()].into(), ..Marks::default() };
                let mut stored = store::load_state(&b);
                stored.marks.insert("a.json".into(), b_marks.clone());
                store::save_state(&b, &stored).unwrap();
                synced().save(&b).unwrap();
                let mut file = load_character_file(&b);
                file.deaths = vec![DeathMark { level: 10, at: 1 }, DeathMark { level: 25, at: 2 }, DeathMark { level: 31, at: 3 }];
                save_character_file(&b, &file).unwrap();
                // C has no build.
                save_character_file(&char_dir(&w.data, "c3"), &CharacterFile::default()).unwrap();

                let (a, b_card) = (card(&w, "c1"), card(&w, "c2"));
                assert_eq!(numbers(&a), tabs(&w), "A's card is A's tabs");
                assert_eq!((a.roadmap, a.gems), (Some([1, 5]), Some([3, 3])), "the checked gem counts in both stages");
                assert!(a.gear_fit.is_some_and(|[fit, all]| fit > 0 && all == 9), "{:?}", a.gear_fit);
                let a_marks = w.state.selected_marks();
                assert_eq!((a.level, a.deaths_this_stage), (5, Some(1)), "levels 1–30: the death at 35 is another stage's");
                assert_eq!(a.next_target, target_name(&w, 5, &a_marks));
                assert!(a.next_target.is_some());
                assert_eq!(a.build_title.as_deref(), Some(PLAN_NAME));
                assert_eq!(a.art, class_art("Monk", None, GameData::bundled()));
                assert_eq!((a.name.as_deref(), a.archived, a.gear_method), (Some("번개몽크"), false, SyncSource::Code));
                assert_eq!((b_card.roadmap, b_card.gems, b_card.gear_fit), (Some([2, 5]), Some([1, 3]), a.gear_fit), "B's own checks and level");
                assert_eq!((b_card.level, b_card.deaths_this_stage), (7, Some(2)));
                assert_eq!(b_card.next_target, target_name(&w, 7, &b_marks));
                let c = card(&w, "c3");
                assert_eq!((c.build_title, c.roadmap, c.gems, c.gear_fit, c.deaths_this_stage, c.next_target), (None, None, None, None, None, None));

                w.switch("c2", NOW);
                assert_eq!(numbers(&b_card), tabs(&w), "B's card is B's tabs once B is current");
                let (a_after, b_after) = (card(&w, "c1"), card(&w, "c2"));
                assert_eq!(numbers(&a_after), numbers(&a), "A's numbers from its folder are the ones it had in memory");
                assert_eq!(numbers(&b_after), numbers(&b_card));
                assert_eq!((a_after.level, a_after.deaths_this_stage, a_after.next_target), (5, Some(1), a.next_target));
                assert_eq!((b_after.level, b_after.deaths_this_stage, b_after.next_target), (7, Some(2), b_card.next_target));
                let v = view(&w);
                assert_eq!(v.current.as_deref(), Some("c2"));
                assert_eq!(v.characters.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["c1", "c2", "c3"]);
            }

            /// Ledger P2: the picture's ascendancy comes from the confirmed PoB file only; a file asked about is not read.
            #[test]
            fn a_card_shows_the_ascendancy_of_a_confirmed_file_only() {
                let w = World::new(&[("번개몽크", "Monk", 44)]);
                let path = w.write("monk.xml", MONK_XML, T1);
                w.auto("c1").expect("a file is found");
                let base = class_art("Monk", None, GameData::bundled());
                assert!(base.is_some());
                assert_eq!(card(&w, "c1").art, base, "asked about, not read");
                confirm(&w.state, &w.gear, "c1", &path, 2000).unwrap();
                let art = card(&w, "c1").art;
                assert_eq!(art, class_art("Monk", Some("Acolyte of Chayula"), GameData::bundled()));
                assert_ne!(art, base);
            }

            /// Spec 6.5: [직접 적어서 등록] is the last way, only while '로그에서 본 이름' lists nothing.
            #[test]
            fn register_manual_is_refused_while_seen_names_exist() {
                let w = World::new(&[("번개몽크", "Monk", 20)]);
                w.state.roster.lock().unwrap().note_seen("얼음워리어", Some("Warrior"), Some(12), 100);
                assert_eq!(register_manual_in(&w.state, "TestChar", "Monk", 5, NOW, &[]), Err(seen_first().to_string()));
                assert_eq!(w.state.character_ids(), ["c1"]);
                assert_eq!(disk_ids(&w), ["c1"]);
                assert_eq!(register_seen(&w.state, "얼음워리어", NOW, &[]), Ok("c2".to_string()));
                assert!(view(&w).seen.is_empty());
                for (name, class, level) in [(" ", "Monk", 5), ("TestChar", " ", 5), ("TestChar", "Monk", 0), ("TestChar", "Monk", 101)] {
                    assert!(register_manual_in(&w.state, name, class, level, NOW, &[]).is_err(), "{name:?} {class:?} {level}");
                }
                assert_eq!(register_manual_in(&w.state, "얼음워리어", "Warrior", 5, NOW, &[]), Err(already_registered().to_string()));
                assert_eq!(register_manual_in(&w.state, " TestChar ", "Monk", 5, NOW, &[]), Ok("c3".to_string()));
                let c3 = disk(&w).characters.into_iter().find(|c| c.id == "c3").unwrap();
                assert_eq!((c3.name.as_deref(), c3.class.as_deref(), c3.level), (Some("TestChar"), Some("Monk"), 5));
                assert_eq!(disk(&w).current.as_deref(), Some("c1"), "registering never switches");
                assert_eq!(w.state.current_id(), "c1");
            }

            /// [+ 등록] takes the class and level the log showed, never switches, and looks for the character's PoB file.
            #[test]
            fn registering_a_seen_name_takes_the_logs_class_and_level_and_looks_for_its_pob_file() {
                let w = World::new(&[("번개몽크", "Monk", 20)]);
                w.state.roster.lock().unwrap().note_seen("TestChar", Some("Monk"), Some(44), 100);
                let path = w.write("monk.xml", MONK_XML, T1);
                assert_eq!(register_seen(&w.state, "Nobody", NOW, &scan(&w.pob)), Err(not_seen().to_string()));
                assert_eq!(register_seen(&w.state, "TestChar", NOW, &scan(&w.pob)), Ok("c2".to_string()));
                let c2 = disk(&w).characters.into_iter().find(|c| c.id == "c2").unwrap();
                assert_eq!((c2.name.as_deref(), c2.class.as_deref(), c2.level), (Some("TestChar"), Some("Monk"), 44));
                assert_eq!(w.link("c2"), Some(PobLink::found(path)), "asked about, not read");
                assert_eq!((w.state.current_id(), disk(&w).current.as_deref()), ("c1".to_string(), Some("c1")));
                assert_eq!(register_seen(&w.state, "TestChar", NOW, &[]), Ok("c2".to_string()), "registered already: its id");
                assert_eq!(w.state.character_ids(), ["c1", "c2"]);
            }

            /// Spec 6.4 #6: the first registration names a character with no name yet, and the progress follows the name.
            #[test]
            fn the_first_registration_names_an_unnamed_current_character_and_its_progress() {
                let w = World::new(&[("번개몽크", "Monk", 12)]);
                {
                    let mut roster = w.state.roster.lock().unwrap();
                    roster.characters[0].name = None;
                    roster.note_seen("TestChar", Some("Monk"), Some(13), 100);
                }
                w.state.tracking.lock().unwrap().progress.switch_character(None, 12, None);
                assert_eq!(register_seen(&w.state, "TestChar", NOW, &[]), Ok("c1".to_string()));
                let p = w.state.progress_for("c1");
                assert_eq!((p.character.as_deref(), p.level), (Some("TestChar"), 13));
                assert_eq!(disk(&w).characters[0].name.as_deref(), Some("TestChar"));
                assert_eq!(card(&w, "c1").name.as_deref(), Some("TestChar"));
                assert_eq!(w.state.character_ids(), ["c1"]);
            }

            #[test]
            fn hidden_names_and_the_switch_settings_are_saved() {
                let w = World::new(&[("번개몽크", "Monk", 20)]);
                w.state.roster.lock().unwrap().note_seen("TestChar", Some("Monk"), Some(5), 100);
                assert_eq!(view(&w).seen.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["TestChar"]);
                assert_eq!(hide_name_in(&w.state, "번개몽크", NOW), Err(hide_registered().to_string()));
                hide_name_in(&w.state, "TestChar", NOW).unwrap();
                let v = view(&w);
                assert_eq!((v.seen.len(), v.hidden_count), (0, 1));
                assert_eq!(disk(&w).hidden, ["TestChar"]);
                show_hidden_in(&w.state, NOW).unwrap();
                assert!(disk(&w).hidden.is_empty());
                assert_eq!(view(&w).hidden_count, 0);
                set_roster_flag(&w.state, NOW, |r| r.auto_switch = false).unwrap();
                set_roster_flag(&w.state, NOW, |r| r.toast_on_switch = false).unwrap();
                let (v, d) = (view(&w), disk(&w));
                assert_eq!((v.auto_switch, v.toast_on_switch, d.auto_switch, d.toast_on_switch), (false, false, false, false));
            }

            /// Spec 6.5: only an archived character can be deleted, never the current one; the roster is written
            /// without it first, then its folder goes to the Recycle Bin, else away.
            #[test]
            fn delete_is_refused_for_unarchived() {
                let w = World::new(&[("번개몽크", "Monk", 20), ("얼음워리어", "Monk", 30), ("TestChar", "Monk", 5)]);
                let (b, c) = (char_dir(&w.data, "c2"), char_dir(&w.data, "c3"));
                let unarchived = Err("보관한 캐릭터만 지울 수 있어요. 먼저 보관해 주세요.".to_string());
                assert_eq!(delete_in(&w.state, "c2", NOW, &never, &never, &|| {}), unarchived);
                assert_eq!(delete_in(&w.state, "c1", NOW, &never, &never, &|| {}), Err(delete_current().to_string()));
                assert_eq!(delete_in(&w.state, "c9", NOW, &never, &never, &|| {}), Err(unknown_character().to_string()));
                assert!(b.is_dir());
                assert_eq!(disk_ids(&w), ["c1", "c2", "c3"]);
                let current = Err("지금 하는 캐릭터는 보관할 수 없어요. 다른 캐릭터로 바꾼 뒤 보관해 주세요.".to_string());
                assert_eq!(archive_in(&w.state, "c1", NOW), current);
                assert_eq!(archive_in(&w.state, "c9", NOW), Err(unknown_character().to_string()));
                assert_eq!(unarchive_in(&w.state, "c9", NOW), Err(unknown_character().to_string()));
                archive_in(&w.state, "c2", NOW).unwrap();
                assert!(disk(&w).characters[1].archived && card(&w, "c2").archived);
                unarchive_in(&w.state, "c2", NOW).unwrap();
                assert!(!disk(&w).characters[1].archived);
                assert_eq!(delete_in(&w.state, "c2", NOW, &never, &never, &|| {}), unarchived);
                archive_in(&w.state, "c2", NOW).unwrap();
                // No Recycle Bin: deleted for good instead.
                delete_in(&w.state, "c2", NOW, &no_bin, &remove, &|| {}).unwrap();
                assert!(!b.exists());
                assert_eq!(disk_ids(&w), ["c1", "c3"]);
                assert_eq!(w.state.character_ids(), ["c1", "c3"]);
                // Neither works: off the list already, and said so.
                archive_in(&w.state, "c3", NOW).unwrap();
                let said = delete_in(&w.state, "c3", NOW, &no_bin, &in_use, &|| {}).unwrap_err();
                assert!(said.contains("목록에서는 뺐지만"), "{said}");
                assert!(c.is_dir());
                assert_eq!(disk_ids(&w), ["c1"]);
                assert_eq!(view(&w).characters.len(), 1);
            }

            /// A Recycle Bin call that reports success but leaves the folder is not taken at its word.
            #[test]
            fn a_folder_the_recycle_bin_left_is_deleted_for_good() {
                let w = World::new(&[("번개몽크", "Monk", 20), ("얼음워리어", "Monk", 30)]);
                archive_in(&w.state, "c2", NOW).unwrap();
                delete_in(&w.state, "c2", NOW, &|_| Ok(()), &remove, &|| {}).unwrap();
                assert!(!char_dir(&w.data, "c2").exists());
            }

            /// The roster is written without the character before its folder goes: when it cannot be written, both stay.
            #[test]
            fn a_delete_whose_roster_cannot_be_written_keeps_the_character_and_its_folder() {
                let w = World::new(&[("번개몽크", "Monk", 20), ("얼음워리어", "Monk", 30)]);
                archive_in(&w.state, "c2", NOW).unwrap();
                // characters.json cannot be written: a folder stands in its place.
                let roster_file = w.data.join("characters.json");
                std::fs::remove_file(&roster_file).unwrap();
                std::fs::create_dir_all(&roster_file).unwrap();
                assert!(delete_in(&w.state, "c2", NOW, &never, &never, &|| {}).is_err());
                assert_eq!(w.state.character_ids(), ["c1", "c2"]);
                assert!(char_dir(&w.data, "c2").is_dir());
            }

            /// `characters.json` cannot be written from here on: a folder stands in its place.
            fn block_roster(w: &World) {
                let roster_file = w.data.join("characters.json");
                std::fs::remove_file(&roster_file).unwrap();
                std::fs::create_dir_all(&roster_file).unwrap();
            }

            /// Fills character `id`'s folder with records of its own: gear, checks, deaths and a confirmed PoB file.
            fn lived_in(w: &World, id: &str) {
                let dir = char_dir(&w.data, id);
                synced().save(&dir).unwrap();
                let mut stored = store::load_state(&dir);
                stored.marks.insert("a.json".into(), Marks { gems_done: ["x".to_string()].into(), ..Marks::default() });
                store::save_state(&dir, &stored).unwrap();
                let path = w.write(&format!("{id}.xml"), MONK_XML, T1);
                let file = CharacterFile {
                    selected_build: Some("a.json".into()),
                    deaths: vec![DeathMark { level: 3, at: 1 }],
                    pob: Some(PobLink::chosen(path)),
                    ..CharacterFile::default()
                };
                save_character_file(&dir, &file).unwrap();
            }

            /// Fix round 1, Important 1: a deleted character's folder that stayed (both deletes failed, or it came back
            /// from the Recycle Bin) is never given to a new character: not its gear, checks, deaths or PoB file.
            #[test]
            fn a_new_character_never_inherits_a_deleted_characters_leftover_folder() {
                let w = World::new(&[("번개몽크", "Monk", 20), ("얼음워리어", "Monk", 30), ("TestChar", "Monk", 5)]);
                lived_in(&w, "c3");
                archive_in(&w.state, "c3", NOW).unwrap();
                assert!(delete_in(&w.state, "c3", NOW, &no_bin, &in_use, &|| {}).is_err());
                assert!(char_dir(&w.data, "c3").join("gear.json").is_file(), "the leftover stays");
                w.state.roster.lock().unwrap().note_seen("TestChar2", Some("Monk"), Some(8), 100);
                let id = register_seen(&w.state, "TestChar2", NOW, &[]).unwrap();
                assert_eq!(id, "c4", "c3 is never given again");
                let dir = char_dir(&w.data, &id);
                assert!(!dir.join("gear.json").exists() && !dir.join("state.json").exists());
                assert_eq!(load_character_file(&dir), CharacterFile::default());
                let c = card(&w, &id);
                assert_eq!((c.build_title, c.gear_fit, c.deaths_this_stage), (None, None, None));
                assert_eq!(w.link(&id), None);
            }

            /// A folder `c<N>` on disk that the roster does not list is some lost character's: register goes past it.
            #[test]
            fn register_goes_past_a_folder_the_roster_does_not_list() {
                let w = World::new(&[("번개몽크", "Monk", 20)]);
                lived_in(&w, "c2");
                w.state.roster.lock().unwrap().note_seen("TestChar", Some("Monk"), Some(8), 100);
                assert_eq!(register_seen(&w.state, "TestChar", NOW, &[]), Ok("c3".to_string()));
                assert_eq!(load_character_file(&char_dir(&w.data, "c3")), CharacterFile::default());
                assert!(char_dir(&w.data, "c2").join("gear.json").is_file(), "left alone");
                assert_eq!(disk(&w).last_number, 3);
            }

            /// Fix round 1: a roster rebuilt from folders has c1 (current) and c2 unnamed. The first name goes to c1, the
            /// current one; a later name gets a new folder and c2 stays unnamed (spec 6.4 #6).
            #[test]
            fn after_a_rebuilt_roster_only_the_current_character_takes_a_name() {
                let w = World::new(&[("번개몽크", "Monk", 20), ("얼음워리어", "Monk", 30)]);
                {
                    let mut roster = w.state.roster.lock().unwrap();
                    for c in &mut roster.characters {
                        c.name = None;
                    }
                    roster.note_seen("TestChar", Some("Monk"), Some(20), 100);
                    roster.note_seen("TestChar2", Some("Monk"), Some(8), 101);
                }
                assert_eq!(register_seen(&w.state, "TestChar", NOW, &[]), Ok("c1".to_string()));
                assert_eq!(register_seen(&w.state, "TestChar2", NOW, &[]), Ok("c3".to_string()));
                let names: Vec<_> = disk(&w).characters.into_iter().map(|c| (c.id, c.name)).collect();
                assert_eq!(
                    names,
                    [("c1".to_string(), Some("TestChar".to_string())), ("c2".to_string(), None), ("c3".to_string(), Some("TestChar2".to_string()))]
                );
            }

            /// Fix round 1, M3: a change whose roster cannot be written is not kept in memory either.
            #[test]
            fn a_change_whose_roster_cannot_be_written_is_not_kept() {
                let w = World::new(&[("번개몽크", "Monk", 20), ("얼음워리어", "Monk", 30)]);
                w.state.roster.lock().unwrap().note_seen("TestChar", Some("Monk"), Some(8), 100);
                let before = w.state.roster.lock().unwrap().clone();
                block_roster(&w);
                let unwritten = |out: Result<String, String>| out.is_err_and(|e| e.starts_with("캐릭터 목록을 저장하지 못했어요"));
                assert!(unwritten(register_seen(&w.state, "TestChar", NOW, &[])));
                assert!(hide_name_in(&w.state, "TestChar", NOW).is_err());
                assert!(archive_in(&w.state, "c2", NOW).is_err());
                assert!(set_roster_flag(&w.state, NOW, |r| r.auto_switch = false).is_err());
                assert_eq!(*w.state.roster.lock().unwrap(), before, "nothing changed in memory");
                let v = view(&w);
                assert_eq!((v.characters.len(), v.seen.len(), v.auto_switch), (2, 1, true));
                // [직접 적어서 등록] with no seen names left: refused by the failed write, not before it.
                w.state.roster.lock().unwrap().seen.clear();
                let before = w.state.roster.lock().unwrap().clone();
                assert!(unwritten(register_manual_in(&w.state, "TestChar2", "Monk", 5, NOW, &[])));
                assert_eq!(*w.state.roster.lock().unwrap(), before, "nothing changed in memory");
                assert_eq!(view(&w).characters.len(), 2);
            }

            /// Fix round 1, M5: only ids of the form `c<digits>` name a folder; a hand-edited record cannot point the
            /// delete at `characters\` or elsewhere.
            #[test]
            fn delete_refuses_an_id_that_is_not_c_digits() {
                let w = World::new(&[("번개몽크", "Monk", 20)]);
                for id in ["", "c", "c1x", "..", "c1/../.."] {
                    w.state.roster.lock().unwrap().characters.push(CharacterRecord { id: id.into(), archived: true, ..CharacterRecord::default() });
                    assert_eq!(delete_in(&w.state, id, NOW, &never, &never, &|| {}), Err(bad_id().to_string()), "{id:?}");
                }
                assert!(w.data.join("characters").join("c1").is_dir());
                assert_eq!(w.state.character_ids().len(), 6, "refused: nothing taken off the list");
            }

            /// Fix round 1, M9: the deleted character's chat and gear reminders are dropped inside the switch gate, once
            /// it is off the list; not for a refused delete.
            #[test]
            fn a_deleted_characters_memory_is_dropped_inside_the_gate() {
                let w = World::new(&[("번개몽크", "Monk", 20), ("얼음워리어", "Monk", 30)]);
                let gate_held = std::cell::Cell::new(None);
                let forget = || gate_held.set(Some(w.state.switch_gate.try_lock().is_err()));
                assert!(delete_in(&w.state, "c2", NOW, &never, &never, &forget).is_err(), "not archived");
                assert_eq!(gate_held.get(), None);
                archive_in(&w.state, "c2", NOW).unwrap();
                delete_in(&w.state, "c2", NOW, &no_bin, &remove, &forget).unwrap();
                assert_eq!(gate_held.get(), Some(true));
            }

            /// The path `SHFileOperationW` takes: wide, ending in two NULs.
            #[cfg(windows)]
            #[test]
            fn a_recycle_bin_path_ends_in_two_nuls() {
                let wide = double_nul(Path::new(r"C:\data\characters\c2"));
                assert_eq!(&wide[wide.len() - 2..], [0, 0]);
                assert_eq!(String::from_utf16(&wide[..wide.len() - 2]).unwrap(), r"C:\data\characters\c2");
            }

            /// Run by hand (`cargo test -- --ignored`): it puts a tempdir folder in this PC's Recycle Bin.
            #[test]
            #[ignore]
            fn the_recycle_bin_takes_a_folder() {
                let dir = tempfile::tempdir().unwrap();
                let folder = dir.path().join("c9");
                std::fs::create_dir_all(&folder).unwrap();
                std::fs::write(folder.join("state.json"), "{}").unwrap();
                to_recycle_bin(&folder).unwrap();
                assert!(!folder.exists());
            }

            fn old_world() -> World {
                let dir = tempfile::tempdir().unwrap();
                let (data, pob) = (dir.path().join("data"), dir.path().join("pob"));
                std::fs::create_dir_all(&data).unwrap();
                std::fs::create_dir_all(&pob).unwrap();
                std::fs::write(data.join("settings.json"), r#"{"selected_build":"a.json"}"#).unwrap();
                World::with(dir, data, pob, Records::OldLayout)
            }

            /// After a failed move nothing can be kept per character: every change to the list is refused, and the
            /// list shows the one character there is.
            #[test]
            fn an_old_layout_run_refuses_every_roster_change_and_lists_its_one_character() {
                let w = old_world();
                w.state.tracking.lock().unwrap().progress.switch_character(Some("TestChar".into()), 30, None);
                w.state.roster.lock().unwrap().note_seen("얼음워리어", Some("Warrior"), Some(12), 100);
                let refused = Err(old_layout_roster().to_string());
                assert_eq!(register_seen(&w.state, "얼음워리어", NOW, &[]).map(drop), refused);
                assert_eq!(register_manual_in(&w.state, "TestChar", "Monk", 5, NOW, &[]).map(drop), refused);
                assert_eq!(hide_name_in(&w.state, "얼음워리어", NOW), refused);
                assert_eq!(show_hidden_in(&w.state, NOW), refused);
                assert_eq!(archive_in(&w.state, "c1", NOW), refused);
                assert_eq!(unarchive_in(&w.state, "c1", NOW), refused);
                assert_eq!(delete_in(&w.state, "c1", NOW, &never, &never, &|| {}), refused);
                assert_eq!(set_roster_flag(&w.state, NOW, |r| r.auto_switch = false), refused);
                let parts = Parts { state: &w.state, gear: &w.gear };
                assert_eq!(switch(&parts, "c1", SwitchWhy::Manual, NOW).map(drop), Err(crate::switch::old_layout_switch().to_string()));
                let v = view(&w);
                assert_eq!(v.current.as_deref(), Some("c1"));
                let [c] = v.characters.as_slice() else { panic!("one card: {:?}", v.characters) };
                assert_eq!((c.id.as_str(), c.name.as_deref(), c.level, c.archived), ("c1", Some("TestChar"), 30, false));
                assert_eq!(c.build_title.as_deref(), Some(PLAN_NAME));
                assert!(c.roadmap.is_some() && c.gems.is_some());
                assert!(!w.data.join("characters").exists() && !w.data.join("characters.json").exists());
            }

            /// An unreadable `characters.json` is never written this run: the list cannot change, a switch still happens
            /// in memory.
            #[test]
            fn a_read_only_roster_refuses_changes_but_still_switches() {
                let w = World::new(&[("번개몽크", "Monk", 20), ("얼음워리어", "Monk", 30)]);
                let roster = w.state.roster.lock().unwrap().clone();
                let state = AppState::new(w.data.clone(), None, Records::Characters { roster, read_only: true });
                state.builds.lock().unwrap().scan(&w.data.join("builds"), GameData::bundled());
                let gear = Gear::default();
                state.roster.lock().unwrap().note_seen("TestChar", Some("Monk"), Some(5), 100);
                let before = std::fs::read_to_string(w.data.join("characters.json")).unwrap();
                let refused = Err(read_only_roster().to_string());
                assert_eq!(register_seen(&state, "TestChar", NOW, &[]).map(drop), refused);
                assert_eq!(register_manual_in(&state, "얼음워리어2", "Monk", 5, NOW, &[]).map(drop), refused);
                assert_eq!(hide_name_in(&state, "TestChar", NOW), refused);
                assert_eq!(show_hidden_in(&state, NOW), refused);
                assert_eq!(archive_in(&state, "c2", NOW), refused);
                assert_eq!(unarchive_in(&state, "c2", NOW), refused);
                assert_eq!(delete_in(&state, "c2", NOW, &never, &never, &|| {}), refused);
                assert_eq!(set_roster_flag(&state, NOW, |r| r.toast_on_switch = false), refused);
                switch(&Parts { state: &state, gear: &gear }, "c2", SwitchWhy::Manual, NOW).unwrap().expect("switched");
                assert_eq!(state.current_id(), "c2");
                assert_eq!(roster_view(&state).current.as_deref(), Some("c2"));
                assert_eq!(std::fs::read_to_string(w.data.join("characters.json")).unwrap(), before, "never written");
            }
        }
    }
}
