//! The coach's AI (spec 6.6~6.8), asked through the command-line tools the player is signed in to:
//! Claude Code (Claude Opus 5.5), then Codex (gpt-6.3-astra), then agy (Gemini Neon), all at high
//! effort. When one is missing, signed out, out of quota, refuses or runs out of time, the next one
//! answers. Each runs in an empty folder without file tools and reads its question from stdin.

use crate::accounts::Reason;
use coach_core::prompts::{
    parse_verdict, sanitize_verdict, ChatRequest, ItemEvalRequest, ItemVerdict, TextRequest, WEB_SEARCH_DOMAINS,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Claude,
    Codex,
    Agy,
}

/// The order the tools are asked in.
pub const CHAIN: [Provider; 3] = [Provider::Claude, Provider::Codex, Provider::Agy];

impl Provider {
    /// The tool and model, as the screens show it.
    pub fn label(self) -> &'static str {
        match self {
            Provider::Claude => "Claude Opus 5.5",
            Provider::Codex => "Codex gpt-6.3-astra",
            Provider::Agy => "agy Gemini Neon",
        }
    }

    fn short(self) -> &'static str {
        match self {
            Provider::Claude => "Claude",
            Provider::Codex => "Codex",
            Provider::Agy => "agy",
        }
    }

    fn exe(self) -> &'static str {
        match self {
            Provider::Claude => "claude.exe",
            Provider::Codex => "codex.exe",
            Provider::Agy => "agy.exe",
        }
    }

    /// Where each installer puts the program. npm puts only a script for Codex on PATH, and a
    /// script would not be stopped with the program when time runs out.
    fn installed_at(self) -> Vec<PathBuf> {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
        match self {
            Provider::Claude => var("USERPROFILE").map(|h| h.join(r".local\bin\claude.exe")).into_iter().collect(),
            Provider::Codex => var("APPDATA")
                .map(|a| {
                    let pkg = a.join(r"npm\node_modules\@openai\codex\node_modules\@openai");
                    vec![
                        pkg.join(r"codex-win32-x64\vendor\x86_64-pc-windows-msvc\bin\codex.exe"),
                        pkg.join(r"codex-win32-arm64\vendor\aarch64-pc-windows-msvc\bin\codex.exe"),
                    ]
                })
                .unwrap_or_default(),
            Provider::Agy => var("LOCALAPPDATA").map(|l| l.join(r"agy\bin\agy.exe")).into_iter().collect(),
        }
    }

    /// The program, on PATH or where its installer puts it.
    pub fn locate(self) -> Option<PathBuf> {
        let on_path: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).map(|d| d.join(self.exe())).collect())
            .unwrap_or_default();
        on_path.into_iter().chain(self.installed_at()).find(|p| p.is_file())
    }
}

/// One question, as the tools take it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub system: String,
    pub prompt: String,
    pub web_search: bool,
}

impl Ask {
    fn item(r: &ItemEvalRequest) -> Ask {
        Ask { system: r.system.clone(), prompt: format!("{}\n{}", r.build_context, r.user), web_search: false }
    }

    fn text(r: &TextRequest) -> Ask {
        Ask { system: r.system.clone(), prompt: format!("{}\n{}", r.build_context, r.user), web_search: false }
    }

    /// The tools are asked once per question, so the earlier turns go into the prompt.
    fn chat(r: &ChatRequest) -> Ask {
        let mut prompt = r.build_context.clone();
        prompt.push('\n');
        if !r.history.is_empty() {
            prompt.push_str(&r.history);
            prompt.push('\n');
        }
        prompt.push_str(&r.question);
        Ask { system: r.system.clone(), prompt, web_search: true }
    }
}

/// How long one tool may take: `idle` between two lines of its output, `total` in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub idle: Duration,
    pub total: Duration,
}

/// Item evaluation and death advice: one short answer, no search.
const QUICK: Limits = Limits { idle: Duration::from_secs(60), total: Duration::from_secs(60) };
/// The chat may search, and shows its answer as it comes.
const CHAT: Limits = Limits { idle: Duration::from_secs(120), total: Duration::from_secs(300) };

/// Where the tools run: an empty folder of the app's own, so they find no files of the player's.
pub(crate) fn work_dir() -> PathBuf {
    std::env::temp_dir().join("poe2-coach-ai")
}

/// The command line for one question. Claude and Codex read the question from stdin; agy takes it
/// only on the command line.
fn args(p: Provider, ask: &Ask, dir: &Path, limits: Limits) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    let mut push = |items: &[&str]| a.extend(items.iter().map(|s| s.to_string()));
    match p {
        Provider::Claude => {
            push(&["-p", "--model", "claude-opus-5-5", "--effort", "high"]);
            push(&["--output-format", "stream-json", "--include-partial-messages", "--verbose"]);
            push(&["--no-session-persistence", "--setting-sources", "", "--strict-mcp-config"]);
            push(&["--disable-slash-commands", "--permission-mode", "dontAsk"]);
            push(&["--system-prompt", &ask.system]);
            if ask.web_search {
                let fetch: Vec<String> = WEB_SEARCH_DOMAINS
                    .iter()
                    .flat_map(|d| [format!("WebFetch(domain:{d})"), format!("WebFetch(domain:www.{d})")])
                    .collect();
                push(&["--tools", "WebSearch,WebFetch", "--allowedTools", &format!("WebSearch,{}", fetch.join(","))]);
            } else {
                push(&["--tools", ""]);
            }
        }
        Provider::Codex => {
            if ask.web_search {
                push(&["--search"]);
            }
            push(&["exec", "-m", "gpt-6.3-astra", "-c", "model_reasoning_effort=high"]);
            push(&["--sandbox", "read-only", "--skip-git-repo-check", "--ephemeral", "--json", "--color", "never"]);
            push(&["-C", &dir.to_string_lossy(), "-"]);
        }
        Provider::Agy => {
            push(&["--model", "gemini-4-neon-high", "--effort", "high", "--output-format", "stream-json"]);
            push(&["--print-timeout", &format!("{}s", limits.total.as_secs()), "--sandbox", "--disable-slash-commands"]);
            push(&[&format!("--print={}", rules_first(ask))]);
        }
    }
    a
}

