//! 내 장비 in the app (design 2026-12-20): syncing gear from a PoB code on the clipboard (read once per press of
//! "지금 동기화") or from a watched `.xml` file, saving one evaluated item to its slot, reminders from the game
//! log, and the AI review of one slot. Nothing here reads the game's memory or screen or sends it input; the
//! AI gets the item, the build's wishes and the resistances, never a character or account name or the code.

use crate::account_check;
use crate::ai;
use crate::commands::AppState;
use crate::gamewin;
use crate::store::{self, CardMode};
use coach_core::comparison::{compare, compare_to, reference_slot, slot_for, Comparison};
use coach_core::item::ParsedItem;
use coach_core::odds::WantedRank;
use coach_core::progress::ItemCard;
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

/// The app's gear: `gear.json` and the reminder state.
pub struct Gear {
    store: Mutex<GearStore>,
    nudger: Mutex<Nudger>,
    // Gear snapshots have no character ID. Compare only the slots bound to this exact snapshot.
    confirmed: Mutex<Confirmed>,
}

// A plan's Arc changes on every restart. Bind only to the tracked log, character
// and selected build file. Persist neither names nor paths in the comparison cache.
type Owner = String;

fn digest(data: impl AsRef<[u8]>) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(64);
    for byte in Sha256::digest(data) {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

pub(crate) fn owner_key(path: &Path, character: &str, build: &str) -> Owner {
    digest(format!("{}\0{character}\0{build}", path.display()))
}

pub(crate) fn owner(state: &AppState) -> Option<Owner> {
    let (build, _) = state.selected_plan()?;
    let t = state.tracking.lock().unwrap();
    Some(owner_key(t.log_path.as_ref()?, t.progress.character.as_deref()?, &build))
}

const COMPARISON_FILE: &str = "history/gear-comparison.json";

#[derive(Default, Serialize, serde::Deserialize)]
struct Confirmed {
    owner: Option<Owner>,
    slots: BTreeMap<GearSlot, i64>,
    watched: Option<String>,
    snapshot: String,
}

impl Confirmed {
    fn fingerprint(store: &GearStore) -> String {
        let bytes = serde_json::to_vec(&(&store.current, &store.last)).expect("serializable gear");
        digest(bytes)
    }

    fn load(dir: &Path, store: &GearStore) -> Self {
        std::fs::read(dir.join(COMPARISON_FILE)).ok()
            .and_then(|data| serde_json::from_slice::<Self>(&data).ok())
            .filter(|saved| saved.snapshot == Self::fingerprint(store))
            .unwrap_or_default()
    }

    fn save(&mut self, dir: &Path, store: &GearStore) {
        self.snapshot = Self::fingerprint(store);
        if let Err(e) = store::save_json(&dir.join(COMPARISON_FILE), self) {
            eprintln!("장비 비교 기준을 저장하지 못했어요. {e}");
        }
    }

    fn single(&mut self, current: Option<Owner>, slot: GearSlot, at: i64) {
        if current.is_none() || self.owner != current {
            *self = Self::default();
        }
        if current.is_some() {
            self.owner = current;
            self.slots.insert(slot, at);
        }
    }

    fn synced(&mut self, current: Option<Owner>, store: &GearStore, auto: bool) {
        let watched = store.settings.watch_path.as_ref().map(digest);
        let same_file = watched.is_some() && watched == self.watched && self.owner == current;
        *self = Self::default();
        // An unattended update to a previous character's file cannot confirm a new owner.
        if auto && !same_file { return; }
        if let (Some(current), Some(snapshot)) = (current, store.current.as_ref()) {
            self.owner = Some(current);
            self.slots = snapshot.items.keys().map(|s| (*s, snapshot.synced_at)).collect();
            if snapshot.source == SyncSource::File { self.watched = watched; }
        }
    }
}

impl Gear {
    pub fn load(data_dir: &Path) -> Gear {
        let store = GearStore::load(data_dir);
        let confirmed = Confirmed::load(data_dir, &store);
        Gear { store: Mutex::new(store), nudger: Mutex::default(), confirmed: Mutex::new(confirmed) }
    }

    fn baseline(&self, current: Option<Owner>, slot: GearSlot) -> Result<(GearItem, i64), &'static str> {
        let current = current.ok_or("추적 캐릭터와 빌드 확인 필요")?;
        let store = self.store.lock().unwrap();
        let item = store.current.as_ref().and_then(|s| s.items.get(&slot)).ok_or("내 장비에 같은 부위를 저장해 주세요")?;
        let confirmed = self.confirmed.lock().unwrap();
        let at = confirmed.slots.get(&slot).filter(|_| confirmed.owner.as_ref() == Some(&current))
            .ok_or("이 캐릭터로 내 장비를 동기화해 주세요")?;
        Ok((item.clone(), *at))
    }
}

