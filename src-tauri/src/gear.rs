//! 내 장비 in the app (design 2026-12-20): syncing gear from a PoB code on the clipboard (read once per press of
//! "지금 동기화") or from a watched `.xml` file, saving one evaluated item to its slot, reminders from the game
//! log, and the AI review of one slot. Nothing here reads the game's memory or screen or sends it input; the
//! AI gets the item, the build's wishes and the resistances, never a character or account name or the code.

use crate::account_check;
use crate::characters::{self, PobLine};
use crate::ai;
use crate::commands::{AppState, SWITCHING};
use crate::gamewin;
use crate::store::{self, CardMode};
use coach_core::gear::{read_gear, GearError, GearItem, GearSettings, GearSlot, GearStore, SyncOutcome, SyncResult, SyncSource, AfterSync};
use coach_core::gear_sync::{LastSync, Nudge, Nudger};
use coach_core::gear_view::{gear_view, place, review_request, GearAsk, GearView, Verdict};
use coach_core::log::LogEvent;
use coach_core::prompts::ItemVerdict;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;

/// How often the watched file's time is checked.
const WATCH_EVERY: Duration = Duration::from_secs(2);
/// Item evaluations searched for a saved review of the same item.
const SAVED_SCAN: usize = 2000;

/// Sent with a [`GearPayload`] whenever the gear or its reminder changes.
pub const GEAR_CHANGED: &str = "gear-changed";

/// The app's gear: the current character's `gear.json`, and each character's reminder state by id (spec 6.3: the
/// reminders are kept per character and count only that character's level-ups).
pub struct Gear {
    held: Mutex<Held>,
    nudgers: Mutex<HashMap<String, Nudger>>,
}

/// The current character's `gear.json` with its id and folder, under one lock: a writer saves the gear it changed into
/// that gear's own folder, even while a switch is going on.
#[derive(Debug, Clone)]
pub(crate) struct Held {
    pub id: String,
    pub dir: PathBuf,
    pub store: GearStore,
}

impl Held {
    /// Character `id`'s gear in `dir`. Reads the file only: no lock is taken.
    pub fn read(id: &str, dir: PathBuf) -> Held {
        Held { id: id.to_string(), store: GearStore::load(&dir), dir }
    }
}

impl Gear {
    /// The current character's gear.
    pub fn load(id: &str, dir: PathBuf) -> Gear {
        Gear { held: Mutex::new(Held::read(id, dir)), nudgers: Mutex::new(HashMap::new()) }
    }

    /// Puts another character's gear in place, read before.
    pub(crate) fn take(&self, held: Held) {
        *self.held.lock().unwrap() = held;
    }

    #[cfg(test)]
    pub(crate) fn store_now(&self) -> GearStore {
        self.held.lock().unwrap().store.clone()
    }

    /// The id of the character whose gear is in place, with its settings, read together: a sync chosen by these
    /// settings goes only into that character's gear.
    pub(crate) fn settings(&self) -> (String, GearSettings) {
        let held = self.held.lock().unwrap();
        (held.id.clone(), held.store.settings.clone())
    }

    /// Changes character `id`'s sync settings in place and saves them into its folder, under one lock: refused when
    /// another character's gear is in place.
    pub(crate) fn change_settings(&self, id: &str, change: impl FnOnce(&mut GearSettings)) -> Result<(), String> {
        let mut held = self.held.lock().unwrap();
        let Held { id: held_id, dir, store } = &mut *held;
        if held_id != id {
            return Err(SWITCHING.into());
        }
        let mut next = store.clone();
        change(&mut next.settings);
        next.save(dir).map_err(|e| format!("장비 동기화 설정을 저장하지 못했어요: {e}"))?;
        *store = next;
        Ok(())
    }

    /// Character `id`'s `gear.json` while it is the gear in place.
    pub(crate) fn store_of(&self, id: &str) -> Option<GearStore> {
        let held = self.held.lock().unwrap();
        (held.id == id).then(|| held.store.clone())
    }

    /// Character `id`'s reminder state.
    fn nudger(&self, id: &str) -> Nudger {
        self.nudgers.lock().unwrap().get(id).cloned().unwrap_or_default()
    }

