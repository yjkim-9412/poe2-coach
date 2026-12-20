//! What the app's pages can ask for (Tauri commands) and the state behind it.

use crate::hotkeys::EvalModeNow;
use crate::characters::{self, Records};
use crate::store::{self, CharacterFile, ItemEvalMode, Settings, State as Stored};
use crate::switch::RosterWrites;
use crate::watch::{BuildEntry, Catalog};
use crate::passives::Tracker;
use coach_core::buildfile::{build_planner_dir, export_guide, to_build_file, GuideExport};
use coach_core::plan::ResolvedPlan;
use coach_core::gamedata::GameData;
use coach_core::progress::{current_stage, ActKey, Marks, Progress};
use coach_core::roster::Roster;
use coach_core::roadmap::{character_tree, roadmap, Roadmap};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;

/// Where the player is, as the log shows it.
#[derive(Default)]
pub struct Tracking {
    /// `None` while no log file is found.
    pub log_path: Option<PathBuf>,
    pub progress: Progress,
    pub passives: Tracker,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarksView {
    #[serde(flatten)]
    pub(crate) progress: crate::passives::View,
    pub gem_sync: crate::gem_sync::Status,
}

/// The id used before any character is known, and to key memory in an old-layout run.
const FIRST_ID: &str = "c1";

/// The current character's records in memory, with its id and the folder they belong to. They are kept under one
/// lock, so a writer always saves data into the folder it came from, even while a switch is going on (spec 6.3).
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
    pub gem_cache: crate::gem_sync::Cache,
}

impl Slot {
    /// Character `id`'s records in `dir`. Reads files only: no lock is taken.
    pub fn read(id: &str, dir: PathBuf) -> Slot {
        Slot { id: id.to_string(), character: characters::load_character_file(&dir), stored: store::load_state(&dir), gem_cache: crate::gem_sync::Cache::load(&dir), dir }
    }
}

/// Where a question comes from: the character's id, folder and selected build when it was asked. Its answer is kept
/// there even if the player switches before it comes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub id: String,
    pub dir: PathBuf,
    pub build: Option<String>,
}

/// Take switch_gate before the individual state locks when data must agree across
/// character records, tracking and gear. Never hold the gate across an AI request.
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
    /// The current character's records with their folder.
    pub slot: Mutex<Slot>,
    pub builds: Mutex<Catalog>,
    pub tracking: Mutex<Tracking>,
    /// Deferred roster writes (spec 6.3: at most once a minute).
    pub roster_writes: Mutex<RosterWrites>,
    /// Held by a switch from its start to its end (see the lock rule above).
    pub switch_gate: Mutex<()>,
}

