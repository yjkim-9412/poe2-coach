//! The item-evaluation keys (F2, and Shift+F2 for one detailed evaluation; spec 6.6 and 6.10, design
//! 2026-12-19-item-eval-tiers 5.1).

use crate::account_check;
use crate::ai;
use crate::commands::{AppState, Origin};
use crate::gamewin;
use crate::store::{self, CardMode, ItemEvalMode};
use coach_core::comparison::Comparison;
use coach_core::odds::WantedRank;
use coach_core::item::{parse_item, ParsedItem};
use coach_core::judge::{app_eval, key_targets, wanted_ranks, KeyTarget};
use coach_core::mods::ModData;
use coach_core::orbs::{applicable_orbs, slots_for_item_class};
use coach_core::plan::ResolvedPlan;
use coach_core::progress::{nearest_stage, ActKey, AiPart, Card, ItemCard, Progress};
use coach_core::prompts::{item_eval_request_detailed, slot_criteria, ItemEvalRequest, ItemVerdict};
use coach_core::reading::read_item;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{atomic::Ordering, Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

/// How long a result stays on the overlay when the key is not pressed again.
const RESULT_SECONDS: u64 = 60;
/// How long the short cards (no item, error) stay, like the event cards.
const NOTE_SECONDS: u64 = 8;
/// Evaluations kept for the companion's list.
pub const ITEMS_SHOWN: usize = 200;

type Waiters = Vec<(u64, Box<Followup>)>;

/// The item card controlled by the evaluation keys.
#[derive(Default)]
pub struct EvalState {
    display: Mutex<Display>,
    // A closed card may still have a request in flight. Explicitly asking for
    // the same question again joins that request instead of launching another CLI.
    pending: Mutex<HashMap<String, Waiters>>,
}

#[derive(Default)]
struct Display {
    generation: u64,
    open: bool,
    busy: bool,
    followup: Option<Box<Followup>>,
}

/// An explicit detailed press uses the visible item, even if the clipboard or level has changed.
struct Followup {
    /// The folder of the character the item was evaluated for: its record goes there even after a switch.
    dir: PathBuf,
    build: String,
    plan: Arc<ResolvedPlan>,
    stage: usize,
    card: ItemCard,
    comparison: Comparison,
    wanted: Vec<WantedRank>,
    record_id: Option<String>,
}

impl Followup {
    fn using_copy(&self) -> bool {
        matches!(&self.comparison, Comparison::Ready { current, .. } if current.copied)
    }

    fn request(&self) -> ItemEvalRequest {
        let card = &self.card;
        let reading = read_item(ModData::bundled(), &card.item);
        let orbs = applicable_orbs(&card.item, &reading.slots);
        coach_core::prompts::item_eval_with_comparison(
            &self.plan, self.stage, &card.item, &reading, &card.app, &orbs, Some(&self.comparison),
        )
    }
}

impl Display {
    fn reset(&mut self) {
        *self = Self { generation: self.generation + 1, ..Default::default() };
    }

    fn active(&self, generation: u64) -> bool { self.generation == generation }
}

/// Keep the last foreground attempt available after Alt+Tab. Do not retain clipboard contents.
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyStatus {
    in_front: bool,
    game_elevated: Option<bool>,
    coach_elevated: Option<bool>,
    registered: Vec<String>,
    failures: Vec<String>,
    last_press: Option<String>,
    last_eval: Option<String>,
    hidden: bool,
}

#[tauri::command]
pub fn hotkey_status(keys: State<'_, Keys>, overlay: State<'_, crate::OverlayState>) -> HotkeyStatus {
    let mut status = keys.gate.lock().unwrap().status.clone();
    status.hidden = overlay.user_hidden.load(Ordering::Relaxed);
    status.coach_elevated = gamewin::coach_elevated();
    status
}

/// Focus and ownership are independent: a busy shortcut may become available without
/// another focus transition. Only ever release shortcuts we acquired.
#[derive(Default)]
pub struct KeyGate {
    held: Vec<Shortcut>,
    status: HotkeyStatus,
    warned: bool,
}

impl KeyGate {
    fn reconcile(
        &mut self,
        active: bool,
        bindings: Bindings,
        mut register: impl FnMut(Shortcut) -> Result<(), String>,
        mut release: impl FnMut(Shortcut) -> Result<(), String>,
    ) {
        let desired = bindings.all();
        self.status.in_front = active;
        if active {
            self.status.failures.clear();
        }
        self.held.retain(|key| {
            if active && desired.contains(key) {
                return true;
            }
            if let Err(e) = release(*key) {
                let reason = tr_format!("{key} 해제 실패 · {e}", "Failed to release {key} · {e}");
                if !self.status.failures.contains(&reason) {
                    self.status.failures.push(reason);
                }
                return true;
            }
            false
        });
        if active {
            for &key in &desired {
                if !self.held.contains(&key) {
                    match register(key) {
                        Ok(()) => self.held.push(key),
                        Err(e) => self.status.failures.push(tr_format!("{key} 등록 실패 · {e}", "Failed to register {key} · {e}")),
                    }
                }
            }
            self.status.registered = self.held.iter().filter(|k| desired.contains(k)).map(ToString::to_string).collect();
        }
    }
}

pub fn item_in_front(app: &AppHandle) -> bool {
    let state = app.state::<EvalState>();
    let display = state.display.lock().unwrap();
    display.open || display.busy
}

/// The gem keys stay registered with the others: on a closed guide they open it (guide::interact).
pub fn gate_hotkeys(app: &AppHandle, window: Option<gamewin::GameWindow>) {
    let keys = app.state::<Keys>();
    let mut gate = keys.gate.lock().unwrap();
    let window = window.filter(|w| gamewin::is_foreground(w.hwnd));
    if window.is_none() && !gate.status.in_front && gate.held.is_empty() {
        return;
    }
    if window.is_some() { moved_keys_notice(app); }
    if let Some(window) = window.as_ref().filter(|_| !gate.status.in_front) {
        gate.status.game_elevated = gamewin::game_elevated(window);
        gate.status.coach_elevated = gamewin::coach_elevated();
    }
    let bindings = *keys.bindings.lock().unwrap();
    let shortcuts = app.global_shortcut();
    gate.reconcile(
        window.is_some(), bindings,
        |key| shortcuts.register(key).map_err(|e| e.to_string()),
        |key| shortcuts.unregister(key).map_err(|e| e.to_string()),
    );
    if window.is_some() && !gate.warned && !app.state::<crate::OverlayState>().user_hidden.load(Ordering::Relaxed) {
        let mismatch = gate.status.game_elevated == Some(true) && gate.status.coach_elevated == Some(false);
        let note = if mismatch {
            Some(tr!("게임과 코치의 실행 권한이 달라요. 단축키가 안 되면 코치 설정을 확인해 주세요.", "The game and Coach are running with different privilege levels. Check Coach Settings if hotkeys do not respond.").into())
        } else {
            gate.status.failures.first().map(|e| tr_format!("{} · 코치 설정에서 단축키를 확인해 주세요.", "{} · Check your hotkeys in Coach Settings.", e.split(" · ").next().unwrap_or(e)))
        };
        if let Some(text) = note {
            gate.warned = true;
            drop(gate);
            crate::watch::show_card(app, &error_card(&text));
        }
    }
}

/// Once, over the game, after this run moved the old default keys (store::KEYS_VERSION).
fn moved_keys_notice(app: &AppHandle) {
    if app.state::<crate::OverlayState>().user_hidden.load(Ordering::Relaxed) { return; }
    let state = app.state::<AppState>();
    let message = {
        let mut s = state.settings.lock().unwrap();
        if !std::mem::take(&mut s.moved_keys) { return; }
        let mut parts = vec![tr_format!("숨김 {}", "Hide {}", s.hotkey_toggle.trim())];
        if !s.hotkey_guide.trim().is_empty() { parts.push(tr_format!("가이드 {}", "Guide {}", s.hotkey_guide.trim())); }
        if !s.hotkey_gem_done.trim().is_empty() { parts.push(tr_format!("젬 완료 {}", "Mark Gem {}", s.hotkey_gem_done.trim())); }
        parts.join(" · ")
    };
    let _ = app.emit_to("overlay", "overlay-notice", serde_json::json!({
        "ok": true, "title": tr!("기본 단축키가 바뀌었어요", "Default Hotkeys Updated"), "message": message, "seconds": 12
    }));
}

fn stamped(text: impl std::fmt::Display) -> String {
    format!("{} · {text}", chrono::Local::now().format("%H:%M:%S"))
}

pub fn pressed(app: &AppHandle, shortcut: &Shortcut) {
    app.state::<Keys>().gate.lock().unwrap().status.last_press = Some(stamped(shortcut));
}

fn eval_status(app: &AppHandle, text: &str) {
    app.state::<Keys>().gate.lock().unwrap().status.last_eval = Some(stamped(text));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bindings {
    pub toggle: Shortcut,
    pub eval: Shortcut,
    pub detailed: Shortcut,
    pub reference: Option<Shortcut>,
    pub guide: Option<Shortcut>,
    pub gem_next: Option<Shortcut>,
    pub gem_done: Option<Shortcut>,
}

impl Bindings {
    pub fn parse(s: &store::Settings) -> Result<Self, String> {
        let parse = |key: &str| key.trim().parse::<Shortcut>().map_err(|_| tr_format!("'{key}' 키는 단축키로 쓸 수 없어요.", "'{key}' is not a valid hotkey."));
        let keys = Self {
            toggle: parse(&s.hotkey_toggle)?,
            eval: parse(&s.hotkey_eval)?,
            detailed: parse(&s.hotkey_eval_detailed)?,
            gem_next: (!s.hotkey_gem_next.trim().is_empty()).then(|| parse(&s.hotkey_gem_next)).transpose()?,
            gem_done: (!s.hotkey_gem_done.trim().is_empty()).then(|| parse(&s.hotkey_gem_done)).transpose()?,
            reference: (!s.hotkey_reference.trim().is_empty()).then(|| parse(&s.hotkey_reference)).transpose()?,
            guide: (!s.hotkey_guide.trim().is_empty()).then(|| parse(&s.hotkey_guide)).transpose()?,
        };
        if keys.eval == keys.toggle {
            return Err(tr!("평가 키와 오버레이 키가 같아요. 서로 다른 키를 골라 주세요.", "The Item Eval key and Overlay Toggle key cannot be the same. Choose different keys.").into());
        }
        if keys.detailed == keys.eval || keys.detailed == keys.toggle {
            return Err(tr!("1회 상세 평가 키가 다른 키와 같아요. 서로 다른 키를 골라 주세요.", "The Detailed Eval key conflicts with another hotkey. Choose different keys.").into());
        }
        if keys.guide.is_some_and(|key| [keys.toggle, keys.eval, keys.detailed].contains(&key)) {
            return Err(tr!("육성 가이드 키가 다른 키와 같아요. 서로 다른 키를 골라 주세요.", "The Leveling Guide key conflicts with another hotkey. Choose different keys.").into());
        }
        if keys.reference.is_some_and(|k| [keys.toggle, keys.eval, keys.detailed].contains(&k) || Some(k) == keys.guide) {
            return Err(tr!("비교 기준 전환 키가 다른 키와 같아요. 서로 다른 키를 골라 주세요.", "The Comparison Reference key conflicts with another hotkey. Choose different keys.").into());
        }
        let all = keys.all();
        if all.iter().enumerate().any(|(i, k)| all[..i].contains(k)) {
            return Err(tr!("젬 이동·완료 키가 다른 키와 같아요. 서로 다른 키를 골라 주세요.", "The Gem Next / Mark Done keys conflict with another hotkey. Choose different keys.").into());
        }
        Ok(keys)
    }

    pub fn all(self) -> Vec<Shortcut> {
        [self.toggle, self.eval, self.detailed].into_iter().chain(self.reference)
            .chain(self.gem_next).chain(self.gem_done).chain(self.guide).collect()
    }
}

pub struct Keys {
    gate: Mutex<KeyGate>,
    pub bindings: Mutex<Bindings>,
}

impl Keys {
    pub fn new(settings: &store::Settings) -> Self {
        let bindings = Bindings::parse(settings).unwrap_or_else(|e| {
            eprintln!("{e}");
            Bindings::parse(&store::Settings::default()).unwrap()
        });
        Self { gate: Mutex::default(), bindings: Mutex::new(bindings) }
    }

    /// Reserve only new shortcuts, keeping the previous ones until the file is saved.
    /// Swapping two actions therefore needs no new Windows registrations.
    fn replace(
        &self,
        next: Bindings,
        mut register: impl FnMut(Shortcut) -> Result<(), String>,
        mut release: impl FnMut(Shortcut) -> Result<(), String>,
        persist: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let mut gate = self.gate.lock().unwrap();
        let old = self.bindings.lock().unwrap().all();
        let mut reserved = Vec::new();
        let result = next.all().into_iter().filter(|k| !old.contains(k) && !gate.held.contains(k)).try_for_each(|key| {
            register(key)?;
            reserved.push(key);
            Ok(())
        }).and_then(|()| persist());
        gate.held.extend(reserved);
        let keep = if result.is_ok() { next.all() } else { old.clone() };
        let live = gate.status.in_front;
        gate.held.retain(|key| (live && keep.contains(key)) || release(*key).is_err());
        result?;
        if old != next.all() {
            gate.status.registered.clear();
            gate.status.failures.clear();
        }
        *self.bindings.lock().unwrap() = next;
        Ok(())
    }
}

pub fn save(app: &AppHandle, next: Bindings, persist: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let shortcuts = app.global_shortcut();
    app.state::<Keys>().replace(
        next,
        |key| shortcuts.register(key).map_err(|e| tr_format!("'{key}' 단축키를 등록하지 못했어요: {e}", "Could not register hotkey '{key}': {e}")),
        |key| shortcuts.unregister(key).map_err(|e| e.to_string()),
        persist,
    )
}

pub fn clear_localized_status(app: &AppHandle) {
    let keys = app.state::<Keys>();
    let mut gate = keys.gate.lock().unwrap();
    gate.status.last_eval = None;
    gate.status.failures.clear();
}

pub fn close_card(app: &AppHandle) {
    close_if_current(app, None);
}

fn close_if_current(app: &AppHandle, expected: Option<u64>) {
    let state = app.state::<EvalState>();
    let mut display = state.display.lock().unwrap();
    if expected.is_some_and(|generation| !display.active(generation)) { return; }
    display.reset();
    let _ = app.emit_to("overlay", "item-card-close", ());
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OverlayCard<'a> {
    #[serde(flatten)]
    card: &'a Card,
    comparison: Option<&'a Comparison>,
    eval_key: &'a str,
    detailed_key: &'a str,
    reference_key: &'a str,
    /// How long the card stays from now, for its countdown bar; none while the AI is asked.
    seconds: Option<u64>,
}

/// A press, its timeout and its AI completion may race. Only the current generation
/// may publish or replace the follow-up action.
fn show(app: &AppHandle, card: Card, generation: u64, source: Option<&Followup>, followup: Option<Box<Followup>>) -> bool {
    let settings = app.state::<AppState>().settings.lock().unwrap().clone();
    let state = app.state::<EvalState>();
    let mut display = state.display.lock().unwrap();
    if !display.active(generation) { return false; }
    let waiting = matches!(&card, Card::ItemResult(c) if c.ai == AiPart::Waiting);
    display.busy = waiting;
    if settings.card_mode == CardMode::Toast {
        drop(display);
        if !waiting { crate::watch::toast(app, &card); }
        return true;
    }
    display.open = true;
    display.followup = followup;
    let seconds = if matches!(card, Card::ItemResult(_)) { RESULT_SECONDS } else { NOTE_SECONDS };
    let payload = OverlayCard {
        seconds: (!waiting).then_some(seconds),
        card: &card, comparison: source.or(display.followup.as_deref()).map(|s| &s.comparison),
        reference_key: settings.hotkey_reference.trim(),
        eval_key: settings.hotkey_eval.trim(), detailed_key: settings.hotkey_eval_detailed.trim(),
    };
    let mut payload = serde_json::to_value(payload).expect("overlay card serializes");
    if settings.language == coach_core::Lang::En {
        coach_core::item_display::english_evaluation(&mut payload);
    }
    let _ = app.emit_to("overlay", "item-card", &payload);
    drop(display);
    if !waiting {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(seconds));
            close_if_current(&app, Some(generation));
        });
    }
    true
}

