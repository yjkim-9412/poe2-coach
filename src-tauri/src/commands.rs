//! What the app's pages can ask for (Tauri commands) and the state behind it.

use crate::paths::{self, FoundPaths};
use coach_core::Lang;
use crate::hotkeys::EvalModeNow;
use crate::characters::{self, Records, FIRST};
use crate::passives::Tracker;
use crate::store::{self, CharacterFile, ItemEvalMode, Settings, State as Stored, TreeFailure};
use crate::switch::{RosterWrites, Startup};
use crate::watch::{BuildEntry, Catalog};
use coach_core::buildfile::{build_planner_dir, export_guide, to_build_file, GuideExport};
use coach_core::gear::{GearSettings, GearStore};
use coach_core::plan::ResolvedPlan;
use coach_core::gamedata::GameData;
use coach_core::progress::{current_stage, ActKey, Marks, Progress};
use coach_core::roster::{CharacterRecord, Roster};
use coach_core::roadmap::{character_tree, roadmap, CharacterTree, Roadmap};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// Where the player is, as the log shows it.
#[derive(Default)]
pub struct Tracking {
    /// `None` while no log file is found.
    pub log_path: Option<PathBuf>,
    /// The id of the character `progress` belongs to. It changes with the progress, in the same guard.
    pub id: String,
    pub progress: Progress,
    /// Passive allocations the log shows, per character name.
    pub passives: Tracker,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarksView {
    #[serde(flatten)]
    pub(crate) progress: crate::passives::View,
    pub gem_sync: crate::gem_sync::Status,
}

/// Said when what is changed is no longer the current character's: a switch came in between.
pub(crate) fn switching() -> &'static str {
    tr!("캐릭터가 바뀌는 중이었어요. 다시 해 주세요.", "A character switch was in progress. Please try again.")
}

/// Refuses with [`switching`] when the character a page asked for (`asked`) is not the one in place (`held`).
pub(crate) fn same_character(held: &str, asked: &str) -> Result<(), String> {
    if held == asked {
        Ok(())
    } else {
        Err(switching().into())
    }
}

/// The current character's records and gear in memory, with its id and the folder they belong to. They are kept
/// under one lock, so a writer always saves data into the folder it came from, even while a switch is going on
/// (spec 6.3).
#[derive(Debug, Clone)]
pub struct Slot {
    /// Keys what is kept per character in memory (chat, gear reminders).
    pub id: String,
    /// `state.json`, `gear.json`, `character.json`, `history/`; `data_dir` itself after a failed move.
    pub dir: PathBuf,
    /// `character.json`.
    pub character: CharacterFile,
    /// `state.json`.
    pub stored: Stored,
    /// `gear.json`.
    pub gear: GearStore,
}

impl Slot {
    /// Character `id`'s records and gear in `dir`. Reads files only: no lock is taken.
    pub fn read(id: &str, dir: PathBuf) -> Slot {
        Slot {
            id: id.to_string(),
            character: characters::load_character_file(&dir),
            stored: store::load_state(&dir),
            gear: GearStore::load(&dir),
            dir,
        }
    }

    /// Where a question asked now comes from.
    pub fn origin(&self) -> Origin {
        Origin { id: self.id.clone(), dir: self.dir.clone(), build: self.character.selected_build.clone() }
    }
}

/// Where a question comes from: the character's id, folder and selected build when it was asked. Its answer is kept
/// there even if the player switches before it comes.
#[derive(Debug, Clone)]
pub struct Origin {
    pub id: String,
    pub dir: PathBuf,
    pub build: Option<String>,
}

impl Origin {
    /// The plan of the build selected when the question was asked, with its file name: when it is in the folder and
    /// has no errors.
    pub fn plan(&self, state: &AppState) -> Option<(String, Arc<ResolvedPlan>)> {
        self.build.clone().and_then(|b| state.plan_of(b))
    }

    /// The character's level and place: the log's while the progress is its, else its record's.
    pub fn progress(&self, state: &AppState) -> Progress {
        state.progress_for(&self.id)
    }
}

/// `switch_gate`, held (the lock rule, [`AppState`]): what needs it takes one.
pub(crate) struct Gate<'a> {
    _held: MutexGuard<'a, ()>,
}

/// Each lock is held briefly and never while taking another. The one exception is `switch_gate`: a switch takes it
/// first, with no other lock held, and keeps it to its end while it takes the others one at a time, so two switches
/// never interleave. A command that writes into a character's folder that may not be current (a PoB file confirmed
/// or chosen on another character's card, a found file linked to it, a deleted character's folder) takes it the same
/// way, first and with no other lock held, for that write only: a switch never loads that folder half-written, and
/// whether the character is current cannot change during the write. So do archiving (the current character cannot
/// be archived), registering (a first name for the current character goes to its progress) and a restore of the
/// log's end (the progress it builds stays with the character it was built for). Whoever holds it never waits for it
/// again, so it cannot deadlock.
pub struct AppState {
    /// Shared by all characters: settings, AI accounts. The character's own records are in `char_dir()`.
    pub data_dir: PathBuf,
    /// The agent folder's `builds`; `None` without a user folder.
    pub builds_dir: Option<PathBuf>,
    pub settings: Mutex<Settings>,
    pub roster: Mutex<Roster>,
    /// The old files in `data_dir` are the records (the move failed), not a character folder.
    old_layout: bool,
    /// `characters.json` could not be read this run: the roster is never written.
    roster_read_only: bool,
    /// The current character's records and gear with their folder.
    pub slot: Mutex<Slot>,
    /// Gems confirmed by a sync, per owner (log, character, build): kept in `data_dir`.
    pub gem_cache: Mutex<crate::gem_sync::Cache>,
    pub builds: Mutex<Catalog>,
    pub tracking: Mutex<Tracking>,
    /// Deferred roster writes (spec 6.3: at most once a minute).
    pub roster_writes: Mutex<RosterWrites>,
    /// Held by a switch from its start to its end (see the lock rule above).
    pub switch_gate: Mutex<()>,
    /// The start-up line or switch (spec 6.4), kept until the companion window reads it: it may be sent before the
    /// window listens.
    pub startup: Mutex<Startup>,
}

