//! 내 장비 in the app (design 2026-12-20): syncing gear from a PoB code on the clipboard (read once per press of
//! "지금 동기화") or from a watched `.xml` file, saving one evaluated item to its slot, reminders from the game
//! log, and the AI review of one slot. Nothing here reads the game's memory or screen or sends it input; the
//! AI gets the item, the build's wishes and the resistances, never a character or account name or the code.

use coach_core::Lang;
use crate::account_check;
use crate::characters::{self, PobLine};
use crate::ai;
use crate::commands::{same_character, AppState};
use crate::gamewin;
use crate::store::{self, now, CardMode};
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
use std::time::Duration;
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

/// Each character's gear reminder state by id (spec 6.3: the reminders are kept per character and count only that
/// character's level-ups). The current character's `gear.json` is in [`AppState`]'s slot, with its records.
#[derive(Default)]
pub struct Gear {
    nudgers: Mutex<HashMap<String, Nudger>>,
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

const COMPARISON_FILE: &str = "shared/gear-comparison.json";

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
            eprintln!("{}", tr_format!("장비 비교 기준을 저장하지 못했어요. {e}", "Could not save gear comparison baseline: {e}"));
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
    /// The comparison baseline kept in the app folder (`data_dir`), for `store`, the current character's gear. Each
    /// character's reminders start empty.
    pub fn load(data_dir: &Path, store: &GearStore) -> Gear {
        Gear { nudgers: Mutex::default(), confirmed: Mutex::new(Confirmed::load(data_dir, store)) }
    }

    /// Character `id`'s reminder state.
    fn nudger(&self, id: &str) -> Nudger {
        self.nudgers.lock().unwrap().get(id).cloned().unwrap_or_default()
    }

    /// What `change` does to character `id`'s reminder state, under its lock.
    fn with_nudger<R>(&self, id: &str, change: impl FnOnce(&mut Nudger) -> R) -> R {
        change(self.nudgers.lock().unwrap().entry(id.to_string()).or_default())
    }

    /// Drops character `id`'s reminder state (a deleted character).
    pub(crate) fn forget(&self, id: &str) {
        self.nudgers.lock().unwrap().remove(id);
    }

    /// The item in `slot` of `store` (the current character's gear) with the time it was confirmed for `current`.
    fn baseline(&self, current: Option<Owner>, slot: GearSlot, store: &GearStore) -> Result<(GearItem, i64), &'static str> {
        let current = current.ok_or(tr!("추적 캐릭터와 빌드 확인 필요", "Verify tracked character and build first"))?;
        let item = store.current.as_ref().and_then(|s| s.items.get(&slot)).ok_or(tr!("내 장비에 같은 부위를 저장해 주세요", "Save this slot in My Gear first"))?;
        let confirmed = self.confirmed.lock().unwrap();
        let at = confirmed.slots.get(&slot).filter(|_| confirmed.owner.as_ref() == Some(&current))
            .ok_or(tr!("이 캐릭터로 내 장비를 동기화해 주세요", "Sync My Gear for this character first"))?;
        Ok((item.clone(), *at))
    }

    /// After a sync of `store` (saved) that read something (`read`) or failed: the baseline follows it and is saved
    /// in `data_dir`. The owner it is now confirmed for.
    fn after_sync(&self, data_dir: &Path, current: Option<Owner>, store: &GearStore, read: bool, auto: bool) -> Option<Owner> {
        let mut confirmed = self.confirmed.lock().unwrap();
        if read {
            confirmed.synced(current, store, auto);
        } else {
            confirmed.slots.clear();
        }
        confirmed.save(data_dir, store);
        confirmed.owner.clone()
    }

}

/// Alternate comparison is owned exclusively by the current evaluation card.
pub fn copied_comparison(card: &ItemCard, wanted: &[WantedRank], parsed: &ParsedItem) -> Result<Comparison, &'static str> {
    if reference_slot(&card.item)? != reference_slot(parsed)? {
        return Err(tr!("후보와 같은 부위의 장비를 복사해 주세요", "Copy an item for the same slot as the candidate"));
    }
    if parsed.has_headers && !parsed.advanced { return Err(tr!("비교할 장비의 옵션을 다시 복사해 주세요", "Copy the reference item's mods again (Ctrl+Alt+C)")); }
    let saved = GearItem::from_evaluated(&serde_json::json!(parsed)).ok_or(tr!("비교할 장비를 읽지 못했어요", "Could not parse the reference item"))?;
    compare_to(&card.item, &card.mods, &saved, now(), wanted, true)
}