fn error_card(message_ko: &str) -> Card {
    Card::Error { message_ko: message_ko.to_string() }
}

/// The entire decision is made under the display lock, before any clipboard or AI work.
#[derive(Debug, PartialEq, Eq)]
enum Press {
    Reveal,
    Close,
    /// Close, unless the clipboard now holds another item: then evaluate that one instead.
    CloseOrReplace,
    Evaluate,
    Followup,
    Ignore,
}

impl Display {
    /// The evaluation key opens and closes; the detailed key only ever asks (or does nothing).
    fn press(&self, hidden: bool, detailed: bool) -> Press {
        if hidden && self.open { return Press::Reveal; }
        if self.busy && (detailed || !self.open) { return Press::Ignore; }
        if !self.open { return Press::Evaluate; }
        if detailed {
            return match &self.followup {
                Some(item) if matches!(item.card.ai, AiPart::Answered { .. }) => Press::Ignore,
                Some(_) => Press::Followup,
                None => Press::Evaluate,
            };
        }
        if self.busy { Press::Close } else { Press::CloseOrReplace }
    }
}

/// Whether a press on an open card evaluates the copied item instead of closing the card.
fn replaces(shown: Option<&ParsedItem>, copied: Option<&ParsedItem>) -> bool {
    copied.is_some_and(|copied| shown != Some(copied))
}