impl AppState {
    pub(crate) fn write_agent_files(&self) -> Result<(), String> {
        let Some(dir) = self.builds_dir.as_deref().and_then(std::path::Path::parent) else { return Ok(()) };
        std::env::current_exe()
            .and_then(|exe| coach_core::agents::write_agent_files(dir, &exe.with_file_name("poe2-coach-cli.exe")))
            .map_err(|e| tr_format!("에이전트 안내 파일을 생성하지 못했어요({}): {e}", "Failed to generate agent instruction files ({}): {e}", dir.display()))
    }

    // The catalog caches by file timestamp. Discard those entries on a locale
    // change, including errors for invalid JSON (normally retried by the watcher).
    fn reload_builds(&self) {
        let Some(dir) = &self.builds_dir else { return };
        let mut builds = self.builds.lock().unwrap();
        *builds = Catalog::default();
        let data = GameData::bundled();
        if builds.scan(dir, data).retry {
            builds.scan(dir, data);
        }
    }

    #[cfg(test)]
    pub fn new(data_dir: PathBuf, builds_dir: Option<PathBuf>, records: Records) -> Self {
        let settings = store::load_settings(&data_dir);
        Self::from_settings(data_dir, builds_dir, records, settings)
    }

    pub fn from_settings(data_dir: PathBuf, builds_dir: Option<PathBuf>, records: Records, settings: Settings) -> Self {
        let (roster, old_layout, roster_read_only) = match records {
            Records::Characters { roster, read_only } => (roster, false, read_only),
            Records::OldLayout => (Roster::default(), true, false),
        };
        let id = roster.current.clone().filter(|_| !old_layout).unwrap_or_else(|| FIRST.to_string());
        let dir = if old_layout { data_dir.clone() } else { characters::char_dir(&data_dir, &id) };
        let mut slot = Slot::read(&id, dir);
        if old_layout && !slot.dir.join("character.json").is_file() {
            slot.character = CharacterFile { selected_build: settings.selected_build.clone(), ..CharacterFile::default() };
        }
        AppState {
            settings: Mutex::new(settings),
            slot: Mutex::new(slot),
            roster: Mutex::new(roster),
            old_layout,
            roster_read_only,
            gem_cache: Mutex::new(crate::gem_sync::Cache::load(&data_dir)),
            builds: Mutex::new(Catalog::default()),
            tracking: Mutex::new(Tracking { id: id.clone(), ..Tracking::default() }),
            roster_writes: Mutex::new(RosterWrites::default()),
            switch_gate: Mutex::new(()),
            startup: Mutex::new(Startup::default()),
            data_dir,
            builds_dir,
        }
    }

    /// Where the current character's records are: `state.json`, `gear.json`, `character.json`, `history/`.
    /// After a failed move it is `data_dir` itself.
    pub fn char_dir(&self) -> PathBuf {
        self.slot.lock().unwrap().dir.clone()
    }

    /// The move to character folders failed this run: no switching, no registering, no `characters/` folder.
    pub fn old_layout(&self) -> bool {
        self.old_layout
    }

