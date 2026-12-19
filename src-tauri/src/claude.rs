//! The app's one door to Claude (spec 6.8): turns the requests `coach_core::prompts` builds into SDK calls.

use anthropic::error::RequestError;
use anthropic::types::beta::messages::{
    BetaCacheControl, BetaContentBlock, BetaEffortLevel, BetaFallbacksParam, BetaJsonOutputFormat, BetaMessage,
    BetaMessageParam, BetaMessageStreamEvent, BetaOutputConfig, BetaOutputError, BetaStopReason, BetaTextBlockParam,
    BetaTextCitation, BetaToolUnion, BetaWebSearchTool20260318, MessageCreateParams,
};
use anthropic::StreamError;
use anthropic::types::models::ModelListParams;
use anthropic::{ApiErrorKind, CallError, Client};
use coach_core::prompts::{ChatRequest, Effort, ItemEvalRequest, ItemVerdict, Role, TextRequest, NO_ORB};
use serde::Serialize;
use std::time::Duration;

pub const MODEL: &str = "claude-opus-5-5";
/// Server-side fallback when the model declines (spec 6.8).
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
/// The whole call, retries included: past this the card says Claude did not answer.
const TIMEOUT: Duration = Duration::from_secs(30);
/// Thinking is always on for this model and counts toward the limit; the answers themselves are short.
const ITEM_MAX_TOKENS: i64 = 8000;
const ADVICE_MAX_TOKENS: i64 = 4000;
/// Chat answers can search and think at length; they stream, so a long one does not time out.
const CHAT_MAX_TOKENS: i64 = 16000;
const CHAT_MAX_SEARCHES: i64 = 5;
/// How many times a turn the server paused (`pause_turn`) is sent back to go on.
const CHAT_CONTINUATIONS: usize = 3;
/// A streamed answer may wait this long for its headers, then this long between pieces.
const CHAT_HEADERS_TIMEOUT: Duration = Duration::from_secs(30);
const CHAT_READ_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoachError {
    NoCredentials,
    Network,
    Refused,
    Timeout,
    Other(String),
}

impl CoachError {
    pub fn message_ko(&self) -> &'static str {
        match self {
            CoachError::NoCredentials => {
                "Claude에 로그인되어 있지 않아요. 터미널에서 ant auth login을 실행하거나 ANTHROPIC_API_KEY를 설정한 뒤 앱을 다시 켜세요."
            }
            CoachError::Network => "Claude에 연결하지 못했어요. 인터넷 연결을 확인하세요.",
            CoachError::Refused => "Claude가 이 요청에는 답하지 않았어요.",
            CoachError::Timeout => "Claude가 30초 안에 답하지 않았어요. 잠시 뒤 다시 해 보세요.",
            CoachError::Other(_) => "Claude 요청이 실패했어요. 잠시 뒤 다시 해 보세요.",
        }
    }
}

impl From<StreamError> for CoachError {
    fn from(e: StreamError) -> Self {
        match e {
            StreamError::Timeout(_) => CoachError::Timeout,
            StreamError::Connection(_) => CoachError::Network,
            other => CoachError::Other(other.to_string()),
        }
    }
}

impl From<CallError> for CoachError {
    fn from(e: CallError) -> Self {
        match e {
            CallError::Request(RequestError::MissingCredentials { .. } | RequestError::Credentials(_)) => {
                CoachError::NoCredentials
            }
            CallError::Api(a) if matches!(a.kind(), ApiErrorKind::Authentication | ApiErrorKind::PermissionDenied) => {
                CoachError::NoCredentials
            }
            CallError::Timeout(_) => CoachError::Timeout,
            CallError::Connection(_) => CoachError::Network,
            other => CoachError::Other(other.to_string()),
        }
    }
}

fn effort_level(e: Effort) -> BetaEffortLevel {
    match e {
        Effort::Low => BetaEffortLevel::Low,
        Effort::Medium => BetaEffortLevel::Medium,
    }
}

/// System prompt, then the build context with a cache breakpoint, then the question (spec 6.8).
fn params(system: String, build_context: String, user: String, max_tokens: i64) -> MessageCreateParams {
    params_with(system, build_context, vec![BetaMessageParam::user(user)], max_tokens)
}

