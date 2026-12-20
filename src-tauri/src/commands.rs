//! What the app's pages can ask for (Tauri commands) and the state behind it.

use crate::hotkeys::EvalModeNow;
use crate::store::{self, ItemEvalMode, Settings, State as Stored};
use crate::watch::{BuildEntry, Catalog};
use coach_core::buildfile::{build_planner_dir, to_build_file, write_build};
use coach_core::log::{LogEvent, Restored};
use coach_core::plan::ResolvedPlan;
use coach_core::gamedata::GameData;
use coach_core::progress::{current_stage, ActKey, Marks, Progress};
use coach_core::roadmap::{character_tree, roadmap, Roadmap};
use serde::Serialize;
use std::collections::HashMap;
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
    latest: Option<String>,
    levels: HashMap<String, u8>,
    pub progress: Progress,
    /// Characters named in the log, most recent first. Shown on screen only, never sent anywhere.
    pub characters_seen: Vec<String>,
}

impl Tracking {
    pub fn start(&mut self, path: PathBuf, restored: Restored, chosen: Option<&str>) {
        self.progress = Progress::from_restored(&restored, chosen);
        self.log_path = Some(path);
        self.characters_seen = restored.characters_seen;
        self.levels.clear();
        self.latest = restored.character;
        if let (Some(name), Some(level)) = (&self.latest, restored.level) {
            self.levels.insert(name.clone(), level);
        }
    }

    /// Remember names for the picker even when a party member's event is ignored.
    /// Only the selected character may advance progress or trigger gear reminders.
    pub fn observe(&mut self, event: &LogEvent) -> bool {
        let name = match event {
            LogEvent::AreaEntered { .. } => return true,
            LogEvent::LevelUp { character, level, .. } => {
                self.latest = Some(character.clone());
                self.levels.insert(character.clone(), *level);
                character
            }
            LogEvent::Death { character } => character,
        };
        self.characters_seen.retain(|n| n != name);
        self.characters_seen.insert(0, name.clone());
        self.progress.character.as_ref().is_none_or(|active| active == name)
    }

    /// Switching the filter never replays the startup log. The area (including
    /// the last act before a hideout) belongs to the live game window.
    fn follow(&mut self, chosen: Option<String>) -> bool {
        let next = chosen.or_else(|| self.latest.clone());
        if self.progress.character == next {
            return false;
        }
        if let Some(name) = &self.progress.character {
            self.levels.insert(name.clone(), self.progress.level);
        }
        let level = next.as_ref().and_then(|name| self.levels.get(name)).copied().unwrap_or(0);
        self.progress.switch_character(next, level);
        true
    }
}

/// Each lock is held briefly and never while taking another.
pub struct AppState {
    pub data_dir: PathBuf,
    /// The agent folder's `builds`; `None` without a user folder.
    pub builds_dir: Option<PathBuf>,
    pub settings: Mutex<Settings>,
    pub stored: Mutex<Stored>,
    pub builds: Mutex<Catalog>,
    pub tracking: Mutex<Tracking>,
}

impl AppState {
    pub fn new(data_dir: PathBuf, builds_dir: Option<PathBuf>) -> Self {
        AppState {
            settings: Mutex::new(store::load_settings(&data_dir)),
            stored: Mutex::new(store::load_state(&data_dir)),
            builds: Mutex::new(Catalog::default()),
            tracking: Mutex::new(Tracking::default()),
            data_dir,
            builds_dir,
        }
    }

    /// The selected build's file name and plan, when it is in the folder and has no errors.
    pub fn selected_plan(&self) -> Option<(String, Arc<ResolvedPlan>)> {
        let file = self.settings.lock().unwrap().selected_build.clone()?;
        let plan = self.builds.lock().unwrap().resolved(&file)?;
        Some((file, plan))
    }