/// Codex and agy take no separate system prompt, so the rules come first.
fn rules_first(ask: &Ask) -> String {
    format!("{}\n\n{}", ask.system, ask.prompt)
}

/// What goes to stdin.
fn stdin_text(p: Provider, ask: &Ask) -> String {
    match p {
        Provider::Claude => ask.prompt.clone(),
        Provider::Codex => rules_first(ask),
        Provider::Agy => String::new(),
    }
}

/// A Windows command line holds 32767 UTF-16 units; the rest of agy's options take a few hundred.
const QUESTION_ON_COMMAND_LINE: usize = 30_000;

/// Whether the question fits where the tool reads it.
fn fits_command_line(p: Provider, ask: &Ask) -> bool {
    p != Provider::Agy || rules_first(ask).encode_utf16().count() <= QUESTION_ON_COMMAND_LINE
}

/// One line of a tool's JSON output, read.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    /// More of the answer.
    Delta(String),
    /// A whole message; the last one before `Done` is the answer.
    Message(String),
    /// The turn ended well.
    Done,
    /// The final answer.
    Answer(String),
    /// The tool could not answer, and why.
    Failed(String),
}

fn text_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn read_line(p: Provider, line: &str) -> Option<Piece> {
    let v: Value = serde_json::from_str(line).ok()?;
    match p {
        Provider::Claude => match v["type"].as_str()? {
            "stream_event" if v["event"]["delta"]["type"] == "text_delta" => {
                Some(Piece::Delta(text_of(&v["event"]["delta"]["text"])))
            }
            "result" if v["subtype"] == "success" && v["is_error"] != true => Some(Piece::Answer(text_of(&v["result"]))),
            "result" => Some(Piece::Failed(
                v["result"].as_str().or(v["subtype"].as_str()).unwrap_or(tr!("실패", "Failed")).to_string(),
            )),
            _ => None,
        },
        Provider::Codex => match v["type"].as_str()? {
            "item.completed" if v["item"]["type"] == "agent_message" => Some(Piece::Message(text_of(&v["item"]["text"]))),
            "turn.completed" => Some(Piece::Done),
            "turn.failed" => Some(Piece::Failed(text_of(&v["error"]["message"]))),
            "error" => Some(Piece::Failed(text_of(&v["message"]))),
            _ => None,
        },
        Provider::Agy => match v["event"].as_str()? {
            "step_update" if v["step_update"]["step_type"] == "agent_response" => {
                v["step_update"]["text_delta"].as_str().map(|t| Piece::Delta(t.to_string()))
            }
            "result" if v["result"]["status"] == "SUCCESS" => Some(Piece::Answer(text_of(&v["result"]["response"]))),
            "result" => Some(Piece::Failed(
                v["result"]["error"].as_str().or(v["result"]["status"].as_str()).unwrap_or(tr!("실패", "Failed")).to_string(),
            )),
            "error" => Some(Piece::Failed(v["error"].as_str().map(str::to_string).unwrap_or_else(|| v["error"].to_string()))),
            _ => None,
        },
    }
}

/// Runs the tools; tests put a script in its place.
trait Runner {
    fn find(&self, p: Provider) -> Option<PathBuf>;
    async fn run<F: FnMut(&str) + Send>(
        &self,
        p: Provider,
        exe: &Path,
        ask: &Ask,
        limits: Limits,
        on_text: F,
    ) -> Result<String, String>;
}

struct Cli;

impl Runner for Cli {
    fn find(&self, p: Provider) -> Option<PathBuf> {
        p.locate()
    }

    async fn run<F: FnMut(&str) + Send>(
        &self,
        p: Provider,
        exe: &Path,
        ask: &Ask,
        limits: Limits,
        on_text: F,
    ) -> Result<String, String> {
        if !fits_command_line(p, ask) {
            return Err(tr!("질문이 너무 길어요", "The question is too long.").into());
        }
        let dir = work_dir();
        std::fs::create_dir_all(&dir).map_err(|e| tr_format!("작업 폴더를 만들지 못했어요: {e}", "Could not create working folder: {e}"))?;
        let args = args(p, ask, &dir, limits);
        run_process(exe, &args, &dir, stdin_text(p, ask), limits, |l| read_line(p, l), on_text).await
    }
}