    /// Takes `switch_gate`, first and with no other lock held (the lock rule above).
    pub(crate) fn gate(&self) -> Gate<'_> {
        Gate { _held: self.switch_gate.lock().unwrap() }
    }

    /// The current character's id, which keys what is kept per character in memory (chat, gear reminders).
    pub fn current_id(&self) -> String {
        self.slot.lock().unwrap().id.clone()
    }

    /// The current character's id, folder and selected build, read together when a question is asked.
    pub fn origin(&self) -> Origin {
        self.slot.lock().unwrap().origin()
    }

    /// The current character's id with its gear's sync settings, read together: a sync chosen by these settings goes
    /// only into that character's gear.
    pub(crate) fn gear_settings(&self) -> (String, GearSettings) {
        let slot = self.slot.lock().unwrap();
        (slot.id.clone(), slot.gear.settings.clone())
    }

    /// Character `id`'s gear sync settings while it is the current character; refused once another is in place.
    pub(crate) fn gear_settings_of(&self, id: &str) -> Result<GearSettings, String> {
        let (held, settings) = self.gear_settings();
        same_character(&held, id)?;
        Ok(settings)
    }

    /// What `read` takes from character `id`'s gear, while `id` is the current character.
    pub(crate) fn gear_of<R>(&self, id: &str, read: impl FnOnce(&GearStore) -> R) -> Option<R> {
        let slot = self.slot.lock().unwrap();
        (slot.id == id).then(|| read(&slot.gear))
    }

    /// Changes character `id`'s gear in place under one lock, `change` saving it into the folder it is given; refused
    /// when `id` is not the current character.
    pub(crate) fn change_gear_of<R>(&self, id: &str, change: impl FnOnce(&Path, &mut GearStore) -> Result<R, String>) -> Result<R, String> {
        let mut slot = self.slot.lock().unwrap();
        let Slot { id: held, dir, gear, .. } = &mut *slot;
        same_character(held, id)?;
        change(dir, gear)
    }

    /// Changes character `id`'s gear sync settings in place and saves them into its folder, under one lock: refused
    /// when `id` is not the current character. Nothing changes when they cannot be saved. What `change` gives.
    pub(crate) fn change_gear_settings<R>(&self, id: &str, change: impl FnOnce(&mut GearSettings) -> R) -> Result<R, String> {
        self.change_gear_of(id, |dir, gear| {
            let mut next = gear.clone();
            let out = change(&mut next.settings);
            next.save(dir).map_err(|e| tr_format!("장비 동기화 설정을 저장하지 못했어요: {e}", "Could not save gear sync settings: {e}"))?;
            *gear = next;
            Ok(out)
        })
    }

    #[cfg(test)]
    pub(crate) fn gear_now(&self) -> GearStore {
        self.slot.lock().unwrap().gear.clone()
    }

    #[cfg(test)]
    pub(crate) fn set_gear(&self, gear: GearStore) {
        self.slot.lock().unwrap().gear = gear;
    }

    /// The progress, when it is character `id`'s: its owner is read in the same guard.
    pub fn progress_if(&self, id: &str) -> Option<Progress> {
        let t = self.tracking.lock().unwrap();
        (t.id == id).then(|| t.progress.clone())
    }

    /// Character `id`'s progress: the log's while the progress is that character's, else its record's level, act and
    /// area.
    pub fn progress_for(&self, id: &str) -> Progress {
        if let Some(p) = self.progress_if(id) {
            return p;
        }
        let record = self.roster.lock().unwrap().by_id(id).cloned().unwrap_or_default();
        let mut p = Progress::default();
        from_record(&mut p, record);
        p
    }

    /// Whether character `id` exists: registered, or in an old-layout run the one character there is.
    pub(crate) fn has_character(&self, id: &str) -> bool {
        if self.old_layout {
            return self.current_id() == id;
        }
        self.roster.lock().unwrap().by_id(id).is_some()
    }

    /// Character `id`'s record; in an old-layout run, an empty one for its one character.
    pub(crate) fn record(&self, id: &str) -> Option<CharacterRecord> {
        if self.old_layout {
            return (self.current_id() == id).then(|| CharacterRecord { id: id.to_string(), ..CharacterRecord::default() });
        }
        self.roster.lock().unwrap().by_id(id).cloned()
    }

    /// The ids of every character, the current one too.
    pub(crate) fn character_ids(&self) -> Vec<String> {
        if self.old_layout {
            return vec![self.current_id()];
        }
        self.roster.lock().unwrap().characters.iter().map(|c| c.id.clone()).collect()
    }

    /// Puts another character's records in place and gives back the ones that were.
    pub(crate) fn take_slot(&self, slot: Slot) -> Slot {
        std::mem::replace(&mut *self.slot.lock().unwrap(), slot)
    }

    /// Changes character `id`'s `character.json` in place and saves it, under one lock, when `id` is the current
    /// character; refused otherwise. Nothing changes when `change` refuses or the file cannot be saved.
    pub(crate) fn change_character_of<R>(&self, id: &str, change: impl FnOnce(&mut CharacterFile) -> Result<R, String>) -> Result<R, String> {
        let mut slot = self.slot.lock().unwrap();
        same_character(&slot.id, id)?;
        let mut next = slot.character.clone();
        let out = change(&mut next)?;
        if next != slot.character {
            characters::save_character_file(&slot.dir, &next).map_err(|e| tr_format!("캐릭터 기록을 저장하지 못했어요: {e}", "Could not save character records: {e}"))?;
            slot.character = next;
        }
        Ok(out)
    }

    /// The folders whose saved AI reviews count (spec 6.2): the current character's first, then every other
    /// character's, archived ones too (their records stay). An old-layout run has its data folder only.
    pub fn review_dirs(&self) -> Vec<PathBuf> {
        let (id, dir) = {
            let slot = self.slot.lock().unwrap();
            (slot.id.clone(), slot.dir.clone())
        };
        let others: Vec<String> = self.roster.lock().unwrap().characters.iter().filter(|c| c.id != id).map(|c| c.id.clone()).collect();
        std::iter::once(dir).chain(others.iter().map(|o| characters::char_dir(&self.data_dir, o))).collect()
    }

    /// The newest saved AI review for the question `key`: the same item asked under the same build rules counts
    /// whichever character asked it, since the key already holds the build and the stage (spec 6.2). The current
    /// character's own records are looked at first.
    pub fn saved_review(&self, key: &str) -> Option<serde_json::Value> {
        self.review_dirs().iter().find_map(|dir| store::find_item_eval(dir, key))
    }

    /// Saves the roster; does nothing while it is read-only or the records are the old layout. The file is written
    /// under the roster's lock, so of two writers the later state is always the one left.
    pub fn save_roster(&self) -> Result<(), String> {
        if self.roster_read_only || self.old_layout {
            return Ok(());
        }
        let roster = self.roster.lock().unwrap();
        characters::save_roster(&self.data_dir, &roster).map_err(|e| tr_format!("캐릭터 목록을 저장하지 못했어요: {e}", "Could not save character roster: {e}"))
    }

    /// Changes the roster and writes it, both under the roster's lock: the change is kept only once written, with every
    /// change waiting. Refused in an old-layout run and while the roster is read-only (it is never written then; a
    /// switch still happens, in memory).
    pub fn change_roster<R>(&self, change: impl FnOnce(&mut Roster) -> Result<R, String>) -> Result<R, String> {
        if self.old_layout {
            return Err(characters::old_layout_roster().into());
        }
        if self.roster_read_only {
            return Err(characters::read_only_roster().into());
        }
        let mut roster = self.roster.lock().unwrap();
        let mut next = roster.clone();
        let out = change(&mut next)?;
        characters::save_roster(&self.data_dir, &next).map_err(|e| tr_format!("캐릭터 목록을 저장하지 못했어요: {e}", "Could not save character roster: {e}"))?;
        *roster = next;
        Ok(out)
    }

    /// The selected build's file name and plan, when it is in the folder and has no errors.
    pub fn selected_plan(&self) -> Option<(String, Arc<ResolvedPlan>)> {
        let file = self.slot.lock().unwrap().character.selected_build.clone()?;
        self.plan_of(file)
    }

    /// Build file `file` with its plan, when it is in the folder and has no errors.
    pub fn plan_of(&self, file: String) -> Option<(String, Arc<ResolvedPlan>)> {
        let plan = self.builds.lock().unwrap().resolved(&file)?;
        Some((file, plan))
    }

    pub fn selected_marks(&self) -> Marks {
        self.marks_view().progress.marks
    }

    /// The selected build's checks with what the log and the last sync show: passives allocated since the tree was
    /// kept, gems confirmed by the PoB code.
    pub(crate) fn marks_view(&self) -> MarksView {
        let (file, marks, base) = {
            let slot = self.slot.lock().unwrap();
            let Some(file) = slot.character.selected_build.clone() else { return MarksView::default() };
            let marks = slot.stored.marks.get(&file).cloned().unwrap_or_default();
            let base = slot.stored.passive_bases.get(&file).cloned();
            (file, marks, base)
        };
        let plan = self.builds.lock().unwrap().resolved(&file);
        let class = plan.as_ref().and_then(|p| GameData::bundled().ascendancy(&p.ascendancy_id));
        let t = self.tracking.lock().unwrap();
        let mut view = t.passives.view(marks, base.as_ref(), t.progress.character.as_deref(), class.map_or("", |c| &c.class));
        view.passive.watching &= t.log_path.is_some();
        let key = t.log_path.as_ref().zip(t.progress.character.as_ref())
            .map(|(path, name)| crate::gear::owner_key(path, name, &file));
        drop(t);
        let gem_sync = key.filter(|_| plan.is_some()).map(|key| {
            self.gem_cache.lock().unwrap().apply(&key, &mut view.marks)
        }).unwrap_or_default();
        MarksView { progress: view, gem_sync }
    }

    /// How far the selected build has come, by the checks, the pasted tree and the level the log shows: what the
    /// roadmap tab and the build guide show.
    pub fn roadmap_now(&self) -> Option<Roadmap> {
        let (_, plan) = self.selected_plan()?;
        let level = self.tracking.lock().unwrap().progress.level;
        Some(roadmap(&plan, &self.selected_marks(), level))
    }

    pub fn progress_view(&self) -> ProgressView {
        let plan = self.selected_plan();
        let t = self.tracking.lock().unwrap();
        ProgressView {
            id: t.id.clone(),
            log_path: t.log_path.as_ref().map(|p| p.display().to_string()),
            character: t.progress.character.clone(),
            level: t.progress.level,
            area_id: t.progress.area_id.clone(),
            act: t.progress.act,
            stage: plan.and_then(|(_, p)| current_stage(&p, t.progress.level)),
        }
    }

    /// Changes the settings and saves them; they become current only once saved.
    pub fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
        let mut current = self.settings.lock().unwrap();
        let mut s = current.clone();
        change(&mut s);
        store::save_settings(&self.data_dir, &s).map_err(|e| tr_format!("설정을 저장하지 못했어요: {e}", "Could not save settings: {e}"))?;
        *current = s;
        Ok(())
    }
}