pub fn comparison(app: &AppHandle, card: &ItemCard, wanted: &[WantedRank]) -> Comparison {
    let gear = app.state::<Gear>();
    let state = app.state::<AppState>();
    let current = owner(&state);
    let store = state.slot.lock().unwrap().gear.clone();
    let slots = coach_core::orbs::slots_for_item_class(&card.item.item_class);
    let result = if matches!(slots.as_slice(), [coach_core::plan::SlotKind::Ring1, coach_core::plan::SlotKind::Ring2]) {
        let rings = [GearSlot::RingLeft, GearSlot::RingRight].into_iter()
            .filter_map(|slot| gear.baseline(current.clone(), slot, &store).ok().map(|(item, at)| (slot, item, at)))
            .collect::<Vec<_>>();
        ring_for(&card.item, &rings).and_then(|(slot, saved, at)| {
            let mut result = compare(&card.item, &card.mods, saved, *at, wanted)?;
            if let Comparison::Ready { slot: label, .. } = &mut result { *label = slot.label(Lang::current()); }
            Ok(result)
        })
    } else {
        slot_for(&card.item).and_then(|slot| {
            let (saved, at) = gear.baseline(current, slot, &store)?;
            compare(&card.item, &card.mods, &saved, at, wanted)
        })
    };
    result.unwrap_or_else(|reason| Comparison::Deferred { reason })
}