    /// Drops character `id`'s reminder state (a deleted character).
    pub(crate) fn forget(&self, id: &str) {
        self.nudgers.lock().unwrap().remove(id);
    }

    #[cfg(test)]
    pub(crate) fn set_store(&self, store: GearStore) {
        self.held.lock().unwrap().store = store;
    }
}

/// One AI answer about an item.
#[derive(Debug, Clone, Serialize)]
pub struct Answer {
    verdict: ItemVerdict,
    model: String,
    at: String,
}

impl Answer {
    /// The answer kept in an item evaluation record; `None` for a quick (app-only) record.
    fn of(record: &serde_json::Value) -> Option<Answer> {
        Some(Answer {
            verdict: serde_json::from_value(record["verdict"].clone()).ok()?,
            model: record["model"].as_str().unwrap_or("AI").to_string(),
            at: record["at"].as_str().unwrap_or_default().to_string(),
        })
    }
}

/// A slot's AI review, as the side panel shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Review {
    None,
    /// The same question was answered before.
    Saved(Answer),
    Answered(Answer),
    /// The same item was answered under other build rules: shown as "예전 기준".
    Stale(Answer),
}

/// `get_gear`: everything the 내 장비 tab shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GearPayload {
    /// The character this gear is: a settings form saves with it, refused once another character's is in place.
    id: String,
    view: Option<GearView>,
    last: Option<SyncResult>,
    settings: GearSettings,
    nudge: Option<Nudge>,
    reviews: BTreeMap<GearSlot, Review>,
    next_nudge_level: Option<u8>,
    /// The character's PoB file on the sync line: none, asked about, linked, or not found.
    pob: PobLine,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ToastLine {
    part_ko: String,
    short_ko: String,
    bad: bool,
}

/// The overlay's `gear-toast`: six seconds over the game, nothing to press.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum GearToast {
    Synced { title_ko: String, lines: Vec<ToastLine> },
    Nudge { nudge: Nudge },
}

pub(crate) fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn last_sync(store: &GearStore) -> Option<LastSync> {
    store.current.as_ref().map(|c| LastSync { at: c.synced_at, level: c.level })
}