fn params_with(
    system: String,
    build_context: String,
    messages: Vec<BetaMessageParam>,
    max_tokens: i64,
) -> MessageCreateParams {
    MessageCreateParams::new(MODEL, messages, max_tokens)
        .system([
            BetaTextBlockParam::new(system),
            BetaTextBlockParam::new(build_context).cache_control(BetaCacheControl::ephemeral()),
        ])
        .add_beta(FALLBACK_BETA)
        .fallbacks(BetaFallbacksParam::Default)
}

/// The verdict's schema with `orb` limited to this request's orbs and "없음" (spec 6.6 #6).
fn verdict_format(allowed_orbs: &[String]) -> BetaJsonOutputFormat {
    let mut format = BetaJsonOutputFormat::for_type::<ItemVerdict>();
    let names: Vec<&str> = allowed_orbs.iter().map(String::as_str).chain([NO_ORB]).collect();
    format.schema["properties"]["orb"]["enum"] = serde_json::json!(names);
    format
}

/// The blocks after the last `fallback` block: what came before it is from a model that declined.
fn after_fallback(content: &[BetaContentBlock]) -> &[BetaContentBlock] {
    content.rsplit(|b| b.kind() == "fallback").next().unwrap_or_default()
}

fn blocks_text(content: &[BetaContentBlock]) -> String {
    content
        .iter()
        .filter_map(|b| match b {
            BetaContentBlock::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect()
}

fn answer_text(message: &BetaMessage) -> String {
    blocks_text(after_fallback(&message.content))
}

/// The web pages the text cites, each once, in order.
fn sources(content: &[BetaContentBlock]) -> Vec<Source> {
    let mut out: Vec<Source> = Vec::new();
    for block in content {
        let BetaContentBlock::Text(t) = block else { continue };
        for c in t.citations.iter().flatten() {
            if let BetaTextCitation::WebSearchResultLocation(w) = c {
                if !out.iter().any(|s| s.url == w.url) {
                    out.push(Source { title: w.title.clone().unwrap_or_else(|| w.url.clone()), url: w.url.clone() });
                }
            }
        }
    }
    out
}

/// A web page the answer cites.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Source {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatAnswer {
    pub text: String,
    pub sources: Vec<Source>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ChatDelta<'a> {
    Text(&'a str),
    /// The model declined and the fallback model starts over: drop the text shown so far.
    Restart,
}

#[derive(Clone)]
pub struct ClaudeClient {
    client: anthropic::Client,
}

impl ClaudeClient {
    /// Uses the SDK's own lookup: `ANTHROPIC_API_KEY`, or the `ant auth login` profile. The app stores no key.
    pub fn from_env() -> Result<Self, CoachError> {
        Client::from_env().map(Self::with_client).map_err(|e| CoachError::Other(e.to_string()))
    }

    pub fn with_client(client: anthropic::Client) -> Self {
        ClaudeClient { client }
    }

    /// Structured output through the beta `parse`, which also takes the server-side fallback.
    pub async fn evaluate_item(&self, r: ItemEvalRequest) -> Result<ItemVerdict, CoachError> {
        let output = BetaOutputConfig::new().effort(effort_level(r.effort)).format(verdict_format(&r.allowed_orbs));
        let p = params(r.system, r.build_context, r.user, ITEM_MAX_TOKENS).output_config(output);
        let reply = self.client.beta().messages().parse::<ItemVerdict>(p).total_timeout(TIMEOUT).await?;
        reply.parsed_output.map_err(|e| match e {
            BetaOutputError::Refusal(_) => CoachError::Refused,
            other => CoachError::Other(other.to_string()),
        })
    }

    /// One or two sentences for the repeated-death card.
    pub async fn death_advice(&self, r: TextRequest) -> Result<String, CoachError> {
        let output = BetaOutputConfig::new().effort(effort_level(r.effort));
        let p = params(r.system, r.build_context, r.user, ADVICE_MAX_TOKENS).output_config(output);
        let message = self.client.beta().messages().create(p).total_timeout(TIMEOUT).await?;
        if message.stop_reason == Some(BetaStopReason::Refusal) {
            return Err(CoachError::Refused);
        }
        let text = answer_text(&message).trim().to_string();
        if text.is_empty() {
            return Err(CoachError::Other("빈 답".into()));
        }
        Ok(text)
    }

    /// A chat answer, streamed through `on_delta` (spec 6.7). Restarts the text when the server
    /// hands the turn to the fallback model.
    pub async fn chat_stream(
        &self,
        r: ChatRequest,
        mut on_delta: impl FnMut(ChatDelta<'_>),
    ) -> Result<ChatAnswer, CoachError> {
        let search = BetaWebSearchTool20260318::new()
            .allowed_domains(r.web_search_domains.iter().map(|d| d.to_string()).collect::<Vec<_>>())
            .max_uses(CHAT_MAX_SEARCHES);
        let mut messages: Vec<BetaMessageParam> = r
            .messages
            .iter()
            .map(|t| match t.role {
                Role::User => BetaMessageParam::user(t.text.clone()),
                Role::Assistant => BetaMessageParam::assistant(t.text.clone()),
            })
            .collect();
        let mut content: Vec<BetaContentBlock> = Vec::new();
        for _ in 0..=CHAT_CONTINUATIONS {
            let p = params_with(r.system.clone(), r.build_context.clone(), messages.clone(), CHAT_MAX_TOKENS)
                .output_config(BetaOutputConfig::new().effort(effort_level(r.effort)))
                .tools(vec![BetaToolUnion::from(search.clone())]);
            let mut stream = self
                .client
                .beta()
                .messages()
                .create_stream(p)
                .accumulate()
                .timeout(CHAT_HEADERS_TIMEOUT)
                .read_timeout(CHAT_READ_TIMEOUT)
                .await?;
            while let Some(event) = stream.try_next().await? {
                if let BetaMessageStreamEvent::ContentBlockStart(start) = &event {
                    if start.content_block.kind() == "fallback" {
                        on_delta(ChatDelta::Restart);
                    }
                }
                if let Some(text) = event.text_delta() {
                    on_delta(ChatDelta::Text(text));
                }
            }
            let mut message = stream.final_message().await?;
            if message.stop_reason == Some(BetaStopReason::Refusal) {
                return Err(CoachError::Refused);
            }
            let paused = message.stop_reason == Some(BetaStopReason::PauseTurn);
            if message.content.iter().any(|b| b.kind() == "fallback") {
                content.clear();
                message.content = after_fallback(&message.content).to_vec();
            }
            content.extend(message.content.iter().cloned());
            if !paused {
                break;
            }
            // The API takes the paused turn back as the last assistant message and goes on from there.
            messages.push(message.into());
        }
        let text = blocks_text(&content).trim().to_string();
        if text.is_empty() {
            return Err(CoachError::Other("빈 답".into()));
        }
        Ok(ChatAnswer { text, sources: sources(&content) })
    }

    /// A free request (the model list) that tells whether Claude can be reached with these credentials.
    pub async fn check(&self) -> Result<(), CoachError> {
        self.client.models().list(ModelListParams::new()).total_timeout(TIMEOUT).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anthropic::transport::mock::{InstantSleep, MockHttpClient};
    use anthropic::types::beta::messages::{BetaMessage, BetaStopReason};
    use anthropic::types::shared::ErrorType;
    use coach_core::prompts::Effort;

    const VERDICT: &str =
        r#"{"verdict":"fit","good_mods":[],"weak_mods":[],"orb":"없음","orb_reason":"","summary":"좋아요"}"#;

    fn sample_request() -> ItemEvalRequest {
        ItemEvalRequest {
            system: "시스템 규칙".into(),
            build_context: "빌드 요약".into(),
            user: "아이템".into(),
            allowed_orbs: vec!["카오스 오브".into()],
            effort: Effort::Medium,
        }
    }

    fn death_request() -> TextRequest {
        TextRequest { system: "시스템 규칙".into(), build_context: "빌드 요약".into(), user: "3번째".into(), effort: Effort::Low }
    }

    #[tokio::test]
    async fn parses_verdict_json() {
        let api = MockHttpClient::new();
        api.push_message(BetaMessage::mock(VERDICT));
        let v = ClaudeClient::with_client(api.client()).evaluate_item(sample_request()).await.unwrap();
        assert_eq!(v.summary, "좋아요");
    }

    #[tokio::test]
    async fn item_request_asks_for_fallbacks_caching_effort_and_listed_orbs() {
        let api = MockHttpClient::new();
        api.push_message(BetaMessage::mock(VERDICT));
        ClaudeClient::with_client(api.client()).evaluate_item(sample_request()).await.unwrap();
        let req = api.last_request();
        assert!(req.header("anthropic-beta").unwrap().contains("server-side-fallback-2026-07-01"));
        let body = req.json();
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(body["fallbacks"], "default");
        assert_eq!(body["system"][0]["text"], "시스템 규칙");
        assert_eq!(body["system"][1]["text"], "빌드 요약");
        assert_eq!(body["system"][1]["cache_control"]["type"], "ephemeral");
        assert_eq!(body["output_config"]["effort"], "medium");
        let orb = &body["output_config"]["format"]["schema"]["properties"]["orb"];
        assert_eq!(orb["enum"], serde_json::json!(["카오스 오브", "없음"]));
    }

    #[tokio::test]
    async fn refusal_becomes_coach_error() {
        let api = MockHttpClient::new();
        let mut refused = BetaMessage::mock("");
        refused.stop_reason = Some(BetaStopReason::Refusal);
        api.push_message(refused);
        let r = ClaudeClient::with_client(api.client()).evaluate_item(sample_request()).await;
        assert_eq!(r.unwrap_err(), CoachError::Refused);
    }

    #[tokio::test]
    async fn death_advice_is_low_effort_text() {
        let api = MockHttpClient::new();
        api.push_message(BetaMessage::mock("화염 저항을 먼저 맞추세요."));
        let text = ClaudeClient::with_client(api.client()).death_advice(death_request()).await.unwrap();
        assert_eq!(text, "화염 저항을 먼저 맞추세요.");
        let body = api.last_request().json();
        assert_eq!(body["output_config"]["effort"], "low");
        assert!(body["output_config"].get("format").is_none());
    }

    #[tokio::test]
    async fn missing_credentials_become_no_credentials() {
        let api = MockHttpClient::new();
        let client = anthropic::Client::builder().http_client(api.clone()).async_sleep(InstantSleep::new()).build().unwrap();
        let r = ClaudeClient::with_client(client).death_advice(death_request()).await;
        assert_eq!(r.unwrap_err(), CoachError::NoCredentials);
    }

    #[tokio::test]
    async fn rejected_key_becomes_no_credentials() {
        let api = MockHttpClient::new();
        api.push_api_error(401, ErrorType::Authentication, "invalid x-api-key");
        let r = ClaudeClient::with_client(api.client()).death_advice(death_request()).await;
        assert_eq!(r.unwrap_err(), CoachError::NoCredentials);
    }

    #[tokio::test]
    async fn stalled_reply_times_out() {
        let api = MockHttpClient::new();
        for _ in 0..4 {
            api.push_stall();
        }
        let r = ClaudeClient::with_client(api.client()).evaluate_item(sample_request()).await;
        assert_eq!(r.unwrap_err(), CoachError::Timeout);
    }

    fn chat_request() -> ChatRequest {
        coach_core::prompts::chat_request(None, &Default::default(), &[], "2막 보스 패턴 알려줘")
    }

    fn sse(events: Vec<serde_json::Value>) -> Vec<(String, serde_json::Value)> {
        let mut all = vec![serde_json::json!({ "type": "message_start", "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": MODEL, "content": [],
            "stop_reason": null, "stop_sequence": null, "usage": { "input_tokens": 1, "output_tokens": 0 } } })];
        all.extend(events);
        all.push(serde_json::json!({ "type": "message_stop" }));
        all.into_iter().map(|e| (e["type"].as_str().unwrap().to_string(), e)).collect()
    }

    fn text_block(index: i64, parts: &[&str]) -> Vec<serde_json::Value> {
        let mut v = vec![serde_json::json!({ "type": "content_block_start", "index": index,
            "content_block": { "type": "text", "text": "", "citations": null } })];
        for p in parts {
            v.push(serde_json::json!({ "type": "content_block_delta", "index": index, "delta": { "type": "text_delta", "text": p } }));
        }
        v
    }

    fn stop(index: i64) -> serde_json::Value {
        serde_json::json!({ "type": "content_block_stop", "index": index })
    }

    fn end(reason: &str) -> serde_json::Value {
        serde_json::json!({ "type": "message_delta", "delta": { "stop_reason": reason, "stop_sequence": null }, "usage": { "output_tokens": 5 } })
    }

    fn citation(index: i64, title: &str, url: &str) -> serde_json::Value {
        serde_json::json!({ "type": "content_block_delta", "index": index, "delta": { "type": "citations_delta", "citation": {
            "type": "web_search_result_location", "cited_text": "…", "encrypted_index": "x", "title": title, "url": url } } })
    }

    fn collect(deltas: &mut Vec<String>) -> impl FnMut(ChatDelta<'_>) + '_ {
        move |d| match d {
            ChatDelta::Text(t) => deltas.push(t.to_string()),
            ChatDelta::Restart => deltas.push("<restart>".to_string()),
        }
    }

    #[tokio::test]
    async fn chat_streams_text_and_searches_only_poe2_sites() {
        let api = MockHttpClient::new();
        let mut events = text_block(0, &["보스는 ", "세 번 내려찍어요."]);
        events.push(citation(0, "poe2db", "https://poe2db.tw/kr/boss"));
        events.push(citation(0, "poe2db", "https://poe2db.tw/kr/boss"));
        events.extend([stop(0), end("end_turn")]);
        api.push_events(sse(events));
        let mut deltas = Vec::new();
        let answer = ClaudeClient::with_client(api.client()).chat_stream(chat_request(), collect(&mut deltas)).await.unwrap();
        assert_eq!(deltas, ["보스는 ", "세 번 내려찍어요."]);
        assert_eq!(answer.text, "보스는 세 번 내려찍어요.");
        assert_eq!(answer.sources, vec![Source { title: "poe2db".into(), url: "https://poe2db.tw/kr/boss".into() }]);
        let body = api.last_request().json();
        assert_eq!(body["stream"], true);
        assert_eq!(body["output_config"]["effort"], "medium");
        assert_eq!(body["tools"][0]["type"], "web_search_20260318");
        assert_eq!(body["tools"][0]["allowed_domains"], serde_json::json!(coach_core::prompts::WEB_SEARCH_DOMAINS));
        assert_eq!(body["fallbacks"], "default");
        assert_eq!(body["system"][1]["cache_control"]["type"], "ephemeral");
    }

    #[tokio::test]
    async fn chat_drops_the_text_of_a_model_that_declined() {
        let api = MockHttpClient::new();
        let mut events = text_block(0, &["거절 전"]);
        events.push(stop(0));
        events.push(serde_json::json!({ "type": "content_block_start", "index": 1, "content_block": {
            "type": "fallback", "from": { "model": MODEL }, "to": { "model": "claude-opus-5" }, "trigger": { "type": "refusal" } } }));
        events.push(stop(1));
        events.extend(text_block(2, &["대체 답"]));
        events.extend([stop(2), end("end_turn")]);
        api.push_events(sse(events));
        let mut deltas = Vec::new();
        let answer = ClaudeClient::with_client(api.client()).chat_stream(chat_request(), collect(&mut deltas)).await.unwrap();
        assert_eq!(deltas, ["거절 전", "<restart>", "대체 답"]);
        assert_eq!(answer.text, "대체 답");
    }

    #[tokio::test]
    async fn chat_continues_a_paused_turn() {
        let api = MockHttpClient::new();
        let mut first = text_block(0, &["찾아볼게요. "]);
        first.extend([stop(0), end("pause_turn")]);
        let mut second = text_block(0, &["끝."]);
        second.extend([stop(0), end("end_turn")]);
        api.push_events(sse(first));
        api.push_events(sse(second));
        let mut deltas = Vec::new();
        let answer = ClaudeClient::with_client(api.client()).chat_stream(chat_request(), collect(&mut deltas)).await.unwrap();
        assert_eq!(answer.text, "찾아볼게요. 끝.");
        let body = api.last_request().json();
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.last().unwrap()["role"], "assistant");
    }

    #[tokio::test]
    async fn chat_refusal_becomes_coach_error() {
        let api = MockHttpClient::new();
        let mut events = text_block(0, &[]);
        events.extend([stop(0), end("refusal")]);
        api.push_events(sse(events));
        let r = ClaudeClient::with_client(api.client()).chat_stream(chat_request(), |_| {}).await;
        assert_eq!(r.unwrap_err(), CoachError::Refused);
    }

    #[test]
    fn every_error_has_a_korean_message() {
        for e in [CoachError::NoCredentials, CoachError::Network, CoachError::Refused, CoachError::Timeout, CoachError::Other("x".into())] {
            assert!(!e.message_ko().is_empty());
        }
        assert!(CoachError::NoCredentials.message_ko().contains("ant auth login"));
        assert!(CoachError::Network.message_ko().contains("Claude에 연결하지 못했어요"));
    }
}