/// The progress at `record`'s saved name, level, act and area: where a character the log is not following is.
pub(crate) fn from_record(progress: &mut Progress, record: CharacterRecord) {
    progress.switch_character(record.name, record.level, record.act);
    progress.act = record.act;
    progress.area_id = record.area_id;
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressView {
    /// The character the progress belongs to: what a page that changes it (the level) passes back.
    pub id: String,
    /// `None` while no log file is found.
    pub log_path: Option<String>,
    pub character: Option<String>,
    /// 0 while unknown.
    pub level: u8,
    pub area_id: Option<String>,
    pub act: Option<ActKey>,
    /// Index of the selected build's stage for the level.
    pub stage: Option<usize>,
}

pub fn emit_progress(app: &AppHandle) {
    let view = app.state::<AppState>().progress_view();
    let _ = app.emit("progress-changed", view);
}

#[tauri::command]
pub fn list_builds(state: State<'_, AppState>) -> Vec<BuildEntry> {
    state.builds.lock().unwrap().entries()
}

/// Picks build `file` for character `id`: the build tabs of that character, or its row in settings › 캐릭터. It goes
/// into that character's records only, whichever character is current by then (see
/// [`characters::select_build_in`]).
#[tauri::command]
pub fn select_build(app: AppHandle, state: State<'_, AppState>, id: String, file: String) -> Result<(), String> {
    if characters::select_build_in(&state, &id, &file)? {
        crate::gear::clear_comparison(&app);
        // The new build takes the tree of the character's confirmed PoB file, unless it has a newer one; the sync line
        // says when it does not fit the new build.
        if characters::tree_from_link(&state) {
            let _ = app.emit("builds-changed", ());
        }
        crate::gear::emit_changed(&app);
        emit_progress(&app);
    }
    let _ = app.emit("characters-changed", ());
    Ok(())
}

/// The current character's id: what the pages pass back with a write, so one rendered before a switch is refused.
#[tauri::command]
pub fn current_character(state: State<'_, AppState>) -> String {
    state.current_id()
}

/// The current character's selected build file name.
#[tauri::command]
pub fn get_selected_build(state: State<'_, AppState>) -> Option<String> {
    state.slot.lock().unwrap().character.selected_build.clone()
}

#[tauri::command]
pub fn get_plan(state: State<'_, AppState>) -> Option<ResolvedPlan> {
    state.selected_plan().map(|(_, p)| ResolvedPlan::clone(&p))
}

/// Returns the actual Build Planner path and whether we used a separate copy.
#[tauri::command]
pub fn send_to_game(state: State<'_, AppState>) -> Result<GuideExport, String> {
    let (_, plan) = state.selected_plan().ok_or(tr!("오류 없는 빌드를 먼저 골라 주세요.", "Select a valid build with no errors first."))?;
    let dir = build_planner_dir()
        .ok_or(tr!("게임 폴더(문서\\My Games\\Path of Exile 2)를 찾지 못했어요. 게임을 한 번 켠 뒤 다시 해 보세요.", "Could not find the game folder (Documents\\My Games\\Path of Exile 2). Launch the game once and try again."))?;
    export_guide(&dir, to_build_file(&plan)).map_err(|e| e.to_string())
}

/// What is found on this PC now (spec 6.6): the stored log while it exists, else the game window's or the install
/// folders'. Reads only; nothing is written to the settings. Off the main thread: the registry and the install
/// folders may take a while, and no event-driven state waits on the answer.
#[tauri::command]
pub async fn found_paths(app: AppHandle) -> Result<FoundPaths, String> {
    characters::blocking(app, |app| {
        let state = app.state::<AppState>();
        let stored = state.settings.lock().unwrap().log_path.clone();
        let log = paths::pick_log(&stored, paths::log_by_game_window, paths::log_in_installs);
        Ok(paths::found_folders(log, state.builds_dir.as_deref()))
    })
    .await
}

/// [직접 고르기] on the game log in settings › 캐릭터: the system's open-file dialog; the picked file becomes the
/// log to follow (the log reader moves to it). Its path comes back, shown in the app only; `None` when the dialog is
/// closed.
#[tauri::command]
pub async fn choose_log_file(app: AppHandle) -> Result<Option<String>, String> {
    let dialog = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        dialog.dialog().file().set_title(tr!("게임 로그 파일 (Client.txt 또는 KakaoClient.txt)", "Select Game Log File (Client.txt or KakaoClient.txt)")).add_filter(tr!("게임 로그", "Game Log"), &["txt"]).blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    app.state::<AppState>().update_settings(|s| s.log_path = path.clone())?;
    Ok(Some(path.display().to_string()))
}

/// [다시 찾기]: looks again at the game window and the install folders, ignoring the stored path, which stays
/// as it is unless nothing is found. The caller shows the result; the player's choice is never overwritten here.
#[tauri::command]
pub async fn refind_log(app: AppHandle) -> Result<FoundPaths, String> {
    characters::blocking(app, |app| {
        let state = app.state::<AppState>();
        let stored = state.settings.lock().unwrap().log_path.clone();
        let log = paths::log_by_game_window().or_else(paths::log_in_installs_now).or_else(|| stored.is_file().then_some(stored));
        Ok(paths::found_folders(log, state.builds_dir.as_deref()))
    })
    .await
}

#[tauri::command]
pub fn get_progress(state: State<'_, AppState>) -> ProgressView {
    state.progress_view()
}

/// For when the log has no level-up lines (spec 4.3 #2). `id`: the character the settings tab showed the level of.
#[tauri::command]
pub fn set_level(app: AppHandle, state: State<'_, AppState>, id: String, level: u8) -> Result<(), String> {
    set_level_of(&state, &id, level)?;
    emit_progress(&app);
    Ok(())
}

/// Sets the level of character `id` while the progress is its: refused once another character's is in place.
pub(crate) fn set_level_of(state: &AppState, id: &str, level: u8) -> Result<(), String> {
    if !(1..=100).contains(&level) {
        return Err(tr!("레벨은 1부터 100까지예요.", "Level must be between 1 and 100.").into());
    }
    let mut t = state.tracking.lock().unwrap();
    same_character(&t.id, id)?;
    t.progress.level = level;
    Ok(())
}

/// Changes character `id`'s checks of its selected build and saves them into the folder they came from, under one
/// lock: refused when `id` is no longer the current character.
pub(crate) fn mark(state: &AppState, id: &str, edit: impl FnOnce(&mut Marks)) -> Result<(), String> {
    try_mark(state, Asked { id, build: None }, edit).map_err(MarkError::message)
}

/// Who a change to the marks is for: the character, and the build it was read with when that must still be the one
/// selected (a tree read with that build's rules).
struct Asked<'a> {
    id: &'a str,
    build: Option<&'a Option<String>>,
}