/// The key a review is saved under: the SHA-256 of the question without the resistances (the same formula
/// as the item evaluation's, so its detailed answers for the same item and rules count too).
fn cache_key(ask: &GearAsk) -> String {
    let mut hash = Sha256::new();
    for part in [&ask.request.system, &ask.request.build_context, &ask.plain_user] {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Saved AI answers, newest first: by question key from every folder in `dirs` (the current character's first, spec
/// 6.2), and by item key from the current character's own records only.
fn saved_answers(dirs: &[PathBuf]) -> (HashMap<String, Answer>, HashMap<String, Answer>) {
    let mut by_key = HashMap::new();
    let mut by_item = HashMap::new();
    for (i, dir) in dirs.iter().enumerate() {
        for record in store::list_item_evals(dir, SAVED_SCAN) {
            let Some(answer) = Answer::of(&record) else { continue };
            if let Some(key) = record["key"].as_str() {
                by_key.entry(key.to_string()).or_insert_with(|| answer.clone());
            }
            if i > 0 {
                continue;
            }
            let item_key = record["itemKey"].as_str().map(str::to_string).or_else(|| GearItem::from_evaluated(&record["item"]).map(|i| i.key()));
            if let Some(item_key) = item_key {
                by_item.entry(item_key).or_insert(answer);
            }
        }
    }
    (by_key, by_item)
}

fn reviews(dirs: &[PathBuf], store: &GearStore, plan: &coach_core::plan::ResolvedPlan) -> BTreeMap<GearSlot, Review> {
    let (by_key, by_item) = saved_answers(dirs);
    GearSlot::ALL
        .into_iter()
        .filter_map(|slot| {
            let ask = review_request(store, plan, slot)?;
            let review = match (by_key.get(&cache_key(&ask)), by_item.get(&ask.item_key)) {
                (Some(a), _) => Review::Saved(a.clone()),
                (None, Some(a)) => Review::Stale(a.clone()),
                (None, None) => Review::None,
            };
            Some((slot, review))
        })
        .collect()
}

fn payload(app: &AppHandle) -> GearPayload {
    let state = app.state::<AppState>();
    let plan = state.selected_plan().map(|(_, p)| p);
    let (file_id, file) = {
        let slot = state.slot.lock().unwrap();
        (slot.id.clone(), slot.character.clone())
    };
    let Held { id, store, .. } = app.state::<Gear>().held.lock().unwrap().clone();
    // Part-way through a switch the records and the gear may be two characters': the line waits for the switch's own.
    let pob = if file_id == id { characters::pob_line(&file, &store.settings) } else { PobLine::default() };
    let view = gear_view(&store, plan.as_deref());
    let reviews = match (&plan, &view) {
        (Some(plan), Some(_)) => reviews(&state.review_dirs(), &store, plan),
        _ => BTreeMap::new(),
    };
    let nudger = app.state::<Gear>().nudger(&id);
    GearPayload {
        id: id.clone(),
        view,
        last: store.last.clone(),
        next_nudge_level: if store.settings.nudge_level { nudger.next_level(last_sync(&store)) } else { None },
        nudge: nudger.pending().cloned(),
        settings: store.settings,
        reviews,
        pob,
    }
}

/// `dir` is the folder held with the store.
fn save(dir: &Path, store: &GearStore) {
    if let Err(e) = store.save(dir) {
        eprintln!("장비 목록을 저장하지 못했어요: {e}");
    }
}

pub(crate) fn emit_changed(app: &AppHandle) -> GearPayload {
    let p = payload(app);
    let _ = app.emit(GEAR_CHANGED, &p);
    p
}

/// A toast over the game, or a Windows notification in toast mode, like the app's other cards.
fn show_toast(app: &AppHandle, toast: &GearToast) {
    let mode = app.state::<AppState>().settings.lock().unwrap().card_mode;
    match mode {
        CardMode::Overlay => {
            let _ = app.emit_to("overlay", "gear-toast", toast);
        }
        CardMode::Toast => {
            let (title, body) = match toast {
                GearToast::Synced { title_ko, lines } => (
                    format!("동기화했어요 · {title_ko}"),
                    lines.iter().map(|l| format!("{} {}", l.part_ko, l.short_ko)).collect::<Vec<_>>().join("\n"),
                ),
                GearToast::Nudge { nudge } => (format!("{} · {}", nudge.title_ko, nudge.line_ko), nudge.hint_ko.clone()),
            };
            let _ = app.notification().builder().title(title).body(body).show();
        }
    }
}

fn synced_toast(view: &GearView, slots: &[GearSlot]) -> GearToast {
    let lines = view
        .slots
        .iter()
        .filter(|s| slots.contains(&s.slot))
        .map(|s| ToastLine { part_ko: s.part_ko.clone(), short_ko: s.short_ko.clone(), bad: s.better_before || s.verdict == Verdict::Poor })
        .collect();
    GearToast::Synced { title_ko: format!("바뀐 장비 {}개", slots.len()), lines }
}

/// Takes what a sync read, saves it, and tells the screens. A failure keeps the gear and is said on the bar.
fn sync(app: &AppHandle, id: &str, source: SyncSource, text: Result<String, GearError>) -> GearPayload {
    let (outcome, after) = sync_store(&app.state::<AppState>(), &app.state::<Gear>(), id, source, text, now());
    announce_sync(app, id, outcome, after)
}

/// Reads character `id`'s confirmed PoB file into its gear and tree when it changed since its last import, and tells
/// the screens: when the file is saved, when the character becomes current, at start-up. Nothing when `id` is not the
/// current character or its file is not confirmed.
pub(crate) fn import_linked(app: &AppHandle, id: &str) {
    if let Some(imported) = characters::import_pob(&app.state::<AppState>(), &app.state::<Gear>(), id, false, now()) {
        announce_import(app, id, imported);
    }
}

/// Tells the screens what a read of the character's PoB file led to: the sync, and the tree when it was kept (the
/// tabs reload the selected build's checks on `builds-changed`).
pub(crate) fn announce_import(app: &AppHandle, id: &str, imported: characters::Imported) -> GearPayload {
    if imported.tree {
        let _ = app.emit("builds-changed", ());
    }
    announce_sync(app, id, imported.outcome, imported.after)
}

/// Tells the screens what a sync of character `id` led to: the new gear, a toast for changed items, and the AI
/// reviews the settings ask for.
pub(crate) fn announce_sync(app: &AppHandle, id: &str, outcome: Option<SyncOutcome>, after: AfterSync) -> GearPayload {
    let p = emit_changed(app);
    if let (Some(SyncOutcome::Changed { slots }), Some(view)) = (&outcome, &p.view) {
        show_toast(app, &synced_toast(view, slots));
        if after == AfterSync::Ai {
            for &slot in slots {
                let (app, id) = (app.clone(), id.to_string());
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = review_slot(&app, slot, false, Some(&id)).await {
                        eprintln!("{} AI 리뷰를 받지 못했어요: {e}", slot.label_ko());
                    }
                    emit_changed(&app);
                });
            }
        }
    }
    p
}

/// What a sync read for character `id` (chosen by the settings read with that id) goes into that character's gear and
/// is saved into its own folder, and its reminder starts over when it was read. Nothing changes when another
/// character's gear is in place by then: `None`, so no review starts either. The log's level goes with it only
/// while the progress is that character's; otherwise the snapshot takes PoB's.
pub(crate) fn sync_store(state: &AppState, gear: &Gear, id: &str, source: SyncSource, text: Result<String, GearError>, now: i64) -> (Option<SyncOutcome>, AfterSync) {
    let level = state.progress_if(id).map(|p| p.level).filter(|l| *l > 0);
    let outcome = {
        let mut held = gear.held.lock().unwrap();
        let Held { id: held_id, dir, store } = &mut *held;
        if held_id != id {
            return (None, store.settings.after);
        }
        let outcome = match text.and_then(|t| read_gear(&t)) {
            Ok(read) => Some(store.apply(read, source, now, level)),
            Err(e) => {
                store.fail(&e, source, now);
                None
            }
        };
        save(dir, store);
        (outcome, store.settings.after)
    };
    if outcome.0.is_some() {
        gear.nudgers.lock().unwrap().entry(id.to_string()).or_default().synced();
    }
    outcome
}

fn read_file(path: Option<&str>) -> Result<String, GearError> {
    read_pob_file(Path::new(path.ok_or(GearError::NoFile)?))
}

/// A PoB file's text; a file that is gone says so ("파일을 못 찾았어요").
pub(crate) fn read_pob_file(path: &Path) -> Result<String, GearError> {
    std::fs::read_to_string(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => GearError::Missing,
        _ => GearError::File(e.to_string()),
    })
}

