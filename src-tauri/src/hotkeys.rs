//! The item-evaluation key (F2 by default; spec 6.6 and 6.10).

use crate::account_check;
use crate::ai;
use crate::commands::AppState;
use crate::store::{self, CardMode};
use coach_core::item::{open_slots, parse_item, OpenSlots, ParsedItem};
use coach_core::orbs::applicable_orbs;
use coach_core::plan::ResolvedPlan;
use coach_core::progress::{nearest_stage, Card};
use coach_core::prompts::{item_eval_request, slot_criteria, ItemEvalRequest};
use sha2::{Digest, Sha256};
use std::path::Path;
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

/// The evaluation key and the item card it controls.
#[derive(Default)]
pub struct EvalState {
    key: Mutex<Option<Shortcut>>,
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
    let wanted: Shortcut = key.parse().map_err(|_| format!("'{key}'는 단축키로 쓸 수 없어요."))?;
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

/// The evaluation key, when one is set.
pub fn eval_key(app: &AppHandle) -> Option<Shortcut> {
    *app.state::<EvalState>().key.lock().unwrap()
}

pub fn set_eval_hotkey(app: &AppHandle, key: &str) -> Result<(), String> {
    replace_shortcut(app, &app.state::<EvalState>().key, key)
}

pub fn is_eval_key(app: &AppHandle, shortcut: &Shortcut) -> bool {
    *app.state::<EvalState>().key.lock().unwrap() == Some(*shortcut)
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
    if mode == CardMode::Toast {
        if card != Card::ItemPending {
            crate::watch::toast(app, &card);
        }
        return;
    }
    let seconds = match card {
        Card::ItemPending => None,
        Card::ItemResult { .. } => Some(RESULT_SECONDS),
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

/// One press. The caller has already shown the overlay again if the player had hidden it.
pub fn on_eval_pressed(app: &AppHandle, overlay_was_hidden: bool) {
    let st = app.state::<EvalState>();
    match press(overlay_was_hidden, st.card_open.load(Ordering::SeqCst)) {
        Press::Reveal => return,
        Press::Close => return close_card(app),
        Press::Evaluate => {}
    }
    let generation = st.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let text = app.clipboard().read_text().unwrap_or_default();
    let state = app.state::<AppState>();
    let selected = state.selected_plan();
    let level = state.tracking.lock().unwrap().progress.level;
    let Ask { request, item, open_slots, stage_title, key } = match prepare(&text, selected.as_ref().map(|(_, p)| &**p), level) {
        Prepared::NoItem => return show(app, Card::NoItem, generation),
        Prepared::NoBuild => {
            return show(app, error_card("빌드를 먼저 골라 주세요. 보조 창의 빌드 가이드에서 고를 수 있어요."), generation)
        }
        Prepared::NoCriteria => return show(app, error_card("이 아이템 칸의 기준이 빌드에 없어요."), generation),
        Prepared::Ask(ask) => *ask,
    };
    if let Some(card) = reused_card(&state.data_dir, &key) {
        return show(app, card, generation);
    }
    show(app, Card::ItemPending, generation);
    let build = selected.map(|(file, _)| file);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let card = match ai::evaluate_item(request, &account_check::order(&app, None).0).await {
            Ok((verdict, by, skips)) => {
                account_check::refresh(&app, &ai::failed(&skips));
                let record = serde_json::json!({
                    "build": build, "stage": stage_title, "item": item, "openSlots": open_slots, "verdict": verdict,
                    "model": by.label(), "key": key,
                });
                let dir = &app.state::<AppState>().data_dir;
                if let Err(e) = store::append_item_eval(dir, &record) {
                    eprintln!("평가 기록을 쓰지 못했어요: {e}");
                }
                let _ = app.emit("items-changed", ());
                Card::ItemResult { verdict, open_slots, reused: false }
            }
            Err(e) => {
                account_check::refresh(&app, &e.failed());
                error_card(&e.message_ko())
            }
        };
        show(&app, card, generation);
    });
}

/// What one press of the evaluation key leads to, before anything is sent.
#[derive(Debug)]
pub enum Prepared {
    /// The clipboard holds no item.
    NoItem,
    /// No build is selected, or the selected one has errors.
    NoBuild,
    /// The plan has no rule for the slots this item goes in: Claude is not asked.
    NoCriteria,
    Ask(Box<Ask>),
}

/** What goes to Claude, and what is kept with the answer. */
#[derive(Debug)]
pub struct Ask {
    pub request: ItemEvalRequest,
    pub item: ParsedItem,
    pub open_slots: OpenSlots,
    pub stage_title: String,
    /// The hash of everything Claude is asked: the same item under the same stage rules and orbs gives
    /// the same key, so its saved answer can be shown again instead of asking again.
    pub key: String,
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

/// The answer saved for `key` as a card, when there is one.
pub fn reused_card(dir: &Path, key: &str) -> Option<Card> {
    let mut saved = store::find_item_eval(dir, key)?;
    let verdict = serde_json::from_value(saved["verdict"].take()).ok()?;
    let open_slots = serde_json::from_value(saved["openSlots"].take()).ok()?;
    Some(Card::ItemResult { verdict, open_slots, reused: true })
}

/// Decides from the clipboard text, the selected plan and the level (0 when unknown).
pub fn prepare(clipboard: &str, plan: Option<&ResolvedPlan>, level: u8) -> Prepared {
    let Some(item) = parse_item(clipboard) else { return Prepared::NoItem };
    let Some(plan) = plan else { return Prepared::NoBuild };
    let Some(stage) = nearest_stage(plan, level) else { return Prepared::NoCriteria };
    if slot_criteria(&plan.stages[stage], &item).is_empty() {
        return Prepared::NoCriteria;
    }
    let slots = open_slots(&item);
    let request = item_eval_request(plan, stage, &item, &slots, &applicable_orbs(&item, &slots));
    let key = request_key(&request);
    Prepared::Ask(Box::new(Ask { request, item, open_slots: slots, stage_title: plan.stages[stage].title_ko.clone(), key }))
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

    /// The bundled example: stage 1 (levels 1–30) has weapon and body rules, stage 2 only weapon.
    fn example() -> ResolvedPlan {
        let (plan, report) = check(coach_core::agents::EXAMPLE_PLAN, GameData::bundled());
        plan.unwrap_or_else(|| panic!("{report}"))
    }

    #[test]
    fn text_that_is_no_item_is_said_so() {
        assert!(matches!(prepare("hello", Some(&example()), 10), Prepared::NoItem));
        assert!(matches!(prepare("", None, 10), Prepared::NoItem));
    }

    #[test]
    fn an_item_without_a_build_asks_for_one() {
        assert!(matches!(prepare(BODY, None, 10), Prepared::NoBuild));
    }

    #[test]
    fn a_slot_the_stage_has_no_rule_for_is_not_sent() {
        assert!(matches!(prepare(RING, Some(&example()), 10), Prepared::NoCriteria));
        // Stage 2 has no body rule.
        assert!(matches!(prepare(BODY, Some(&example()), 40), Prepared::NoCriteria));
    }

    #[test]
    fn an_item_with_a_rule_is_sent_with_the_stage() {
        let Prepared::Ask(ask) = prepare(BODY, Some(&example()), 10) else { panic!("expected Ask") };
        let Ask { request, item, open_slots, stage_title, .. } = *ask;
        assert_eq!(item.base, "Waxed Jacket");
        assert_eq!(open_slots.prefix, Some(2));
        assert_eq!(stage_title, "1~3막");
        assert!(request.user.contains("최대 생명력"));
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
        let Prepared::Ask(ask) = prepare(text, Some(&example()), level) else { panic!("expected Ask") };
        ask.key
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
    fn a_saved_answer_for_the_key_comes_back_as_a_reused_card() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(reused_card(dir.path(), "k"), None);
        let record = serde_json::json!({
            "key": "k",
            "verdict": { "verdict": "fit", "good_mods": [], "weak_mods": [], "orb": "없음", "orb_reason": "", "summary": "좋아요" },
            "openSlots": { "prefix": 1, "suffix": 0, "any": 1 },
        });
        store::append_item_eval(dir.path(), &record).unwrap();
        let Some(Card::ItemResult { verdict, open_slots, reused }) = reused_card(dir.path(), "k") else {
            panic!("expected the saved result")
        };
        assert!(reused);
        assert_eq!(verdict.summary, "좋아요");
        assert_eq!(open_slots, OpenSlots { prefix: Some(1), suffix: Some(0), any: Some(1) });
        assert_eq!(reused_card(dir.path(), "other"), None);
    }

    #[test]
    fn unknown_or_past_the_plan_levels_use_the_nearest_stage() {
        assert!(matches!(prepare(BODY, Some(&example()), 0), Prepared::Ask(_)));
        assert!(matches!(prepare(BODY, Some(&example()), 90), Prepared::NoCriteria)); // last stage: weapon only
    }
}