/// Why a change to the marks was not kept.
enum MarkError {
    /// Another character or build is in place.
    Moved,
    NoBuild,
    Save(std::io::Error),
}

impl MarkError {
    fn message(self) -> String {
        match self {
            MarkError::Moved => switching().into(),
            MarkError::NoBuild => tr!("빌드를 먼저 골라 주세요.", "Select a build first.").into(),
            MarkError::Save(e) => tr_format!("완료 표시를 저장하지 못했어요: {e}", "Could not save completion marks: {e}"),
        }
    }
}

/// [`mark`], refused when the character `asked` for, or the build it was read with, is no longer the one in place: the
/// check and the write are under the same guard. The marks in memory change only once `state.json` is saved.
fn try_mark(state: &AppState, asked: Asked, edit: impl FnOnce(&mut Marks)) -> Result<(), MarkError> {
    try_change(state, asked, |file, stored| edit(stored.marks.entry(file).or_default()))
}

/// [`try_mark`] given the whole `state.json` and the selected build's file name.
fn try_change(state: &AppState, asked: Asked, edit: impl FnOnce(String, &mut Stored)) -> Result<(), MarkError> {
    let mut slot = state.slot.lock().unwrap();
    let Slot { id, dir, character, stored, .. } = &mut *slot;
    if asked.id != *id || asked.build.is_some_and(|b| *b != character.selected_build) {
        return Err(MarkError::Moved);
    }
    let file = character.selected_build.clone().ok_or(MarkError::NoBuild)?;
    let mut next = stored.clone();
    edit(file, &mut next);
    store::save_state(dir, &next).map_err(MarkError::Save)?;
    *stored = next;
    Ok(())
}

/// [`mark`] for the current character, refused when build `expected` is no longer the one selected.
pub(crate) fn edit_marks(state: &AppState, expected: Option<&str>, edit: impl FnOnce(&mut Marks)) -> Result<(), String> {
    let id = state.current_id();
    let build = expected.map(|file| Some(file.to_string()));
    try_mark(state, Asked { id: &id, build: build.as_ref() }, edit).map_err(MarkError::message)
}

/// Keeps `tree` as the character's own (none: cleared), with the passives the log shows now as its starting point:
/// only those allocated later count on top of it.
fn set_tree(stored: &mut Stored, file: String, tree: Option<CharacterTree>, base: crate::passives::Baseline) {
    stored.passive_bases.insert(file.clone(), base);
    stored.marks.entry(file).or_default().character = tree;
}

/// The passives the log shows for the character in progress now.
fn passive_base(state: &AppState) -> crate::passives::Baseline {
    let t = state.tracking.lock().unwrap();
    t.passives.baseline(t.progress.character.as_deref())
}

fn set_done(set: &mut std::collections::HashSet<String>, id: String, done: bool) {
    if done {
        set.insert(id);
    } else {
        set.remove(&id);
    }
}

/// What the player marked as done for the selected build.
#[tauri::command]
pub fn get_marks(state: State<'_, AppState>) -> MarksView {
    state.marks_view()
}

#[tauri::command]
pub fn mark_target(state: State<'_, AppState>, id: String, node_id: String, done: bool) -> Result<(), String> {
    mark(&state, &id, |m| set_done(&mut m.targets_done, node_id, done))
}

#[tauri::command]
pub fn mark_gem(state: State<'_, AppState>, id: String, game_id: String, done: bool) -> Result<(), String> {
    uncheck_synced(&state, &game_id, None, done)?;
    mark(&state, &id, |m| set_done(&mut m.gems_done, game_id, done))
}

#[tauri::command]
pub fn mark_support(state: State<'_, AppState>, id: String, game_id: String, support_id: String, done: bool) -> Result<(), String> {
    uncheck_synced(&state, &game_id, Some(&support_id), done)?;
    mark(&state, &id, |m| m.set_support(&game_id, &support_id, done))
}