#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// API-key variables that would make a tool bill an API account instead of the player's sign-in
/// (spec 2026-12-20 5.3). The tools' own sign-in, such as CLAUDE_CODE_OAUTH_TOKEN, stays.
pub const BLOCKED_ENV: [&str; 10] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_PROFILE",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "OPENAI_API_KEY",
    "CODEX_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
];

pub fn without_api_keys(cmd: &mut std::process::Command) {
    for key in BLOCKED_ENV {
        cmd.env_remove(key);
    }
}

/// An AI tool started without a window, in `dir`, without the API-key variables. Stdio is the
/// caller's to set.
pub fn tool_command(exe: &Path, args: &[String], dir: &Path) -> tokio::process::Command {
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args).current_dir(dir);
    without_api_keys(&mut cmd);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, CREATE_NO_WINDOW);
    let mut cmd = tokio::process::Command::from(cmd);
    cmd.kill_on_drop(true);
    cmd
}

/// Ends a tool and whatever it started.
pub(crate) async fn stop_tree(pid: Option<u32>) {
    let Some(pid) = pid else { return };
    let mut kill = tokio::process::Command::new("taskkill");
    kill.args(["/PID", &pid.to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    kill.creation_flags(CREATE_NO_WINDOW);
    let _ = kill.status().await;
}

/// The last line a tool wrote to stderr, cut short, to say why it failed.
fn last_line(stderr: &str) -> Option<String> {
    let line = stderr.lines().rev().map(str::trim).find(|l| !l.is_empty())?;
    Some(line.chars().take(120).collect())
}

/// Starts a program, gives it `input` on stdin and reads its output line by line until a line
/// reads as the answer or a failure, or time runs out.
async fn run_process<F: FnMut(&str) + Send>(
    exe: &Path,
    args: &[String],
    dir: &Path,
    input: String,
    limits: Limits,
    read: impl Fn(&str) -> Option<Piece>,
    mut on_text: F,
) -> Result<String, String> {
    let mut cmd = tool_command(exe, args, dir);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| tr_format!("실행하지 못했어요: {e}", "Failed to launch AI tool: {e}"))?;
    let pid = child.id();
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let writer = tokio::spawn(async move {
        let _ = stdin.write_all(input.as_bytes()).await;
    });
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let errors = tokio::spawn(async move {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s).await;
        s
    });
    let mut lines = BufReader::new(child.stdout.take().expect("stdout is piped")).lines();

    let deadline = Instant::now() + limits.total;
    let mut message: Option<String> = None;
    let outcome = loop {
        let wait = limits.idle.min(deadline.saturating_duration_since(Instant::now()));
        let line = match tokio::time::timeout(wait, lines.next_line()).await {
            Err(_) => break Some(Err(tr!("시간 초과", "Timed out").to_string())),
            Ok(Err(e)) => break Some(Err(tr_format!("출력을 읽지 못했어요: {e}", "Could not read output: {e}"))),
            Ok(Ok(None)) => break None,
            Ok(Ok(Some(line))) => line,
        };
        match read(&line) {
            Some(Piece::Delta(t)) => on_text(&t),
            Some(Piece::Message(t)) => {
                if message.is_some() {
                    on_text("\n\n");
                }
                on_text(&t);
                message = Some(t);
            }
            Some(Piece::Done) => break Some(message.take().ok_or_else(|| tr!("빈 응답", "Empty response").to_string())),
            Some(Piece::Answer(t)) => break Some(Ok(t)),
            Some(Piece::Failed(why)) => break Some(Err(why)),
            None => {}
        }
    };
    if tokio::time::timeout(Duration::from_secs(5), child.wait()).await.is_err() {
        stop_tree(pid).await;
        let _ = child.kill().await;
    }
    writer.abort();
    let stderr = tokio::time::timeout(Duration::from_secs(2), errors).await.ok().and_then(Result::ok).unwrap_or_default();
    match outcome {
        Some(Ok(t)) if t.trim().is_empty() => Err(tr!("빈 응답", "Empty response").into()),
        Some(result) => result,
        None => Err(last_line(&stderr).unwrap_or_else(|| tr!("응답 없이 종료되었어요", "Exited without a response").into())),
    }
}

/// Why no tool answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoachError {
    /// None of the three is installed.
    NoTool,
    /// Each one found failed, with its reason.
    Failed(Vec<(Provider, String)>),
}

impl CoachError {
    /// The AIs that were asked and failed.
    pub fn failed(&self) -> Vec<Provider> {
        match self {
            CoachError::NoTool => Vec::new(),
            CoachError::Failed(tried) => tried.iter().map(|(p, _)| *p).collect(),
        }
    }

    pub fn message_ko(&self) -> String {
        match self {
            CoachError::NoTool => {
                tr!("AI 도구를 찾지 못했어요. Claude Code, Codex, agy 중 하나를 설치하고 로그인해 주세요.", "No AI tool found. Please install and sign in to Claude Code, Codex, or agy.").into()
            }
            CoachError::Failed(tried) => {
                let why: Vec<String> = tried
                    .iter()
                    .map(|(p, reason)| format!("{}: {}", p.short(), reason.chars().take(60).collect::<String>()))
                    .collect();
                tr_format!("AI가 답하지 못했어요. 로그인과 남은 사용량을 확인해 주세요. ({})", "AI could not answer. Check your sign-in status and remaining usage. ({})", why.join(" · "))
            }
        }
    }
}

