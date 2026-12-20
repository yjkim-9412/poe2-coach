//! Sign-in and usage of the three AIs, read with their own commands (spec 2026-12-20 5.1, 5.2): no
//! question is sent, so checking costs no usage. The results stay in memory; the sign-in windows
//! are the tools' own, and the app never reads them.

use crate::accounts::{self, AccountStatus, Reason, SignIn, UsageWindow};
use crate::ai::{self, Provider, CHAIN};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

/// How long one status command may take.
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
/// Seconds after which a state is checked again when a screen asks for it.
pub const STALE_AFTER: i64 = 120;

/// The latest state of each AI, the checks running now and the sign-in windows open now.
#[derive(Default)]
pub struct Accounts {
    statuses: Mutex<HashMap<Provider, AccountStatus>>,
    checking: Mutex<HashSet<Provider>>,
    signing_in: Mutex<HashSet<Provider>>,
}

impl Accounts {
    /// Marks a check of `p` as running; false when one already is.
    pub fn begin(&self, p: Provider) -> bool {
        self.checking.lock().unwrap().insert(p)
    }

    pub fn finish(&self, p: Provider, s: AccountStatus) {
        self.statuses.lock().unwrap().insert(p, s);
        self.checking.lock().unwrap().remove(&p);
    }

    /// Why `p` should not be asked now, if it should not. Without a record yet, only a missing
    /// program counts.
    pub fn unavailable(&self, p: Provider, now: i64) -> Option<Reason> {
        match self.statuses.lock().unwrap().get(&p) {
            Some(s) => accounts::unavailable(s, now),
            None => p.locate().is_none().then_some(Reason::NotInstalled),
        }
    }

    pub fn stale(&self, p: Provider, now: i64) -> bool {
        self.statuses.lock().unwrap().get(&p).is_none_or(|s| now - s.checked_at > STALE_AFTER)
    }

    fn views(&self) -> Vec<AccountView> {
        let statuses = self.statuses.lock().unwrap();
        let checking = self.checking.lock().unwrap();
        CHAIN
            .iter()
            .map(|&p| AccountView {
                provider: p,
                label: p.label(),
                status: statuses.get(&p).cloned(),
                checking: checking.contains(&p),
            })
            .collect()
    }
}

/// One AI as the screens show it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub provider: Provider,
    pub label: &'static str,
    pub status: Option<AccountStatus>,
    pub checking: bool,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// The AIs to ask on auto, best first, leaving out the ones known to be unusable.
pub fn auto_order(app: &AppHandle) -> Vec<Provider> {
    let accounts = app.state::<Accounts>();
    let now = now();
    ai::order(None, |p| accounts.unavailable(p, now)).0
}

/// Checks `which` again in the background, each at most once at a time. The screens hear of each
/// result as "ai-accounts".
pub fn refresh(app: &AppHandle, which: &[Provider]) {
    let accounts = app.state::<Accounts>();
    let started: Vec<Provider> = which.iter().copied().filter(|p| accounts.begin(*p)).collect();
    if started.is_empty() {
        return;
    }
    let _ = app.emit_to("companion", "ai-accounts", accounts.views());
    for p in started {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let status = check(p).await;
            let accounts = app.state::<Accounts>();
            accounts.finish(p, status);
            let _ = app.emit_to("companion", "ai-accounts", accounts.views());
        });
    }
}

/// What a status command printed, and how it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusOutput {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Runs a status command to its end, or gives up after `timeout`.
async fn run_status(program: &Path, args: &[String], timeout: Duration) -> Option<StatusOutput> {
    let dir = ai::work_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let mut cmd = ai::tool_command(program, args, &dir);
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().ok()?;
    let pid = child.id();
    let mut stdout = child.stdout.take()?;
    let mut stderr = child.stderr.take()?;
    let run = async {
        let (mut out, mut err) = (String::new(), String::new());
        let _ = tokio::join!(stdout.read_to_string(&mut out), stderr.read_to_string(&mut err));
        let status = child.wait().await.ok()?;
        Some(StatusOutput { code: status.code(), stdout: out, stderr: err })
    };
    let out = tokio::time::timeout(timeout, run).await.ok().flatten();
    if out.is_none() {
        ai::stop_tree(pid).await;
    }
    out
}

/// What to do after a line from a tool that talks JSON lines.
enum Step<T> {
    Wait,
    Send(String),
    Done(T),
}

