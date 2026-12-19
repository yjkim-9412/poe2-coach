//! "코치에게 묻기" (spec 6.7): the conversation lives in memory and ends with the app.

use crate::claude::{ChatAnswer, ChatDelta, ClaudeClient};
use crate::commands::AppState;
use crate::store;
use crate::watch::{act_label, fit_label};
use coach_core::progress::{nearest_stage, ActKey};
use coach_core::prompts::{chat_request, ChatContext, ChatTurn, Fit, Role, WEB_SEARCH_DOMAINS};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

/// Today's cards and the item evaluations put into the chat's situation.
const RECENT_EVENTS: usize = 5;
const RECENT_EVALS: usize = 3;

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

/// Whether a source link may be opened: https on one of the sites the chat may search.
pub fn allowed_link(url: &str) -> bool {
    let Ok(url) = tauri::Url::parse(url) else { return false };
    let Some(host) = url.host_str() else { return false };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && WEB_SEARCH_DOMAINS.iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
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
fn context(state: &AppState) -> (Option<coach_core::plan::ResolvedPlan>, ChatContext) {
    let plan = state.selected_plan().map(|(_, p)| p);
    let (level, area_id) = {
        let t = state.tracking.lock().unwrap();
        (t.progress.level, t.progress.area_id.clone())
    };
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let events = store::list_events(&state.data_dir, &today);
    let mut recent_events: Vec<String> = events.iter().rev().filter_map(event_line).take(RECENT_EVENTS).collect();
    recent_events.reverse();
    let recent_evals = store::list_item_evals(&state.data_dir, RECENT_EVALS).iter().filter_map(eval_line).collect();
    let stage = plan.as_ref().and_then(|p| nearest_stage(p, level));
    (plan, ChatContext { stage, level, area_id, recent_events, recent_evals })
}

/// Asks the coach. The answer streams to the companion as `chat-delta` (text) and `chat-restart`
/// (drop the text so far), then comes back whole, also as `chat-done`. Errors are Korean.
#[tauri::command]
pub async fn chat_send(app: AppHandle, question: String) -> Result<ChatAnswer, String> {
    let question = question.trim().to_string();
    if question.is_empty() {
        return Err("질문을 적어 주세요.".into());
    }
    let chat = app.state::<ChatState>();
    if chat.busy.swap(true, Ordering::SeqCst) {
        return Err("앞 질문에 답하는 중이에요. 답이 끝나면 다시 물어 주세요.".into());
    }
    let _busy = Busy(&chat.busy);
    let request = {
        let (plan, ctx) = context(&app.state::<AppState>());
        let history = chat.history.lock().unwrap().clone();
        chat_request(plan.as_ref(), &ctx, &history, &question)
    };
    let client = ClaudeClient::from_env().map_err(|e| e.message_ko().to_string())?;
    let answer = client
        .chat_stream(request, |d| {
            let _ = match d {
                ChatDelta::Text(t) => app.emit_to("companion", "chat-delta", t),
                ChatDelta::Restart => app.emit_to("companion", "chat-restart", ()),
            };
        })
        .await
        .map_err(|e| e.message_ko().to_string())?;
    remember(&mut chat.history.lock().unwrap(), &question, &answer.text);
    let _ = app.emit_to("companion", "chat-done", &answer);
    Ok(answer)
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

/// Keeps a question with its answer; a question without an answer is not kept.
fn remember(history: &mut Vec<ChatTurn>, question: &str, answer: &str) {
    history.push(ChatTurn { role: Role::User, text: question.to_string() });
    history.push(ChatTurn { role: Role::Assistant, text: answer.to_string() });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_poe2_sites_open() {
        assert!(allowed_link("https://poe2db.tw/kr/Chaos_Orb"));
        assert!(allowed_link("https://www.pathofexile.com/forum/view-thread/1"));
        assert!(allowed_link("https://maxroll.gg/poe2/build-guides/x"));
        assert!(!allowed_link("http://poe2db.tw/kr/Chaos_Orb"));
        assert!(!allowed_link("https://poe2db.tw.evil.example/"));
        assert!(!allowed_link("https://evilpoe2db.tw/"));
        assert!(!allowed_link("https://user@evil.example/?poe2db.tw"));
        assert!(!allowed_link("file:///C:/Windows/system32/calc.exe"));
        assert!(!allowed_link("not a url"));
    }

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

    #[test]
    fn history_keeps_whole_exchanges() {
        let mut h = Vec::new();
        remember(&mut h, "질문", "답");
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].text, "질문");
        assert_eq!(h[1].text, "답");
    }
}