/// Asks the AI about one slot, or gives back the saved answer to the same question. `for_id`: only for that
/// character, refused once another is in place (a review started by a sync).
async fn review_slot(app: &AppHandle, slot: GearSlot, again: bool, for_id: Option<&str>) -> Result<Review, String> {
    let state = app.state::<AppState>();
    // Where the answer is kept, read when asking: a switch while the AI answers does not move it (spec 6.3).
    let origin = state.origin();
    let (build, plan) = origin
        .build
        .clone()
        .and_then(|b| state.plan_of(b))
        .ok_or("빌드를 먼저 골라 주세요. 코치 창의 빌드 가이드에서 고를 수 있어요.")?;
    let Held { dir, store, .. } = app.state::<Gear>().held.lock().unwrap().clone();
    if dir != origin.dir || for_id.is_some_and(|id| id != origin.id) {
        return Err(SWITCHING.into());
    }
    let ask = review_request(&store, &plan, slot).ok_or("이 부위에는 리뷰할 장비가 없거나, 지금 레벨의 빌드 단계가 없어요.")?;
    let key = cache_key(&ask);
    if !again {
        if let Some(answer) = state.saved_review(&key).as_ref().and_then(Answer::of) {
            return Ok(Review::Saved(answer));
        }
    }
    let GearAsk { request, item, mods, open_slots, app: app_eval, stage_ko, item_key, .. } = ask;
    let (verdict, by, skips) = match ai::evaluate_item(request, &account_check::order(app, None).0).await {
        Ok(answer) => answer,
        Err(e) => {
            account_check::refresh(app, &e.failed());
            return Err(e.message_ko());
        }
    };
    account_check::refresh(app, &ai::failed(&skips));
    let record = serde_json::json!({
        "build": build, "stage": stage_ko, "item": item, "openSlots": open_slots, "mode": "detailed",
        "app": app_eval, "mods": mods, "verdict": verdict, "model": by.label(), "key": key,
        "itemKey": item_key, "source": "gear", "slot": slot,
    });
    if let Err(e) = store::append_item_eval(&origin.dir, &record) {
        eprintln!("평가 기록을 저장하지 못했어요: {e}");
    }
    let _ = app.emit("items-changed", ());
    Ok(Review::Answered(Answer { verdict, model: by.label().to_string(), at: chrono::Local::now().to_rfc3339() }))
}