/// Whether the evaluation key gives the detailed evaluation now, and why (design 5.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalModeNow {
    pub detailed: bool,
    pub why_ko: String,
}

pub fn detailed_now(mode: ItemEvalMode, eval_level: u8, progress: &Progress) -> EvalModeNow {
    let now = |detailed, why_ko: String| EvalModeNow { detailed, why_ko };
    let by_level = |at: u8| match progress.level {
        0 => now(false, tr!("레벨을 확인할 수 없어서", "character level is unknown").into()),
        l if l >= at => now(true, tr_format!("레벨 {at} 이상이라서", "character is Lv. {at} or higher")),
        _ => now(false, tr_format!("레벨 {at} 미만이라서", "character is below Lv. {at}")),
    };
    match mode {
        ItemEvalMode::Short => now(false, tr!("항상 빠른 평가로 설정해서", "set to Always Quick Eval").into()),
        ItemEvalMode::Detailed => now(true, tr!("항상 상세 평가로 설정해서", "set to Always Detailed Eval").into()),
        ItemEvalMode::Level => by_level(eval_level),
        // The act stays the last one seen, through hideouts and towns; it is unknown only until an act area.
        ItemEvalMode::Auto => match progress.act {
            Some(ActKey::Endgame) => now(true, tr!("엔드게임 지역이라서", "currently in an Endgame area").into()),
            Some(_) => now(false, tr!("스토리 지역이라서", "currently in a Campaign area").into()),
            None => by_level(store::DEFAULT_EVAL_LEVEL),
        },
    }
}

/// How the evaluation key judges now, by the saved settings unless `mode` or `eval_level` is given.
pub fn mode_now(state: &AppState, mode: Option<ItemEvalMode>, eval_level: Option<u8>) -> EvalModeNow {
    let progress = state.tracking.lock().unwrap().progress.clone();
    mode_for(state, mode, eval_level, &progress)
}

/// How the evaluation key judges an item for a character at `seen`, by the saved settings unless `mode` or
/// `eval_level` is given.
fn mode_for(state: &AppState, mode: Option<ItemEvalMode>, eval_level: Option<u8>, seen: &Progress) -> EvalModeNow {
    let (mode, eval_level) = {
        let s = state.settings.lock().unwrap();
        (mode.unwrap_or(s.item_eval_mode), eval_level.unwrap_or(s.eval_level))
    };
    detailed_now(mode, eval_level, seen)
}

/// F2 closes, or evaluates a newly copied item in place. The detailed key can promote a quick
/// result or retry a failed one, and never closes. A hidden card is always revealed first,
/// without starting a paid request.
pub fn on_eval_pressed(app: &AppHandle, overlay_was_hidden: bool, detailed: bool) {
    let st = app.state::<EvalState>();
    let mut display = st.display.lock().unwrap();
    let followup = match display.press(overlay_was_hidden, detailed) {
        Press::Reveal => {
            drop(display);
            return eval_status(app, tr!("이전 카드 다시 표시", "Re-displayed previous card"));
        }
        Press::Ignore => return,
        Press::Close => {
            display.reset();
            let _ = app.emit_to("overlay", "item-card-close", ());
            drop(display);
            return eval_status(app, tr!("카드 닫기", "Closed card"));
        }
        Press::CloseOrReplace => {
            let shown = display.followup.as_ref().map(|item| item.card.item.clone());
            let generation = display.generation;
            drop(display);
            let app = app.clone();
            // The clipboard is read once for this press, off the shortcut thread, and reused by the evaluation.
            tauri::async_runtime::spawn_blocking(move || close_or_replace(&app, generation, shown));
            return;
        }
        Press::Followup => display.followup.take(),
        Press::Evaluate => None,
    };
    display.generation += 1;
    display.busy = true;
    let generation = display.generation;
    drop(display);
    let app = app.clone();
    if let Some(mut item) = followup {
        tauri::async_runtime::spawn_blocking(move || {
            if !item.using_copy() {
                item.comparison = crate::gear::comparison(&app, &item.card, &item.wanted);
            }
            let request = item.request();
            ask_ai(&app, generation, item, request);
        });
    } else {
        eval_status(&app, tr!("클립보드 확인 중", "Checking clipboard"));
        tauri::async_runtime::spawn_blocking(move || evaluate(&app, generation, detailed, None));
    }
}