/// A gem the player unchecks stays unchecked: the last sync no longer checks it.
fn uncheck_synced(state: &AppState, skill: &str, link: Option<&str>, done: bool) -> Result<(), String> {
    if !done {
        if let Some(key) = crate::gear::owner(state) {
            state.gem_cache.lock().unwrap().uncheck(&state.data_dir, &key, skill, link)?;
        }
    }
    Ok(())
}

/// Where "Solved Exile에서 열기" goes; its Import → Paste code or link takes the copied code.
const SOLVED_EXILE_URL: &str = "https://app.solvedexile.com/poe2";

/// An explicit, single clipboard read. Leave the saved gear and tree alone.
#[tauri::command]
pub fn sync_character_gems(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let key = crate::gear::owner(&state).ok_or(tr!("빌드와 게임 로그의 추적 캐릭터를 먼저 확인해 주세요.", "Select a build and verify the tracked character from the game log first."))?;
    let code = app.clipboard().read_text().map_err(|_| tr!("내 캐릭터의 PoB 코드를 복사해 주세요.", "Copy your character's PoB code first."))?;
    let read = coach_core::gear::read_gear(&code).map_err(|_| tr!("장비와 젬이 포함된 내 캐릭터의 PoB 코드를 복사해 주세요.", "Copy a character PoB code that includes equipped gear and gems."))?;
    crate::gem_sync::sync(&state, Some(&key), read.gems);
    emit_progress(&app);
    if crate::gear::owner(&state).as_ref() != Some(&key) { return Err(tr!("추적 캐릭터나 빌드가 바뀌었어요.", "The tracked character or selected build changed.").into()); }
    if let Some(reason) = state.marks_view().gem_sync.warning { return Err(reason.into()); }
    Ok(())
}

/// The plan's PoB2 code as one line, the way Solved Exile and PoB take it.
fn code_to_export(plan: &ResolvedPlan) -> Result<String, String> {
    let code = coach_core::pob::clean_code(plan.plan.pob_code.as_deref().unwrap_or_default());
    if code.is_empty() {
        return Err(tr!("이 빌드에는 PoB 코드(pob_code)가 없어요. 빌드를 조사한 에이전트에게 넣어 달라고 해 보세요.", "This build has no PoB code (pob_code). Ask the research agent to add one.").into());
    }
    Ok(code)
}

/// Copies the selected build's PoB2 code and opens Solved Exile, to paste it into Import there.
#[tauri::command]
pub fn open_in_solved_exile(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let (_, plan) = state.selected_plan().ok_or(tr!("빌드를 먼저 골라 주세요.", "Select a build first."))?;
    let code = code_to_export(&plan)?;
    app.clipboard().write_text(code).map_err(|e| tr_format!("빌드 코드를 복사하지 못했어요: {e}", "Could not copy build code: {e}"))?;
    app.opener()
        .open_url(SOLVED_EXILE_URL, None::<&str>)
        .map_err(|e| tr_format!("빌드 코드는 복사했지만 Solved Exile을 열지 못했어요: {e}", "Build code copied, but Solved Exile could not be opened: {e}"))
}

/// Keeps the tree of a pasted PoB code of the player's character with the selected build (spec 6.7.1).
/// The code itself is not kept and never goes to the AI.
#[tauri::command]
pub fn import_character_tree(app: AppHandle, state: State<'_, AppState>, id: String, code: String) -> Result<(), String> {
    let owner = crate::gear::owner(&state);
    import_tree_for(&state, &id, &code, now_ms())?;
    // A plan-only export without equipped items cannot confirm learned gems.
    if let Ok(read) = coach_core::gear::read_gear(&code) {
        crate::gem_sync::sync(&state, owner.as_deref(), read.gems);
        emit_progress(&app);
    }
    Ok(())
}

/// [`import_tree`] for a paste on character `id`'s page: refused when another character is current by then.
pub(crate) fn import_tree_for(state: &AppState, id: &str, code: &str, at: i64) -> Result<(), String> {
    let asked = state.origin();
    same_character(&asked.id, id)?;
    import_tree(state, &asked, code, at)
}

/// Now, Unix milliseconds: the time a pasted tree is kept with.
pub(crate) fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Keeps the tree of `code`, pasted at `at` (Unix milliseconds), read with the build of the character `asked` for,
/// with that character's build: refused when another character or build is in place by the time it is kept. A paste
/// always takes the place of the tree kept: it is the newest.
pub(crate) fn import_tree(state: &AppState, asked: &Origin, code: &str, at: i64) -> Result<(), String> {
    let (_, plan) = asked.plan(state).ok_or(tr!("빌드를 먼저 골라 주세요.", "Select a build first."))?;
    let tree = CharacterTree { at: Some(at), ..character_tree(code, &plan, GameData::bundled())? };
    let base = passive_base(state);
    try_change(state, Asked { id: &asked.id, build: Some(&asked.build) }, |file, s| set_tree(s, file, Some(tree), base))
        .map_err(MarkError::message)
}

/// Keeps the tree PoB had open in the character's confirmed PoB file (its XML, saved at `saved`, Unix milliseconds),
/// read the way a pasted code is, with the build of the character `asked` for. Of the kept tree and this one, the more
/// recent stays (spec 6.6 "내 패시브 트리"): a tree pasted after the file was saved is kept. Whether it was kept.
pub(crate) fn import_file_tree(state: &AppState, asked: &Origin, xml: &str, saved: i64) -> Result<bool, TreeFailure> {
    let Some((_, plan)) = asked.plan(state) else { return Err(TreeFailure::Skipped) };
    let tree = coach_core::roadmap::read_character_tree(xml, &plan, GameData::bundled()).map_err(TreeFailure::Unfit)?;
    let tree = CharacterTree { at: Some(saved), ..tree };
    let mut kept = false;
    let base = passive_base(state);
    let marked = try_change(state, Asked { id: &asked.id, build: Some(&asked.build) }, |file, s| {
        // A tree kept before times were known counts as the oldest.
        let held = s.marks.get(&file).and_then(|m| m.character.as_ref()).and_then(|t| t.at);
        if held.is_none_or(|at| at <= saved) {
            set_tree(s, file, Some(tree), base);
            kept = true;
        }
    });
    match marked {
        Ok(()) => Ok(kept),
        Err(MarkError::Moved | MarkError::NoBuild) => Err(TreeFailure::Skipped),
        Err(MarkError::Save(e)) => Err(TreeFailure::Unsaved(e.to_string())),
    }
}