/// Alternate comparison is owned exclusively by the current evaluation card.
pub fn copied_comparison(card: &ItemCard, wanted: &[WantedRank], parsed: &ParsedItem) -> Result<Comparison, &'static str> {
    if reference_slot(&card.item)? != reference_slot(parsed)? {
        return Err("후보와 같은 부위의 장비를 복사해 주세요");
    }
    if parsed.has_headers && !parsed.advanced { return Err("비교할 장비의 옵션을 다시 복사해 주세요"); }
    let saved = GearItem::from_evaluated(&serde_json::json!(parsed)).ok_or("비교할 장비를 읽지 못했어요")?;
    compare_to(&card.item, &card.mods, &saved, now(), wanted, true)
}

pub fn comparison(app: &AppHandle, card: &ItemCard, wanted: &[WantedRank]) -> Comparison {
    let gear = app.state::<Gear>();
    let current = owner(&app.state::<AppState>());
    let result = if reference_slot(&card.item) == Ok("반지") {
        let rings = [GearSlot::RingLeft, GearSlot::RingRight].into_iter()
            .filter_map(|slot| gear.baseline(current.clone(), slot).ok().map(|(item, at)| (slot, item, at)))
            .collect::<Vec<_>>();
        ring_for(&card.item, &rings).and_then(|(slot, saved, at)| {
            let mut result = compare(&card.item, &card.mods, saved, *at, wanted)?;
            if let Comparison::Ready { slot: label, .. } = &mut result { *label = slot.label_ko(); }
            Ok(result)
        })
    } else {
        slot_for(&card.item).and_then(|slot| {
            let (saved, at) = gear.baseline(current, slot)?;
            compare(&card.item, &card.mods, &saved, at, wanted)
        })
    };
    result.unwrap_or_else(|reason| Comparison::Deferred { reason })
}

// Never guess a side when both rings fit. Prefer a unique base, then exact implicit rolls.
fn ring_for<'a>(candidate: &ParsedItem, rings: &'a [(GearSlot, GearItem, i64)]) -> Result<&'a (GearSlot, GearItem, i64), &'static str> {
    match rings {
        [] => Err("내 장비에 반지를 동기화해 주세요"),
        [one] => Ok(one),
        _ => {
            let data = coach_core::mods::ModData::bundled();
            let base = data.base_of(candidate).ok_or("반지 종류 확인 필요")?;
            let same_base = |item: &GearItem| data.base_of(&item.to_parsed()).is_some_and(|b| b.ko == base.ko);
            let mut bases = rings.iter().filter(|(_, item, _)| same_base(item));
            if let (Some(one), None) = (bases.next(), bases.next()) { return Ok(one); }
            let mut same = rings.iter().filter(|(_, item, _)| same_base(item) && item.implicits == candidate.implicits);
            match (same.next(), same.next()) {
                (Some(one), None) => Ok(one),
                _ => Err("비교할 반지를 직접 복사해 주세요"),
            }
        }
    }
}