fn close_or_replace(app: &AppHandle, generation: u64, shown: Option<ParsedItem>) {
    let text = clipboard_text(app).ok();
    let copied = text.as_deref().and_then(parse_item);
    let state = app.state::<EvalState>();
    let mut display = state.display.lock().unwrap();
    // Another press, a timeout or a result got there first.
    if !display.active(generation) || display.busy { return; }
    if replaces(shown.as_ref(), copied.as_ref()) {
        display.generation += 1;
        display.busy = true;
        let next = display.generation;
        drop(display);
        eval_status(app, tr!("새로 복사한 아이템 평가", "Evaluating newly copied item"));
        evaluate(app, next, false, text);
    } else {
        display.reset();
        let _ = app.emit_to("overlay", "item-card-close", ());
        drop(display);
        eval_status(app, tr!("카드 닫기", "Closed card"));
    }
}

/// Toggle only the visible candidate. No clipboard read on return to synced
/// gear, no sticky override and no AI request as a side effect of switching.
pub fn on_reference_pressed(app: &AppHandle, hidden: bool) {
    let state = app.state::<EvalState>();
    let mut display = state.display.lock().unwrap();
    if display.busy || (hidden && display.open) { return; }
    let Some(mut item) = display.followup.take() else {
        drop(display);
        let settings = app.state::<AppState>().settings.lock().unwrap().clone();
        if settings.card_mode == CardMode::Toast {
            use tauri_plugin_notification::NotificationExt;
            let _ = app.notification().builder().title(tr!("장비 비교", "Gear Comparison")).body(tr!("설정에서 오버레이 카드를 켜 주세요", "Enable Overlay Cards in Settings to use comparison switching.")).show();
        } else {
            let message = tr_format!("후보 복사 후 {} → 비교할 장비 복사 후 {}", "Copy candidate → {}, then copy reference gear → {}", settings.hotkey_eval.trim(), settings.hotkey_reference.trim());
            reference_notice(app, &message);
        }
        return;
    };
    let generation = display.generation;
    display.busy = true;
    drop(display);
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let restore = item.using_copy();
        let result = if restore {
            Ok(crate::gear::comparison(&app, &item.card, &item.wanted))
        } else {
            clipboard_text(&app)
                .and_then(|text| parse_item(&text).ok_or(tr!("비교할 장비를 먼저 복사해 주세요", "Copy the reference item first.")))
                .and_then(|parsed| crate::gear::copied_comparison(&item.card, &item.wanted, &parsed))
        };
        let state = app.state::<EvalState>();
        let mut display = state.display.lock().unwrap();
        if !display.active(generation) { return; }
        match result {
            Err(reason) => {
                display.followup = Some(item);
                display.busy = false;
                drop(display);
                reference_notice(&app, reason);
            }
            Ok(comparison) => {
                item.comparison = comparison;
                item.card.ai = AiPart::Off;
                display.generation += 1;
                let next = display.generation;
                drop(display);
                if show(&app, Card::ItemResult(Box::new(item.card.clone())), next, None, Some(item)) {
                    eval_status(&app, if restore { tr!("내 장비 기준으로 복귀", "Switched back to My Gear reference") } else { tr!("이 카드만 복사 장비와 비교", "Comparing copied item on this card only") });
                }
            }
        }
    });
}

fn reference_notice(app: &AppHandle, message: &str) {
    let title = tr!("비교 기준 유지", "Reference Unchanged");
    eval_status(app, &format!("{title} · {message}"));
    let _ = app.emit_to("overlay", "comparison-reference", serde_json::json!({
        "ok": false, "title": title, "message": message
    }));
}

fn clipboard_text(app: &AppHandle) -> Result<String, &'static str> {
    app.clipboard().read_text().map_err(|_| tr!("클립보드에서 글을 읽지 못했어요. 아이템을 다시 복사해 주세요.", "Could not read text from the clipboard. Please copy the item again."))
}

/// Read exactly once per explicit action. A clipboard access failure is distinct from
/// successfully reading text that is not a PoE item.
/// `origin`: the character the key was pressed for, with its build and level, read once per press.
fn read_clipboard(app: &AppHandle, origin: &Origin, detailed: bool, text: Option<String>) -> Result<(String, Arc<ResolvedPlan>, Eval), Box<Card>> {
    let text = match text {
        Some(text) => text,
        None => clipboard_text(app).map_err(error_card)?,
    };
    let state = app.state::<AppState>();
    let selected = origin.plan(&state);
    let level = origin.progress(&state).level;
    match prepare(&text, selected.as_ref().map(|(_, p)| &**p), level, detailed) {
        Prepared::NoItem => Err(Box::new(Card::NoItem)),
        Prepared::NoBuild => Err(Box::new(error_card(tr!("빌드를 먼저 골라 주세요. 코치 창의 빌드 가이드에서 고를 수 있어요.", "Select a build first in the Coach window's Build Guide tab.")))),
        Prepared::NoCriteria => Err(Box::new(error_card(tr!("이 장비 부위의 기준이 빌드에 없어요.", "This build has no gear criteria for this item slot.")))),
        Prepared::Ready(eval) => {
            let (file, plan) = selected.expect("prepared evaluation needs a build");
            Ok((file, plan, *eval))
        }
    }
}

/// Allows a quick local evaluation from the companion even if Windows cannot deliver
/// a shortcut. No hidden overlay, AI call or automatic clipboard reads.
#[tauri::command]
pub async fn quick_clipboard_eval(app: AppHandle) -> Result<String, String> {
    let origin = app.state::<AppState>().origin();
    let (build, _, eval) = read_clipboard(&app, &origin, false, None).map_err(|card| crate::watch::card_text(&card).1)?;
    record(&app, &origin.dir, &build, &eval.card, "app", None, None)?;
    let item = &eval.card.item;
    let base = tr!(item.base.as_str(), coach_core::item_display::english_base(&item.base, item.rarity));
    Ok(tr_format!("{base} · 빠른 평가를 내역에 추가했어요.", "{base} · Added quick evaluation to history."))
}

/// `text` is the clipboard already read for this press, if any.
fn evaluate(app: &AppHandle, generation: u64, detailed: bool, text: Option<String>) {
    let state = app.state::<AppState>();
    // Where the evaluation is kept, read when the key is pressed: a switch while the AI answers does not move it.
    let origin = state.origin();
    let detailed = detailed || mode_for(&state, None, None, &origin.progress(&state)).detailed;
    let (build, plan, eval) = match read_clipboard(app, &origin, detailed, text) {
        Ok(prepared) => prepared,
        Err(card) => {
            let text = crate::watch::card_text(&card).1;
            if show(app, *card, generation, None, None) {
                eval_status(app, &text);
            }
            return;
        }
    };
    let comparison = crate::gear::comparison(app, &eval.card, &eval.wanted);
    let mut item = Box::new(Followup {
        dir: origin.dir, build, plan, stage: eval.stage, card: eval.card, comparison, wanted: eval.wanted, record_id: None,
    });
    if let Some(request) = eval.ask {
        let request = if matches!(item.comparison, Comparison::Ready { .. }) { item.request() } else { request };
        return ask_ai(app, generation, item, request);
    }
    if !app.state::<EvalState>().display.lock().unwrap().active(generation) { return; }
    let id = format!("{}-{}-{generation}", chrono::Utc::now().to_rfc3339(), std::process::id());
    match record(app, &item.dir, &item.build, &item.card, "app", None, Some(&id)) {
        Ok(()) => {
            item.record_id = Some(id);
            eval_status(app, tr!("빠른 평가 저장 완료", "Quick evaluation saved"));
        }
        Err(message) => {
            eval_status(app, &message);
            item.card.app.notes_ko.push(message);
        }
    }
    show(app, Card::ItemResult(Box::new(item.card.clone())), generation, None, Some(item));
}