/// Starts a tool that talks JSON lines on stdin and stdout, sends `opening`, answers its lines with
/// `reply` until that gives a result, then stops the tool. Gives up after `timeout`.
async fn converse<T>(
    program: &Path,
    args: &[String],
    opening: String,
    timeout: Duration,
    mut reply: impl FnMut(&str) -> Step<T>,
) -> Option<T> {
    let dir = ai::work_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let mut cmd = ai::tool_command(program, args, &dir);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = cmd.spawn().ok()?;
    let pid = child.id();
    let mut stdin = child.stdin.take()?;
    let mut lines = BufReader::new(child.stdout.take()?).lines();
    let talk = async {
        stdin.write_all(opening.as_bytes()).await.ok()?;
        while let Some(line) = lines.next_line().await.ok()? {
            match reply(&line) {
                Step::Wait => {}
                Step::Send(text) => stdin.write_all(text.as_bytes()).await.ok()?,
                Step::Done(v) => return Some(v),
            }
        }
        None
    };
    let out = tokio::time::timeout(timeout, talk).await.ok().flatten();
    ai::stop_tree(pid).await;
    let _ = child.kill().await;
    out
}

fn line(v: serde_json::Value) -> String {
    format!("{v}\n")
}

/// Claude's limits through its control channel: initialize, then get_usage. No prompt is sent.
async fn read_claude_usage(program: &Path, args: &[String], timeout: Duration) -> Option<Vec<UsageWindow>> {
    let request = |id: &str, subtype: &str| {
        line(serde_json::json!({ "type": "control_request", "request_id": id, "request": { "subtype": subtype } }))
    };
    let opening = request("i1", "initialize");
    let usage = request("u1", "get_usage");
    converse(program, args, opening, timeout, |l| {
        if let Some(windows) = accounts::claude_usage(l) {
            return Step::Done(windows);
        }
        let v: serde_json::Value = serde_json::from_str(l).unwrap_or_default();
        if v["type"] == "control_response" && v["response"]["request_id"] == "i1" {
            Step::Send(usage.clone())
        } else {
            Step::Wait
        }
    })
    .await
}

/// Codex's plan and limits through its app server: initialize, initialized, then the limits.
async fn read_codex_usage(
    program: &Path,
    args: &[String],
    timeout: Duration,
) -> Option<(Option<String>, Vec<UsageWindow>)> {
    let opening = line(serde_json::json!({
        "id": 1,
        "method": "initialize",
        "params": { "clientInfo": { "name": "poe2_coach", "title": "POE2 AI 코치", "version": env!("CARGO_PKG_VERSION") } }
    }));
    let next = line(serde_json::json!({ "method": "initialized" }))
        + &line(serde_json::json!({ "id": 2, "method": "account/rateLimits/read" }));
    converse(program, args, opening, timeout, |l| {
        let v: serde_json::Value = serde_json::from_str(l).unwrap_or_default();
        match v["id"].as_i64() {
            Some(1) => Step::Send(next.clone()),
            Some(2) if v["result"].is_object() => Step::Done(accounts::codex_usage(&v["result"])),
            Some(2) => Step::Done((None, Vec::new())),
            _ => Step::Wait,
        }
    })
    .await
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// One AI's state now. Sign-in comes first; usage is read only when signed in.
async fn check(p: Provider) -> AccountStatus {
    let mut status = AccountStatus { sign_in: SignIn::NotInstalled, plan: None, windows: Vec::new(), checked_at: now() };
    let Some(exe) = p.locate() else { return status };
    status.sign_in = SignIn::Unknown;
    match p {
        Provider::Claude => {
            if let Some(out) = run_status(&exe, &strings(&["auth", "status", "--json"]), CHECK_TIMEOUT).await {
                (status.sign_in, status.plan) = accounts::claude_sign_in(&out.stdout);
            }
            if status.sign_in == SignIn::Yes {
                let args = strings(&[
                    "-p",
                    "--input-format",
                    "stream-json",
                    "--output-format",
                    "stream-json",
                    "--verbose",
                    "--setting-sources",
                    "",
                    "--tools",
                    "",
                    "--strict-mcp-config",
                    "--no-session-persistence",
                ]);
                status.windows = read_claude_usage(&exe, &args, CHECK_TIMEOUT).await.unwrap_or_default();
            }
        }
        Provider::Codex => {
            if let Some(out) = run_status(&exe, &strings(&["login", "status"]), CHECK_TIMEOUT).await {
                let said = if out.stdout.trim().is_empty() { &out.stderr } else { &out.stdout };
                status.sign_in = accounts::codex_sign_in(said);
            }
            if status.sign_in == SignIn::Yes {
                if let Some((plan, windows)) = read_codex_usage(&exe, &strings(&["app-server"]), CHECK_TIMEOUT).await {
                    (status.plan, status.windows) = (plan, windows);
                }
            }
        }
        Provider::Agy => {
            if let Some(out) = run_status(&exe, &strings(&["login", "--status"]), CHECK_TIMEOUT).await {
                status.sign_in = accounts::agy_sign_in(out.code);
            }
            if status.sign_in != SignIn::No {
                if let Some(out) = run_status(&exe, &strings(&["usage", "--json"]), CHECK_TIMEOUT).await {
                    match accounts::agy_usage(&out.stdout) {
                        Some(windows) => status.windows = windows,
                        None if format!("{}{}", out.stdout, out.stderr).to_lowercase().contains("please sign in") => {
                            status.sign_in = SignIn::No
                        }
                        None => {}
                    }
                }
            }
        }
    }
    status.checked_at = now();
    status
}

/// The states the screens show. Checks the ones asked for, or any older than two minutes.
#[tauri::command]
pub fn ai_accounts(app: AppHandle, refresh: bool) -> Vec<AccountView> {
    let accounts = app.state::<Accounts>();
    let now = now();
    let due: Vec<Provider> = CHAIN.iter().copied().filter(|p| refresh || accounts.stale(*p, now)).collect();
    self::refresh(&app, &due);
    accounts.views()
}

fn login_args(p: Provider) -> &'static str {
    match p {
        Provider::Claude => "auth login --claudeai",
        Provider::Codex | Provider::Agy => "login",
    }
}