#[tauri::command]
pub fn get_gear(app: AppHandle) -> GearPayload {
    payload(&app)
}

/// "지금 동기화": the chosen file with ② (with the tree in it, when it is the character's confirmed file), else the
/// clipboard, read once.
#[tauri::command]
pub fn gear_sync_now(app: AppHandle) -> GearPayload {
    let (id, settings) = app.state::<Gear>().settings();
    match settings.method {
        SyncSource::File => match characters::import_pob(&app.state::<AppState>(), &app.state::<Gear>(), &id, true, now()) {
            Some(imported) => announce_import(&app, &id, imported),
            None => sync(&app, &id, SyncSource::File, read_file(settings.watch_path.as_deref())),
        },
        SyncSource::Code | SyncSource::Item => {
            let text = app.clipboard().read_text().unwrap_or_default();
            sync(&app, &id, SyncSource::Code, Ok(text))
        }
    }
}

#[tauri::command]
pub async fn gear_review(app: AppHandle, slot: GearSlot, again: bool) -> Result<Review, String> {
    review_slot(&app, slot, again, None).await
}

/// Saves the sync settings of the gear in place. A file or "빌드 코드" picked here is the player's own choice for that
/// character, which finding files never replaces (spec 6.6 #5).
#[tauri::command]
pub fn gear_save_settings(app: AppHandle, id: String, settings: GearSettings) -> Result<GearPayload, String> {
    save_settings(&app.state::<AppState>(), &app.state::<Gear>(), &id, settings)?;
    Ok(emit_changed(&app))
}

/// Saves character `id`'s sync settings, from a form read for that character: refused when another character's gear
/// is in place by then, so a form left open across a switch never writes one character's file into another's.
pub(crate) fn save_settings(state: &AppState, gear: &Gear, id: &str, settings: GearSettings) -> Result<(), String> {
    let before = {
        let mut held = gear.held.lock().unwrap();
        let Held { id: held_id, dir, store } = &mut *held;
        if held_id != id {
            return Err(SWITCHING.into());
        }
        let mut next = store.clone();
        let before = std::mem::replace(&mut next.settings, settings.clone());
        next.save(dir).map_err(|e| format!("설정을 저장하지 못했어요: {e}"))?;
        *store = next;
        before
    };
    if let Err(e) = characters::note_gear_choice(state, id, &before, &settings) {
        eprintln!("고른 동기화 방법을 캐릭터 기록에 적지 못했어요: {e}");
    }
    Ok(())
}

/// The system's open-file dialog for a PoB `.xml`; `None` when the player closes it.
#[tauri::command]
pub async fn gear_pick_file(app: AppHandle) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog().file().set_title("지켜볼 Path of Building 파일").add_filter("PoB 빌드", &["xml"]).blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(picked.and_then(|p| p.into_path().ok()).map(|p| p.display().to_string()))
}