fn ask_ai(app: &AppHandle, generation: u64, mut item: Box<Followup>, request: ItemEvalRequest) {
    let state = app.state::<EvalState>();
    if !state.display.lock().unwrap().active(generation) { return; }
    let key = request_key(&request);
    // Only evaluation workers take this lock. The shortcut handler remains available for F2/F3.
    let mut pending = state.pending.lock().unwrap();
    if let Some((verdict, model)) = app.state::<AppState>().saved_review(&key).and_then(verdict_of) {
        drop(pending);
        finish_ai(app, generation, item, &key, Ok((&verdict, &model)), true);
        return;
    }
    item.card.ai = AiPart::Waiting;
    if !show(app, Card::ItemResult(Box::new(item.card.clone())), generation, Some(&item), None) { return; }
    eval_status(app, tr!("상세 평가 중", "Running detailed evaluation"));
    if let Some(waiters) = pending.get_mut(&key) {
        waiters.push((generation, item));
        return;
    }
    pending.insert(key.clone(), Vec::new());
    drop(pending);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let response = match ai::evaluate_item(request, &account_check::order(&app, None).0).await {
            Ok((verdict, by, skips)) => {
                account_check::refresh(&app, &ai::failed(&skips));
                Ok((verdict, by.label()))
            }
            Err(e) => {
                account_check::refresh(&app, &e.failed());
                Err(e.message_ko())
            }
        };
        let answer = response.as_ref().map(|(verdict, model)| (verdict, *model)).map_err(String::as_str);
        // Publish the saved answer before removing this key from the in-flight set.
        finish_ai(&app, generation, item, &key, answer, false);
        let waiters = app.state::<EvalState>().pending.lock().unwrap().remove(&key).unwrap_or_default();
        for (generation, item) in waiters {
            finish_ai(&app, generation, item, &key, answer, true);
        }
    });
}

fn finish_ai(
    app: &AppHandle, generation: u64, mut item: Box<Followup>, key: &str,
    answer: Result<(&ItemVerdict, &str), &str>, reused: bool,
) {
    match answer {
        Ok((verdict, model)) => {
            let mut verdict = verdict.clone();
            if !matches!(item.comparison, Comparison::Ready { .. }) { verdict.swap = None; }
            item.card.ai = AiPart::Answered { verdict, reused };
            let mut status = if reused { tr!("이전 상세 평가 재사용", "Reused cached detailed evaluation") } else { tr!("상세 평가 저장 완료", "Detailed evaluation saved") }.to_string();
            if !reused || item.record_id.is_some() {
                if let Err(message) = record(app, &item.dir, &item.build, &item.card, model, Some(key), item.record_id.as_deref()) {
                    item.card.app.notes_ko.push(message.clone());
                    status = message;
                }
            }
            // A later Ctrl+F2 can rebase even a completed answer without another
            // candidate copy. A new comparison must not overwrite this answer.
            item.record_id = None;
            if show(app, Card::ItemResult(Box::new(item.card.clone())), generation, None, Some(item)) {
                eval_status(app, &status);
            }
        }
        Err(message) => {
            item.card.ai = AiPart::Failed { message_ko: message.to_string() };
            if show(app, Card::ItemResult(Box::new(item.card.clone())), generation, None, Some(item)) {
                eval_status(app, tr!("AI 응답 실패 · 앱 계산만 표시", "AI failed · Showing local calculation only"));
            }
        }
    }
}

/// Keeps an evaluation in `dir`, the folder of the character it was asked for.
fn record(app: &AppHandle, dir: &Path, build: &str, card: &ItemCard, model: &str, key: Option<&str>, id: Option<&str>) -> Result<(), String> {
    append_record(dir, build, card, model, key, id)
        .map_err(|e| tr_format!("평가 내역을 저장하지 못했어요. {e}", "Could not save evaluation history: {e}"))?;
    let _ = app.emit("items-changed", ());
    Ok(())
}

pub(crate) fn append_record(dir: &Path, build: &str, card: &ItemCard, model: &str, key: Option<&str>, id: Option<&str>) -> std::io::Result<()> {
    let verdict = match &card.ai {
        AiPart::Answered { verdict, .. } => Some(verdict),
        _ => None,
    };
    let mut record = serde_json::json!({
        "build": build, "stage": card.stage_title, "item": card.item, "openSlots": card.open_slots, "app": card.app, "mods": card.mods, "verdict": verdict, "model": model, "key": key,
    });
    if let Some(id) = id { record["evalId"] = serde_json::json!(id); }
    store::append_item_eval(dir, &record)
}

/// What one press of the evaluation key leads to, before anything is sent.
#[derive(Debug)]
pub enum Prepared {
    /// The clipboard holds no item.
    NoItem,
    /// No build is selected, or the selected one has errors.
    NoBuild,
    /// The plan has no rule and no key item for the slots this item goes in.
    NoCriteria,
    Ready(Box<Eval>),
}

/// An item card to show, and in the detailed mode what goes to the AI.
#[derive(Debug)]
pub struct Eval {
    stage: usize,
    wanted: Vec<WantedRank>,
    /// `AiPart::Off` in the quick mode, `AiPart::Waiting` in the detailed one.
    pub card: ItemCard,
    /// The detailed mode's question. Its hash is the key its answer is saved under: the same item under the
    /// same stage rules and orbs asks the same, so the saved answer is shown again instead of asking again.
    pub ask: Option<ItemEvalRequest>,
}