// Never guess a side when both rings fit. Prefer a unique base, then exact implicit rolls.
fn ring_for<'a>(candidate: &ParsedItem, rings: &'a [(GearSlot, GearItem, i64)]) -> Result<&'a (GearSlot, GearItem, i64), &'static str> {
    match rings {
        [] => Err(tr!("내 장비에 반지를 동기화해 주세요", "Sync your rings in My Gear first")),
        [one] => Ok(one),
        _ => {
            let data = coach_core::mods::ModData::bundled();
            let base = data.base_of(candidate).ok_or(tr!("반지 종류 확인 필요", "Could not identify ring base type"))?;
            let same_base = |item: &GearItem| data.base_of(&item.to_parsed()).is_some_and(|b| b.ko == base.ko);
            let mut bases = rings.iter().filter(|(_, item, _)| same_base(item));
            if let (Some(one), None) = (bases.next(), bases.next()) { return Ok(one); }
            // The saved snapshot and the current client may use different languages.
            let candidate = GearItem::from_evaluated(&serde_json::json!(candidate))
                .ok_or(tr!("반지 종류 확인 필요", "Could not identify ring base type"))?;
            let mut same = rings.iter().filter(|(_, item, _)| {
                same_base(item) && item.localized(Lang::current()).implicits == candidate.implicits
            });
            match (same.next(), same.next()) {
                (Some(one), None) => Ok(one),
                _ => Err(tr!("비교할 반지를 직접 복사해 주세요", "Copy the specific ring you want to compare")),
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
    /// The character this gear is: a settings form saves with it, refused once another character's is in place.
    id: String,
    gem_sync: crate::gem_sync::Status,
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

/// The newest saved AI answers to the questions `keys` and about the items `items`: by question key from every folder
/// in `dirs` (the current character's first, spec 6.2), by item key from the current character's own records only.
/// The records are read only until every answer wanted is found, another character's only for questions still open.
fn saved_answers(dirs: &[PathBuf], keys: &[&str], items: &[&str]) -> (HashMap<String, Answer>, HashMap<String, Answer>) {
    let mut by_key = HashMap::new();
    let mut by_item = HashMap::new();
    for (i, dir) in dirs.iter().enumerate() {
        let own = i == 0;
        let open = |by_key: &HashMap<String, Answer>, by_item: &HashMap<String, Answer>| {
            keys.iter().any(|k| !by_key.contains_key(*k)) || (own && items.iter().any(|k| !by_item.contains_key(*k)))
        };
        if !open(&by_key, &by_item) {
            break;
        }
        store::scan_item_evals(dir, SAVED_SCAN, |record| {
            let Some(answer) = Answer::of(&record) else { return true };
            if let Some(key) = record["key"].as_str().filter(|k| keys.contains(k)) {
                by_key.entry(key.to_string()).or_insert_with(|| answer.clone());
            }
            if own {
                let item_key = record["itemKey"].as_str().map(str::to_string).or_else(|| GearItem::from_evaluated(&record["item"]).map(|i| i.key()));
                if let Some(item_key) = item_key.filter(|k| items.contains(&k.as_str())) {
                    by_item.entry(item_key).or_insert(answer);
                }
            }
            open(&by_key, &by_item)
        });
    }
    (by_key, by_item)
}

fn reviews(dirs: &[PathBuf], store: &GearStore, plan: &coach_core::plan::ResolvedPlan) -> BTreeMap<GearSlot, Review> {
    let asks: Vec<(GearSlot, String, String)> = GearSlot::ALL
        .into_iter()
        .filter_map(|slot| review_request(store, plan, slot).map(|ask| (slot, cache_key(&ask), ask.item_key)))
        .collect();
    let keys: Vec<&str> = asks.iter().map(|(_, key, _)| key.as_str()).collect();
    let items: Vec<&str> = asks.iter().map(|(_, _, item)| item.as_str()).collect();
    let (by_key, by_item) = saved_answers(dirs, &keys, &items);
    asks.into_iter()
        .map(|(slot, key, item)| {
            let review = match (by_key.get(&key), by_item.get(&item)) {
                (Some(a), _) => Review::Saved(a.clone()),
                (None, Some(a)) => Review::Stale(a.clone()),
                (None, None) => Review::None,
            };
            (slot, review)
        })
        .collect()
}

fn payload(app: &AppHandle) -> GearPayload {
    let state = app.state::<AppState>();
    let (origin, file, store) = {
        let slot = state.slot.lock().unwrap();
        (slot.origin(), slot.character.clone(), slot.gear.clone())
    };
    let plan = origin.plan(&state).map(|(_, p)| p);
    let id = origin.id;
    let pob = characters::pob_line(&file, &store.settings);
    let view = gear_view(&store, plan.as_deref());
    let reviews = match (&plan, &view) {
        (Some(plan), Some(_)) => reviews(&state.review_dirs(), &store, plan),
        _ => BTreeMap::new(),
    };
    let nudger = app.state::<Gear>().nudger(&id);
    GearPayload {
        id: id.clone(),
        gem_sync: state.marks_view().gem_sync,
        view,
        last: store.last_result(),
        next_nudge_level: if store.settings.nudge_level { nudger.next_level(last_sync(&store)) } else { None },
        nudge: nudger.pending().cloned(),
        settings: store.settings,
        reviews,
        pob,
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
                    tr_format!("동기화했어요 · {title_ko}", "Synced · {title_ko}"),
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
    GearToast::Synced { title_ko: tr_count!(slots.len(), "바뀐 장비 {}개", "{} slot changed", "{} slots changed", slots.len()), lines }
}

/// Takes what a sync read, saves it, and tells the screens. A failure keeps the gear and is said on the bar.
fn sync(app: &AppHandle, id: &str, source: SyncSource, text: Result<&str, GearError>) -> GearPayload {
    let (outcome, after) = sync_store(&app.state::<AppState>(), &app.state::<Gear>(), id, source, text, now(), false);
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
    // The comparison baseline changed: no card compares against the old gear.
    crate::hotkeys::close_card(app);
    if outcome.is_some() {
        // Gems read from the PoB code may have checked some off.
        crate::commands::emit_progress(app);
    }
    let p = emit_changed(app);
    if let (Some(SyncOutcome::Changed { slots }), Some(view)) = (&outcome, &p.view) {
        show_toast(app, &synced_toast(view, slots));
        if after == AfterSync::Ai {
            for &slot in slots {
                let (app, id) = (app.clone(), id.to_string());
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = review_slot(&app, slot, false, &id).await {
                        eprintln!("{}", tr_format!("{} AI 리뷰를 받지 못했어요: {e}", "Could not fetch AI review for {}: {e}", slot.label(Lang::current())));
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
/// character is current by then: `None`, so no review starts either. The log's level goes with it only while the
/// progress is that character's; otherwise the snapshot takes PoB's. `auto`: an unattended read of the watched file,
/// which confirms the comparison baseline only for the owner that last synced that file by hand.
pub(crate) fn sync_store(state: &AppState, gear: &Gear, id: &str, source: SyncSource, text: Result<&str, GearError>, now: i64, auto: bool) -> (Option<SyncOutcome>, AfterSync) {
    let level = state.progress_if(id).map(|p| p.level).filter(|l| *l > 0);
    // Read before the slot lock is taken: a big file takes a while, and the log and every screen wait on that lock.
    let mut read = text.and_then(read_gear);
    let gems = read.as_mut().ok().and_then(|r| r.gems.take());
    let synced = state.change_gear_of(id, |dir, store| {
        // Publish the new snapshot only once it has reached this character's folder.
        let mut next = store.clone();
        let mut outcome = match read {
            Ok(read) => Some(next.apply(read, source, now, level)),
            Err(e) => {
                next.fail(&e, source, now);
                None
            }
        };
        if let Err(e) = next.save(dir) {
            eprintln!("{}", tr_format!("장비 목록을 저장하지 못했어요: {e}", "Could not save gear: {e}"));
            store.fail(&GearError::Save(e.to_string()), source, now);
            outcome = None;
        } else {
            *store = next;
        }
        Ok((outcome, store.settings.after, store.clone()))
    });
    let Ok((outcome, after, store)) = synced else { return (None, AfterSync::default()) };
    let owner = gear.after_sync(&state.data_dir, owner(state), &store, outcome.is_some(), auto);
    if outcome.is_some() {
        gear.with_nudger(id, Nudger::synced);
        crate::gem_sync::sync(state, owner.as_deref(), gems);
    }
    (outcome, after)
}

/// A PoB file's text; a file that is gone says so ("파일을 못 찾았어요").
pub(crate) fn read_pob_file(path: &Path) -> Result<String, GearError> {
    std::fs::read_to_string(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => GearError::Missing,
        _ => GearError::File(e.to_string()),
    })
}

/// Asks the AI about one of character `id`'s slots, or gives back the saved answer to the same question: refused once
/// another character is in place (a review started by a sync, or asked on a tab from before a switch).
async fn review_slot(app: &AppHandle, slot: GearSlot, again: bool, id: &str) -> Result<Review, String> {
    let state = app.state::<AppState>();
    // Where the answer is kept, read when asking with the gear asked about: a switch while the AI answers does not
    // move it (spec 6.3).
    let (origin, store) = {
        let slot = state.slot.lock().unwrap();
        (slot.origin(), slot.gear.clone())
    };
    let (build, plan) = origin.plan(&state).ok_or(tr!("빌드를 먼저 골라 주세요. 코치 창의 빌드 가이드에서 고를 수 있어요.", "Select a build first in the Coach window's Build Guide tab."))?;
    same_character(&origin.id, id)?;
    let ask = review_request(&store, &plan, slot).ok_or(tr!("이 부위에는 리뷰할 장비가 없거나, 지금 레벨의 빌드 단계가 없어요.", "No item in this slot to review, or no build stage matches your current level."))?;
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
        eprintln!("{}", tr_format!("평가 기록을 저장하지 못했어요: {e}", "Could not save evaluation record: {e}"));
    }
    let _ = app.emit("items-changed", ());
    Ok(Review::Answered(Answer { verdict, model: by.label().to_string(), at: chrono::Local::now().to_rfc3339() }))
}

/// On the main thread, as the events that ask for it: the answer never lands after a newer gear-changed.
#[tauri::command]
pub fn get_gear(app: AppHandle) -> GearPayload {
    payload(&app)
}

/// "지금 동기화" on character `id`'s tab: the chosen file with ② (with the tree in it, when it is the character's
/// confirmed file), else the clipboard, read once. Refused when another character is current by then, so a click on a
/// tab left from before a switch never syncs into the new character.
#[tauri::command]
pub fn gear_sync_now(app: AppHandle, id: String) -> Result<GearPayload, String> {
    let settings = app.state::<AppState>().gear_settings_of(&id)?;
    Ok(match settings.method {
        SyncSource::File => match characters::import_pob(&app.state::<AppState>(), &app.state::<Gear>(), &id, true, now()) {
            Some(imported) => announce_import(&app, &id, imported),
            None => {
                let text = settings.watch_path.as_deref().ok_or(GearError::NoFile).and_then(|p| read_pob_file(Path::new(p)));
                sync(&app, &id, SyncSource::File, text.as_deref().map_err(Clone::clone))
            }
        },
        SyncSource::Code | SyncSource::Item => {
            let text = app.clipboard().read_text().unwrap_or_default();
            sync(&app, &id, SyncSource::Code, Ok(&text))
        }
    })
}

/// "이 장비 AI 리뷰 받기" on character `id`'s tab; refused once another character is current.
#[tauri::command]
pub async fn gear_review(app: AppHandle, id: String, slot: GearSlot, again: bool) -> Result<Review, String> {
    review_slot(&app, slot, again, &id).await
}

/// Saves the sync settings of the gear in place. A file or "빌드 코드" picked here is the player's own choice for that
/// character, which finding files never replaces (spec 6.6 #5).
#[tauri::command]
pub fn gear_save_settings(app: AppHandle, id: String, settings: GearSettings) -> Result<GearPayload, String> {
    save_settings(&app.state::<AppState>(), &id, settings)?;
    Ok(emit_changed(&app))
}

/// Saves character `id`'s sync settings, from a form read for that character: refused when another character is
/// current by then, so a form left open across a switch never writes one character's file into another's.
pub(crate) fn save_settings(state: &AppState, id: &str, settings: GearSettings) -> Result<(), String> {
    let before = state.change_gear_settings(id, |s| std::mem::replace(s, settings.clone()))?;
    if let Err(e) = characters::note_gear_choice(state, id, &before, &settings) {
        eprintln!("{}", tr_format!("고른 동기화 방법을 캐릭터 기록에 적지 못했어요: {e}", "Could not record selected sync method in character data: {e}"));
    }
    Ok(())
}

/// The system's open-file dialog for a PoB `.xml`; `None` when the player closes it.
#[tauri::command]
pub async fn gear_pick_file(app: AppHandle) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog().file().set_title(tr!("지켜볼 Path of Building 파일", "Select Path of Building File to Watch")).add_filter(tr!("PoB 빌드", "PoB Build"), &["xml"]).blocking_pick_file()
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
    let slot = save_evaluated(&state, &at, now())?;
    // The one slot saved is confirmed for the comparison; the other synced slots keep their times.
    let (id, store) = {
        let held = state.slot.lock().unwrap();
        (held.id.clone(), held.gear.clone())
    };
    let gear = app.state::<Gear>();
    gear.with_nudger(&id, Nudger::synced);
    {
        let mut confirmed = gear.confirmed.lock().unwrap();
        confirmed.single(owner(&state), slot, now());
        confirmed.save(&state.data_dir, &store);
    }
    crate::hotkeys::close_card(&app);
    emit_changed(&app);
    Ok(slot.label(Lang::current()).to_string())
}

pub fn refresh_reminders(app: &AppHandle) {
    app.state::<Gear>().nudgers.lock().unwrap().clear();
    emit_changed(app);
}

/// The current character's item evaluation saved at `at`, in its folder, goes into its gear, placed by its build.
/// Refused when another character is current by then.
pub(crate) fn save_evaluated(state: &AppState, at: &str, now: i64) -> Result<GearSlot, String> {
    save_evaluated_with(state, at, now, &|| {})
}

/// [`save_evaluated`], calling `between` once the evaluation is found, with no lock held: where tests switch.
pub(crate) fn save_evaluated_with(state: &AppState, at: &str, now: i64, between: &dyn Fn()) -> Result<GearSlot, String> {
    let origin = state.origin();
    let record = store::list_item_evals(&origin.dir, SAVED_SCAN)
        .into_iter()
        .find(|r| r["at"].as_str() == Some(at))
        .ok_or(tr!("저장할 평가를 찾지 못했어요.", "Could not find the saved evaluation."))?;
    let item = GearItem::from_evaluated(&record["item"]).ok_or(tr!("이 아이템은 장비로 저장할 수 없어요.", "This item cannot be saved as equipped gear."))?;
    let plan = origin.plan(state).map(|(_, p)| p);
    between();
    // The item and the plan are that character's: they go into its gear only.
    state.change_gear_of(&origin.id, |dir, store| {
        let slot = place(store, plan.as_deref(), &item).ok_or(tr!("어느 부위에 끼는 아이템인지 알 수 없어요.", "Could not determine which gear slot this item belongs to."))?;
        let mut next = store.clone();
        next.put_item(slot, item, now);
        next.save(dir).map_err(|e| tr_format!("장비를 저장하지 못했어요. {e}", "Could not save gear: {e}"))?;
        *store = next;
        Ok(slot)
    })
}

/// "다시 동기화할 때예요" for a log line of character `id`, the current one, when it is due. Only lines the progress
/// applied come here (a party member's level-up never does). `level` is the progress's level after the line;
/// `game_running` is asked only when a reminder is due. None while another character is current (a switch came
/// after the line was read): the reminder would be worked out with that character's sync.
pub(crate) fn nudge_for(state: &AppState, gear: &Gear, id: &str, event: &LogEvent, level: u8, now: i64, game_running: &dyn Fn() -> bool) -> Option<Nudge> {
    let held = state.gear_of(id, |store| (store.settings.clone(), last_sync(store)));
    if level > 0 {
        gear.with_nudger(id, |n| n.set_level(level));
    }
    let (settings, last) = held?;
    // The game window is looked for with no lock held, and only when a reminder is due.
    let running = gear.with_nudger(id, |n| n.is_due(event, now, &settings, last)) && game_running();
    gear.with_nudger(id, |n| n.on_event(event, now, running, &settings, last))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// An evaluation record answered by the AI with `summary`, under question `key` about item `item`.
    fn answered(key: &str, item: &str, summary: &str) -> serde_json::Value {
        let verdict = serde_json::json!({
            "verdict": "fit", "good_mods": [], "weak_mods": [], "orb": "", "orb_reason": "", "summary": summary,
        });
        serde_json::json!({ "key": key, "itemKey": item, "verdict": verdict, "model": "AI" })
    }

    fn summary(answer: Option<&Answer>) -> Option<&str> {
        answer.map(|a| a.verdict.summary.as_str())
    }

    /// Spec 6.2: a question asked by any character counts, the current character's own answer first; an answer about
    /// the same item counts from the current character's records only. Only the answers asked for are kept.
    #[test]
    fn saved_answers_are_the_newest_for_what_is_asked() {
        let (own, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        for (dir, record) in [
            (&own, answered("both", "i-own", "own old")),
            (&own, answered("both", "i-own", "own new")),
            (&own, answered("not-asked", "i-not-asked", "-")),
            (&other, answered("both", "i-other", "other")),
            (&other, answered("other-only", "i-other", "other only")),
        ] {
            store::append_item_eval(dir.path(), &record).unwrap();
        }
        let dirs = [own.path().to_path_buf(), other.path().to_path_buf()];
        let (by_key, by_item) = saved_answers(&dirs, &["both", "other-only", "never"], &["i-own", "i-other"]);
        assert_eq!(summary(by_key.get("both")), Some("own new"), "the current character's newest first");
        assert_eq!(summary(by_key.get("other-only")), Some("other only"));
        assert!(!by_key.contains_key("never") && !by_key.contains_key("not-asked"));
        assert_eq!(summary(by_item.get("i-own")), Some("own new"));
        assert!(!by_item.contains_key("i-other"), "another character's item answers do not count");
    }

    /// The records are read newest first, no further than asked.
    #[test]
    fn scanning_item_evaluations_stops_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        for n in 1..=4 {
            store::append_item_eval(dir.path(), &serde_json::json!({ "n": n })).unwrap();
        }
        let mut seen = Vec::new();
        store::scan_item_evals(dir.path(), 10, |record| {
            seen.push(record["n"].as_i64().unwrap());
            seen.len() < 2
        });
        assert_eq!(seen, [4, 3]);
        seen.clear();
        store::scan_item_evals(dir.path(), 3, |record| {
            seen.push(record["n"].as_i64().unwrap());
            true
        });
        assert_eq!(seen, [4, 3, 2], "at most the limit");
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
        let lookup = |key| { let store = GearStore::load(dir); Gear::load(dir, &store).baseline(key, slot, &store) };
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
        let gear = Gear::load(dir, &store);
        let settings = GearSettings { nudge_town: true, ..Default::default() };
        let event = LogEvent::AreaEntered { level: 12, area_id: "G1_town".into() };
        let nudge = gear.with_nudger("c1", |n| n.on_event(&event, 1000, true, &settings, last_sync(&store)));
        assert!(nudge.is_some());
        assert_eq!(gear.baseline(Some(owner()), GearSlot::Weapon, &store).unwrap().1, 100);
        store.fail(&GearError::NoItems, SyncSource::Code, 110);
        store.save(dir).unwrap();
        let reloaded = GearStore::load(dir);
        assert!(Gear::load(dir, &reloaded).baseline(Some(owner()), GearSlot::Weapon, &reloaded).is_err());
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
