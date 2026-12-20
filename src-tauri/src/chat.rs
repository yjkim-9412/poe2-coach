//! "코치에게 묻기" (spec 6.7): the conversation lives in memory and ends with the app.

use crate::account_check::{self, Accounts};
use crate::ai::{self, allowed_link, ChatAnswer, ChatDelta, Provider, Skip, CHAIN};
use crate::commands::AppState;
use crate::store;
use crate::watch::{act_label, fit_label};
use coach_core::progress::{nearest_stage, ActKey};
use coach_core::prompts::{chat_request, ChatContext, ChatTurn, Fit};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

/// Today's cards and the item evaluations put into the chat's situation.
const RECENT_EVENTS: usize = 5;
const RECENT_EVALS: usize = 3;
/// Turns kept in memory; the AIs get as many of them as fit (spec 2026-12-20 5.5).
const CHAT_MEMORY_TURNS: usize = 200;

/// What a question led to. A failure is an answer too, so the screen can offer to ask another AI.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ChatReply {
    Answer(ChatAnswer),
    Failed {
        message: String,
        /// The AIs left out, and why.
        skips: Vec<Skip>,
        /// Offered when the player picked the AI that failed.
        retry_with: Option<Provider>,
    },
}

/// The conversation so far, and whether an answer is on its way.
#[derive(Default)]
pub struct ChatState {
    history: Mutex<Vec<ChatTurn>>,
    busy: AtomicBool,
}

/// Lets the next question in when the answer ends, however it ends.
struct Busy<'a>(&'a AtomicBool);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// One line for a card in today's history, such as "레벨 12". Other events give none.
fn event_line(line: &serde_json::Value) -> Option<String> {
    let card = &line["event"]["card"];
    match card["kind"].as_str()? {
        "levelUp" => Some(format!("레벨 {}", card["level"].as_u64()?)),
        "actChanged" => Some(format!("{} 시작", act_label(serde_json::from_value::<ActKey>(card["act"].clone()).ok()?))),
        "repeatedDeath" => Some(format!("{}에서 {}번째 사망", card["areaId"].as_str()?, card["count"].as_u64()?)),
        _ => None,
    }
}

/// One line for a stored item evaluation, such as "Suede Bracers: 애매 — 생명력은 좋아요".
fn eval_line(eval: &serde_json::Value) -> Option<String> {
    let item = &eval["item"];
    let name = item["name"].as_str().or(item["base"].as_str())?;
    let fit: Fit = serde_json::from_value(eval["verdict"]["verdict"].clone()).ok()?;
    Some(format!("{name}: {} — {}", fit_label(fit), eval["verdict"]["summary"].as_str().unwrap_or_default()))
}

/// The situation the next question is asked in. The character name stays out.
fn context(state: &AppState) -> (Option<std::sync::Arc<coach_core::plan::ResolvedPlan>>, ChatContext) {
    let plan = state.selected_plan().map(|(_, p)| p);
    let (level, area_id) = {
        let t = state.tracking.lock().unwrap();
        (t.progress.level, t.progress.area_id.clone())
    };
    let events = store::list_events(&state.data_dir, &store::today());
    let mut recent_events: Vec<String> = events.iter().rev().filter_map(event_line).take(RECENT_EVENTS).collect();
    recent_events.reverse();
    let recent_evals = store::list_item_evals(&state.data_dir, RECENT_EVALS).iter().filter_map(eval_line).collect();
    let stage = plan.as_ref().and_then(|p| nearest_stage(p, level));
    (plan, ChatContext { stage, level, area_id, recent_events, recent_evals })
}

/// Asks the coach: the AI picked in the chat tab, or `retry_with` once, or on auto the usable ones in
/// order (spec 2026-12-20 5.6). The answer streams to the companion as `chat-delta` (text) and
/// `chat-restart` (drop the text so far), then comes back whole. Errors are Korean.
#[tauri::command]
pub async fn chat_send(app: AppHandle, question: String, retry_with: Option<Provider>) -> Result<ChatReply, String> {
    let question = question.trim().to_string();
    if question.is_empty() {
        return Err("질문을 적어 주세요.".into());
    }
    let chat = app.state::<ChatState>();
    if chat.busy.swap(true, Ordering::SeqCst) {
        return Err("앞 질문에 답하는 중이에요. 답이 끝나면 다시 물어 주세요.".into());
    }
    let _busy = Busy(&chat.busy);
    let choice = retry_with.or_else(|| app.state::<AppState>().settings.lock().unwrap().chat_ai.provider());
    let accounts = app.state::<Accounts>();
    let now = chrono::Utc::now().timestamp();
    let unavailable = |p| accounts.unavailable(p, now);
    let (order, left_out) = ai::order(choice, unavailable);
    if let (Some(p), true) = (choice, order.is_empty()) {
        return Ok(ChatReply::Failed {
            message: format!("{}에게 지금 물을 수 없어요.", p.label()),
            skips: left_out,
            retry_with: ai::retry_after(p, unavailable),
        });
    }
    let request = {
        let (plan, ctx) = context(&app.state::<AppState>());
        let history = chat.history.lock().unwrap();
        chat_request(plan.as_deref(), &ctx, &history, &question)
    };
    let reply = ai::chat(request, &order, |d| {
        let _ = match d {
            ChatDelta::Text(t) => app.emit_to("companion", "chat-delta", t),
            ChatDelta::Restart => app.emit_to("companion", "chat-restart", ()),
        };
    })
    .await;
    match reply {
        Ok(mut answer) => {
            account_check::refresh(&app, &ai::failed(&answer.skips));
            answer.skips = passed_over(left_out, answer.skips, answer.provider);
            remember(&mut chat.history.lock().unwrap(), &question, &answer);
            Ok(ChatReply::Answer(answer))
        }
        Err(e) => {
            account_check::refresh(&app, &e.failed());
            Ok(ChatReply::Failed {
                message: e.message_ko(),
                skips: left_out,
                retry_with: choice.and_then(|p| ai::retry_after(p, unavailable)),
            })
        }
    }
}

