//! The item-evaluation keys (F2, and Shift+F2 for one detailed evaluation; spec 6.6 and 6.10, design
//! 2026-12-19-item-eval-tiers 5.1).

use crate::account_check;
use crate::ai;
use crate::commands::{AppState, Origin};
use crate::store::{self, CardMode, ItemEvalMode};
use coach_core::item::parse_item;
use coach_core::judge::{app_eval, key_targets, wanted_ranks, KeyTarget};
use coach_core::mods::ModData;
use coach_core::orbs::{applicable_orbs, slots_for_item_class};
use coach_core::plan::ResolvedPlan;
use coach_core::progress::{nearest_stage, ActKey, AiPart, Card, ItemCard, Progress};
use coach_core::prompts::{item_eval_request_detailed, slot_criteria, ItemEvalRequest, ItemVerdict};
use coach_core::reading::read_item;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

/// How long a result stays on the overlay when the key is not pressed again.
const RESULT_SECONDS: u64 = 60;
/// How long the short cards (no item, error) stay, like the event cards.
const NOTE_SECONDS: u64 = 8;
/// Evaluations kept for the companion's list.
pub const ITEMS_SHOWN: usize = 200;

/// The evaluation keys and the item card they control.
#[derive(Default)]
pub struct EvalState {
    key: Mutex<Option<Shortcut>>,
    /// Evaluates one item in the detailed mode.
    detailed_key: Mutex<Option<Shortcut>>,
    /// An item card is on the overlay: the next press closes it.
    card_open: AtomicBool,
    /// Bumped by each press and each close, so a late answer for an older press is dropped.
    generation: AtomicU64,
}

/// Whether the hotkeys are registered with Windows. They are only while the game is the window in
/// front, so the same keys keep working in other programs.
#[derive(Debug, Default)]
pub struct KeyGate {
    live: bool,
}

impl KeyGate {
    /// The change to make as the game comes to the front or leaves it: `Some(true)` to register,
    /// `Some(false)` to let go, `None` for no change.
    pub fn update(&mut self, game_in_front: bool) -> Option<bool> {
        if self.live == game_in_front {
            return None;
        }
        self.live = game_in_front;
        Some(game_in_front)
    }
}

/// The gate as app state. Taken before a shortcut slot whenever shortcuts are registered or let go.
#[derive(Default)]
pub struct Keys(pub Mutex<KeyGate>);

/// Puts `key` in place of the shortcut held in `slot`. It is registered at once only while the game
/// is in front; otherwise it is registered and let go, to check no other program holds it.
pub fn replace_shortcut(app: &AppHandle, slot: &Mutex<Option<Shortcut>>, key: &str) -> Result<(), String> {
    let wanted: Shortcut = key.parse().map_err(|_| format!("'{key}' 키는 단축키로 쓸 수 없어요."))?;
    let keys = app.state::<Keys>();
    let gate = keys.0.lock().unwrap();
    let mut current = slot.lock().unwrap();
    if *current == Some(wanted) {
        return Ok(());
    }
    let shortcuts = app.global_shortcut();
    shortcuts.register(wanted).map_err(|e| format!("'{key}' 단축키를 등록하지 못했어요: {e}"))?;
    if !gate.live {
        let _ = shortcuts.unregister(wanted);
    }
    if let Some(old) = current.replace(wanted) {
        if gate.live {
            let _ = shortcuts.unregister(old);
        }
    }
    Ok(())
}

/// The evaluation key and the one-time detailed key, when set.
pub fn eval_keys(app: &AppHandle) -> [Option<Shortcut>; 2] {
    let st = app.state::<EvalState>();
    let keys = [*st.key.lock().unwrap(), *st.detailed_key.lock().unwrap()];
    keys
}

pub fn set_eval_hotkeys(app: &AppHandle, key: &str, detailed: &str) -> Result<(), String> {
    let st = app.state::<EvalState>();
    replace_shortcut(app, &st.key, key)?;
    replace_shortcut(app, &st.detailed_key, detailed)
}

/// For an evaluation key: whether it is the one-time detailed key. `None` for any other key.
pub fn eval_key_detailed(app: &AppHandle, shortcut: &Shortcut) -> Option<bool> {
    eval_keys(app).iter().position(|k| *k == Some(*shortcut)).map(|i| i == 1)
}

fn close_card(app: &AppHandle) {
    let st = app.state::<EvalState>();
    st.card_open.store(false, Ordering::SeqCst);
    st.generation.fetch_add(1, Ordering::SeqCst);
    let _ = app.emit_to("overlay", "item-card-close", ());
}