/// ③ "내 장비로 저장": the item evaluation saved at `at` goes into its slot, whose name comes back. A ring goes
/// where the worse ring is.
#[tauri::command]
pub fn gear_save_evaluated(app: AppHandle, at: String) -> Result<String, String> {
    let slot = save_evaluated(&app.state::<AppState>(), &app.state::<Gear>(), &at, now())?;
    emit_changed(&app);
    Ok(slot.label_ko().to_string())
}

/// The item evaluation saved at `at`, in the folder of the gear in place, goes into that gear's slot, placed by that
/// character's build. Refused when the records or the gear in place are another character's by then.
pub(crate) fn save_evaluated(state: &AppState, gear: &Gear, at: &str, now: i64) -> Result<GearSlot, String> {
    let (id, dir) = {
        let held = gear.held.lock().unwrap();
        (held.id.clone(), held.dir.clone())
    };
    let record = store::list_item_evals(&dir, SAVED_SCAN)
        .into_iter()
        .find(|r| r["at"].as_str() == Some(at))
        .ok_or("저장할 평가를 찾지 못했어요.")?;
    let item = GearItem::from_evaluated(&record["item"]).ok_or("이 아이템은 장비로 저장할 수 없어요.")?;
    // The build of the same character as the gear, or none.
    let origin = state.origin();
    if origin.id != id {
        return Err(SWITCHING.into());
    }
    let plan = origin.build.and_then(|b| state.plan_of(b)).map(|(_, p)| p);
    let mut held = gear.held.lock().unwrap();
    let Held { id: held_id, dir: held_dir, store } = &mut *held;
    // The item and the plan are that character's: they go into its gear only.
    if *held_id != id {
        return Err(SWITCHING.into());
    }
    let slot = place(store, plan.as_deref(), &item).ok_or("어느 부위에 끼는 아이템인지 알 수 없어요.")?;
    store.put_item(slot, item, now);
    save(held_dir, store);
    Ok(slot)
}

/// "다시 동기화할 때예요" for a log line of character `id`, the current one, when it is due. Only lines the progress
/// applied come here (a party member's level-up never does). `level` is the progress's level after the line;
/// `game_running` is asked only when a reminder could be due. None while another character's gear is in place (a
/// switch came after the line was read): the reminder would be worked out with that character's sync.
pub(crate) fn nudge_for(gear: &Gear, id: &str, event: &LogEvent, level: u8, now: i64, game_running: &dyn Fn() -> bool) -> Option<Nudge> {
    let (held_id, settings, last) = {
        let held = gear.held.lock().unwrap();
        (held.id.clone(), held.store.settings.clone(), last_sync(&held.store))
    };
    if level > 0 {
        gear.nudgers.lock().unwrap().entry(id.to_string()).or_default().set_level(level);
    }
    // No reminder before a first sync or with both turned off: no need to look for the game window.
    if held_id != id || last.is_none() || !(settings.nudge_level || settings.nudge_town) {
        return None;
    }
    let running = game_running();
    gear.nudgers.lock().unwrap().entry(id.to_string()).or_default().on_event(event, now, running, &settings, last)
}

/// Shows a reminder over the game and on the sync bar.
pub(crate) fn show_nudge(app: &AppHandle, nudge: Nudge) {
    show_toast(app, &GearToast::Nudge { nudge });
    emit_changed(app);
}

/// Whether the game is running, for the reminders.
pub(crate) fn game_running() -> bool {
    gamewin::find_game_window().is_some()
}

/// A file's modified time, Unix milliseconds; `None` when it is gone.
pub(crate) fn modified_ms(path: &Path) -> Option<i64> {
    let time = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    Some(match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => d.as_millis() as i64,
        Err(e) => -(e.duration().as_millis() as i64),
    })
}

/// ② The current character's confirmed PoB file: read into the gear and tree whenever its time differs from the last
/// import's, while the player has "바뀌면 바로" on. The time is kept in `character.json`, so a save made while the
/// app was off, or while another character was current, is read when the character is current again.
pub fn run_watch(app: AppHandle) {
    loop {
        std::thread::sleep(WATCH_EVERY);
        let id = app.state::<AppState>().current_id();
        import_linked(&app, &id);
    }
}