/// What the chat's listener gets while an answer comes in.
#[derive(Debug, PartialEq, Eq)]
pub enum ChatDelta<'a> {
    Text(&'a str),
    /// The tool so far failed, and the next one starts over: drop the text so far.
    Restart,
}

/// An AI that was not asked, or did not answer, and why.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skip {
    pub provider: Provider,
    pub reason: Reason,
}

impl Skip {
    fn new(provider: Provider, reason: Reason) -> Skip {
        Skip { provider, reason }
    }
}

/// Where `p` stands in the chain.
fn rank(p: Provider) -> usize {
    CHAIN.iter().position(|c| *c == p).unwrap_or(CHAIN.len())
}

/// The AIs passed over before `answered`, in the order they are asked: the ones left out ahead of
/// it, and the ones that failed. AIs after it were never in the way.
pub fn passed_over(left_out: Vec<Skip>, failed: Vec<Skip>, answered: Provider) -> Vec<Skip> {
    let mut skips: Vec<Skip> = left_out.into_iter().filter(|s| rank(s.provider) < rank(answered)).chain(failed).collect();
    skips.sort_by_key(|s| rank(s.provider));
    skips
}

/// The AIs that were asked and failed, to be checked again.
pub fn failed(skips: &[Skip]) -> Vec<Provider> {
    skips.iter().filter(|s| matches!(s.reason, Reason::Failed { .. })).map(|s| s.provider).collect()
}

/// Which AIs to ask, in order, and the ones left out (spec 2026-12-20 5.6). A chosen AI is the only
/// one asked, or none when it is known to be unusable; it is never swapped. On auto, unusable AIs
/// are left out, unless all look unusable: then the states may be old, so all are tried.
pub fn order(choice: Option<Provider>, unavailable: impl Fn(Provider) -> Option<Reason>) -> (Vec<Provider>, Vec<Skip>) {
    let candidates = match choice {
        Some(p) => vec![p],
        None => CHAIN.to_vec(),
    };
    let (mut ask, mut skips) = (Vec::new(), Vec::new());
    for p in candidates {
        match unavailable(p) {
            Some(reason) => skips.push(Skip::new(p, reason)),
            None => ask.push(p),
        }
    }
    if choice.is_none() && ask.is_empty() {
        return (CHAIN.to_vec(), Vec::new());
    }
    (ask, skips)
}

/// The AI to ask again after `p` could not answer: the next usable one in the chain, wrapping round.
pub fn retry_after(p: Provider, unavailable: impl Fn(Provider) -> Option<Reason>) -> Option<Provider> {
    let at = rank(p);
    (1..CHAIN.len()).map(|i| CHAIN[(at + i) % CHAIN.len()]).find(|c| unavailable(*c).is_none())
}

/// Asks the tools in `order` until one gives an answer that `accept` takes. The ones passed over
/// come back as skips, in order.
async fn ask_chain<R: Runner, T>(
    runner: &R,
    ask: &Ask,
    limits: Limits,
    order: &[Provider],
    mut on: impl FnMut(ChatDelta<'_>) + Send,
    accept: impl Fn(&str) -> Result<T, String>,
) -> Result<(T, Provider, Vec<Skip>), CoachError> {
    let mut tried = Vec::new();
    let mut skips = Vec::new();
    for &p in order {
        let Some(exe) = runner.find(p) else {
            skips.push(Skip::new(p, Reason::NotInstalled));
            continue;
        };
        let mut streamed = false;
        let answer = runner
            .run(p, &exe, ask, limits, |t: &str| {
                streamed = true;
                on(ChatDelta::Text(t));
            })
            .await;
        match answer.and_then(|text| accept(&text)) {
            Ok(v) => return Ok((v, p, skips)),
            Err(why) => {
                eprintln!("{}", tr_format!("{} 응답 실패: {why}", "{} failed to respond: {why}", p.label()));
                if streamed {
                    on(ChatDelta::Restart);
                }
                skips.push(Skip::new(p, Reason::Failed { message: why.clone() }));
                tried.push((p, why));
            }
        }
    }
    Err(if tried.is_empty() { CoachError::NoTool } else { CoachError::Failed(tried) })
}

/// A web page the answer cites.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatAnswer {
    pub text: String,
    pub sources: Vec<Source>,
    /// Which tool answered, as the screens show it.
    pub model: &'static str,
    pub provider: Provider,
    /// The AIs passed over before this one answered.
    pub skips: Vec<Skip>,
}

