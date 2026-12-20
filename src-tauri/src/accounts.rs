//! What the AI programs say about sign-in and usage (spec 2026-12-20 5.1), read into one shape.
//! Only typed fields are kept: no email, organization or account id ever leaves these readers.

use serde::Serialize;
use serde_json::Value;

/// Whether the program is signed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SignIn {
    Yes,
    No,
    Unknown,
    NotInstalled,
}

/// One usage limit, such as the five-hour one.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageWindow {
    pub label: String,
    pub used_percent: f64,
    /// Unix seconds.
    pub resets_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountStatus {
    pub sign_in: SignIn,
    pub plan: Option<String>,
    pub windows: Vec<UsageWindow>,
    /// Unix seconds.
    pub checked_at: i64,
}

/// Why an AI was not asked, or did not answer.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Reason {
    NotInstalled,
    SignedOut,
    UsedUp { window: String, resets_at: Option<i64> },
    Failed { message: String },
}

fn unix(iso: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(iso).ok().map(|d| d.timestamp())
}

/// `claude auth status --json`: signed in or not, and the plan.
pub fn claude_sign_in(status_json: &str) -> (SignIn, Option<String>) {
    let Ok(v) = serde_json::from_str::<Value>(status_json) else { return (SignIn::Unknown, None) };
    match v["loggedIn"].as_bool() {
        Some(true) => (SignIn::Yes, v["subscriptionType"].as_str().map(str::to_string)),
        Some(false) => (SignIn::No, None),
        None => (SignIn::Unknown, None),
    }
}

/// One stream-json line from Claude: the `get_usage` reply, or `None` for any other line.
pub fn claude_usage(line: &str) -> Option<Vec<UsageWindow>> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v["type"] != "control_response" {
        return None;
    }
    let usage = &v["response"]["response"];
    let available = usage["rate_limits_available"].as_bool()?;
    if !available {
        return Some(Vec::new());
    }
    let limits = &usage["rate_limits"];
    let windows = [("five_hour", tr!("5시간", "5h")), ("seven_day", tr!("7일", "7d")), ("seven_day_opus", tr!("7일 Opus", "7d Opus"))]
        .iter()
        .filter_map(|(key, label)| {
            let w = &limits[*key];
            let used = w["utilization_precise"].as_f64().or_else(|| w["utilization"].as_f64())?;
            Some(UsageWindow { label: label.to_string(), used_percent: used, resets_at: w["resets_at"].as_str().and_then(unix) })
        })
        .collect();
    Some(windows)
}

/// `codex login status`: judged by its wording, since an exit code cannot tell a passing error
/// from being signed out.
pub fn codex_sign_in(stdout: &str) -> SignIn {
    let out = stdout.trim_start();
    if out.starts_with("Logged in") {
        SignIn::Yes
    } else if out.starts_with("Not logged in") {
        SignIn::No
    } else {
        SignIn::Unknown
    }
}

/// The `result` of Codex's `account/rateLimits/read`: the plan and the limits.
pub fn codex_usage(result: &Value) -> (Option<String>, Vec<UsageWindow>) {
    let limits = &result["rateLimits"];
    let plan = limits["planType"].as_str().map(str::to_string);
    let windows = ["primary", "secondary"]
        .iter()
        .filter_map(|key| {
            let w = &limits[*key];
            Some(UsageWindow {
                label: window_label(w["windowDurationMins"].as_u64()?),
                used_percent: w["usedPercent"].as_f64()?,
                resets_at: w["resetsAt"].as_i64(),
            })
        })
        .collect();
    (plan, windows)
}

/// `agy login --status`: 0 signed in, 1 not (agy's help), anything else unknown.
pub fn agy_sign_in(exit_code: Option<i32>) -> SignIn {
    match exit_code {
        Some(0) => SignIn::Yes,
        Some(1) => SignIn::No,
        _ => SignIn::Unknown,
    }
}

