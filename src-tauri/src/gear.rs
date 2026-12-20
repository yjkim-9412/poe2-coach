//! 내 장비 in the app (design 2026-12-20): syncing gear from a PoB code on the clipboard (read once per press of
//! "지금 동기화") or from a watched `.xml` file, saving one evaluated item to its slot, reminders from the game
//! log, and the AI review of one slot. Nothing here reads the game's memory or screen or sends it input; the
//! AI gets the item, the build's wishes and the resistances, never a character or account name or the code.

use crate::account_check;
use crate::ai;
use crate::commands::AppState;
use crate::gamewin;
use crate::store::{self, CardMode};
use coach_core::gear::{read_gear, GearError, GearItem, GearSettings, GearSlot, GearStore, SyncOutcome, SyncResult, SyncSource, AfterSync};
use coach_core::gear_sync::{LastSync, Nudge, Nudger};
use coach_core::gear_view::{gear_view, review_request, GearAsk, GearView, Verdict};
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

/// The app's gear: `gear.json` and the reminder state.
pub struct Gear {
    store: Mutex<GearStore>,
    nudger: Mutex<Nudger>,
}

impl Gear {
    pub fn load(data_dir: &Path) -> Gear {
        Gear { store: Mutex::new(GearStore::load(data_dir)), nudger: Mutex::new(Nudger::default()) }
    }
}

/// A slot's AI review, as the side panel shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Review {
    None,
    /// The same question was answered before.
    Saved { verdict: ItemVerdict, model: String, at: String },
    Answered { verdict: ItemVerdict, model: String, at: String },
    /// The same item was answered under other build rules: shown as "예전 기준".
    Stale { verdict: ItemVerdict, model: String, at: String },
}

/// `get_gear`: everything the 내 장비 tab shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GearPayload {
    view: Option<GearView>,
    last: Option<SyncResult>,
    settings: GearSettings,
    nudge: Option<Nudge>,
    reviews: BTreeMap<GearSlot, Review>,
    next_nudge_level: Option<u8>,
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

fn now() -> i64 {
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

struct SavedAnswer {
    verdict: ItemVerdict,
    model: String,
    at: String,
}

/// Saved AI answers, newest first: by question key and by item key.
fn saved_answers(dir: &Path) -> (HashMap<String, SavedAnswer>, HashMap<String, SavedAnswer>) {
    let mut by_key = HashMap::new();
    let mut by_item = HashMap::new();
    for record in store::list_item_evals(dir, SAVED_SCAN) {
        let Ok(verdict) = serde_json::from_value::<ItemVerdict>(record["verdict"].clone()) else { continue };
        let answer = || SavedAnswer {
            verdict: verdict.clone(),
            model: record["model"].as_str().unwrap_or("AI").to_string(),
            at: record["at"].as_str().unwrap_or_default().to_string(),
        };
        if let Some(key) = record["key"].as_str() {
            by_key.entry(key.to_string()).or_insert_with(answer);
        }
        let item_key = record["itemKey"].as_str().map(str::to_string).or_else(|| GearItem::from_evaluated(&record["item"]).map(|i| i.key()));
        if let Some(item_key) = item_key {
            by_item.entry(item_key).or_insert_with(answer);
        }
    }
    (by_key, by_item)
}

fn reviews(dir: &Path, store: &GearStore, plan: &coach_core::plan::ResolvedPlan) -> BTreeMap<GearSlot, Review> {
    let (by_key, by_item) = saved_answers(dir);
    GearSlot::ALL
        .into_iter()
        .filter_map(|slot| {
            let ask = review_request(store, plan, slot)?;
            let review = if let Some(a) = by_key.get(&cache_key(&ask)) {
                Review::Saved { verdict: a.verdict.clone(), model: a.model.clone(), at: a.at.clone() }
            } else if let Some(a) = by_item.get(&ask.item_key) {
                Review::Stale { verdict: a.verdict.clone(), model: a.model.clone(), at: a.at.clone() }
            } else {
                Review::None
            };
            Some((slot, review))
        })
        .collect()
}

fn payload(app: &AppHandle) -> GearPayload {
    let state = app.state::<AppState>();
    let plan = state.selected_plan().map(|(_, p)| p);
    let store = app.state::<Gear>().store.lock().unwrap().clone();
    let view = gear_view(&store, plan.as_deref());
    let reviews = match (&plan, &view) {
        (Some(plan), Some(_)) => reviews(&state.data_dir, &store, plan),
        _ => BTreeMap::new(),
    };
    let nudger = app.state::<Gear>().nudger.lock().unwrap().clone();
    GearPayload {
        view,
        last: store.last.clone(),
        next_nudge_level: if store.settings.nudge_level { nudger.next_level(last_sync(&store)) } else { None },
        nudge: nudger.pending().cloned(),
        settings: store.settings,
        reviews,
    }
}

fn save(app: &AppHandle, store: &GearStore) {
    if let Err(e) = store.save(&app.state::<AppState>().data_dir) {
        eprintln!("장비 목록을 저장하지 못했어요: {e}");
    }
}

fn emit_changed(app: &AppHandle) -> GearPayload {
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
fn sync(app: &AppHandle, source: SyncSource, text: Result<String, GearError>) -> GearPayload {
    let level = {
        let l = app.state::<AppState>().tracking.lock().unwrap().progress.level;
        (l > 0).then_some(l)
    };
    let gear = app.state::<Gear>();
    let (outcome, after) = {
        let mut store = gear.store.lock().unwrap();
        let outcome = match text.and_then(|t| read_gear(&t)) {
            Ok(read) => Some(store.apply(read, source, now(), level)),
            Err(e) => {
                store.fail(&e, source, now());
                None
            }
        };
        save(app, &store);
        (outcome, store.settings.after)
    };
    if outcome.is_some() {
        gear.nudger.lock().unwrap().synced();
    }
    let p = emit_changed(app);
    if let (Some(SyncOutcome::Changed { slots }), Some(view)) = (&outcome, &p.view) {
        show_toast(app, &synced_toast(view, slots));
        if after == AfterSync::Ai {
            for &slot in slots {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = review_slot(&app, slot, false).await {
                        eprintln!("{} AI 리뷰를 받지 못했어요: {e}", slot.label_ko());
                    }
                    emit_changed(&app);
                });
            }
        }
    }
    p
}