/// The AIs passed over before `answered`, in the order they are asked: the ones left out ahead of
/// it, and the ones that failed. AIs after it were never in the way.
fn passed_over(left_out: Vec<Skip>, failed: Vec<Skip>, answered: Provider) -> Vec<Skip> {
    let at = |p: Provider| CHAIN.iter().position(|c| *c == p);
    let mut skips: Vec<Skip> = left_out.into_iter().filter(|s| at(s.provider) < at(answered)).chain(failed).collect();
    skips.sort_by_key(|s| at(s.provider));
    skips
}

/// Starts a new conversation.
#[tauri::command]
pub fn chat_clear(state: tauri::State<'_, ChatState>) {
    state.history.lock().unwrap().clear();
}

/// Opens a cited page in the default browser. Only the sites the chat may search open.
#[tauri::command]
pub fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    if !allowed_link(&url) {
        return Err("POE2 자료 사이트 주소만 열 수 있어요.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| format!("주소를 열지 못했어요: {e}"))
}

/// Keeps a question with its answer, who gave it and its sources; a question without an answer is
/// not kept. Only the last `CHAT_MEMORY_TURNS` stay, starting at a question.
fn remember(history: &mut Vec<ChatTurn>, question: &str, answer: &ChatAnswer) {
    history.push(ChatTurn::question(question));
    let sources = answer.sources.iter().map(|s| s.url.clone()).collect();
    history.push(ChatTurn::answer(&answer.text, answer.model, sources));
    let over = history.len().saturating_sub(CHAT_MEMORY_TURNS);
    history.drain(..over);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_lines_are_short_korean() {
        let level = serde_json::json!({ "at": "x", "event": { "kind": "card", "card": { "kind": "levelUp", "level": 12, "nextTarget": null, "gems": [] } } });
        let act = serde_json::json!({ "at": "x", "event": { "kind": "card", "card": { "kind": "actChanged", "act": { "act": 2 }, "stageTitle": null, "tips": [] } } });
        let death = serde_json::json!({ "at": "x", "event": { "kind": "card", "card": { "kind": "repeatedDeath", "areaId": "G2_3", "count": 3 } } });
        assert_eq!(event_line(&level).as_deref(), Some("레벨 12"));
        assert_eq!(event_line(&act).as_deref(), Some("2막 시작"));
        assert_eq!(event_line(&death).as_deref(), Some("G2_3에서 3번째 사망"));
        assert_eq!(event_line(&serde_json::json!({ "at": "x", "event": { "kind": "other" } })), None);

        let eval = serde_json::json!({ "item": { "name": null, "base": "Suede Bracers" },
            "verdict": { "verdict": "maybe", "summary": "생명력은 좋아요" } });
        assert_eq!(eval_line(&eval).as_deref(), Some("Suede Bracers: 애매 — 생명력은 좋아요"));
        assert_eq!(eval_line(&serde_json::json!({})), None);
    }

    fn answer(text: &str) -> ChatAnswer {
        ChatAnswer {
            text: text.into(),
            sources: vec![ai::Source { title: "poe2db.tw/a".into(), url: "https://poe2db.tw/a".into() }],
            model: "Codex gpt-6.3-astra",
            provider: ai::Provider::Codex,
            skips: vec![],
        }
    }

    #[test]
    fn history_keeps_who_answered_and_sources() {
        let mut h = Vec::new();
        remember(&mut h, "질문", &answer("답"));
        assert_eq!(h.len(), 2);
        assert_eq!((h[0].text.as_str(), h[1].text.as_str()), ("질문", "답"));
        assert_eq!(h[1].by.as_deref(), Some("Codex gpt-6.3-astra"));
        assert_eq!(h[1].sources, ["https://poe2db.tw/a"]);
    }

    #[test]
    fn memory_keeps_the_last_200_turns() {
        let mut h = Vec::new();
        for n in 0..150 {
            remember(&mut h, &format!("질문 {n}"), &answer("답"));
        }
        assert_eq!(h.len(), CHAT_MEMORY_TURNS);
        assert_eq!(h[0].role, coach_core::prompts::Role::User);
        assert_eq!(h[0].text, "질문 50");
    }
}