#[tauri::command]
pub fn clear_character_tree(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let base = passive_base(&state);
    try_change(&state, Asked { id: &id, build: None }, |file, s| set_tree(s, file, None, base)).map_err(MarkError::message)
}

/// How far the selected build has come, by the checks, the pasted tree and the level the log shows.
#[tauri::command]
pub fn get_roadmap(state: State<'_, AppState>) -> Option<Roadmap> {
    state.roadmap_now()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_language(app: AppHandle, state: State<'_, AppState>, language: Lang) -> Result<(), String> {
    state.update_settings(|s| s.language = language)?;
    language.activate();
    // Invalidate in-flight cards before publishing the new language to either WebView.
    crate::hotkeys::close_card(&app);
    crate::guide::close(&app);
    crate::hotkeys::clear_localized_status(&app);
    let shell = crate::localize_shell(&app).map_err(|e| e.to_string());
    let _ = app.emit("language-changed", language);
    let files = state.write_agent_files();
    refresh_language_views(&state, |event| { let _ = app.emit(event, ()); });
    crate::gear::refresh_reminders(&app);
    emit_progress(&app);
    crate::account_check::refresh(&app, &crate::ai::CHAIN);
    files.and(shell)
}

/// Refresh localized build and roster snapshots together, after invalidating cached plan labels.
fn refresh_language_views(state: &AppState, mut emit: impl FnMut(&'static str)) {
    state.reload_builds();
    emit("builds-changed");
    emit("characters-changed");
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    let old = state.settings.lock().unwrap().clone();
    let close_guide = settings.hotkey_guide != old.hotkey_guide || settings.guide_pinned != old.guide_pinned
        || settings.hotkey_gem_next != old.hotkey_gem_next || settings.hotkey_gem_done != old.hotkey_gem_done
        || settings.gem_alerts != old.gem_alerts || settings.card_mode != old.card_mode;
    let close_item = settings.card_mode != old.card_mode || settings.hotkey_eval != old.hotkey_eval
        || settings.hotkey_eval_detailed != old.hotkey_eval_detailed || settings.hotkey_reference != old.hotkey_reference;
    let reset = settings.log_path != old.log_path;
    let bindings = crate::hotkeys::Bindings::parse(&settings)?;
    let corner = settings.corner;
    crate::hotkeys::save(&app, bindings, || state.update_settings(|s| *s = merge_settings(settings, s)))?;
    crate::set_corner(&app, corner);
    if close_guide { crate::guide::close(&app); }
    if reset { crate::gear::clear_comparison(&app); }
    else if close_item { crate::hotkeys::close_card(&app); }
    Ok(())
}

/// Language and chat AI are persisted by their own commands. A stale settings
/// form must preserve them and the backend-managed key migration fields.
fn merge_settings(incoming: Settings, current: &Settings) -> Settings {
    Settings {
        language: current.language,
        chat_ai: current.chat_ai,
        keys_version: current.keys_version,
        moved_keys: current.moved_keys,
        // Only character migration can clear these legacy values.
        character: current.character.clone(),
        selected_build: current.selected_build.clone(),
        ..incoming
    }
}

/// The chat tab's AI pick.
#[tauri::command]
pub fn set_chat_ai(state: State<'_, AppState>, ai: crate::store::ChatAi) -> Result<(), String> {
    state.update_settings(|s| s.chat_ai = ai)
}

/// Whether the evaluation key gives the detailed evaluation now, and why. `mode` and `eval_level` as the
/// settings tab shows them before saving; the saved ones when left out.
#[tauri::command]
pub fn eval_mode_now(state: State<'_, AppState>, mode: Option<ItemEvalMode>, eval_level: Option<u8>) -> EvalModeNow {
    crate::hotkeys::mode_now(&state, mode, eval_level)
}

/// Past item evaluations, newest first. On the main thread, as the events that ask for it: the answer never lands
/// after a newer event's (another character's, after a switch).
#[tauri::command]
pub fn list_item_evals(state: State<'_, AppState>) -> Vec<serde_json::Value> {
    let mut records = store::list_item_evals(&state.char_dir(), crate::hotkeys::ITEMS_SHOWN);
    if Lang::current() == Lang::En {
        for record in &mut records {
            coach_core::item_display::english_evaluation(record);
        }
    }
    records
}

/// One day's events (`YYYY-MM-DD`), oldest first. On the main thread, as [`list_item_evals`].
#[tauri::command]
pub fn list_events(state: State<'_, AppState>, day: String) -> Vec<serde_json::Value> {
    store::list_events(&state.char_dir(), &day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_language_persists_and_rechecks_unchanged_build_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("POE2Coach");
        let builds = root.join("builds");
        std::fs::create_dir_all(&builds).unwrap();
        std::fs::write(builds.join("bad.json"), "{").unwrap();
        std::fs::write(dir.path().join("settings.json"), "{}").unwrap();
        let state = AppState::new(dir.path().to_owned(), Some(builds), Records::Characters { roster: Roster::default(), read_only: false });
        let original = state.settings.lock().unwrap().clone();
        assert_eq!(original.language, Lang::Ko);
        let change = |lang: Lang| {
            state.update_settings(|s| s.language = lang).unwrap();
            lang.with(|| {
                state.write_agent_files().unwrap();
                state.reload_builds();
            });
            let entries = state.builds.lock().unwrap().entries();
            entries[0].errors[0].message_ko.clone()
        };
        let korean = change(Lang::Ko);
        let english = change(Lang::En);
        assert_ne!(english, korean);
        assert_eq!(std::fs::read_to_string(root.join("CLAUDE.md")).unwrap(), coach_core::agents::CLAUDE_MD_EN);
        state.update_settings(|s| *s = merge_settings(original, s)).unwrap();
        assert_eq!(store::load_settings(dir.path()).language, Lang::En);
        assert_eq!(change(Lang::Ko), korean);
        assert_eq!(store::load_settings(dir.path()).language, Lang::Ko);
    }

    #[test]
    fn language_refresh_publishes_new_character_labels_without_changing_records() {
        let dir = tempfile::tempdir().unwrap();
        let mut roster = Roster::default();
        roster.characters.push(CharacterRecord {
            id: "c1".into(), name: Some("Ash".into()), class: Some("몽크".into()), ..Default::default()
        });
        roster.current = Some("c1".into());
        roster.note_seen("Sky", Some("Abyssal Lich"), Some(45), 1);
        let state = AppState::new(dir.path().into(), None, Records::Characters { roster: roster.clone(), read_only: false });
        for (lang, class, seen, label) in [
            (Lang::En, "Monk", "Abyssal Lich", "No PoB file · Syncing via build code"),
            (Lang::Ko, "몽크", "심연의 리치", "PoB 파일 없음 · 빌드 코드로 동기화"),
        ] {
            state.update_settings(|settings| settings.language = lang).unwrap();
            let mut events = Vec::new();
            lang.with(|| refresh_language_views(&state, |event| {
                events.push(event);
                if event == "characters-changed" {
                    let view = characters::roster_view(&state);
                    assert_eq!(view.characters[0].class.as_deref(), Some(class));
                    assert_eq!(view.seen[0].class.as_deref(), Some(seen));
                    assert_eq!(view.characters[0].pob.text_ko, label);
                }
            }));
            assert_eq!(events, ["builds-changed", "characters-changed"]);
            assert_eq!(*state.roster.lock().unwrap(), roster);
        }
    }

    #[test]
    fn record_migration_and_stale_settings_keep_the_key_move_notice() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"),
            r#"{"language":"en","character":"Ash","selected_build":"a.json","hotkey_toggle":"F3","hotkey_guide":""}"#).unwrap();
        let mut settings = store::load_settings(dir.path());
        let records = characters::prepare_records(dir.path(), &mut settings);
        let state = AppState::from_settings(dir.path().into(), None, records, settings);
        let current = state.settings.lock().unwrap();
        let stale = Settings { character: Some("old".into()), selected_build: Some("old.json".into()), keys_version: 1, ..Settings::default() };
        let merged = merge_settings(stale, &current);
        assert_eq!(merged.language, Lang::En);
        assert_eq!(merged.keys_version, store::KEYS_VERSION);
        assert!(merged.moved_keys);
        assert_eq!((merged.character, merged.selected_build), (None, None));
        assert_eq!(state.slot.lock().unwrap().character.selected_build.as_deref(), Some("a.json"));
        assert!(!store::load_settings(dir.path()).moved_keys);
    }

    #[test]
    fn saving_settings_keeps_the_chosen_chat_ai() {
        let current = Settings { chat_ai: crate::store::ChatAi::Agy, ..Settings::default() };
        let incoming = Settings { hotkey_eval: "F4".into(), ..Settings::default() };
        let kept = merge_settings(incoming, &current);
        assert_eq!(kept.chat_ai, crate::store::ChatAi::Agy);
        assert_eq!(kept.hotkey_eval, "F4");
    }

    fn plan_with_code(code: Option<&str>) -> ResolvedPlan {
        let mut plan: coach_core::plan::BuildPlan = serde_json::from_str(coach_core::agents::EXAMPLE_PLAN).unwrap();
        plan.pob_code = code.map(str::to_string);
        coach_core::plan::validate(&plan, coach_core::gamedata::GameData::bundled()).0.unwrap()
    }

    #[test]
    fn the_build_code_to_open_elsewhere_is_one_line() {
        let code = include_str!("../../crates/coach-core/tests/fixtures/pob/monk.txt");
        let wrapped = format!("  {}\n{}  ", &code[..40], &code[40..]);
        let exported = code_to_export(&plan_with_code(Some(&wrapped))).unwrap();
        assert_eq!(exported, code.split_whitespace().collect::<String>());
        assert!(!exported.contains(char::is_whitespace));
    }

    #[test]
    fn a_build_without_a_code_cannot_be_opened_elsewhere() {
        for code in [None, Some("  ")] {
            let e = code_to_export(&plan_with_code(code)).unwrap_err();
            assert!(e.contains("pob_code"), "{e}");
        }
    }

    #[test]
    fn the_same_key_written_two_ways_is_the_same_key() {
        let clashes = |a: &str, b: &str| {
            crate::hotkeys::Bindings::parse(&Settings {
                hotkey_toggle: a.into(), hotkey_eval: b.into(), hotkey_reference: String::new(), ..Settings::default()
            }).is_err()
        };
        assert!(clashes("Ctrl+F2", "control+f2"));
        assert!(clashes(" F3", "f3"));
        assert!(!clashes("F2", "F5"));
        assert!(!clashes("Ctrl+F2", "F2"));
    }

    use crate::characters::Records;

    #[test]
    fn the_old_layout_session_works_in_data_dir_and_reads_its_character_json() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), r#"{"selected_build":"from-settings.json"}"#).unwrap();
        let state = AppState::new(dir.path().to_path_buf(), None, Records::OldLayout);
        assert_eq!(state.char_dir(), dir.path());
        assert_eq!(state.slot.lock().unwrap().character.selected_build.as_deref(), Some("from-settings.json"));
        std::fs::write(dir.path().join("character.json"), r#"{"selected_build":"picked.json"}"#).unwrap();
        let again = AppState::new(dir.path().to_path_buf(), None, Records::OldLayout);
        assert_eq!(again.slot.lock().unwrap().character.selected_build.as_deref(), Some("picked.json"));
    }

    #[test]
    fn a_read_only_roster_is_not_saved() {
        let dir = tempfile::tempdir().unwrap();
        let roster = Roster { current: Some("c1".into()), ..Roster::default() };
        let state = AppState::new(dir.path().to_path_buf(), None, Records::Characters { roster, read_only: true });
        assert_eq!(state.char_dir(), characters::char_dir(dir.path(), "c1"));
        state.save_roster().unwrap();
        assert!(!dir.path().join("characters.json").exists());
    }
}