    pub fn selected_marks(&self) -> Marks {
        let Some(file) = self.settings.lock().unwrap().selected_build.clone() else { return Marks::default() };
        self.stored.lock().unwrap().marks.get(&file).cloned().unwrap_or_default()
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
            characters_seen: t.characters_seen.clone(),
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
    pub characters_seen: Vec<String>,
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
    state.update_settings(|s| s.selected_build = Some(file))?;
    emit_progress(&app);
    Ok(())
}

#[tauri::command]
pub fn get_plan(state: State<'_, AppState>) -> Option<ResolvedPlan> {
    state.selected_plan().map(|(_, p)| ResolvedPlan::clone(&p))
}

/// Writes the selected build into the game's Build Planner folder and returns the file's path.
#[tauri::command]
pub fn send_to_game(state: State<'_, AppState>) -> Result<String, String> {
    let (_, plan) = state.selected_plan().ok_or("오류 없는 빌드를 먼저 골라 주세요.")?;
    let dir = build_planner_dir()
        .ok_or("게임 폴더(문서\\My Games\\Path of Exile 2)를 찾지 못했어요. 게임을 한 번 켠 뒤 다시 해 보세요.")?;
    let path = write_build(&dir, &to_build_file(&plan)).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn get_progress(state: State<'_, AppState>) -> ProgressView {
    state.progress_view()
}

/// Follows `name`, or the latest level-up in the log with `None`.
#[tauri::command]
pub fn set_character(app: AppHandle, state: State<'_, AppState>, name: Option<String>) -> Result<(), String> {
    state.update_settings(|s| s.character = name.clone())?;
    let changed = state.tracking.lock().unwrap().follow(name);
    if changed {
        crate::gear::reset_reminders(&app);
    }
    emit_progress(&app);
    Ok(())
}

/// For when the log has no level-up lines (spec 4.3 #2).
#[tauri::command]
pub fn set_level(app: AppHandle, state: State<'_, AppState>, level: u8) -> Result<(), String> {
    if !(1..=100).contains(&level) {
        return Err("레벨은 1부터 100까지예요.".into());
    }
    state.tracking.lock().unwrap().progress.level = level;
    emit_progress(&app);
    Ok(())
}

fn mark(state: &AppState, edit: impl FnOnce(&mut Marks)) -> Result<(), String> {
    let file = state.settings.lock().unwrap().selected_build.clone().ok_or("빌드를 먼저 골라 주세요.")?;
    let mut stored = state.stored.lock().unwrap();
    edit(stored.marks.entry(file).or_default());
    store::save_state(&state.data_dir, &stored).map_err(|e| format!("완료 표시를 저장하지 못했어요: {e}"))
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
pub fn get_marks(state: State<'_, AppState>) -> Marks {
    state.selected_marks()
}

#[tauri::command]
pub fn mark_target(state: State<'_, AppState>, node_id: String, done: bool) -> Result<(), String> {
    mark(&state, |m| set_done(&mut m.targets_done, node_id, done))
}

#[tauri::command]
pub fn mark_gem(state: State<'_, AppState>, game_id: String, done: bool) -> Result<(), String> {
    mark(&state, |m| set_done(&mut m.gems_done, game_id, done))
}

/// Where "Solved Exile에서 열기" goes; its Import → Paste code or link takes the copied code.
const SOLVED_EXILE_URL: &str = "https://app.solvedexile.com/poe2";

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
pub fn import_character_tree(state: State<'_, AppState>, code: String) -> Result<(), String> {
    let (_, plan) = state.selected_plan().ok_or("빌드를 먼저 골라 주세요.")?;
    let tree = character_tree(&code, &plan, GameData::bundled())?;
    mark(&state, |m| m.character = Some(tree))
}

#[tauri::command]
pub fn clear_character_tree(state: State<'_, AppState>) -> Result<(), String> {
    mark(&state, |m| m.character = None)
}

/// How far the selected build has come, by the checks, the pasted tree and the level the log shows.
#[tauri::command]
pub fn get_roadmap(state: State<'_, AppState>) -> Option<Roadmap> {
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
    let bindings = crate::hotkeys::Bindings::parse(&settings)?;
    let corner = settings.corner;
    crate::hotkeys::save(&app, bindings, || state.update_settings(|s| *s = keep_chat_ai(settings, s)))?;
    crate::set_corner(&app, corner);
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
    store::list_item_evals(&state.data_dir, crate::hotkeys::ITEMS_SHOWN)
}

/// One day's events (`YYYY-MM-DD`), oldest first.
#[tauri::command]
pub fn list_events(state: State<'_, AppState>, day: String) -> Vec<serde_json::Value> {
    store::list_events(&state.data_dir, &day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(name: &str, level: u8) -> LogEvent {
        LogEvent::LevelUp { character: name.into(), class: "Monk".into(), level }
    }

    fn apply(t: &mut Tracking, event: LogEvent) -> bool {
        let accepted = t.observe(&event);
        if accepted {
            t.progress.apply(&event, None, &Marks::default());
        }
        accepted
    }

    #[test]
    fn switching_to_auto_keeps_the_live_area_level_and_act() {
        let mut t = Tracking::default();
        let initial = Restored {
            character: Some("Player".into()), level: Some(20),
            area_id: Some("MapBeach".into()), ..Restored::default()
        };
        t.start("log".into(), initial, Some("Player"));
        apply(&mut t, LogEvent::AreaEntered { area_id: "G3_1".into(), level: 30 });
        apply(&mut t, level("Player", 22));
        assert!(!t.follow(None));
        assert_eq!(t.progress.level, 22);
        assert_eq!(t.progress.area_id.as_deref(), Some("G3_1"));
        assert_eq!(t.progress.act, Some(ActKey::Act(3)));
    }

    #[test]
    fn another_character_is_selectable_but_does_not_trigger_gear_reminders() {
        let mut t = Tracking::default();
        assert!(apply(&mut t, level("Player", 22)));
        apply(&mut t, LogEvent::AreaEntered { area_id: "MapBeach".into(), level: 70 });
        apply(&mut t, LogEvent::AreaEntered { area_id: "Hideout".into(), level: 1 });
        assert!(!apply(&mut t, level("Other", 99)));
        assert_eq!(t.progress.level, 22);
        assert_eq!(t.characters_seen, ["Other", "Player"]);
        t.progress.level = 24; // Manual override.
        assert!(t.follow(Some("Other".into())));
        assert_eq!(t.progress.level, 99);
        assert_eq!(t.progress.act, Some(ActKey::Endgame));
        assert!(t.follow(Some("Player".into())));
        assert_eq!(t.progress.level, 24);
        assert_eq!(t.progress.area_id.as_deref(), Some("Hideout"));
    }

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
                hotkey_toggle: a.into(), hotkey_eval: b.into(), ..Settings::default()
            }).is_err()
        };
        assert!(clashes("Ctrl+F2", "control+f2"));
        assert!(clashes(" F3", "f3"));
        assert!(!clashes("F2", "F3"));
        assert!(!clashes("Ctrl+F2", "F2"));
    }
}