/// `agy usage --json`: the limits of the Gemini groups only, since the app asks only Gemini.
pub fn agy_usage(stdout: &str) -> Option<Vec<UsageWindow>> {
    let v: Value = serde_json::from_str(stdout).ok()?;
    let groups = v["command"]["data"]["groups"].as_array()?;
    let windows = groups
        .iter()
        .filter(|g| g["name"].as_str().is_some_and(|n| n.contains("Gemini")))
        .flat_map(|g| g["buckets"].as_array().into_iter().flatten())
        .filter_map(|b| {
            let label = match b["window"].as_str()? {
                "5h" => tr!("5시간", "5h").to_string(),
                "weekly" => tr!("주간", "Weekly").to_string(),
                other => other.to_string(),
            };
            Some(UsageWindow {
                label,
                used_percent: (1.0 - b["remaining_fraction"].as_f64()?) * 100.0,
                resets_at: b["reset_time"].as_str().and_then(unix),
            })
        })
        .collect();
    Some(windows)
}

/// A limit's name from its length, such as "5시간" or "주간".
fn window_label(minutes: u64) -> String {
    match minutes {
        300 => tr!("5시간", "5h").into(),
        10080 => tr!("주간", "Weekly").into(),
        m if m % 1440 == 0 => tr_format!("{}일", "{}d", m / 1440),
        m => tr_format!("{}시간", "{}h", m / 60),
    }
}

