//! The app's one door to Claude (spec 6.8): turns the requests `coach_core::prompts` builds into SDK calls.

use anthropic::error::RequestError;
use anthropic::types::beta::messages::{
    BetaCacheControl, BetaContentBlock, BetaEffortLevel, BetaFallbacksParam, BetaJsonOutputFormat, BetaMessage,
    BetaMessageParam, BetaOutputConfig, BetaOutputError, BetaStopReason, BetaTextBlockParam, MessageCreateParams,
};
use anthropic::types::models::ModelListParams;
use anthropic::{ApiErrorKind, CallError, Client};
use coach_core::prompts::{Effort, ItemEvalRequest, ItemVerdict, TextRequest, NO_ORB};
use std::time::Duration;

pub const MODEL: &str = "claude-opus-5-5";
/// Server-side fallback when the model declines (spec 6.8).
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
/// The whole call, retries included: past this the card says Claude did not answer.
const TIMEOUT: Duration = Duration::from_secs(30);
/// Thinking is always on for this model and counts toward the limit; the answers themselves are short.
const ITEM_MAX_TOKENS: i64 = 8000;
const ADVICE_MAX_TOKENS: i64 = 4000;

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
    MessageCreateParams::new(MODEL, [BetaMessageParam::user(user)], max_tokens)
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

/// The text after the last `fallback` block: what came before it is from a model that declined.
fn answer_text(message: &BetaMessage) -> String {
    let attempt = message.content.rsplit(|b| b.kind() == "fallback").next().unwrap_or_default();
    attempt
        .iter()
        .filter_map(|b| match b {
            BetaContentBlock::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect()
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

    #[test]
    fn every_error_has_a_korean_message() {
        for e in [CoachError::NoCredentials, CoachError::Network, CoachError::Refused, CoachError::Timeout, CoachError::Other("x".into())] {
            assert!(!e.message_ko().is_empty());
        }
        assert!(CoachError::NoCredentials.message_ko().contains("ant auth login"));
        assert!(CoachError::Network.message_ko().contains("Claude에 연결하지 못했어요"));
    }
}