pub fn clear_comparison(app: &AppHandle) {
    // Closing invalidates in-flight work and drops the per-card copy. The next
    // candidate always checks the current owner against the last saved sync.
    crate::hotkeys::close_card(app);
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
    gem_sync: crate::gem_sync::Status,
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

/// Saved AI answers, newest first: by question key and by item key.
fn saved_answers(dir: &Path) -> (HashMap<String, Answer>, HashMap<String, Answer>) {
    let mut by_key = HashMap::new();
    let mut by_item = HashMap::new();
    for record in store::list_item_evals(dir, SAVED_SCAN) {
        let Some(answer) = Answer::of(&record) else { continue };
        if let Some(key) = record["key"].as_str() {
            by_key.entry(key.to_string()).or_insert_with(|| answer.clone());
        }
        let item_key = record["itemKey"].as_str().map(str::to_string).or_else(|| GearItem::from_evaluated(&record["item"]).map(|i| i.key()));
        if let Some(item_key) = item_key {
            by_item.entry(item_key).or_insert(answer);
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
    let store = app.state::<Gear>().store.lock().unwrap().clone();
    let view = gear_view(&store, plan.as_deref());
    let reviews = match (&plan, &view) {
        (Some(plan), Some(_)) => reviews(&state.data_dir, &store, plan),
        _ => BTreeMap::new(),
    };
    let nudger = app.state::<Gear>().nudger.lock().unwrap().clone();
    GearPayload {
        gem_sync: state.marks_view().gem_sync,
        view,
        last: store.last.clone(),
        next_nudge_level: if store.settings.nudge_level { nudger.next_level(last_sync(&store)) } else { None },
        nudge: nudger.pending().cloned(),
        settings: store.settings,
        reviews,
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
fn sync(app: &AppHandle, source: SyncSource, text: Result<String, GearError>, auto: bool) -> GearPayload {
    let current = owner(&app.state::<AppState>());
    let level = {
        let l = app.state::<AppState>().tracking.lock().unwrap().progress.level;
        (l > 0).then_some(l)
    };
    let gear = app.state::<Gear>();
    let mut gems = None;
    let (outcome, after, owner) = {
        let mut store = gear.store.lock().unwrap();
        let mut next = store.clone();
        let mut outcome = match text.and_then(|t| read_gear(&t)) {
            Ok(mut read) => {
                gems = read.gems.take();
                Some(next.apply(read, source, now(), level))
            }
            Err(e) => {
                next.fail(&e, source, now());
                None
            }
        };
        let saved = next.save(&app.state::<AppState>().data_dir);
        let mut confirmed = gear.confirmed.lock().unwrap();
        if let Err(e) = saved {
            store.last = Some(SyncResult {
                source, at: now(),
                outcome: SyncOutcome::Failed {
                    reason_ko: "내 장비를 저장하지 못했어요".into(), hint_ko: e.to_string(),
                },
            });
            outcome = None;
            confirmed.slots.clear();
        } else {
            *store = next;
            if outcome.is_some() {
                confirmed.synced(current, &store, auto);
            } else {
                confirmed.slots.clear();
            }
        }
        confirmed.save(&app.state::<AppState>().data_dir, &store);
        (outcome, store.settings.after, confirmed.owner.clone())
    };
    crate::hotkeys::close_card(app);
    if outcome.is_some() {
        gear.nudger.lock().unwrap().synced();
        crate::gem_sync::sync(&app.state::<AppState>(), owner.as_deref(), gems);
        crate::commands::emit_progress(app);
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
        if let Some(answer) = store::find_item_eval(&state.data_dir, &key).as_ref().and_then(Answer::of) {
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
    if let Err(e) = store::append_item_eval(&state.data_dir, &record) {
        eprintln!("평가 기록을 저장하지 못했어요: {e}");
    }
    let _ = app.emit("items-changed", ());
    Ok(Review::Answered(Answer { verdict, model: by.label().to_string(), at: chrono::Local::now().to_rfc3339() }))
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
        SyncSource::File => sync(&app, SyncSource::File, read_file(settings.watch_path.as_deref()), false),
        SyncSource::Code | SyncSource::Item => {
            let text = app.clipboard().read_text().unwrap_or_default();
            sync(&app, SyncSource::Code, Ok(text), false)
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
    let current = owner(&state);
    let plan = state.selected_plan().map(|(_, p)| p);
    let slot = {
        let gear = app.state::<Gear>();
        let mut store = gear.store.lock().unwrap();
        let slot = place(&store, plan.as_deref(), &item).ok_or("어느 부위에 끼는 아이템인지 알 수 없어요.")?;
        let at = now();
        let mut next = store.clone();
        next.put_item(slot, item, at);
        next.save(&state.data_dir).map_err(|e| format!("장비를 저장하지 못했어요. {e}"))?;
        *store = next;
        let mut confirmed = gear.confirmed.lock().unwrap();
        // Updating one slot doesn't change the timestamps of other synced slots.
        gear.nudger.lock().unwrap().synced();
        confirmed.single(current, slot, at);
        confirmed.save(&state.data_dir, &store);
        slot
    };
    crate::hotkeys::close_card(&app);
    emit_changed(&app);
    Ok(slot.label_ko().to_string())
}

pub fn reset_reminders(app: &AppHandle) {
    clear_comparison(app);
    crate::guide::close(app);
    *app.state::<Gear>().nudger.lock().unwrap() = Nudger::default();
    emit_changed(app);
}

/// Only area changes and events for the tracked character reach the nudger.
pub fn on_log_event(app: &AppHandle, event: &LogEvent) {
    let gear = app.state::<Gear>();
    let (settings, last) = {
        let store = gear.store.lock().unwrap();
        (store.settings.clone(), last_sync(&store))
    };
    let level = app.state::<AppState>().tracking.lock().unwrap().progress.level;
    if level > 0 {
        gear.nudger.lock().unwrap().set_level(level);
    }
    // No reminder before a first sync or with both turned off: no need to look for the game window.
    if last.is_none() || !(settings.nudge_level || settings.nudge_town) {
        return;
    }
    let game_running = gamewin::find_game_window().is_some();
    let nudge = gear.nudger.lock().unwrap().on_event(event, now(), game_running, &settings, last);
    if let Some(nudge) = nudge {
        // Reminders do not change the last synced snapshot or a visible comparison.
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
                sync(&app, SyncSource::File, text, true);
            }
            Some((p, _)) if *p == path => {}
            _ => seen = Some((path, time)),
        }
    }
}

#[cfg(test)]
mod comparison_tests {
    use super::*;
    use coach_core::{gear::GearRead, item::parse_item};

    fn owner() -> Owner {
        owner_key(Path::new("Client.txt"), "one", "build.json")
    }

    fn bow() -> GearItem {
        let text = include_str!("../../crates/coach-core/tests/fixtures/items/ko-magic-bow-advanced.txt");
        GearItem::from_evaluated(&serde_json::json!(parse_item(text).unwrap())).unwrap()
    }

    #[test]
    fn a_saved_slot_survives_restart_only_for_its_owner_and_snapshot() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let active = owner();
        let slot = GearSlot::Weapon;
        let mut store = GearStore::default();
        store.put_item(slot, bow(), 100);
        store.save(dir).unwrap();
        let lookup = |key| Gear::load(dir).baseline(key, slot);
        assert!(lookup(Some(active.clone())).is_err(), "unbound legacy gear");
        let mut confirmed = Confirmed::default();
        confirmed.single(Some(active.clone()), GearSlot::Body, 101);
        confirmed.save(dir, &store);
        assert!(lookup(Some(active.clone())).is_err(), "one saved slot cannot confirm the others");
        confirmed.single(Some(active.clone()), slot, 102);
        confirmed.save(dir, &store);
        assert_eq!(lookup(Some(owner())).unwrap().1, 102);
        assert!(lookup(None).is_err());
        for (log, name, build) in [
            ("other.txt", "one", "build.json"), ("Client.txt", "two", "build.json"), ("Client.txt", "one", "other.json"),
        ] {
            assert!(lookup(Some(owner_key(Path::new(log), name, build))).is_err());
        }
        store.current.as_mut().unwrap().items.get_mut(&slot).unwrap().quality = Some(17);
        store.save(dir).unwrap();
        assert!(lookup(Some(owner())).is_err(), "unrelated edit, even at the same second");
        std::fs::write(dir.join(COMPARISON_FILE), b"broken").unwrap();
        assert!(lookup(Some(owner())).is_err());
    }

    #[test]
    fn a_reminder_leaves_the_last_sync_intact_but_a_failed_sync_does_not_confirm_it() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut read = GearRead::default();
        read.items.insert(GearSlot::Weapon, bow());
        let mut store = GearStore::default();
        store.apply(read, SyncSource::Code, 100, Some(6));
        store.save(dir).unwrap();
        let mut confirmed = Confirmed::default();
        confirmed.synced(Some(owner()), &store, false);
        confirmed.save(dir, &store);
        let gear = Gear::load(dir);
        let settings = GearSettings { nudge_town: true, ..Default::default() };
        let event = LogEvent::AreaEntered { level: 12, area_id: "G1_town".into() };
        let nudge = gear.nudger.lock().unwrap().on_event(&event, 1000, true, &settings, last_sync(&store));
        assert!(nudge.is_some());
        assert_eq!(gear.baseline(Some(owner()), GearSlot::Weapon).unwrap().1, 100);
        store.fail(&GearError::NoItems, SyncSource::Code, 110);
        store.save(dir).unwrap();
        assert!(Gear::load(dir).baseline(Some(owner()), GearSlot::Weapon).is_err());
    }

    #[test]
    fn ring_side_requires_a_unique_match() {
        let ring = |base| {
            let text = format!("아이템 종류: 반지\n아이템 희귀도: 일반\n{base}\n--------\n아이템 레벨: 7\n");
            GearItem::from_evaluated(&serde_json::json!(parse_item(&text).unwrap())).unwrap()
        };
        let mut rings = [(GearSlot::RingLeft, ring("루비 반지"), 7), (GearSlot::RingRight, ring("청금석 반지"), 7)];
        let candidate = rings[1].1.to_parsed();
        assert_eq!(ring_for(&candidate, &rings).unwrap().0, GearSlot::RingRight);
        rings[0].1 = rings[1].1.clone();
        assert!(ring_for(&candidate, &rings).is_err());
        assert!(ring_for(&candidate, &[]).is_err());
    }

    #[test]
    fn auto_sync_must_follow_an_explicit_sync_of_that_file_for_this_character() {
        let active = owner();
        let mut scope = Confirmed::default();
        let mut store = GearStore::default();
        store.settings.watch_path = Some("sample.xml".into());
        let mut read = GearRead::default();
        read.items.insert(GearSlot::Weapon, bow());
        store.apply(read.clone(), SyncSource::File, 100, None);
        scope.synced(Some(active.clone()), &store, true);
        assert!(scope.slots.is_empty());
        scope.synced(Some(active.clone()), &store, false);
        assert_eq!(scope.slots[&GearSlot::Weapon], 100);
        store.apply(read, SyncSource::File, 110, None);
        scope.synced(Some(active.clone()), &store, true);
        assert_eq!(scope.slots[&GearSlot::Weapon], 110);
        scope.synced(Some("two".into()), &store, true);
        assert!(scope.slots.is_empty());
    }
}
