//! Per-character storage: `characters.json` and `characters/<id>/` (spec 6.1, 6.2), and the one-time move of the
//! old single-character records into the first character (spec 6.8).

use crate::store::{self, CharacterFile, Settings};
use coach_core::log::{restore, Restored, RESTORE_BYTES};
use coach_core::progress::act_of;
use coach_core::roster::{CharacterRecord, Roster};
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
}