/// Opens the tool's own sign-in in a console window of its own. The app does not read the window;
/// when it closes, the AI is checked again.
#[tauri::command]
pub fn ai_login(app: AppHandle, provider: Provider) -> Result<(), String> {
    let exe = provider.locate().ok_or_else(|| format!("{}이(가) 설치되어 있지 않아요.", provider.label()))?;
    let accounts = app.state::<Accounts>();
    if !accounts.signing_in.lock().unwrap().insert(provider) {
        return Err("이미 로그인 창이 열려 있어요.".into());
    }
    let dir = ai::work_dir();
    let _ = std::fs::create_dir_all(&dir);
    // `start` gives the tool a console window of its own; `/wait` lets the app know when it closes.
    let mut cmd = std::process::Command::new("cmd.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.raw_arg(format!("/c start \"\" /wait \"{}\" {}", exe.display(), login_args(provider)));
        cmd.creation_flags(ai::CREATE_NO_WINDOW);
    }
    cmd.current_dir(&dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    ai::without_api_keys(&mut cmd);
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            accounts.signing_in.lock().unwrap().remove(&provider);
            return Err(format!("로그인 창을 열지 못했어요: {e}"));
        }
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _ = child.wait();
        app.state::<Accounts>().signing_in.lock().unwrap().remove(&provider);
        refresh(&app, &[provider]);
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::{AccountStatus, SignIn};
    use crate::ai::Provider;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    fn node() -> Option<PathBuf> {
        std::env::var_os("PATH")?.to_str()?.split(';').map(|d| Path::new(d).join("node.exe")).find(|p| p.is_file())
    }

    fn block_on<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
    }

    fn script(js: &str) -> Vec<String> {
        vec!["-e".into(), js.into()]
    }

    const CLAUDE_USAGE: &str = r#"{"type":"control_response","response":{"request_id":"u1","subtype":"success","response":{"subscription_type":"max","rate_limits_available":true,"rate_limits":{"five_hour":{"utilization":23,"utilization_precise":23,"resets_at":"2026-12-20T08:10:00+00:00"},"seven_day":{"utilization":60,"utilization_precise":59.6,"resets_at":"2026-12-22T18:00:00+00:00"},"seven_day_opus":null}}}}"#;

    #[test]
    fn claude_usage_waits_for_initialize_then_reads_usage() {
        let Some(node) = node() else { return };
        let js = format!(
            r#"let ready=false;require("readline").createInterface({{input:process.stdin}}).on("line",l=>{{const m=JSON.parse(l);
            if(m.request.subtype==="initialize"){{ready=true;console.log(JSON.stringify({{type:"system",subtype:"init"}}));
              console.log(JSON.stringify({{type:"control_response",response:{{request_id:m.request_id,subtype:"success",response:{{}}}}}}));}}
            else if(m.request.subtype==="get_usage"){{if(!ready)process.exit(3);console.log({usage:?});}}}})"#,
            usage = CLAUDE_USAGE
        );
        let windows = block_on(read_claude_usage(&node, &script(&js), Duration::from_secs(20))).unwrap();
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].label, "5시간");
    }

    #[test]
    fn codex_usage_speaks_initialize_then_reads_limits() {
        let Some(node) = node() else { return };
        let js = r#"let step=0;require("readline").createInterface({input:process.stdin}).on("line",l=>{const m=JSON.parse(l);
            if(step===0&&m.method==="initialize"&&m.id===1){step=1;console.log(JSON.stringify({id:1,result:{userAgent:"x"}}));}
            else if(step===1&&m.method==="initialized"){step=2;}
            else if(step===2&&m.method==="account/rateLimits/read"){console.log(JSON.stringify({id:m.id,result:{rateLimits:{primary:{usedPercent:1,windowDurationMins:10080,resetsAt:1798330169},secondary:null,planType:"prolite"}}}));}
            else process.exit(3);})"#;
        let (plan, windows) = block_on(read_codex_usage(&node, &script(js), Duration::from_secs(20))).unwrap();
        assert_eq!(plan.as_deref(), Some("prolite"));
        assert_eq!(windows.len(), 1);
    }

    #[test]
    fn a_check_that_never_answers_gives_up_in_time() {
        let Some(node) = node() else { return };
        let started = Instant::now();
        let silent = script("setTimeout(()=>{}, 60000)");
        assert_eq!(block_on(read_claude_usage(&node, &silent, Duration::from_secs(1))), None);
        assert_eq!(block_on(run_status(&node, &silent, Duration::from_secs(1))), None);
        assert!(started.elapsed() < Duration::from_secs(6), "{:?}", started.elapsed());
    }

    #[test]
    fn a_status_command_gives_its_exit_code_and_output() {
        let Some(node) = node() else { return };
        let out = block_on(run_status(&node, &script("console.log('Not logged in');process.exit(1)"), Duration::from_secs(20)));
        let out = out.unwrap();
        assert_eq!(out.code, Some(1));
        assert!(out.stdout.starts_with("Not logged in"));
    }

    #[test]
    fn a_check_already_running_is_not_started_twice() {
        let accounts = Accounts::default();
        assert!(accounts.begin(Provider::Claude));
        assert!(!accounts.begin(Provider::Claude));
        accounts.finish(Provider::Claude, AccountStatus { sign_in: SignIn::Yes, plan: None, windows: vec![], checked_at: 0 });
        assert!(accounts.begin(Provider::Claude));
    }

    #[test]
    fn unknown_records_count_as_usable() {
        let accounts = Accounts::default();
        accounts.finish(Provider::Codex, AccountStatus { sign_in: SignIn::Unknown, plan: None, windows: vec![], checked_at: 0 });
        assert_eq!(accounts.unavailable(Provider::Codex, 100), None);
        accounts.finish(Provider::Agy, AccountStatus { sign_in: SignIn::No, plan: None, windows: vec![], checked_at: 0 });
        assert_eq!(accounts.unavailable(Provider::Agy, 100), Some(crate::accounts::Reason::SignedOut));
    }

    /// Checks each installed AI for real with its own commands. Sends no question, so it uses no
    /// quota: `cargo test -p poe2-coach real_checks -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_checks_read_each_ai() {
        for p in crate::ai::CHAIN {
            let started = Instant::now();
            let s = block_on(check(p));
            eprintln!("{}: {:?} plan {:?} windows {:?} ({:?})", p.label(), s.sign_in, s.plan, s.windows, started.elapsed());
            if s.sign_in == SignIn::Yes {
                assert!(!s.windows.is_empty(), "{}: signed in but no usage read", p.label());
            }
        }
    }

    #[test]
    fn old_or_missing_records_are_stale() {
        let accounts = Accounts::default();
        assert!(accounts.stale(Provider::Claude, 1_000));
        accounts.finish(Provider::Claude, AccountStatus { sign_in: SignIn::Yes, plan: None, windows: vec![], checked_at: 1_000 });
        assert!(!accounts.stale(Provider::Claude, 1_000 + STALE_AFTER));
        assert!(accounts.stale(Provider::Claude, 1_001 + STALE_AFTER));
    }
}