impl AppState {
    pub fn new(data_dir: PathBuf, builds_dir: Option<PathBuf>, records: Records) -> Self {
        let (roster, old_layout, roster_read_only) = match records {
            Records::Characters { roster, read_only } => (roster, false, read_only),
            Records::OldLayout => (Roster::default(), true, false),
        };
        let id = roster.current.clone().filter(|_| !old_layout).unwrap_or_else(|| FIRST_ID.to_string());
        let dir = if old_layout { data_dir.clone() } else { characters::char_dir(&data_dir, &id) };
        let settings = store::load_settings(&data_dir);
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
            builds: Mutex::new(Catalog::default()),
            tracking: Mutex::new(Tracking::default()),
            roster_writes: Mutex::new(RosterWrites::default()),
            switch_gate: Mutex::new(()),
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

    /// The current character's id, which keys what is kept per character in memory (chat, gear reminders).
    pub fn current_id(&self) -> String {
        self.slot.lock().unwrap().id.clone()
    }

    /// The current character's id, folder and selected build, read together when a question is asked.
    pub fn origin(&self) -> Origin {
        let slot = self.slot.lock().unwrap();
        Origin { id: slot.id.clone(), dir: slot.dir.clone(), build: slot.character.selected_build.clone() }
    }

    /// Puts another character's records in place and gives back the ones that were.
    pub(crate) fn take_slot(&self, slot: Slot) -> Slot {
        std::mem::replace(&mut *self.slot.lock().unwrap(), slot)
    }

    /// Changes the current character's `character.json` and saves it into the folder it came from, under one lock.
    /// Nothing changes when it cannot be saved.
    pub(crate) fn change_character(&self, change: impl FnOnce(&mut CharacterFile)) -> std::io::Result<()> {
        let mut slot = self.slot.lock().unwrap();
        let mut next = slot.character.clone();
        change(&mut next);
        characters::save_character_file(&slot.dir, &next)?;
        slot.character = next;
        Ok(())
    }

    /// The folders whose saved AI reviews count: the current character's first, then the others' (spec 6.2).
    pub fn review_dirs(&self) -> Vec<PathBuf> {
        if self.old_layout {
            return vec![self.data_dir.clone()];
        }
        let id = self.current_id();
        let roster = self.roster.lock().unwrap().clone();
        characters::review_dirs(&self.data_dir, &roster, &id)
    }

    /// The newest saved AI review for the question `key`, from any character's folder, the current one's first.
    pub fn saved_review(&self, key: &str) -> Option<serde_json::Value> {
        if self.old_layout {
            return store::find_item_eval(&self.data_dir, key);
        }
        let id = self.current_id();
        let roster = self.roster.lock().unwrap().clone();
        characters::find_saved_review(&self.data_dir, &roster, &id, key)
    }

    /// Saves the roster; does nothing while it is read-only or the records are the old layout. The file is written
    /// under the roster's lock, so of two writers the later state is always the one left.
    pub fn save_roster(&self) -> Result<(), String> {
        if self.roster_read_only || self.old_layout {
            return Ok(());
        }
        let roster = self.roster.lock().unwrap();
        characters::save_roster(&self.data_dir, &roster).map_err(|e| format!("캐릭터 목록을 저장하지 못했어요: {e}"))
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

    pub(crate) fn marks_view(&self) -> MarksView {
        let (id, file, marks, base) = {
            let slot = self.slot.lock().unwrap();
            let Some(file) = &slot.character.selected_build else { return MarksView::default() };
            (slot.id.clone(), file.clone(), slot.stored.marks.get(file).cloned().unwrap_or_default(),
             slot.stored.passive_bases.get(file).cloned())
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
            let slot = self.slot.lock().unwrap();
            if slot.id != id { return Default::default(); }
            slot.gem_cache.apply(&key, &mut view.marks)
        }).unwrap_or_default();
        MarksView { progress: view, gem_sync }
    }

    pub fn progress_view(&self) -> ProgressView {
        let plan = self.selected_plan();
        let t = self.tracking.lock().unwrap();
        ProgressView {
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
        let mut s = self.settings.lock().unwrap().clone();
        change(&mut s);
        store::save_settings(&self.data_dir, &s).map_err(|e| format!("설정을 저장하지 못했어요: {e}"))?;
        *self.settings.lock().unwrap() = s;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressView {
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

#[tauri::command]
pub fn select_build(app: AppHandle, state: State<'_, AppState>, file: String) -> Result<(), String> {
    let _gate = state.switch_gate.lock().unwrap();
    let changed = state.origin().build.as_ref() != Some(&file);
    state.change_character(|c| c.selected_build = Some(file)).map_err(|e| format!("고른 빌드를 저장하지 못했어요: {e}"))?;
    if changed { crate::gear::clear_comparison(&app); }
    emit_progress(&app);
    Ok(())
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
    let (_, plan) = state.selected_plan().ok_or("오류 없는 빌드를 먼저 골라 주세요.")?;
    let dir = build_planner_dir()
        .ok_or("게임 폴더(문서\\My Games\\Path of Exile 2)를 찾지 못했어요. 게임을 한 번 켠 뒤 다시 해 보세요.")?;
    export_guide(&dir, to_build_file(&plan)).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_progress(state: State<'_, AppState>) -> ProgressView {
    state.progress_view()
}

/// For when the log has no level-up lines (spec 4.3 #2).
#[tauri::command]
pub fn set_level(app: AppHandle, state: State<'_, AppState>, level: u8) -> Result<(), String> {
    let _gate = state.switch_gate.lock().unwrap();
    if !(1..=100).contains(&level) {
        return Err("레벨은 1부터 100까지예요.".into());
    }
    state.tracking.lock().unwrap().progress.level = level;
    emit_progress(&app);
    Ok(())
}

/// Changes the selected build's checks and saves them into the folder they came from, under one lock.
pub(crate) fn mark(state: &AppState, edit: impl FnOnce(&mut Marks)) -> Result<(), String> {
    edit_marks(state, None, edit)
}

pub(crate) fn edit_marks(state: &AppState, expected: Option<&str>, edit: impl FnOnce(&mut Marks)) -> Result<(), String> {
    let mut slot = state.slot.lock().unwrap();
    let Slot { dir, character, stored, .. } = &mut *slot;
    let file = character.selected_build.clone().ok_or("빌드를 먼저 골라 주세요.")?;
    if expected.is_some_and(|origin| origin != file) { return Err("빌드가 바뀌었어요.".into()); }
    let mut next = stored.clone();
    edit(next.marks.entry(file).or_default());
    store::save_state(dir, &next).map_err(|e| format!("완료 표시를 저장하지 못했어요: {e}"))?;
    *stored = next;
    Ok(())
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
    let _gate = state.switch_gate.lock().unwrap();
    state.marks_view()
}

#[tauri::command]
pub fn mark_target(state: State<'_, AppState>, node_id: String, done: bool) -> Result<(), String> {
    mark(&state, |m| set_done(&mut m.targets_done, node_id, done))
}

#[tauri::command]
pub fn mark_gem(state: State<'_, AppState>, game_id: String, done: bool) -> Result<(), String> {
    let _gate = state.switch_gate.lock().unwrap();
    uncheck_synced(&state, &game_id, None, done)?;
    edit_marks(&state, None, |m| set_done(&mut m.gems_done, game_id, done))
}

#[tauri::command]
pub fn mark_support(state: State<'_, AppState>, game_id: String, support_id: String, done: bool) -> Result<(), String> {
    let _gate = state.switch_gate.lock().unwrap();
    uncheck_synced(&state, &game_id, Some(&support_id), done)?;
    edit_marks(&state, None, |m| m.set_support(&game_id, &support_id, done))
}

fn uncheck_synced(state: &AppState, skill: &str, link: Option<&str>, done: bool) -> Result<(), String> {
    if !done {
        if let Some(key) = crate::gear::owner(state) {
            let mut slot = state.slot.lock().unwrap();
            let Slot { dir, gem_cache, .. } = &mut *slot;
            gem_cache.uncheck(dir, &key, skill, link)?;
        }
    }
    Ok(())
}

/// Where "Solved Exile에서 열기" goes; its Import → Paste code or link takes the copied code.
const SOLVED_EXILE_URL: &str = "https://app.solvedexile.com/poe2";

/// An explicit, single clipboard read. Leave the saved gear and tree alone.
#[tauri::command]
pub fn sync_character_gems(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let _gate = state.switch_gate.lock().unwrap();
    let key = crate::gear::owner(&state).ok_or("빌드와 게임 로그의 추적 캐릭터를 먼저 확인해 주세요.")?;
    let code = app.clipboard().read_text().map_err(|_| "내 캐릭터의 PoB 코드를 복사해 주세요.")?;
    let read = coach_core::gear::read_gear(&code).map_err(|_| "장비와 젬이 포함된 내 캐릭터의 PoB 코드를 복사해 주세요.")?;
    crate::gem_sync::sync(&state, Some(&key), read.gems);
    emit_progress(&app);
    if crate::gear::owner(&state).as_ref() != Some(&key) { return Err("추적 캐릭터나 빌드가 바뀌었어요.".into()); }
    if let Some(reason) = state.marks_view().gem_sync.warning { return Err(reason.into()); }
    Ok(())
}

/// The plan's PoB2 code as one line, the way Solved Exile and PoB take it.
fn code_to_export(plan: &ResolvedPlan) -> Result<String, String> {
    let code = coach_core::pob::clean_code(plan.plan.pob_code.as_deref().unwrap_or_default());
    if code.is_empty() {
        return Err("이 빌드에는 PoB 코드(pob_code)가 없어요. 빌드를 조사한 에이전트에게 넣어 달라고 해 보세요.".into());
    }
    Ok(code)
}

/// Copies the selected build's PoB2 code and opens Solved Exile, to paste it into Import there.
#[tauri::command]
pub fn open_in_solved_exile(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let (_, plan) = state.selected_plan().ok_or("빌드를 먼저 골라 주세요.")?;
    let code = code_to_export(&plan)?;
    app.clipboard().write_text(code).map_err(|e| format!("빌드 코드를 복사하지 못했어요: {e}"))?;
    app.opener()
        .open_url(SOLVED_EXILE_URL, None::<&str>)
        .map_err(|e| format!("빌드 코드는 복사했지만 Solved Exile을 열지 못했어요: {e}"))
}

/// Keeps the tree of a pasted PoB code of the player's character with the selected build (spec 6.7.1).
/// The code itself is not kept and never goes to the AI.
#[tauri::command]
pub fn import_character_tree(app: AppHandle, state: State<'_, AppState>, code: String) -> Result<(), String> {
    let _gate = state.switch_gate.lock().unwrap();
    let owner = crate::gear::owner(&state);
    let (file, plan) = state.selected_plan().ok_or("빌드를 먼저 골라 주세요.")?;
    let tree = character_tree(&code, &plan, GameData::bundled())?;
    replace_tree(&state, file, Some(tree))?;
    // A plan-only export without equipped items cannot confirm learned gems.
    if let Ok(read) = coach_core::gear::read_gear(&code) {
        crate::gem_sync::sync(&state, owner.as_deref(), read.gems);
        emit_progress(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn clear_character_tree(state: State<'_, AppState>) -> Result<(), String> {
    let _gate = state.switch_gate.lock().unwrap();
    let file = state.origin().build.ok_or("빌드를 먼저 골라 주세요.")?;
    replace_tree(&state, file, None)
}

fn replace_tree(state: &AppState, file: String, tree: Option<coach_core::roadmap::CharacterTree>) -> Result<(), String> {
    let base = {
        let t = state.tracking.lock().unwrap();
        t.passives.baseline(t.progress.character.as_deref())
    };
    let mut slot = state.slot.lock().unwrap();
    let Slot { dir, character, stored, .. } = &mut *slot;
    if character.selected_build.as_ref() != Some(&file) { return Err("빌드가 바뀌었어요.".into()); }
    let mut next = stored.clone();
    next.passive_bases.insert(file.clone(), base);
    next.marks.entry(file).or_default().character = tree;
    store::save_state(dir, &next).map_err(|e| format!("트리를 저장하지 못했어요: {e}"))?;
    *stored = next;
    Ok(())
}

/// How far the selected build has come, by the checks, the pasted tree and the level the log shows.
#[tauri::command]
pub fn get_roadmap(state: State<'_, AppState>) -> Option<Roadmap> {
    let _gate = state.switch_gate.lock().unwrap();
    let (_, plan) = state.selected_plan()?;
    let level = state.tracking.lock().unwrap().progress.level;
    Some(roadmap(&plan, &state.selected_marks(), level))
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    let old = state.settings.lock().unwrap().clone();
    let close_guide = settings.hotkey_guide != old.hotkey_guide || settings.guide_pinned != old.guide_pinned
        || settings.hotkey_gem_next != old.hotkey_gem_next || settings.hotkey_gem_done != old.hotkey_gem_done
        || settings.gem_alerts != old.gem_alerts || settings.card_mode != old.card_mode;
    let close_item = settings.card_mode != old.card_mode || settings.hotkey_eval != old.hotkey_eval
        || settings.hotkey_eval_detailed != old.hotkey_eval_detailed || settings.hotkey_reference != old.hotkey_reference;
    let reset = settings.selected_build != old.selected_build || settings.log_path != old.log_path;
    let bindings = crate::hotkeys::Bindings::parse(&settings)?;
    let corner = settings.corner;
    crate::hotkeys::save(&app, bindings, || state.update_settings(|s| *s = keep_chat_ai(settings, s)))?;
    crate::set_corner(&app, corner);
    if close_guide { crate::guide::close(&app); }
    if reset { crate::gear::clear_comparison(&app); }
    else if close_item { crate::hotkeys::close_card(&app); }
    Ok(())
}

/// The settings tab's save carries the chat AI it loaded, which may be older than the chat tab's
/// pick: that one stays.
fn keep_chat_ai(incoming: Settings, current: &Settings) -> Settings {
    Settings { chat_ai: current.chat_ai, ..incoming }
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

/// Past item evaluations, newest first.
#[tauri::command]
pub fn list_item_evals(state: State<'_, AppState>) -> Vec<serde_json::Value> {
    store::list_item_evals(&state.char_dir(), crate::hotkeys::ITEMS_SHOWN)
}

/// One day's events (`YYYY-MM-DD`), oldest first.
#[tauri::command]
pub fn list_events(state: State<'_, AppState>, day: String) -> Vec<serde_json::Value> {
    store::list_events(&state.char_dir(), &day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_settings_keeps_the_chosen_chat_ai() {
        let current = Settings { chat_ai: crate::store::ChatAi::Agy, ..Settings::default() };
        let incoming = Settings { hotkey_eval: "F4".into(), ..Settings::default() };
        let kept = keep_chat_ai(incoming, &current);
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
        assert!(!clashes("F2", "F3"));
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