fn read_file(path: Option<&str>) -> Result<String, GearError> {
    let path = path.ok_or(GearError::NoFile)?;
    std::fs::read_to_string(path).map_err(|e| GearError::File(e.to_string()))
}

/// Asks the AI about one slot, or gives back the saved answer to the same question.
async fn review_slot(app: &AppHandle, slot: GearSlot, again: bool) -> Result<Review, String> {
    let state = app.state::<AppState>();
    let (build, plan) = state.selected_plan().ok_or("빌드를 먼저 골라 주세요. 코치 창의 빌드 가이드에서 고를 수 있어요.")?;
    let store = app.state::<Gear>().store.lock().unwrap().clone();
    let ask = review_request(&store, &plan, slot).ok_or("이 부위에는 리뷰할 장비가 없거나, 지금 레벨의 빌드 단계가 없어요.")?;
    let key = cache_key(&ask);
    if !again {
        if let Some(record) = store::find_item_eval(&state.data_dir, &key) {
            if let Ok(verdict) = serde_json::from_value::<ItemVerdict>(record["verdict"].clone()) {
                let model = record["model"].as_str().unwrap_or("AI").to_string();
                return Ok(Review::Saved { verdict, model, at: record["at"].as_str().unwrap_or_default().to_string() });
            }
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
    if let Err(e) = store::append_item_eval(&state.data_dir, &record) {
        eprintln!("평가 기록을 저장하지 못했어요: {e}");
    }
    let _ = app.emit("items-changed", ());
    Ok(Review::Answered { verdict, model: by.label().to_string(), at: chrono::Local::now().to_rfc3339() })
}

#[tauri::command]
pub fn get_gear(app: AppHandle) -> GearPayload {
    payload(&app)
}

/// "지금 동기화": the chosen file with ②, else the clipboard, read once.
#[tauri::command]
pub fn gear_sync_now(app: AppHandle) -> GearPayload {
    let settings = app.state::<Gear>().store.lock().unwrap().settings.clone();
    match settings.method {
        SyncSource::File => sync(&app, SyncSource::File, read_file(settings.watch_path.as_deref())),
        SyncSource::Code | SyncSource::Item => {
            let text = app.clipboard().read_text().unwrap_or_default();
            sync(&app, SyncSource::Code, Ok(text))
        }
    }
}

#[tauri::command]
pub async fn gear_review(app: AppHandle, slot: GearSlot, again: bool) -> Result<Review, String> {
    review_slot(&app, slot, again).await
}

#[tauri::command]
pub fn gear_save_settings(app: AppHandle, settings: GearSettings) -> Result<GearPayload, String> {
    {
        let gear = app.state::<Gear>();
        let mut store = gear.store.lock().unwrap();
        store.settings = settings;
        store.save(&app.state::<AppState>().data_dir).map_err(|e| format!("설정을 저장하지 못했어요: {e}"))?;
    }
    Ok(emit_changed(&app))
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
    let state = app.state::<AppState>();
    let record = store::list_item_evals(&state.data_dir, SAVED_SCAN)
        .into_iter()
        .find(|r| r["at"].as_str() == Some(at.as_str()))
        .ok_or("저장할 평가를 찾지 못했어요.")?;
    let item = GearItem::from_evaluated(&record["item"]).ok_or("이 아이템은 장비로 저장할 수 없어요.")?;
    let places = GearSlot::for_item(&item);
    if places.is_empty() {
        return Err("어느 부위에 끼는 아이템인지 알 수 없어요.".to_string());
    }
    let plan = state.selected_plan().map(|(_, p)| p);
    let slot = {
        let gear = app.state::<Gear>();
        let mut store = gear.store.lock().unwrap();
        let view = gear_view(&store, plan.as_deref());
        let slot_view = |s: GearSlot| view.as_ref().and_then(|v| v.slots.iter().find(|x| x.slot == s));
        let same = places.iter().copied().find(|&s| slot_view(s).and_then(|v| v.item_key.as_deref()) == Some(item.key().as_str()));
        let empty = places.iter().copied().find(|&s| slot_view(s).is_none_or(|v| v.item.is_none()));
        let worst = places.iter().copied().max_by_key(|&s| slot_view(s).map_or(0, |v| v.verdict.rank()));
        let slot = same.or(empty).or(worst).unwrap_or(places[0]);
        store.put_item(slot, item, now());
        save(&app, &store);
        slot
    };
    emit_changed(&app);
    Ok(slot.label_ko().to_string())
}

/// Called with each game log line the app reads (watch.rs): "다시 동기화할 때예요" when it is due.
pub fn on_log_event(app: &AppHandle, event: &LogEvent) {
    let gear = app.state::<Gear>();
    let (settings, last) = {
        let store = gear.store.lock().unwrap();
        (store.settings.clone(), last_sync(&store))
    };
    let level = app.state::<AppState>().tracking.lock().unwrap().progress.level;
    let game_running = gamewin::find_game_window().is_some();
    let nudge = {
        let mut nudger = gear.nudger.lock().unwrap();
        if level > 0 {
            nudger.set_level(level);
        }
        nudger.on_event(event, now(), game_running, &settings, last)
    };
    if let Some(nudge) = nudge {
        show_toast(app, &GearToast::Nudge { nudge });
        emit_changed(app);
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// ② The watched file: re-read when its time changes, while the player has it on.
pub fn run_watch(app: AppHandle) {
    let mut seen: Option<(PathBuf, Option<SystemTime>)> = None;
    loop {
        std::thread::sleep(WATCH_EVERY);
        let settings = app.state::<Gear>().store.lock().unwrap().settings.clone();
        let path = match (&settings.method, settings.watch_auto, &settings.watch_path) {
            (SyncSource::File, true, Some(p)) => PathBuf::from(p),
            _ => {
                seen = None;
                continue;
            }
        };
        let time = modified(&path);
        match &seen {
            Some((p, t)) if *p == path && *t != time && time.is_some() => {
                seen = Some((path.clone(), time));
                let text = read_file(Some(&path.display().to_string()));
                sync(&app, SyncSource::File, text);
            }
            Some((p, _)) if *p == path => {}
            _ => seen = Some((path, time)),
        }
    }
}
