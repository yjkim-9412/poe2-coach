//! "코치에게 묻기" (spec 6.7). The selected local session supplies the chat context.

mod history;
use history::{ChatIndex, ChatView, History};

use crate::account_check;
use crate::ai::{self, allowed_link, ChatAnswer, ChatDelta, Provider, Skip};
use crate::commands::AppState;
use crate::store;
use crate::watch::{act_label, fit_label};
use coach_core::progress::{nearest_stage, ActKey};
use coach_core::prompts::{chat_request, ChatContext, Fit};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

/// Today's cards and the item evaluations put into the chat's situation.
const RECENT_EVENTS: usize = 5;
const RECENT_EVALS: usize = 3;

/// What a question led to. A failure is an answer too, so the screen can offer to ask another AI.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ChatReply {
    Answer {
        #[serde(flatten)]
        answer: ChatAnswer,
        index: ChatIndex,
    },
    Failed {
        message: String,
        /// The AIs left out, and why.
        skips: Vec<Skip>,
        /// Offered when the player picked the AI that failed.
        retry_with: Option<Provider>,
    },
}

/// Each character's saved conversations, by id, read from its folder when first used (spec 6.2: one per character),
/// and whether an answer is on its way.
#[derive(Default)]
pub struct ChatState {
    histories: Mutex<HashMap<String, History>>,
    busy: AtomicBool,
}

impl ChatState {
    /// Runs `f` on the conversations of character `id`, whose folder is `dir`.
    fn with<T>(&self, id: &str, dir: &Path, f: impl FnOnce(&mut History) -> T) -> T {
        let mut histories = self.histories.lock().unwrap();
        f(histories.entry(id.to_string()).or_insert_with(|| History::load(dir)))
    }

    #[cfg(test)]
    pub(crate) fn turns(&self, id: &str, dir: &Path) -> Vec<coach_core::prompts::ChatTurn> {
        self.with(id, dir, |h| h.prompt_turns())
    }

    #[cfg(test)]
    pub(crate) fn remember(&self, id: &str, dir: &Path, question: &str, answer: &ChatAnswer) {
        self.with(id, dir, |h| h.remember(question.to_string(), answer));
    }

    /// Drops what is held of character `id`'s conversations (a deleted character; its folder holds the file).
    pub(crate) fn forget(&self, id: &str) {
        self.histories.lock().unwrap().remove(id);
    }