/// Shows an item card for press `generation`, unless a later press or a close came first.
fn show(app: &AppHandle, card: Card, generation: u64) {
    let st = app.state::<EvalState>();
    if st.generation.load(Ordering::SeqCst) != generation {
        return;
    }
    let mode = app.state::<AppState>().settings.lock().unwrap().card_mode;
    let waiting = matches!(&card, Card::ItemResult(c) if c.ai == AiPart::Waiting);
    if mode == CardMode::Toast {
        if !waiting {
            crate::watch::toast(app, &card);
        }
        return;
    }
    let seconds = match card {
        _ if waiting => None,
        Card::ItemResult(_) => Some(RESULT_SECONDS),
        _ => Some(NOTE_SECONDS),
    };
    st.card_open.store(true, Ordering::SeqCst);
    let _ = app.emit_to("overlay", "item-card", &card);
    if let Some(seconds) = seconds {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(seconds));
            if app.state::<EvalState>().generation.load(Ordering::SeqCst) == generation {
                close_card(&app);
            }
        });
    }
}

fn error_card(message_ko: &str) -> Card {
    Card::Error { message_ko: message_ko.to_string() }
}

/// What one press of the evaluation key does.
#[derive(Debug, PartialEq, Eq)]
pub enum Press {
    /// The card is behind an overlay the player hid: showing the overlay again is the whole press.
    Reveal,
    /// Close the card that is up.
    Close,
    /// Read the clipboard once and evaluate what is on it.
    Evaluate,
}

/// Decides a press from whether the player had hidden the overlay with the toggle key and whether
/// an item card is up. A press never closes a card the player cannot see.
pub fn press(overlay_was_hidden: bool, card_open: bool) -> Press {
    match (overlay_was_hidden, card_open) {
        (true, true) => Press::Reveal,
        (false, true) => Press::Close,
        (_, false) => Press::Evaluate,
    }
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
        0 => now(false, "레벨을 확인할 수 없어서".into()),
        l if l >= at => now(true, format!("레벨 {at} 이상이라서")),
        _ => now(false, format!("레벨 {at} 미만이라서")),
    };
    match mode {
        ItemEvalMode::Short => now(false, "항상 빠른 평가로 설정해서".into()),
        ItemEvalMode::Detailed => now(true, "항상 상세 평가로 설정해서".into()),
        ItemEvalMode::Level => by_level(eval_level),
        // The act stays the last one seen, through hideouts and towns; it is unknown only until an act area.
        ItemEvalMode::Auto => match progress.act {
            Some(ActKey::Endgame) => now(true, "엔드게임 지역이라서".into()),
            Some(_) => now(false, "스토리 지역이라서".into()),
            None => by_level(store::DEFAULT_EVAL_LEVEL),
        },
    }
}

/// How the evaluation key judges now, by the saved settings unless `mode` or `eval_level` is given.
pub fn mode_now(state: &AppState, mode: Option<ItemEvalMode>, eval_level: Option<u8>) -> EvalModeNow {
    let (mode, eval_level) = {
        let s = state.settings.lock().unwrap();
        (mode.unwrap_or(s.item_eval_mode), eval_level.unwrap_or(s.eval_level))
    };
    detailed_now(mode, eval_level, &state.tracking.lock().unwrap().progress)
}

/// How the evaluation key judges an item for a character at `seen`, by the saved settings.
fn mode_for(state: &AppState, seen: &Progress) -> EvalModeNow {
    let (mode, eval_level) = {
        let s = state.settings.lock().unwrap();
        (s.item_eval_mode, s.eval_level)
    };
    detailed_now(mode, eval_level, seen)
}

/// One press; `detailed` for the one-time detailed key. The caller has already shown the overlay again
/// if the player had hidden it. The item is read and judged off the shortcut thread, which on Windows runs
/// the windows.
pub fn on_eval_pressed(app: &AppHandle, overlay_was_hidden: bool, detailed: bool) {
    let st = app.state::<EvalState>();
    match press(overlay_was_hidden, st.card_open.load(Ordering::SeqCst)) {
        Press::Reveal => return,
        Press::Close => return close_card(app),
        Press::Evaluate => {}
    }
    let generation = st.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || evaluate(&app, generation, detailed));
}

