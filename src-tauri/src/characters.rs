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
const OLD_FILES: [&str; 2] = ["state.json", "gear.json"];
const OLD_HISTORY: &str = "history";

/// `data_dir/characters/<id>`.
pub fn char_dir(data_dir: &Path, id: &str) -> PathBuf {
    data_dir.join("characters").join(id)
}

/// `None` when the file is missing or does not read.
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

/// The roster to start with. Runs the move when `characters.json` is missing, reading the log for the
/// character's name when settings have none. Once the move has committed, the old `character` and
/// `selected_build` keys leave `settings.json`.
pub fn prepare(data_dir: &Path) -> io::Result<Roster> {
    let mut settings = store::load_settings(data_dir);
    let restored = if data_dir.join(ROSTER_FILE).exists() || !settings.log_path.is_file() {
        None
    } else {
        restore(&settings.log_path, RESTORE_BYTES).ok()
    };
    let roster = migrate(data_dir, &settings, restored.as_ref())?;
    if settings.character.is_some() || settings.selected_build.is_some() {
        settings.character = None;
        settings.selected_build = None;
        if let Err(e) = store::save_settings(data_dir, &settings) {
            eprintln!("설정에서 옛 캐릭터 항목을 지우지 못했어요(다음에 켤 때 다시 해요): {e}");
        }
    }
    Ok(roster)
}

fn has_old_files(data_dir: &Path) -> bool {
    OLD_FILES.iter().any(|n| data_dir.join(n).is_file()) || data_dir.join(OLD_HISTORY).is_dir()
}

/// Moves the old records into `characters/c1/` (spec 6.8). Copies, writes `characters.json` as the end mark,
/// and only then deletes the old files; a delete that fails is left for the next start. With `characters.json`
/// already there it only deletes leftovers. A lost or unreadable `characters.json` is rebuilt from the folders.
pub fn migrate(data_dir: &Path, legacy: &Settings, restored: Option<&Restored>) -> io::Result<Roster> {
    migrate_with(data_dir, legacy, restored, remove_old_files)
}

fn migrate_with(
    data_dir: &Path,
    legacy: &Settings,
    restored: Option<&Restored>,
    remove_old: impl Fn(&Path) -> io::Result<()>,
) -> io::Result<Roster> {
    let leftovers = |data_dir: &Path| {
        if let Err(e) = remove_old(data_dir) {
            eprintln!("옮기고 남은 옛 기록 파일을 지우지 못했어요(다음에 켤 때 다시 지워요): {e}");
        }
    };
    let roster_path = data_dir.join(ROSTER_FILE);
    if roster_path.exists() {
        if let Some(roster) = load_roster(data_dir) {
            leftovers(data_dir);
            return Ok(roster);
        }
        // Never overwritten: kept aside, and the roster is rebuilt from the character folders.
        let aside = free_name(data_dir, "characters.json.broken");
        std::fs::rename(&roster_path, &aside)?;
        eprintln!("characters.json을 읽지 못해 {}로 옮겨 두었어요.", aside.display());
    }
    if !has_old_files(data_dir) {
        if let Some(roster) = rebuild_from_folders(data_dir) {
            save_roster(data_dir, &roster)?;
            return Ok(roster);
        }
    }
    let dir = char_dir(data_dir, FIRST);
    // A run that stopped before `characters.json` left a partial folder; the old files are the truth.
    if has_old_files(data_dir) && dir.exists() {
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
    save_character_file(&dir, &CharacterFile { selected_build: legacy.selected_build.clone(), ..CharacterFile::default() })?;
    let roster = first_roster(legacy, restored);
    save_roster(data_dir, &roster)?;
    leftovers(data_dir);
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

fn remove_old_files(data_dir: &Path) -> io::Result<()> {
    for name in OLD_FILES {
        match std::fs::remove_file(data_dir.join(name)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    match std::fs::remove_dir_all(data_dir.join(OLD_HISTORY)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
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
        let roster = prepare(dir.path()).unwrap();
        assert_eq!(roster.current.as_deref(), Some("c1"));
        assert_eq!(prepare(dir.path()).unwrap(), roster);
    }


    fn failing_remover(_: &Path) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "in use"))
    }

    #[test]
    fn a_failed_delete_after_the_commit_point_keeps_the_roster_and_c1() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), r#"{"character":"A"}"#);
        let roster = migrate_with(dir.path(), &legacy(dir.path()), None, failing_remover).unwrap();
        assert_eq!(roster.current.as_deref(), Some("c1"));
        assert!(char_dir(dir.path(), "c1").join("state.json").is_file());
        assert!(dir.path().join("state.json").exists(), "the old file is left for the next start");
        // Next start: roster exists, the delete fails again, still the roster.
        let again = migrate_with(dir.path(), &legacy(dir.path()), None, failing_remover).unwrap();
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
    fn old_files_win_over_an_existing_c1_when_the_roster_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        old_layout(dir.path(), "{}");
        std::fs::create_dir_all(char_dir(dir.path(), "c1")).unwrap();
        std::fs::write(char_dir(dir.path(), "c1").join("state.json"), "stale").unwrap();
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
        prepare(dir.path()).unwrap();
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.path().join("settings.json")).unwrap()).unwrap();
        assert!(json.get("character").is_none() && json.get("selected_build").is_none(), "{json}");
        assert_eq!(load_character_file(&char_dir(dir.path(), "c1")).selected_build.as_deref(), Some("b.json"));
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