    // Keep the destination fixed throughout streaming, without holding a Mutex across await.
    fn begin(&self) -> Result<Busy<'_>, String> {
        if self.busy.swap(true, Ordering::SeqCst) {
            return Err(tr!("대화를 처리하고 있어요. 잠시 후 다시 시도해 주세요.", "Already processing a message. Please try again in a moment.").into());
        }
        Ok(Busy(&self.busy))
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
        "levelUp" => Some(tr_format!("레벨 {}", "Level {}", card["level"].as_u64()?)),
        "actChanged" => Some(tr_format!("{} 시작", "Entered {}", act_label(serde_json::from_value::<ActKey>(card["act"].clone()).ok()?))),
        "repeatedDeath" => Some(tr_format!("{}에서 {}번째 사망", "Death #{1} in {0}", card["areaId"].as_str()?, card["count"].as_u64()?)),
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
pub(crate) fn context(state: &AppState) -> (crate::commands::Origin, Option<std::sync::Arc<coach_core::plan::ResolvedPlan>>, ChatContext) {
    let origin = state.origin();
    let plan = origin.plan(state).map(|(_, p)| p);
    // That character's level and place: the log's while the progress is its, else its record's.
    let seen = origin.progress(state);
    let (level, area_id) = (seen.level, seen.area_id);
    let events = store::list_events(&origin.dir, &store::today());
    let mut recent_events: Vec<String> = events.iter().rev().filter_map(event_line).take(RECENT_EVENTS).collect();
    recent_events.reverse();
    let recent_evals = store::list_item_evals(&origin.dir, RECENT_EVALS).iter().filter_map(eval_line).collect();
    let stage = plan.as_ref().and_then(|p| nearest_stage(p, level));
    (origin, plan, ChatContext { stage, level, area_id, recent_events, recent_evals })
}

/// Asks the coach: the AI picked in the chat tab, or `retry_with` once, or on auto the usable ones in
/// order (spec 2026-12-20 5.6). The answer streams to the companion as `chat-delta` (text) and
/// `chat-restart` (drop the text so far), then comes back whole. Errors are Korean.
#[tauri::command]
pub async fn chat_send(app: AppHandle, question: String, retry_with: Option<Provider>) -> Result<ChatReply, String> {
    let question = question.trim().to_string();
    if question.is_empty() {
        return Err(tr!("질문을 적어 주세요.", "Please enter a question.").into());
    }
    let chat = app.state::<ChatState>();
    let _busy = chat.begin()?;
    let choice = retry_with.or_else(|| app.state::<AppState>().settings.lock().unwrap().chat_ai.provider());
    let (order, left_out) = account_check::order(&app, choice);
    // A chosen AI that could not answer is never swapped: the player is offered the next one.
    let failed = |message: String, skips: Vec<Skip>| ChatReply::Failed {
        message,
        skips,
        retry_with: choice.and_then(|p| account_check::retry_after(&app, p)),
    };
    if let (Some(p), true) = (choice, order.is_empty()) {
        return Ok(failed(tr_format!("{}에게 지금 물을 수 없어요.", "Cannot ask {} right now.", p.label()), left_out));
    }
    // The answer joins the conversation of the character it was asked for, even after a switch.
    let (origin, plan, ctx) = context(&app.state::<AppState>());
    let history = chat.with(&origin.id, &origin.dir, |h| h.prompt_turns());
    let request = chat_request(plan.as_deref(), &ctx, &history, &question);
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
            let index = chat.with(&origin.id, &origin.dir, |h| h.remember(question, &answer));
            Ok(ChatReply::Answer { answer, index })
        }
        Err(e) => {
            account_check::refresh(&app, &e.failed());
            Ok(failed(e.message_ko(), left_out))
        }
    }
}

/// The current character's conversations.
#[tauri::command]
pub fn chat_history(chat: tauri::State<'_, ChatState>, state: tauri::State<'_, AppState>) -> ChatView {
    let origin = state.origin();
    chat.with(&origin.id, &origin.dir, |h| h.view())
}

/// A null selection starts a blank chat and leaves the previous one available.
#[tauri::command]
pub async fn chat_select(chat: tauri::State<'_, ChatState>, state: tauri::State<'_, AppState>, id: Option<u32>) -> Result<ChatView, String> {
    let _busy = chat.begin()?;
    let origin = state.origin();
    chat.with(&origin.id, &origin.dir, |h| h.select(id))
}

#[tauri::command]
pub async fn chat_delete(chat: tauri::State<'_, ChatState>, state: tauri::State<'_, AppState>, id: u32) -> Result<ChatView, String> {
    let _busy = chat.begin()?;
    let origin = state.origin();
    chat.with(&origin.id, &origin.dir, |h| h.delete(id))
}

/// Opens a cited page in the default browser. Only the sites the chat may search open.
#[tauri::command]
pub fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    if !allowed_link(&url) {
        return Err(tr!("POE2 자료 사이트 주소만 열 수 있어요.", "Only POE2 reference site links can be opened.").into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| tr_format!("주소를 열지 못했어요: {e}", "Could not open link: {e}"))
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

    #[test]
    fn session_cannot_change_during_a_reply() {
        let state = ChatState::default();
        let answer = state.begin().unwrap();
        assert!(state.begin().is_err());
        drop(answer);
        assert!(state.begin().is_ok());
    }
}