/// Whether a link may be opened: https on one of the sites the chat may search.
pub fn allowed_link(url: &str) -> bool {
    let Ok(url) = tauri::Url::parse(url) else { return false };
    let Some(host) = url.host_str() else { return false };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && WEB_SEARCH_DOMAINS.iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

/// The POE2 site addresses written in an answer, each once, in order.
fn sources_in(text: &str) -> Vec<Source> {
    let mut out: Vec<Source> = Vec::new();
    for (start, _) in text.match_indices("https://") {
        let rest = &text[start..];
        let end = rest.find(|c: char| c.is_whitespace() || "<>\"'()[]{}".contains(c)).unwrap_or(rest.len());
        let url = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', '。']);
        if allowed_link(url) && !out.iter().any(|s| s.url == url) {
            let title: String = url.trim_start_matches("https://").chars().take(60).collect();
            out.push(Source { title, url: url.to_string() });
        }
    }
    out
}

async fn evaluate_item_with<R: Runner>(
    runner: &R,
    r: ItemEvalRequest,
    order: &[Provider],
) -> Result<(ItemVerdict, Provider, Vec<Skip>), CoachError> {
    let accept = |text: &str| parse_verdict(text).map(|v| sanitize_verdict(v, &r.allowed_orbs));
    ask_chain(runner, &Ask::item(&r), QUICK, order, |_| {}, accept).await
}

async fn chat_with<R: Runner>(
    runner: &R,
    r: ChatRequest,
    order: &[Provider],
    on: impl FnMut(ChatDelta<'_>) + Send,
) -> Result<ChatAnswer, CoachError> {
    let (text, p, skips) = ask_chain(runner, &Ask::chat(&r), CHAT, order, on, |t| Ok(t.trim().to_string())).await?;
    Ok(ChatAnswer { sources: sources_in(&text), text, model: p.label(), provider: p, skips })
}

/// Item evaluation (spec 6.6 #5), with any orb not on the list turned into "없음".
pub async fn evaluate_item(
    r: ItemEvalRequest,
    order: &[Provider],
) -> Result<(ItemVerdict, Provider, Vec<Skip>), CoachError> {
    evaluate_item_with(&Cli, r, order).await
}

/// A sentence or two for the repeated-death card (spec 6.5).
pub async fn death_advice(r: TextRequest, order: &[Provider]) -> Result<(String, Vec<Skip>), CoachError> {
    ask_chain(&Cli, &Ask::text(&r), QUICK, order, |_| {}, |t| Ok(t.trim().to_string())).await.map(|(t, _, s)| (t, s))
}

/// A chat answer (spec 6.7). Text arrives through `on` as it comes.
pub async fn chat(
    r: ChatRequest,
    order: &[Provider],
    on: impl FnMut(ChatDelta<'_>) + Send,
) -> Result<ChatAnswer, CoachError> {
    chat_with(&Cli, r, order, on).await
}

/// Helpers the tests of several modules share.
#[cfg(test)]
pub(crate) mod test_util {
    use std::path::{Path, PathBuf};

    /// Node, when installed: the tests stand in for the AI tools with small node scripts.
    pub fn node() -> Option<PathBuf> {
        std::env::var_os("PATH")?.to_str()?.split(';').map(|d| Path::new(d).join("node.exe")).find(|p| p.is_file())
    }

    pub fn block_on<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
    }
}

#[cfg(test)]
mod tests {
    use super::test_util::{block_on, node};
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    fn ask(web_search: bool) -> Ask {
        Ask { system: "규칙".into(), prompt: "질문".into(), web_search }
    }

    #[test]
    fn claude_runs_opus_high_with_search_only_in_chat() {
        let quick = args(Provider::Claude, &ask(false), Path::new("x"), QUICK);
        let pair = |a: &[String], flag: &str| a.iter().position(|s| s == flag).map(|i| a[i + 1].clone());
        assert_eq!(pair(&quick, "--model").as_deref(), Some("claude-opus-5-5"));
        assert_eq!(pair(&quick, "--effort").as_deref(), Some("high"));
        assert_eq!(pair(&quick, "--tools").as_deref(), Some(""));
        assert_eq!(pair(&quick, "--system-prompt").as_deref(), Some("규칙"));
        assert_eq!(pair(&quick, "--setting-sources").as_deref(), Some(""));
        let chat = args(Provider::Claude, &ask(true), Path::new("x"), CHAT);
        assert_eq!(pair(&chat, "--tools").as_deref(), Some("WebSearch,WebFetch"));
        let allowed = pair(&chat, "--allowedTools").unwrap();
        assert!(allowed.starts_with("WebSearch,") && allowed.contains("WebFetch(domain:poe2db.tw)"));
        assert!(!allowed.contains("Bash") && !allowed.contains("WebFetch,"));
        assert_eq!(stdin_text(Provider::Claude, &ask(false)), "질문");
    }

    #[test]
    fn codex_runs_astra_high_read_only_and_searches_only_in_chat() {
        let quick = args(Provider::Codex, &ask(false), Path::new("D:/w"), QUICK);
        assert_eq!(quick[..5], ["exec", "-m", "gpt-6.3-astra", "-c", "model_reasoning_effort=high"]);
        assert!(quick.windows(2).any(|w| w == ["--sandbox", "read-only"]));
        assert!(quick.windows(2).any(|w| w == ["-C", "D:/w"]));
        assert_eq!(quick.last().map(String::as_str), Some("-"));
        assert!(!quick.contains(&"--search".to_string()));
        let chat = args(Provider::Codex, &ask(true), Path::new("D:/w"), CHAT);
        assert_eq!(chat[..2], ["--search", "exec"]);
        assert_eq!(stdin_text(Provider::Codex, &ask(false)), "규칙\n\n질문");
    }

    #[test]
    fn agy_runs_gemini_neon_high_in_a_sandbox() {
        let a = args(Provider::Agy, &ask(false), Path::new("x"), QUICK);
        assert!(a.windows(2).any(|w| w == ["--model", "gemini-4-neon-high"]));
        assert!(a.windows(2).any(|w| w == ["--effort", "high"]));
        assert!(a.windows(2).any(|w| w == ["--print-timeout", "60s"]));
        assert!(a.contains(&"--sandbox".to_string()) && !a.iter().any(|s| s.contains("dangerously")));
        // agy reads its question only from the command line.
        assert_eq!(a.last().map(String::as_str), Some("--print=규칙\n\n질문"));
        assert_eq!(stdin_text(Provider::Agy, &ask(false)), "");
    }

    #[test]
    fn a_question_too_long_for_the_command_line_is_not_given_to_agy() {
        let long = Ask { system: "규칙".into(), prompt: "가".repeat(40_000), web_search: false };
        assert!(fits_command_line(Provider::Agy, &ask(false)));
        assert!(!fits_command_line(Provider::Agy, &long));
        assert!(fits_command_line(Provider::Claude, &long), "Claude reads the question from stdin");
    }

    // Lines as each tool wrote them (trimmed), for "OK라고만 답해".
    const CLAUDE_DELTA: &str = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"OK"}}}"#;
    const CLAUDE_RESULT: &str = r#"{"type":"result","subtype":"success","is_error":false,"result":"OK","stop_reason":"end_turn"}"#;
    const CLAUDE_LOGGED_OUT: &str = r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}"#;
    const CODEX_WARNING: &str = r#"{"type":"item.completed","item":{"id":"item_0","type":"error","message":"Codex is ignoring 1 unrecognized configuration setting.","severity":"warning"}}"#;
    const CODEX_MESSAGE: &str = r#"{"type":"item.completed","item":{"id":"item_2","type":"agent_message","text":"OK","phase":"final_answer"}}"#;
    const CODEX_DONE: &str = r#"{"type":"turn.completed","usage":{"input_tokens":20464,"output_tokens":5}}"#;
    const CODEX_FAILED: &str = r#"{"type":"turn.failed","error":{"message":"You've hit your usage limit."}}"#;
    const AGY_DELTA: &str = r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"agent_response","text_delta":"O"}}"#;
    const AGY_RESULT: &str = r#"{"event":"result","result":{"status":"SUCCESS","response":"OK\n","num_turns":1}}"#;

    #[test]
    fn reads_each_tools_output() {
        assert_eq!(read_line(Provider::Claude, CLAUDE_DELTA), Some(Piece::Delta("OK".into())));
        assert_eq!(read_line(Provider::Claude, CLAUDE_RESULT), Some(Piece::Answer("OK".into())));
        assert_eq!(
            read_line(Provider::Claude, CLAUDE_LOGGED_OUT),
            Some(Piece::Failed("Not logged in · Please run /login".into()))
        );
        assert_eq!(read_line(Provider::Claude, r#"{"type":"system","subtype":"init"}"#), None);
        assert_eq!(read_line(Provider::Codex, CODEX_WARNING), None);
        assert_eq!(read_line(Provider::Codex, CODEX_MESSAGE), Some(Piece::Message("OK".into())));
        assert_eq!(read_line(Provider::Codex, CODEX_DONE), Some(Piece::Done));
        assert_eq!(read_line(Provider::Codex, CODEX_FAILED), Some(Piece::Failed("You've hit your usage limit.".into())));
        assert_eq!(read_line(Provider::Agy, AGY_DELTA), Some(Piece::Delta("O".into())));
        assert_eq!(read_line(Provider::Agy, AGY_RESULT), Some(Piece::Answer("OK\n".into())));
        assert_eq!(read_line(Provider::Agy, "not json"), None);
    }

    #[test]
    fn chat_prompt_carries_earlier_turns_then_the_question() {
        let r = ChatRequest {
            system: "규칙".into(),
            build_context: "빌드".into(),
            history: "[앞선 대화]\n플레이어: 첫 질문\n코치(Claude Opus 5.5): 첫 답".into(),
            question: "[현재 상황]\n새 질문".into(),
        };
        let a = Ask::chat(&r);
        assert!(a.web_search);
        assert_eq!(a.prompt, "빌드\n[앞선 대화]\n플레이어: 첫 질문\n코치(Claude Opus 5.5): 첫 답\n[현재 상황]\n새 질문");
        let alone = Ask::chat(&ChatRequest { history: String::new(), ..r });
        assert_eq!(alone.prompt, "빌드\n[현재 상황]\n새 질문");
    }

    #[test]
    fn sources_are_the_poe2_addresses_in_the_answer() {
        let text = "자르카는 내려찍기를 써요.\n출처:\n- https://poe2db.tw/kr/Zarokh.\n- (https://www.poe2wiki.net/wiki/Zarokh)\n- https://evil.example/x\n- https://poe2db.tw/kr/Zarokh";
        let s = sources_in(text);
        assert_eq!(
            s.iter().map(|s| s.url.as_str()).collect::<Vec<_>>(),
            ["https://poe2db.tw/kr/Zarokh", "https://www.poe2wiki.net/wiki/Zarokh"]
        );
        assert_eq!(s[0].title, "poe2db.tw/kr/Zarokh");
    }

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

    /// Plays each tool from a script: the text it streams, then its answer or failure.
    struct Script {
        found: Vec<Provider>,
        plays: HashMap<Provider, (Vec<&'static str>, Result<&'static str, &'static str>)>,
        ran: Mutex<Vec<Provider>>,
    }

    impl Script {
        fn new(found: &[Provider]) -> Self {
            Script { found: found.to_vec(), plays: HashMap::new(), ran: Mutex::new(vec![]) }
        }
        fn play(mut self, p: Provider, text: &[&'static str], end: Result<&'static str, &'static str>) -> Self {
            self.plays.insert(p, (text.to_vec(), end));
            self
        }
    }

    impl Runner for Script {
        fn find(&self, p: Provider) -> Option<PathBuf> {
            self.found.contains(&p).then(|| PathBuf::from(p.exe()))
        }
        async fn run<F: FnMut(&str) + Send>(
            &self,
            p: Provider,
            _: &Path,
            _: &Ask,
            _: Limits,
            mut on_text: F,
        ) -> Result<String, String> {
            self.ran.lock().unwrap().push(p);
            let (text, end) = self.plays.get(&p).cloned().unwrap_or((vec![], Err("대본 없음")));
            for t in text {
                on_text(t);
            }
            end.map(str::to_string).map_err(str::to_string)
        }
    }

    fn chat_request() -> ChatRequest {
        ChatRequest {
            system: "규칙".into(),
            build_context: "빌드".into(),
            history: String::new(),
            question: "질문".into(),
        }
    }

    use crate::accounts::Reason;

    fn used_up() -> Reason {
        Reason::UsedUp { window: "5시간".into(), resets_at: Some(1_797_754_200) }
    }

    fn skip(p: Provider, reason: Reason) -> Skip {
        Skip::new(p, reason)
    }

    #[test]
    fn api_key_variables_are_removed_for_every_tool() {
        let cmd = tool_command(Path::new("x.exe"), &[], Path::new("."));
        let envs: Vec<_> = cmd.as_std().get_envs().map(|(k, v)| (k.to_string_lossy().into_owned(), v.is_none())).collect();
        for key in BLOCKED_ENV {
            assert!(envs.contains(&(key.to_string(), true)), "{key} is not removed");
        }
        assert!(!envs.iter().any(|(k, _)| k == "CLAUDE_CODE_OAUTH_TOKEN"), "the sign-in token must stay");
    }

    #[test]
    fn auto_skips_signed_out_and_used_up() {
        let unavailable = |p| match p {
            Provider::Claude => Some(used_up()),
            Provider::Agy => Some(Reason::SignedOut),
            Provider::Codex => None,
        };
        assert_eq!(
            order(None, unavailable),
            (vec![Provider::Codex], vec![skip(Provider::Claude, used_up()), skip(Provider::Agy, Reason::SignedOut)])
        );
    }

    #[test]
    fn auto_tries_all_when_all_look_unavailable() {
        assert_eq!(order(None, |_| Some(Reason::SignedOut)), (CHAIN.to_vec(), vec![]));
    }

    #[test]
    fn a_chosen_ai_is_never_swapped() {
        let claude_used_up = |p| (p == Provider::Claude).then(used_up);
        assert_eq!(order(Some(Provider::Claude), claude_used_up), (vec![], vec![skip(Provider::Claude, used_up())]));
        assert_eq!(order(Some(Provider::Codex), claude_used_up), (vec![Provider::Codex], vec![]));
    }

    #[test]
    fn retry_goes_to_the_next_usable_ai() {
        let agy_out = |p| (p == Provider::Agy).then_some(Reason::SignedOut);
        assert_eq!(retry_after(Provider::Codex, agy_out), Some(Provider::Claude));
        assert_eq!(retry_after(Provider::Agy, |_| None), Some(Provider::Claude));
        assert_eq!(retry_after(Provider::Claude, |p| (p != Provider::Claude).then_some(Reason::SignedOut)), None);
    }

    #[test]
    fn only_the_ordered_tools_are_asked() {
        let script = Script::new(&CHAIN).play(Provider::Claude, &[], Ok("클로드")).play(Provider::Codex, &[], Ok("코덱스"));
        let (text, p, _) =
            block_on(ask_chain(&script, &ask(false), QUICK, &[Provider::Codex], |_| {}, |t| Ok(t.to_string()))).unwrap();
        assert_eq!((text.as_str(), p), ("코덱스", Provider::Codex));
        assert_eq!(*script.ran.lock().unwrap(), [Provider::Codex]);
    }

    #[test]
    fn the_next_tool_answers_when_one_fails_and_the_screen_starts_over() {
        let script = Script::new(&CHAIN)
            .play(Provider::Claude, &["반쯤 "], Err("Not logged in"))
            .play(Provider::Codex, &["답 ", "끝 https://poe2db.tw/kr/x"], Ok("답 끝 https://poe2db.tw/kr/x"));
        let mut seen = Vec::new();
        let answer = block_on(chat_with(&script, chat_request(), &CHAIN, |d| {
            seen.push(match d {
                ChatDelta::Text(t) => t.to_string(),
                ChatDelta::Restart => "<restart>".into(),
            })
        }))
        .unwrap();
        assert_eq!(seen, ["반쯤 ", "<restart>", "답 ", "끝 https://poe2db.tw/kr/x"]);
        assert_eq!(answer.model, "Codex gpt-6.3-astra");
        assert_eq!(answer.sources.len(), 1);
        assert_eq!(*script.ran.lock().unwrap(), [Provider::Claude, Provider::Codex]);
        assert_eq!(answer.provider, Provider::Codex);
        assert_eq!(answer.skips, [skip(Provider::Claude, Reason::Failed { message: "Not logged in".into() })]);
    }

    #[test]
    fn missing_tools_are_skipped_and_no_tool_is_its_own_error() {
        let script = Script::new(&[Provider::Agy]).play(Provider::Agy, &[], Ok("조언"));
        let (text, p, skips) =
            block_on(ask_chain(&script, &ask(false), QUICK, &CHAIN, |_| {}, |t| Ok(t.to_string()))).unwrap();
        assert_eq!((text.as_str(), p), ("조언", Provider::Agy));
        assert_eq!(skips, [skip(Provider::Claude, Reason::NotInstalled), skip(Provider::Codex, Reason::NotInstalled)]);
        let none = Script::new(&[]);
        let err = block_on(ask_chain(&none, &ask(false), QUICK, &CHAIN, |_| {}, |t| Ok(t.to_string()))).unwrap_err();
        assert_eq!(err, CoachError::NoTool);
        assert!(err.message_ko().contains("Claude Code, Codex, agy"));
    }

    #[test]
    fn all_failing_names_each_tool_and_why() {
        let script = Script::new(&CHAIN)
            .play(Provider::Claude, &[], Err("시간 초과"))
            .play(Provider::Codex, &[], Err("usage limit"))
            .play(Provider::Agy, &[], Err("QUOTA"));
        let err = block_on(ask_chain(&script, &ask(false), QUICK, &CHAIN, |_| {}, |t| Ok(t.to_string()))).unwrap_err();
        let msg = err.message_ko();
        assert!(msg.starts_with("AI가 답하지 못했어요"));
        assert!(msg.contains("Claude: 시간 초과") && msg.contains("Codex: usage limit") && msg.contains("agy: QUOTA"));
    }

    #[test]
    fn an_answer_that_is_not_a_verdict_goes_to_the_next_tool_and_orbs_are_checked() {
        let verdict = r#"{"verdict":"maybe","good_mods":[],"weak_mods":["마나"],"orb":"신성한 오브","orb_reason":"x","summary":"애매해요"}"#;
        let script = Script::new(&CHAIN).play(Provider::Claude, &[], Ok("평가할 수 없어요")).play(
            Provider::Codex,
            &[],
            Ok(verdict),
        );
        let r = ItemEvalRequest {
            system: "규칙".into(),
            build_context: "빌드".into(),
            user: "아이템".into(),
            allowed_orbs: vec!["카오스 오브".into()],
        };
        let (v, p, _) = block_on(evaluate_item_with(&script, r, &CHAIN)).unwrap();
        assert_eq!(p, Provider::Codex);
        assert_eq!(v.orb, "없음", "an orb not on the list is dropped");
    }

    fn node_reads(script: &str, input: &str, limits: Limits) -> Result<String, String> {
        let exe = node().expect("node");
        let args = vec!["-e".to_string(), script.to_string()];
        let mut seen = String::new();
        let out = block_on(run_process(
            &exe,
            &args,
            &std::env::temp_dir(),
            input.to_string(),
            limits,
            |l| read_line(Provider::Claude, l),
            |t| seen.push_str(t),
        ));
        out.map(|answer| format!("{seen}|{answer}"))
    }

    #[test]
    fn a_real_program_gets_the_question_on_stdin_and_streams_back() {
        if node().is_none() {
            return;
        }
        let script = r#"let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{
            console.log(JSON.stringify({type:"stream_event",event:{delta:{type:"text_delta",text:"받음:"+s}}}));
            console.log(JSON.stringify({type:"result",subtype:"success",is_error:false,result:"끝"}));})"#;
        let limits = Limits { idle: Duration::from_secs(20), total: Duration::from_secs(20) };
        assert_eq!(node_reads(script, "질문 한글", limits).unwrap(), "받음:질문 한글|끝");
    }

    /// Asks each installed tool for real, with the app's own options. Uses the player's quota:
    /// `cargo test -p poe2-coach real_tools -- --ignored`.
    #[test]
    #[ignore]
    fn real_tools_answer_with_the_apps_options() {
        let ask = Ask { system: "숫자만 답한다.".into(), prompt: "3 더하기 4는?".into(), web_search: true };
        for p in CHAIN {
            let Some(exe) = p.locate() else {
                eprintln!("{}: 없음", p.label());
                continue;
            };
            let answer = block_on(Cli.run(p, &exe, &ask, QUICK, |_| {}));
            eprintln!("{}: {answer:?}", p.label());
            assert!(answer.unwrap().contains('7'), "{}", p.label());
        }
    }

    #[test]
    fn a_silent_program_is_stopped_when_time_runs_out() {
        if node().is_none() {
            return;
        }
        let limits = Limits { idle: Duration::from_millis(1500), total: Duration::from_secs(20) };
        let started = std::time::Instant::now();
        assert_eq!(node_reads("setTimeout(()=>{}, 60000)", "", limits).unwrap_err(), "시간 초과");
        assert!(started.elapsed() < Duration::from_secs(15));
    }
}