/// Reads the clipboard once and shows press `generation`'s card; in the detailed mode, then asks the AI.
fn evaluate(app: &AppHandle, generation: u64, detailed: bool) {
    let text = app.clipboard().read_text().unwrap_or_default();
    let state = app.state::<AppState>();
    // Where the evaluation is kept, read when the key is pressed: a switch while the AI answers does not move it.
    let origin = state.origin();
    let selected = origin.build.clone().and_then(|b| state.plan_of(b));
    // The level and act of that character: the log's while the progress is its, else its record's.
    let seen = state.progress_for(&origin.id);
    let detailed = detailed || mode_for(&state, &seen).detailed;
    let level = seen.level;
    let Eval { mut card, ask } = match prepare(&text, selected.as_ref().map(|(_, p)| &**p), level, detailed) {
        Prepared::NoItem => return show(app, Card::NoItem, generation),
        Prepared::NoBuild => {
            return show(app, error_card("빌드를 먼저 골라 주세요. 코치 창의 빌드 가이드에서 고를 수 있어요."), generation)
        }
        Prepared::NoCriteria => return show(app, error_card("이 장비 부위의 기준이 빌드에 없어요."), generation),
        Prepared::Ready(eval) => *eval,
    };
    let Some(request) = ask else {
        record(app, &origin, &card, "app", None);
        return show(app, Card::ItemResult(Box::new(card)), generation);
    };
    let key = request_key(&request);
    if let Some(verdict) = state.saved_review(&key).and_then(verdict_of) {
        card.ai = AiPart::Answered { verdict, reused: true };
        return show(app, Card::ItemResult(Box::new(card)), generation);
    }
    show(app, Card::ItemResult(Box::new(card.clone())), generation);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match ai::evaluate_item(request, &account_check::order(&app, None).0).await {
            Ok((verdict, by, skips)) => {
                account_check::refresh(&app, &ai::failed(&skips));
                card.ai = AiPart::Answered { verdict, reused: false };
                record(&app, &origin, &card, by.label(), Some(&key));
            }
            Err(e) => {
                account_check::refresh(&app, &e.failed());
                card.ai = AiPart::Failed { message_ko: e.message_ko() };
            }
        }
        show(&app, Card::ItemResult(Box::new(card)), generation);
    });
}

/// Saves an evaluation for the item tab: a quick one at once, a detailed one with the AI's answer and the
/// key of its question. A record without an answer is a quick one.
fn record(app: &AppHandle, origin: &Origin, card: &ItemCard, model: &str, key: Option<&str>) {
    if let Err(e) = keep_eval(origin, card, model, key) {
        eprintln!("평가 기록을 저장하지 못했어요: {e}");
    }
    let _ = app.emit("items-changed", ());
}

/// Keeps an evaluation in the folder of the character it was asked for, with that character's build.
pub(crate) fn keep_eval(origin: &Origin, card: &ItemCard, model: &str, key: Option<&str>) -> std::io::Result<()> {
    let verdict = match &card.ai {
        AiPart::Answered { verdict, .. } => Some(verdict),
        _ => None,
    };
    let record = serde_json::json!({
        "build": origin.build, "stage": card.stage_title, "item": card.item, "openSlots": card.open_slots, "app": card.app, "mods": card.mods, "verdict": verdict, "model": model, "key": key,
    });
    store::append_item_eval(&origin.dir, &record)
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

/// The AI's answer in a saved evaluation record, when it has one.
pub fn verdict_of(mut record: serde_json::Value) -> Option<ItemVerdict> {
    serde_json::from_value(record["verdict"].take()).ok()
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
    Prepared::Ready(Box::new(Eval { card, ask }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_evaluation_key_never_acts_on_a_card_the_player_cannot_see() {
        // Overlay hidden with the toggle key, a card up: show it again rather than close it.
        assert_eq!(press(true, true), Press::Reveal);
        assert_eq!(press(true, false), Press::Evaluate);
        assert_eq!(press(false, true), Press::Close);
        assert_eq!(press(false, false), Press::Evaluate);
    }

    #[test]
    fn hotkeys_are_held_only_while_the_game_is_in_front() {
        let mut gate = KeyGate::default();
        assert_eq!(gate.update(false), None, "not held while the game is not in front, start included");
        assert_eq!(gate.update(true), Some(true));
        assert_eq!(gate.update(true), None);
        assert_eq!(gate.update(false), Some(false));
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
        let Eval { card, ask } = ready(BODY, 10, true);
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
    fn the_quick_mode_asks_nothing() {
        let Eval { card, ask } = ready(BODY, 10, false);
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

    fn saved_verdict(dir: &std::path::Path, key: &str) -> Option<ItemVerdict> {
        store::find_item_eval(dir, key).and_then(verdict_of)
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
        assert_eq!(saved_verdict(dir.path(), "k").expect("the saved answer").summary, "좋아요");
        assert_eq!(saved_verdict(dir.path(), "other"), None);
    }

    #[test]
    fn unknown_or_past_the_plan_levels_use_the_nearest_stage() {
        assert!(matches!(prepare(BODY, Some(&example()), 0, false), Prepared::Ready(_)));
        assert!(matches!(prepare(BODY, Some(&example()), 90, false), Prepared::NoCriteria)); // last stage: weapon only
    }
}