/// Why the AI should not be asked now, if it should not: signed out, not installed, or a limit used
/// up that has not reset yet. An unknown state is worth a try.
pub fn unavailable(s: &AccountStatus, now: i64) -> Option<Reason> {
    match s.sign_in {
        SignIn::NotInstalled => return Some(Reason::NotInstalled),
        SignIn::No => return Some(Reason::SignedOut),
        SignIn::Yes | SignIn::Unknown => {}
    }
    s.windows
        .iter()
        .find(|w| w.used_percent >= 100.0 && w.resets_at.is_none_or(|t| t > now))
        .map(|w| Reason::UsedUp { window: w.label.clone(), resets_at: w.resets_at })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLAUDE_STATUS: &str = r#"{ "loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "subscriptionType": "max" }"#;
    const CLAUDE_USAGE: &str = r#"{"type":"control_response","response":{"request_id":"u1","subtype":"success","response":{"subscription_type":"max","rate_limits_available":true,"rate_limits":{"five_hour":{"utilization":23,"utilization_precise":23,"resets_at":"2026-12-20T08:10:00+00:00","locked_reason":null},"seven_day":{"utilization":60,"utilization_precise":59.6,"resets_at":"2026-12-22T18:00:00+00:00","locked_reason":null},"seven_day_opus":null,"seven_day_sonnet":null}}}}"#;
    const CODEX_RESULT: &str = r#"{"rateLimits":{"limitId":"codex","primary":{"usedPercent":1,"windowDurationMins":10080,"resetsAt":1798330169},"secondary":null,"credits":{"hasCredits":true,"unlimited":false,"balance":"100.0"},"planType":"prolite","rateLimitReachedType":null}}"#;
    const AGY_USAGE: &str = r#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[{"name":"Gemini Models","buckets":[{"id":"gemini-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.5367,"reset_time":"2026-12-22T01:09:56Z"},{"id":"gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":0.9189,"reset_time":"2026-12-20T08:18:37Z"}]},{"name":"Claude and GPT models","buckets":[{"id":"3p-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":1}]}]}}}"#;

    fn w(label: &str, used: f64, resets_at: Option<i64>) -> UsageWindow {
        UsageWindow { label: label.into(), used_percent: used, resets_at }
    }

    #[test]
    fn claude_status_reads_sign_in_and_plan() {
        assert_eq!(claude_sign_in(CLAUDE_STATUS), (SignIn::Yes, Some("max".into())));
        assert_eq!(claude_sign_in(r#"{"loggedIn":false}"#), (SignIn::No, None));
        assert_eq!(claude_sign_in("oops"), (SignIn::Unknown, None));
    }

    #[test]
    fn claude_usage_reads_five_hour_seven_day_and_opus() {
        assert_eq!(
            claude_usage(CLAUDE_USAGE),
            Some(vec![w("5시간", 23.0, Some(1797754200)), w("7일", 59.6, Some(1797962400))])
        );
        let with_opus = CLAUDE_USAGE.replace(
            r#""seven_day_opus":null"#,
            r#""seven_day_opus":{"utilization":10,"resets_at":"2026-12-22T18:00:00+00:00"}"#,
        );
        assert_eq!(claude_usage(&with_opus).unwrap()[2], w("7일 Opus", 10.0, Some(1797962400)));
        let unavailable = CLAUDE_USAGE.replace(r#""rate_limits_available":true"#, r#""rate_limits_available":false"#);
        assert_eq!(claude_usage(&unavailable), Some(vec![]));
        let init = r#"{"type":"control_response","response":{"request_id":"i1","subtype":"success","response":{}}}"#;
        assert_eq!(claude_usage(init), None);
    }

    #[test]
    fn codex_sign_in_reads_the_wording() {
        assert_eq!(codex_sign_in("Logged in using ChatGPT\n"), SignIn::Yes);
        assert_eq!(codex_sign_in("Not logged in\n"), SignIn::No);
        assert_eq!(codex_sign_in(""), SignIn::Unknown);
        assert_eq!(codex_sign_in("error: x"), SignIn::Unknown);
    }

    #[test]
    fn codex_usage_reads_primary_secondary_and_plan() {
        let result: Value = serde_json::from_str(CODEX_RESULT).unwrap();
        assert_eq!(codex_usage(&result), (Some("prolite".into()), vec![w("주간", 1.0, Some(1798330169))]));
        let both: Value = serde_json::from_str(&CODEX_RESULT.replace(
            r#""secondary":null"#,
            r#""secondary":{"usedPercent":40,"windowDurationMins":300,"resetsAt":1798300000}"#,
        ))
        .unwrap();
        assert_eq!(codex_usage(&both).1[1], w("5시간", 40.0, Some(1798300000)));
        assert_eq!(codex_usage(&serde_json::json!({ "rateLimits": null })), (None, vec![]));
    }

    #[test]
    fn window_labels() {
        assert_eq!(window_label(300), "5시간");
        assert_eq!(window_label(10080), "주간");
        assert_eq!(window_label(1440), "1일");
        assert_eq!(window_label(120), "2시간");
    }

    #[test]
    fn agy_sign_in_reads_exit_codes() {
        assert_eq!(agy_sign_in(Some(0)), SignIn::Yes);
        assert_eq!(agy_sign_in(Some(1)), SignIn::No);
        assert_eq!(agy_sign_in(Some(2)), SignIn::Unknown);
        assert_eq!(agy_sign_in(None), SignIn::Unknown);
    }

    #[test]
    fn agy_usage_reads_only_gemini_groups() {
        let ws = agy_usage(AGY_USAGE).unwrap();
        assert_eq!(ws.len(), 2);
        assert_eq!((ws[0].label.as_str(), ws[0].resets_at), ("주간", Some(1797901796)));
        assert!((ws[0].used_percent - 46.33).abs() < 0.01);
        assert_eq!((ws[1].label.as_str(), ws[1].resets_at), ("5시간", Some(1797754717)));
        assert!((ws[1].used_percent - 8.11).abs() < 0.01);
        assert_eq!(agy_usage("oops"), None);
    }

    #[test]
    fn used_up_until_it_resets() {
        let now = 1_000;
        let status = |sign_in, windows| AccountStatus { sign_in, plan: None, windows, checked_at: now };
        let used_up = |resets_at| status(SignIn::Yes, vec![w("5시간", 100.0, resets_at)]);
        assert_eq!(
            unavailable(&used_up(Some(now + 60)), now),
            Some(Reason::UsedUp { window: "5시간".into(), resets_at: Some(now + 60) })
        );
        assert_eq!(unavailable(&used_up(Some(now - 1)), now), None);
        assert_eq!(unavailable(&status(SignIn::Yes, vec![w("5시간", 99.5, Some(now + 60))]), now), None);
        assert_eq!(unavailable(&used_up(None), now), Some(Reason::UsedUp { window: "5시간".into(), resets_at: None }));
        assert_eq!(unavailable(&status(SignIn::No, vec![]), now), Some(Reason::SignedOut));
        assert_eq!(unavailable(&status(SignIn::NotInstalled, vec![]), now), Some(Reason::NotInstalled));
        assert_eq!(unavailable(&status(SignIn::Unknown, vec![]), now), None);
    }

    #[test]
    fn read_status_carries_no_personal_values() {
        let raw = CLAUDE_STATUS.replace(r#""loggedIn": true"#, r#""loggedIn": true, "email":"a@b.c", "orgName":"Org""#);
        let (sign_in, plan) = claude_sign_in(&raw);
        let windows = claude_usage(CLAUDE_USAGE).unwrap();
        let json = serde_json::to_string(&AccountStatus { sign_in, plan, windows, checked_at: 0 }).unwrap();
        assert!(!json.contains('@') && !json.contains("Org"), "{json}");
    }
}
