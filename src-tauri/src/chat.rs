//! "코치에게 묻기" (spec 6.7): the conversation lives in memory and ends with the app.

use crate::account_check;
use crate::ai::{self, allowed_link, ChatAnswer, ChatDelta, Provider, Skip};
use crate::commands::AppState;
use crate::store;
use crate::watch::{act_label, fit_label};
use coach_core::progress::{nearest_stage, ActKey};
use coach_core::prompts::{chat_request, ChatContext, ChatTurn, Fit};
use std::collections::HashMap;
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

/// The conversation so far with each character, by id (spec 6.2: in memory, one per character), and whether an
/// answer is on its way.
#[derive(Default)]
pub struct ChatState {
    history: Mutex<HashMap<String, Vec<ChatTurn>>>,
    busy: AtomicBool,
}

impl ChatState {
    /// The conversation with character `id`.
    pub(crate) fn turns(&self, id: &str) -> Vec<ChatTurn> {
        self.history.lock().unwrap().get(id).cloned().unwrap_or_default()
    }

    /// Keeps a question and its answer in the conversation with character `id`.
    pub(crate) fn remember(&self, id: &str, question: &str, answer: &ChatAnswer) {
        remember(self.history.lock().unwrap().entry(id.to_string()).or_default(), question, answer);
    }

    /// Drops the conversation with character `id` (a deleted character).
    pub(crate) fn forget(&self, id: &str) {
        self.history.lock().unwrap().remove(id);
    }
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

/// One line for a stored item evaluation, such as "Suede Bracers: 애매함 — 생명력은 좋아요". A quick evaluation
/// has no AI answer and goes by the app's verdict.
fn eval_line(eval: &serde_json::Value) -> Option<String> {
    let item = &eval["item"];
    let name = item["name"].as_str().or(item["base"].as_str())?;
    let (fit, summary) = match &eval["verdict"] {
        serde_json::Value::Null => (&eval["app"]["fit"], &eval["app"]["lineKo"]),
        verdict => (&verdict["verdict"], &verdict["summary"]),
    };
    let fit: Fit = serde_json::from_value(fit.clone()).ok()?;
    Some(format!("{name}: {} — {}", fit_label(fit), summary.as_str().unwrap_or_default()))
}

/// The situation the next question is asked in, and the id of the character it is asked for: the id, build and
/// records are read together, so the answer joins that character's conversation even after a switch. The character
/// name stays out.
pub(crate) fn context(state: &AppState) -> (String, Option<std::sync::Arc<coach_core::plan::ResolvedPlan>>, ChatContext) {
    let origin = state.origin();
    let plan = origin.build.and_then(|b| state.plan_of(b)).map(|(_, p)| p);
    // That character's level and place: the log's while the progress is its, else its record's.
    let seen = state.progress_for(&origin.id);
    let (level, area_id) = (seen.level, seen.area_id);
    let events = store::list_events(&origin.dir, &store::today());
    let mut recent_events: Vec<String> = events.iter().rev().filter_map(event_line).take(RECENT_EVENTS).collect();
    recent_events.reverse();
    let recent_evals = store::list_item_evals(&origin.dir, RECENT_EVALS).iter().filter_map(eval_line).collect();
    let stage = plan.as_ref().and_then(|p| nearest_stage(p, level));
    (origin.id, plan, ChatContext { stage, level, area_id, recent_events, recent_evals })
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
        return Err("이전 질문에 답변하는 중이에요. 답변이 끝나면 다시 질문해 주세요.".into());
    }
    let _busy = Busy(&chat.busy);
    let choice = retry_with.or_else(|| app.state::<AppState>().settings.lock().unwrap().chat_ai.provider());
    let (order, left_out) = account_check::order(&app, choice);
    // A chosen AI that could not answer is never swapped: the player is offered the next one.
    let failed = |message: String, skips: Vec<Skip>| ChatReply::Failed {
        message,
        skips,
        retry_with: choice.and_then(|p| account_check::retry_after(&app, p)),
    };
    if let (Some(p), true) = (choice, order.is_empty()) {
        return Ok(failed(format!("{}에게 지금 물을 수 없어요.", p.label()), left_out));
    }
    // The answer joins the conversation of the character it was asked for, even after a switch.
    let (id, plan, ctx) = context(&app.state::<AppState>());
    let request = chat_request(plan.as_deref(), &ctx, &chat.turns(&id), &question);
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
            answer.skips = ai::passed_over(left_out, answer.skips, answer.provider);
            chat.remember(&id, &question, &answer);
            Ok(ChatReply::Answer(answer))
        }
        Err(e) => {
            account_check::refresh(&app, &e.failed());
            Ok(failed(e.message_ko(), left_out))
        }
    }
}

/// Starts a new conversation with the current character.
#[tauri::command]
pub fn chat_clear(chat: tauri::State<'_, ChatState>, state: tauri::State<'_, AppState>) {
    let id = state.current_id();
    chat.history.lock().unwrap().remove(&id);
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
        assert_eq!(eval_line(&eval).as_deref(), Some("Suede Bracers: 애매함 — 생명력은 좋아요"));
        let quick = serde_json::json!({ "item": { "name": null, "base": "Suede Bracers" }, "verdict": null,
            "app": { "fit": "fit", "lineKo": "원하는 옵션이 붙어 있어요: 생명력" } });
        assert_eq!(eval_line(&quick).as_deref(), Some("Suede Bracers: 맞음 — 원하는 옵션이 붙어 있어요: 생명력"));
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