/// The SHA-256, in hex, of the question as Claude receives it.
fn request_key(request: &ItemEvalRequest) -> String {
    let mut hash = Sha256::new();
    for part in [&request.system, &request.build_context, &request.user] {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The AI's answer and who gave it, in a saved evaluation record, when it has one.
fn verdict_of(mut saved: serde_json::Value) -> Option<(ItemVerdict, String)> {
    let model = saved["model"].as_str().unwrap_or("AI").to_owned();
    Some((serde_json::from_value(saved["verdict"].take()).ok()?, model))
}

/// The AI's answer saved for `key` in `dir`, when there is one.
#[cfg(test)]
fn saved_verdict(dir: &Path, key: &str) -> Option<(ItemVerdict, String)> {
    verdict_of(store::find_item_eval(dir, key)?)
}

/// Decides from the clipboard text, the selected plan, the level (0 when unknown) and the mode.
pub fn prepare(clipboard: &str, plan: Option<&ResolvedPlan>, level: u8, detailed: bool) -> Prepared {
    let Some(item) = parse_item(clipboard) else { return Prepared::NoItem };
    let Some(plan) = plan else { return Prepared::NoBuild };
    let Some(stage) = nearest_stage(plan, level) else { return Prepared::NoCriteria };
    let criteria = slot_criteria(&plan.stages[stage], &item);
    let keys: Vec<KeyTarget> =
        slots_for_item_class(&item.item_class).into_iter().flat_map(|slot| key_targets(plan, slot, stage)).collect();
    if criteria.is_empty() && keys.is_empty() {
        return Prepared::NoCriteria;
    }
    let data = ModData::bundled();
    let reading = read_item(data, &item);
    let wanted = criteria.first().map(|slot| wanted_ranks(data, reading.pool.as_ref(), slot)).unwrap_or_default();
    let orbs = applicable_orbs(&item, &reading.slots);
    let app = app_eval(&item, &reading, &wanted, &keys, &orbs);
    let ask = detailed.then(|| item_eval_request_detailed(plan, stage, &item, &reading, &app, &orbs));
    let card = ItemCard {
        stage_title: plan.stages[stage].title_ko.clone(),
        open_slots: reading.slots,
        mods: reading.mods,
        app,
        ai: if detailed { AiPart::Waiting } else { AiPart::Off },
        item,
    };
    Prepared::Ready(Box::new(Eval { card, ask, stage, wanted }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_evaluation_key_never_acts_on_a_card_the_player_cannot_see() {
        // Overlay hidden with the toggle key, a card up: show it again rather than close it.
        let mut display = Display::default();
        for detailed in [false, true] {
            assert_eq!(display.press(true, detailed), Press::Evaluate);
            assert_eq!(display.press(false, detailed), Press::Evaluate);
        }
        display.open = true;
        assert_eq!(display.press(true, false), Press::Reveal);
        assert_eq!(display.press(true, true), Press::Reveal);
        assert_eq!(display.press(false, false), Press::CloseOrReplace);
    }

    #[test]
    fn a_new_copy_replaces_the_open_card_and_the_same_one_closes_it() {
        let bow = parse_item(include_str!("../../crates/coach-core/tests/fixtures/items/ko-magic-bow-advanced.txt")).unwrap();
        let body = parse_item(BODY).unwrap();
        assert!(replaces(Some(&bow), Some(&body)));
        assert!(!replaces(Some(&bow), Some(&bow.clone())));
        assert!(!replaces(Some(&body), parse_item(&BODY.replace('\n', "\r\n")).as_ref()), "the same item copied again");
        assert!(!replaces(Some(&bow), None), "text that is no item closes the card");
        assert!(replaces(None, Some(&body)), "a no-item or error card gives way to a copied item");
        assert!(!replaces(None, None));
    }

    #[test]
    fn the_detailed_key_never_closes_a_card() {
        let display = Display { open: true, ..Display::default() };
        assert_eq!(display.press(false, true), Press::Evaluate, "an error card: evaluate the copy in detail");
        let busy = Display { open: true, busy: true, ..Display::default() };
        assert_eq!(busy.press(false, true), Press::Ignore);
        assert_eq!(busy.press(false, false), Press::Close, "a waiting card closes without reading the clipboard");
    }

    #[test]
    fn repeated_presses_cannot_launch_another_ai_or_read_a_second_item_while_waiting() {
        let mut display = Display { busy: true, ..Display::default() };
        assert_eq!(display.press(false, false), Press::Ignore);
        assert_eq!(display.press(false, true), Press::Ignore);
        display.open = true;
        assert_eq!(display.press(false, true), Press::Ignore);
        assert_eq!(display.press(true, true), Press::Reveal);
        assert_eq!(display.press(false, false), Press::Close);
    }

    #[test]
    fn hotkeys_are_held_only_while_the_game_is_in_front() {
        let keys = Bindings::parse(&store::Settings::default()).unwrap();
        let mut gate = KeyGate::default();
        gate.reconcile(false, keys, |_| panic!(), |_| panic!());
        gate.reconcile(true, keys, |_| Ok(()), |_| panic!());
        gate.reconcile(true, keys, |_| panic!(), |_| panic!());
        assert_eq!(gate.held, keys.all());
        gate.reconcile(false, keys, |_| panic!(), |_| Ok(()));
        assert!(gate.held.is_empty());
        assert!(!gate.status.in_front);
        assert_eq!(gate.status.registered.len(), keys.all().len());
    }

    #[test]
    fn busy_eval_is_retried_without_reregistering_the_other_keys() {
        let keys = Bindings::parse(&store::Settings::default()).unwrap();
        let mut gate = KeyGate::default();
        let busy = |k| if k == keys.eval { Err("busy".into()) } else { Ok(()) };
        gate.reconcile(true, keys, busy, |_| panic!());
        assert_eq!(gate.held, keys.all().into_iter().filter(|k| *k != keys.eval).collect::<Vec<_>>());
        assert!(gate.status.failures[0].contains("F2"));
        gate.reconcile(false, keys, |_| panic!(), |k| { assert_ne!(k, keys.eval); Ok(()) });
        assert_eq!(gate.status.failures.len(), 1, "still visible after Alt+Tab");
        gate.reconcile(true, keys, busy, |_| panic!());
        gate.reconcile(true, keys, |k| { assert_eq!(k, keys.eval); Ok(()) }, |_| panic!());
        assert!(gate.status.failures.is_empty());
        assert_eq!(gate.held.len(), keys.all().len());
    }

    #[test]
    fn changing_then_restoring_keys_does_not_leave_f7_or_f8_registered() {
        let keys = Keys::new(&store::Settings::default());
        let default = *keys.bindings.lock().unwrap();
        let other = Bindings { eval: "F7".parse().unwrap(), toggle: "F8".parse().unwrap(), ..default };
        let held = std::cell::RefCell::new(Vec::new());
        let register = |k| {
            assert!(!held.borrow().contains(&k));
            held.borrow_mut().push(k);
            Ok(())
        };
        let release = |k| {
            assert!(held.borrow().contains(&k));
            held.borrow_mut().retain(|key| *key != k);
            Ok(())
        };
        for active in [false, true] {
            keys.gate.lock().unwrap().reconcile(active, default, register, release);
            for desired in [other, default] {
                keys.replace(desired, register, release, || Ok(())).unwrap();
                let actual = held.borrow();
                assert_eq!(actual.len(), if active { desired.all().len() } else { 0 });
                assert!(actual.iter().all(|k| desired.all().contains(k)));
            }
        }
        keys.gate.lock().unwrap().reconcile(false, default, register, release);
        assert!(held.borrow().is_empty());
    }

    #[test]
    fn failed_release_is_retried_until_the_key_is_free() {
        let keys = Bindings::parse(&store::Settings::default()).unwrap();
        let mut gate = KeyGate::default();
        gate.reconcile(true, keys, |_| Ok(()), |_| panic!());
        gate.reconcile(false, keys, |_| panic!(), |key| {
            if key == keys.toggle { Err("release failed".into()) } else { Ok(()) }
        });
        assert_eq!(gate.held, [keys.toggle]);
        gate.reconcile(false, keys, |_| panic!(), |_| Ok(()));
        assert!(gate.held.is_empty());
    }

    #[test]
    fn invalid_or_duplicate_detailed_keys_fail_before_registration() {
        for detailed in ["InvalidKey", "f8", "F3"] {
            let settings = store::Settings {
                hotkey_eval: "F8".into(), hotkey_eval_detailed: detailed.into(), ..Default::default()
            };
            assert!(Bindings::parse(&settings).is_err());
        }
    }

    #[test]
    fn registration_and_disk_errors_leave_all_old_keys_in_place() {
        let keys = Keys::new(&store::Settings::default());
        let old = *keys.bindings.lock().unwrap();
        let next = Bindings { eval: "F8".parse().unwrap(), detailed: "F9".parse().unwrap(), ..old };
        for live in [false, true] {
            keys.gate.lock().unwrap().reconcile(live, old, |_| Ok(()), |_| panic!());
            let mut released = Vec::new();
            let err = keys.replace(
                next,
                |k| if k == next.detailed { Err("busy".into()) } else { Ok(()) },
                |k| { released.push(k); Ok(()) },
                || panic!("must not write settings"),
            );
            assert!(err.is_err());
            assert_eq!(released, [next.eval]);
            assert_eq!(*keys.bindings.lock().unwrap(), old);
            released.clear();
            let err = keys.replace(next, |_| Ok(()), |k| { released.push(k); Ok(()) }, || Err("disk full".into()));
            assert!(err.is_err());
            assert_eq!(released, [next.eval, next.detailed]);
            assert_eq!(*keys.bindings.lock().unwrap(), old);
        }
    }

    #[test]
    fn swapping_hotkeys_reuses_their_registrations() {
        let keys = Keys::new(&store::Settings::default());
        let old = *keys.bindings.lock().unwrap();
        keys.gate.lock().unwrap().reconcile(true, old, |_| Ok(()), |_| panic!());
        let next = Bindings { toggle: old.eval, eval: old.toggle, ..old };
        keys.replace(next, |_| panic!(), |_| panic!(), || Ok(())).unwrap();
        assert_eq!(*keys.bindings.lock().unwrap(), next);
    }
    use coach_core::gamedata::GameData;
    use coach_core::plan::check;

    const BODY: &str = "Item Class: Body Armours
Rarity: Rare
Gale Shell
Waxed Jacket
--------
Item Level: 20
--------
{ Prefix Modifier \"Healthy\" (Tier: 8) — Life }
+25(20-29) to maximum Life
";
    const RING: &str = "Item Class: Rings
Rarity: Magic
Healthy Ruby Ring
--------
+30 to maximum Life
";

    /// The bundled example: stage 1 (levels 1~30) has weapon and body rules, stage 2 only weapon.
    fn example() -> ResolvedPlan {
        let (plan, report) = check(coach_core::agents::EXAMPLE_PLAN, GameData::bundled());
        plan.unwrap_or_else(|| panic!("{report}"))
    }

    fn ready(text: &str, level: u8, detailed: bool) -> Eval {
        let Prepared::Ready(eval) = prepare(text, Some(&example()), level, detailed) else { panic!("expected a card") };
        *eval
    }

    #[test]
    fn text_that_is_no_item_is_said_so() {
        assert!(matches!(prepare("hello", Some(&example()), 10, false), Prepared::NoItem));
        assert!(matches!(prepare("", None, 10, true), Prepared::NoItem));
    }

    #[test]
    fn an_item_without_a_build_asks_for_one() {
        assert!(matches!(prepare(BODY, None, 10, false), Prepared::NoBuild));
    }

    #[test]
    fn a_slot_the_stage_has_no_rule_for_is_not_judged() {
        assert!(matches!(prepare(RING, Some(&example()), 10, true), Prepared::NoCriteria));
        // Stage 2 has no body rule.
        assert!(matches!(prepare(BODY, Some(&example()), 40, false), Prepared::NoCriteria));
    }

    #[test]
    fn the_detailed_mode_sends_the_app_figures_with_the_stage() {
        let Eval { card, ask, .. } = ready(BODY, 10, true);
        assert_eq!(card.item.base, "Waxed Jacket");
        assert_eq!(card.open_slots.prefix, Some(2));
        assert_eq!(card.stage_title, "1~3막");
        assert_eq!(card.ai, AiPart::Waiting);
        assert_eq!(card.mods[0].tier, Some(8));
        let request = ask.expect("a question for the AI");
        assert!(request.user.contains("최대 생명력"));
        assert!(request.user.contains("앱이 계산한 오브별 확률"));
    }

    #[test]
    fn kakao_bow_at_level_six_adds_a_ninth_local_record() {
        let text = include_str!("../../crates/coach-core/tests/fixtures/items/ko-magic-bow-advanced.txt");
        let p = progress(6, Some("G1_1"));
        let detailed = detailed_now(ItemEvalMode::Auto, 65, &p).detailed;
        let eval = ready(text, p.level, detailed);
        assert!(eval.ask.is_none());
        assert_eq!(eval.card.item.item_level, Some(5));
        assert_eq!(eval.card.mods.iter().map(|m| m.tier).collect::<Vec<_>>(), [Some(10), Some(6)]);
        assert!(eval.card.mods.iter().all(|m| m.known));
        assert_eq!(eval.card.open_slots.any, Some(0));
        let dir = tempfile::tempdir().unwrap();
        for n in 0..8 {
            store::append_item_eval(dir.path(), &serde_json::json!({ "old": n })).unwrap();
        }
        append_record(dir.path(), "bow.json", &eval.card, "app", None, None).unwrap();
        let records = store::list_item_evals(dir.path(), ITEMS_SHOWN);
        assert_eq!(records.len(), 9);
        assert_eq!(records[0]["item"]["itemClass"], "활");
        assert_eq!(records[0]["model"], "app");
        assert_eq!(records[1]["old"], 7);
    }

    #[test]
    fn the_quick_mode_asks_nothing() {
        let Eval { card, ask, .. } = ready(BODY, 10, false);
        assert!(ask.is_none());
        assert_eq!(card.ai, AiPart::Off);
        assert!(!card.app.line_ko.is_empty());
    }

    fn progress(level: u8, area_id: Option<&str>) -> Progress {
        let mut p = Progress::default();
        p.level = level;
        p.area_id = area_id.map(str::to_string);
        p.act = area_id.and_then(coach_core::progress::act_of);
        p
    }

    #[test]
    fn the_mode_follows_the_area_the_level_or_the_setting() {
        let auto = |p: &Progress| detailed_now(ItemEvalMode::Auto, 65, p).detailed;
        assert!(!auto(&progress(70, Some("G2_3"))), "a story area is quick whatever the level");
        assert!(auto(&progress(40, Some("MapCrypt"))), "maps are detailed");
        assert!(auto(&progress(65, None)) && !auto(&progress(64, None)), "an unknown area goes by level 65");
        assert!(auto(&progress(70, Some("HideoutFelled"))), "a hideout before any act area goes by level too");
        let at_level = detailed_now(ItemEvalMode::Level, 50, &progress(50, Some("G1_1")));
        assert_eq!(at_level, EvalModeNow { detailed: true, why_ko: "레벨 50 이상이라서".into() });
        assert!(!detailed_now(ItemEvalMode::Level, 50, &progress(0, None)).detailed);
        assert!(!detailed_now(ItemEvalMode::Short, 1, &progress(90, Some("MapCrypt"))).detailed);
        assert!(detailed_now(ItemEvalMode::Detailed, 90, &progress(1, Some("G1_1"))).detailed);
    }

    /// A magic quarterstaff as the Kakao client copies it: both of the example's stages have a weapon rule.
    const STAFF: &str = "아이템 종류: 육척봉
아이템 희귀도: 마법
싸맨 육척봉 - 위험
--------
아이템 레벨: 6
--------
치명타 확률 12% 증가
";

    fn key_of(text: &str, level: u8) -> String {
        request_key(&ready(text, level, true).ask.expect("a question for the AI"))
    }

    #[test]
    fn the_same_item_copied_again_has_the_same_key() {
        let key = key_of(BODY, 10);
        assert_eq!(key.len(), 64, "a SHA-256 in hex");
        assert_eq!(key_of(&BODY.replace('\n', "\r\n"), 10), key);
        assert_eq!(key_of(BODY, 20), key, "a level in the same stage asks the same question");
    }

    #[test]
    fn another_roll_or_the_next_stage_has_another_key() {
        assert_ne!(key_of(&BODY.replace("+25(20-29)", "+28(20-29)"), 10), key_of(BODY, 10));
        assert_ne!(key_of(STAFF, 10), key_of(STAFF, 40), "the next stage asks with other rules");
    }

    #[test]
    fn a_saved_answer_for_the_key_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(saved_verdict(dir.path(), "k"), None);
        let record = serde_json::json!({
            "key": "k",
            "verdict": { "verdict": "fit", "good_mods": [], "weak_mods": [], "orb": "없음", "orb_reason": "", "summary": "좋아요" },
            "openSlots": { "prefix": 1, "suffix": 0, "any": 1 },
        });
        store::append_item_eval(dir.path(), &record).unwrap();
        assert_eq!(saved_verdict(dir.path(), "k").expect("the saved answer").0.summary, "좋아요");
        assert_eq!(saved_verdict(dir.path(), "other"), None);
    }

    #[test]
    fn unknown_or_past_the_plan_levels_use_the_nearest_stage() {
        assert!(matches!(prepare(BODY, Some(&example()), 0, false), Prepared::Ready(_)));
        assert!(matches!(prepare(BODY, Some(&example()), 90, false), Prepared::NoCriteria)); // last stage: weapon only
    }

    #[test]
    fn optional_guide_rejects_duplicates_and_rolls_back_without_losing_eval() {
        let mut settings = store::Settings { hotkey_guide: String::new(), ..Default::default() };
        let keys = Keys::new(&settings);
        let before = *keys.bindings.lock().unwrap();
        assert_eq!(before.guide, None);
        for key in ["shift+f2", "F2", "f4", "Ctrl+F2", "Shift+F3", "Ctrl+F3", "NotAKey"] {
            settings.hotkey_guide = key.into();
            assert!(Bindings::parse(&settings).is_err());
        }
        settings.hotkey_guide = "Ctrl+F6".into();
        let next = Bindings::parse(&settings).unwrap();
        keys.gate.lock().unwrap().reconcile(true, before, |_| Ok(()), |_| panic!());
        assert!(keys.replace(next, |_| Err("busy".into()), |_| panic!(), || panic!()).is_err());
        assert_eq!(keys.gate.lock().unwrap().held, before.all());
        assert!(keys.replace(next, |_| Ok(()), |k| { assert_eq!(Some(k), next.guide); Ok(()) }, || Err("disk".into())).is_err());
        assert_eq!(*keys.bindings.lock().unwrap(), before);
        keys.replace(next, |_| Ok(()), |_| panic!(), || Ok(())).unwrap();
        assert_eq!(keys.gate.lock().unwrap().held, next.all());
        keys.replace(before, |_| panic!(), |k| { assert_eq!(Some(k), next.guide); Ok(()) }, || Ok(())).unwrap();
        assert_eq!(keys.gate.lock().unwrap().held, before.all());
    }

    #[test]
    fn copied_comparison_belongs_only_to_the_visible_card() {
        let text = include_str!("../../crates/coach-core/tests/fixtures/items/ko-magic-bow-advanced.txt");
        let eval = ready(text, 6, false);
        let mut entry = Followup {
            dir: PathBuf::new(),
            build: "test.json".into(), plan: Arc::new(example()), stage: eval.stage, card: eval.card,
            wanted: eval.wanted, comparison: Comparison::Deferred { reason: "missing" }, record_id: None,
        };
        let candidate = entry.card.item.clone();
        let read = |s: &str| crate::gear::copied_comparison(&entry.card, &entry.wanted, &parse_item(s).unwrap());
        assert!(read(&text.replace("치명타 확률", "모르는 값")).is_err());
        assert!(read(&text.replace("종류: 활", "종류: 반지")).is_err());
        assert!(!entry.using_copy());
        entry.comparison = read(&text.replace("13(10-16)", "11(10-16)")).unwrap();
        assert!(entry.using_copy());
        assert_eq!(entry.card.item, candidate);
        assert!(entry.request().user.contains("치명타 확률 11% 증가"));
        let mut display = Display { open: true, followup: Some(Box::new(entry)), ..Default::default() };
        display.reset();
        assert!(display.followup.is_none());
        assert!(!display.active(0));
    }

    #[test]
    fn comparison_prompt_has_only_current_slot_data_and_keys_the_pair() {
        let text = include_str!("../../crates/coach-core/tests/fixtures/items/ko-magic-bow-advanced.txt");
        let eval = ready(text, 6, false);
        let mut entry = Followup {
            dir: PathBuf::new(),
            build: "test.json".into(), plan: Arc::new(example()), stage: eval.stage, card: eval.card,
            wanted: eval.wanted, comparison: Comparison::Deferred { reason: "missing" }, record_id: None,
        };
        let without = entry.request();
        assert!(!without.user.contains("\"swap\""));
        let mut pair = |roll: u8, at: i64, copied: bool| {
            let worn = format!("아이템 종류: 활\n아이템 희귀도: 희귀\n장착 이름 비공개\n단궁\n--------\n아이템 레벨: 7\n--------\n물리 피해 47% 증가\n냉기 피해 1~4 추가\n번개 피해 1~4 추가\n민첩 +{roll}\n");
            let old = coach_core::gear::GearItem::from_evaluated(&serde_json::json!(parse_item(&worn).unwrap())).unwrap();
            entry.comparison = coach_core::comparison::compare_to(
                &entry.card.item, &entry.card.mods, &old, at, &entry.wanted, copied,
            ).unwrap();
            entry.request()
        };
        let first = pair(8, 123456789, true);
        for expected in ["단궁", "물리 피해 47% 증가", "민첩 +8", "화염 피해", "치명타 확률", "\"swap\"", "\"keep\""] {
            assert!(first.user.contains(expected), "missing {expected}");
        }
        assert!(!first.user.contains("장착 이름 비공개"));
        assert!(!first.user.contains("123456789"));
        assert_eq!(first, pair(8, 12, false));
        assert_ne!(request_key(&first), request_key(&without));
        assert_ne!(request_key(&first), request_key(&pair(9, 12, true)));
    }

    #[test]
    fn promoting_the_visible_item_uses_its_original_stage_and_one_history_entry() {
        let text = include_str!("../../crates/coach-core/tests/fixtures/items/ko-magic-bow-advanced.txt");
        let eval = ready(text, 6, false);
        let mut entry = Followup {
            dir: PathBuf::new(),
            build: "test.json".into(), plan: Arc::new(example()), stage: eval.stage, card: eval.card,
            wanted: eval.wanted, comparison: Comparison::Deferred { reason: "comparison is private" }, record_id: Some("test".into()),
        };
        let request = entry.request();
        assert_eq!(request, ready(text, 6, true).ask.unwrap());
        assert!(!request.user.contains("comparison is private"));
        assert_ne!(request, ready(text, 40, true).ask.unwrap());
        let key = request_key(&request);
        let dir = tempfile::tempdir().unwrap();
        let id = entry.record_id.as_deref();
        append_record(dir.path(), "test.json", &entry.card, "app", None, id).unwrap();
        store::append_item_eval(dir.path(), &serde_json::json!({"other": true})).unwrap();
        let verdict = serde_json::from_value(serde_json::json!({
            "verdict":"fit", "good_mods":[], "weak_mods":[], "orb":"없음", "orb_reason":"", "summary":"좋아요"
        })).unwrap();
        entry.card.ai = AiPart::Answered { verdict, reused: false };
        append_record(dir.path(), "test.json", &entry.card, "tester", Some(&key), id).unwrap();
        let records = store::list_item_evals(dir.path(), 200);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0]["verdict"]["summary"], "좋아요");
        assert_eq!(records[1]["other"], true);
        assert_eq!(saved_verdict(dir.path(), &key).unwrap().1, "tester");
        let mut display = Display { open: true, followup: Some(Box::new(entry)), ..Default::default() };
        assert_eq!(display.press(true, true), Press::Reveal);
        assert_eq!(display.press(false, true), Press::Ignore, "an answered card stays");
        display.followup.as_mut().unwrap().card.ai = AiPart::Off;
        assert_eq!(display.press(false, true), Press::Followup);
        assert_eq!(display.press(false, false), Press::CloseOrReplace);
        let generation = display.generation;
        display.reset();
        assert!(!display.active(generation) && display.followup.is_none() && !display.open);
    }
}
