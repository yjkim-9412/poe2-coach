//! Following the agent folder's `builds` and the game's log, and delivering the cards log events raise.

use coach_core::Lang;
use crate::account_check;
use crate::commands::{emit_progress, AppState};
use crate::paths;
use crate::store::{self, CardMode};
use coach_core::gamedata::GameData;
use coach_core::log::{parse_line, LogEvent, LogTail, RESTORE_BYTES};
use coach_core::plan::{load_plan, validate, Issue, ResolvedPlan};
use crate::ai;
use coach_core::judge::NO_SHORT_ORB;
use crate::switch::{self, Startup, SwitchWhy};
use coach_core::progress::{nearest_stage, ActKey, AiPart, Card, ItemCard};
use coach_core::prompts::{death_advice_request, Fit, SwapChoice};
#[cfg(test)]
use coach_core::prompts::NO_ORB;
use notify::{RecursiveMode, Watcher};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Wait after a change before reading, so a writer can finish.
const SETTLE: Duration = Duration::from_millis(500);
/// Rescan the builds folder this often even without a change event, in case one is missed.
const RESCAN_EVERY: Duration = Duration::from_secs(30);
const LOG_POLL_EVERY: Duration = Duration::from_millis(250);
/// How often to look again for a log file that is not there yet.
const LOG_SEARCH_EVERY: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildEntry {
    /// File name in `builds`.
    pub file: String,
    pub name: String,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

/// File modification time and size: a changed stamp means the file was written.
type Stamp = (Option<SystemTime>, u64);

struct Loaded {
    stamp: Stamp,
    /// The file did not parse once and is read again at the next scan, in case it was still being
    /// written. A second failure shows its error.
    retry_due: bool,
    /// `None` until the file has been read once with a result to show.
    entry: Option<BuildEntry>,
    resolved: Option<Arc<ResolvedPlan>>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Scan {
    pub changed: bool,
    pub retry: bool,
}

/// The build plans in the agent folder, checked against the game data.
#[derive(Default)]
pub struct Catalog {
    files: BTreeMap<String, Loaded>,
}

impl Catalog {
    pub fn entries(&self) -> Vec<BuildEntry> {
        self.files.values().filter_map(|l| l.entry.clone()).collect()
    }

    pub fn resolved(&self, file: &str) -> Option<Arc<ResolvedPlan>> {
        self.files.get(file)?.resolved.clone()
    }

    /// The build's name as the build list shows it, errors or not.
    pub fn name(&self, file: &str) -> Option<String> {
        Some(self.files.get(file)?.entry.as_ref()?.name.clone())
    }

    /// Reads the plan files that changed since the last scan and forgets deleted ones.
    pub fn scan(&mut self, dir: &Path, data: &GameData) -> Scan {
        let mut out = Scan::default();
        let mut seen = HashSet::new();
        for (file, path) in plan_files(dir) {
            seen.insert(file.clone());
            let meta = std::fs::metadata(&path).ok();
            let stamp = (meta.as_ref().and_then(|m| m.modified().ok()), meta.map_or(0, |m| m.len()));
            let retrying = match self.files.get(&file) {
                Some(l) if l.retry_due => true,
                Some(l) if l.stamp == stamp => continue,
                _ => false,
            };
            let parsed = std::fs::read(&path)
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
                .ok_or_else(|| Issue::new("", tr!("파일을 읽지 못했어요. UTF-8 JSON 파일이어야 해요.", "Could not read file. It must be a valid UTF-8 JSON file.")))
                .and_then(|text| load_plan(&text));
            let loaded = match parsed {
                Ok(plan) => {
                    let (resolved, report) = validate(&plan, data);
                    let entry = BuildEntry { file: file.clone(), name: plan.name, errors: report.errors, warnings: report.warnings };
                    Loaded { stamp, retry_due: false, entry: Some(entry), resolved: resolved.map(Arc::new) }
                }
                Err(_) if !retrying => {
                    out.retry = true;
                    let entry = self.files.remove(&file).and_then(|l| l.entry);
                    self.files.insert(file, Loaded { stamp, retry_due: true, entry, resolved: None });
                    continue;
                }
                Err(e) => {
                    let name = Path::new(&file).file_stem().map_or(file.clone(), |s| s.to_string_lossy().into_owned());
                    let entry = BuildEntry { file: file.clone(), name, errors: vec![e], warnings: Vec::new() };
                    Loaded { stamp, retry_due: false, entry: Some(entry), resolved: None }
                }
            };
            self.files.insert(file, loaded);
            out.changed = true;
        }
        let before = self.files.len();
        self.files.retain(|file, _| seen.contains(file));
        out.changed |= self.files.len() != before;
        out
    }
}


/// `*.json` files in `dir`, by name.
fn plan_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<_> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")))
        .filter_map(|p| Some((p.file_name()?.to_str()?.to_string(), p)))
        .collect();
    files.sort();
    files
}

/// Keeps the catalog in step with the `builds` folder.
pub fn run_builds(app: AppHandle) {
    let state = app.state::<AppState>();
    let Some(dir) = state.builds_dir.clone() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let (tx, rx) = mpsc::channel();
    let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if res.is_ok() {
            let _ = tx.send(());
        }
    })
    .and_then(|mut w| w.watch(&dir, RecursiveMode::NonRecursive).map(|()| w));
    if let Err(e) = &watcher {
        eprintln!("{}", tr_format!("빌드 폴더를 감시하지 못해서 {}초마다 다시 읽어요: {e}", "Could not watch builds folder; rescanning every {}s: {e}", RESCAN_EVERY.as_secs()));
    }
    let data = GameData::bundled();
    let mut due = true;
    loop {
        if !due {
            if let Err(RecvTimeoutError::Disconnected) = rx.recv_timeout(RESCAN_EVERY) {
                std::thread::sleep(RESCAN_EVERY);
            }
        }
        std::thread::sleep(SETTLE);
        while rx.try_recv().is_ok() {}
        let before = state.selected_plan();
        let scan = state.builds.lock().unwrap().scan(&dir, data);
        if before.is_some_and(|(_, p)| !state.selected_plan().is_some_and(|(_, next)| Arc::ptr_eq(&p, &next))) {
            crate::gear::clear_comparison(&app);
        }
        if scan.changed {
            let _ = app.emit("builds-changed", ());
            emit_progress(&app);
        }
        due = scan.retry;
    }
}

/// The log to follow (spec 6.6): the stored one while it exists, else the one next to the running game, which is
/// then saved (the stored path was gone, so nothing the player kept is overwritten), else the newest log in the
/// install folders, which is followed but not saved: the player may only have a drive unplugged.
fn find_log(app: &AppHandle) -> Option<PathBuf> {
    let state = app.state::<AppState>();
    let stored = state.settings.lock().unwrap().log_path.clone();
    let from_window = || {
        let found = paths::log_by_game_window()?;
        let mut settings = state.settings.lock().unwrap();
        settings.log_path = found.clone();
        if let Err(e) = store::save_settings(&state.data_dir, &settings) {
            eprintln!("{}", tr_format!("설정을 저장하지 못했어요: {e}", "Could not save settings: {e}"));
        }
        Some(found)
    };
    paths::pick_log(&stored, from_window, paths::log_in_installs)
}

/// Follows the game log: restores where the player is, then turns new lines into cards. The first restore is the
/// app's start (spec 6.4): it may switch to the character the log played last, or say which one the app started with.
pub fn run_log(app: AppHandle) {
    let state = app.state::<AppState>();
    let mut started = false;
    loop {
        let Some(path) = find_log(&app) else {
            if state.tracking.lock().unwrap().log_path.take().is_some() {
                emit_progress(&app);
            }
            std::thread::sleep(LOG_SEARCH_EVERY);
            continue;
        };
        let mut passives = crate::passives::Tracker::load(&state.data_dir, &path);
        let Ok((mut tail, restored)) = LogTail::resume(&path, RESTORE_BYTES, |line, event| {
            passives.observe(line, event);
        }) else {
            if state.tracking.lock().unwrap().log_path.take().is_some() { emit_progress(&app); }
            std::thread::sleep(LOG_SEARCH_EVERY);
            continue;
        };
        passives.flush(&state.data_dir);
        let start = switch::on_restore(&state, &restored, store::now());
        {
            let mut tracking = state.tracking.lock().unwrap();
            tracking.log_path = Some(path.clone());
            tracking.passives = passives;
        }
        let _ = app.emit("characters-changed", ());
        emit_progress(&app);
        if !std::mem::replace(&mut started, true) {
            // Kept before each event is sent: the companion window may not listen yet, and reads it when it opens.
            match (start.switch_to, start.notice) {
                (Some(id), _) => match switch::switch(&switch::Parts::of(&app), &id, SwitchWhy::Startup, store::now()) {
                    Ok(Some(switched)) => {
                        switch::keep_startup(&state, Startup { notice: None, switched: Some(switched.clone()) });
                        switch::announce(&app, &switched);
                    }
                    Ok(None) => {}
                    Err(e) => eprintln!("{}", tr_format!("지난번에 한 캐릭터로 바꾸지 못했어요: {e}", "Could not restore the last played character: {e}")),
                },
                (None, Some(notice)) => {
                    switch::keep_startup(&state, Startup { notice: Some(notice.clone()), switched: None });
                    let _ = app.emit("startup-notice", notice);
                }
                (None, None) => {}
            }
        }
        loop {
            std::thread::sleep(LOG_POLL_EVERY);
            if switch::flush_due(&state, store::now()) {
                let _ = app.emit("characters-changed", ());
            }
            let other = {
                let settings = state.settings.lock().unwrap();
                (settings.log_path != path).then(|| settings.log_path.clone())
            };
            if other.is_some_and(|stored| stored.is_file()) {
                break; // The player chose another log.
            }
            let Ok(lines) = tail.poll() else { break };
            if tail.truncated() { state.tracking.lock().unwrap().passives.reset_session(); }
            let mut changed = tail.truncated();
            for line in &lines {
                let event = parse_line(line);
                changed |= state.tracking.lock().unwrap().passives.observe(line, event.as_ref());
                if let Some(event) = event.filter(|e| !matches!(e, LogEvent::Passive { .. })) {
                    handle_event(&app, &event);
                }
            }
            if changed {
                state.tracking.lock().unwrap().passives.flush(&state.data_dir);
                emit_progress(&app);
            }
        }
    }
}

fn handle_event(app: &AppHandle, event: &LogEvent) {
    let line = switch::on_line(&switch::Parts::of(app), event, store::now(), &crate::gear::game_running);
    if let Some(switched) = &line.switched {
        switch::announce(app, switched);
    }
    for card in &line.cards {
        deliver(app, &line.dir, card);
    }
    if let Some(nudge) = line.nudge {
        crate::gear::show_nudge(app, nudge);
    }
    if line.roster_changed {
        let _ = app.emit("characters-changed", ());
    }
    emit_progress(app);
}

/// Puts a card on the overlay, or in a Windows notification in toast mode.
pub fn show_card(app: &AppHandle, card: &Card) {
    if matches!(card, Card::LevelUp { .. }) && crate::guide::level_up(app) { return; }
    let mode = app.state::<AppState>().settings.lock().unwrap().card_mode;
    match mode {
        CardMode::Overlay => {
            let _ = app.emit_to("overlay", "card", card);
        }
        CardMode::Toast => toast(app, card),
    }
}

/// Shows a card as a Windows notification.
pub fn toast(app: &AppHandle, card: &Card) {
    let (title, body) = card_text(card);
    let _ = app.notification().builder().title(title).body(body).show();
}

/// Keeps a card in the character's history of today, where the progress tab and the chat's context read it.
pub(crate) fn record_card(dir: &Path, card: &Card) -> std::io::Result<()> {
    store::append_event(dir, &serde_json::json!({ "kind": "card", "card": card }))
}

/// Shows a card and keeps it in `dir`, the folder of the character the log line was applied to.
fn deliver(app: &AppHandle, dir: &Path, card: &Card) {
    show_card(app, card);
    match record_card(dir, card) {
        Ok(()) => {
            let _ = app.emit("history-changed", ());
        }
        Err(e) => eprintln!("{}", tr_format!("이벤트 기록을 저장하지 못했어요: {e}", "Could not save event history: {e}")),
    }
    if let Card::RepeatedDeath { area_id, count, advice: None } = card {
        add_death_advice(app, area_id.clone(), *count);
    }
}

/// Asks the AI for a sentence or two and shows the death card again with them (spec 6.5).
/// Without a build or an answer the card stays as it was.
fn add_death_advice(app: &AppHandle, area_id: String, count: u32) {
    let state = app.state::<AppState>();
    // The build and level of one character, read for its id.
    let origin = state.origin();
    let Some((_, plan)) = origin.plan(&state) else { return };
    let level = origin.progress(&state).level;
    let Some(stage) = nearest_stage(&plan, level) else { return };
    let language = Lang::current();
    let request = death_advice_request(&plan, stage, &area_id, count);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match ai::death_advice(request, &account_check::order(&app, None).0).await {
            Ok((advice, skips)) => {
                account_check::refresh(&app, &ai::failed(&skips));
                if Lang::current() != language { return; }
                show_card(&app, &Card::RepeatedDeath { area_id, count, advice: Some(advice) })
            }
            Err(e) => {
                account_check::refresh(&app, &e.failed());
                eprintln!("{}", tr_format!("사망 조언을 받지 못했어요: {e:?}", "Could not fetch death advice: {e:?}"))
            }
        }
    });
}

pub fn act_label(act: ActKey) -> String {
    match act {
        ActKey::Act(n) => tr_format!("{n}막", "Act {n}"),
        ActKey::Interlude(n) => tr_format!("막간 {n}", "Interlude {n}"),
        ActKey::Endgame => tr!("엔드게임", "Endgame").to_string(),
    }
}

/// Said with an answer saved for the same question (the overlay card says the same).
const REUSED_NOTE: &str = "같은 아이템의 이전 평가 결과예요. AI를 다시 호출하지 않았어요.";

/// A card as a Windows notification: title and body.
pub fn card_text(card: &Card) -> (String, String) {
    let name = |ko: &Option<String>, en: &str| coach_core::Lang::current().display(ko.as_deref(), en).to_string();
    match card {
        Card::LevelUp { level, next_target, gems } => {
            let mut lines = vec![tr!("패시브 포인트 +1", "Passive Point +1").to_string()];
            if let Some(t) = next_target {
                lines.push(tr_format!("다음 목표: {}", "Next Target: {}", name(&t.name_ko, &t.name_en)));
            }
            if !gems.is_empty() {
                let names: Vec<_> = gems.iter().map(|g| name(&g.name_ko, &g.name_en)).collect();
                lines.push(tr_format!("젬: {}", "Gems: {}", names.join(", ")));
            }
            (tr_format!("레벨 {level}", "Level {level}"), lines.join("\n"))
        }
        Card::ActChanged { act, stage_title, tips } => {
            let mut lines: Vec<String> = stage_title.iter().map(|t| tr_format!("현재 단계: {t}", "Current Stage: {t}")).collect();
            lines.extend(tips.iter().cloned());
            lines.push(tr!("저항과 생명력을 점검할 때예요.", "Good time to check your resistances and life.").to_string());
            (tr_format!("{} 시작", "Entered {}", act_label(*act)), lines.join("\n"))
        }
        Card::RepeatedDeath { count, advice, .. } => (
            tr_format!("같은 지역에서 {count}번째 사망", "Death #{count} in Same Area"),
            advice.clone().unwrap_or_else(|| tr!("장비의 저항과 생명력을 점검해 보세요.", "Check your gear's resistances and life.").to_string()),
        ),
        Card::ItemResult(card) => item_text(card),
        Card::NoItem => (
            tr!("복사된 아이템이 없어요", "No Copied Item").to_string(),
            tr!("아이템에 마우스를 올리고 Ctrl+Alt+C를 누른 뒤 평가 키를 눌러 주세요.", "Hover over an item, press Ctrl+Alt+C, then press the Evaluate key.").to_string(),
        ),
        Card::Error { message_ko } => (tr!("코치가 답하지 못했어요", "Coach Couldn't Answer").to_string(), message_ko.clone()),
    }
}

/// An item card as a notification. A detailed card waiting for the AI is not sent as one.
fn item_text(card: &ItemCard) -> (String, String) {
    let app = &card.app;
    if let AiPart::Answered { verdict, .. } = &card.ai {
        if let Some(advice) = &verdict.swap {
            let title = match advice.choice {
                SwapChoice::Equip => tr!("교체 추천", "Equip New"),
                SwapChoice::Keep => tr!("장착 유지", "Keep Equipped"),
                SwapChoice::Check => tr!("판단 보류", "Undecided"),
            };
            return (tr_format!("장비 비교 · {title}", "Gear Compare · {title}"), format!("{}\n{}", advice.reason, verdict.summary));
        }
    }
    let title = match (&app.strong, &card.ai) {
        (Some(_), _) => tr!("★ 강력 추천", "★ Strong Pick").to_string(),
        (None, AiPart::Answered { verdict, .. }) => tr_format!("아이템 평가: {}", "Item Eval: {}", fit_label(verdict.verdict)),
        (None, _) => quick_label(app.fit).to_string(),
    };
    let body = match &card.ai {
        AiPart::Answered { verdict, reused } => {
            let mut body = verdict.summary.clone();
            if !coach_core::prompts::is_no_orb(&verdict.orb) {
                body.push_str(&tr_format!("\n추천 오브: {}", "\nRecommended Orb: {}", verdict.orb));
            }
            if *reused {
                body.push_str(&format!("\n{}", tr!(REUSED_NOTE, "Cached result for this item. AI was not called again.")));
            }
            body
        }
        AiPart::Failed { message_ko } => format!("{}\n{message_ko}", app.line_ko),
        AiPart::Off | AiPart::Waiting => {
            format!("{}\n{}", app.line_ko, app.short_orb.as_ref().map_or(tr!(NO_SHORT_ORB, "No basic orb recommended."), |o| o.line_ko.as_str()))
        }
    };
    (title, body)
}

/// The quick mode's verdict (design 5.2).
pub fn quick_label(fit: Fit) -> &'static str {
    match fit {
        Fit::Fit => tr!("✓ 쓸 만해요", "✓ Usable"),
        Fit::Maybe => tr!("△ 애매해요", "△ Maybe"),
        Fit::Poor => tr!("✕ 패스해요", "✕ Skip"),
    }
}

pub fn fit_label(fit: Fit) -> &'static str {
    match fit {
        Fit::Fit => tr!("맞음", "Good Fit"),
        Fit::Maybe => tr!("애매함", "Maybe"),
        Fit::Poor => tr!("안 맞음", "Poor Fit"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coach_core::plan::ResolvedTarget;

    const EXAMPLE: &str = coach_core::agents::EXAMPLE_PLAN;

    #[test]
    fn log_search_keeps_both_clients_in_locale_order() {
        assert_eq!(paths::log_names(Lang::En), ["Client.txt", "KakaoClient.txt"]);
        assert_eq!(paths::log_names(Lang::Ko), ["KakaoClient.txt", "Client.txt"]);
    }

    #[test]
    fn half_written_file_is_retried_then_shown_as_an_error() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.json"), "{ \"format\":").unwrap();
        let mut c = Catalog::default();
        assert_eq!(c.scan(dir.path(), GameData::bundled()), Scan { changed: false, retry: true });
        assert!(c.entries().is_empty());
        assert_eq!(c.scan(dir.path(), GameData::bundled()), Scan { changed: true, retry: false });
        let entries = c.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "a");
        assert!(!entries[0].errors.is_empty());
        // Nothing changed since: no reread.
        assert_eq!(c.scan(dir.path(), GameData::bundled()), Scan::default());
    }

    #[test]
    fn finished_write_after_a_retry_is_shown() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("chayula.json");
        std::fs::write(&path, &EXAMPLE[..40]).unwrap();
        let mut c = Catalog::default();
        assert!(c.scan(dir.path(), GameData::bundled()).retry);
        std::fs::write(&path, EXAMPLE).unwrap();
        assert!(c.scan(dir.path(), GameData::bundled()).changed);
        let entries = c.entries();
        assert_eq!(entries[0].errors, Vec::new());
        assert!(c.resolved("chayula.json").is_some());
    }

    #[test]
    fn deleted_files_leave_the_list_and_other_files_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.json"), EXAMPLE).unwrap();
        std::fs::write(dir.path().join("notes.txt"), "x").unwrap();
        let mut c = Catalog::default();
        assert!(c.scan(dir.path(), GameData::bundled()).changed);
        assert_eq!(c.entries().len(), 1);
        std::fs::remove_file(dir.path().join("a.json")).unwrap();
        assert!(c.scan(dir.path(), GameData::bundled()).changed);
        assert!(c.entries().is_empty());
    }

    #[test]
    fn level_up_toast_names_the_next_target_in_korean_when_known() {
        let target = ResolvedTarget {
            node_id: "x".into(),
            name_en: "Mystic Stance".into(),
            name_ko: Some("신비한 자세".into()),
            note_ko: None,
        };
        let (title, body) = card_text(&Card::LevelUp { level: 8, next_target: Some(target), gems: Vec::new() });
        assert_eq!(title, "레벨 8");
        assert_eq!(body, "패시브 포인트 +1\n다음 목표: 신비한 자세");
    }

    #[test]
    fn a_reused_answer_says_so_in_its_toast() {
        let verdict: coach_core::prompts::ItemVerdict = serde_json::from_value(serde_json::json!({
            "verdict": "fit", "good_mods": [], "weak_mods": [], "orb": NO_ORB, "orb_reason": "", "summary": "좋아요"
        }))
        .unwrap();
        let card = |ai| {
            Card::ItemResult(Box::new(ItemCard {
                item: coach_core::item::parse_item("Item Class: Rings\nRarity: Normal\nRuby Ring\n").unwrap(),
                stage_title: "1~3막".into(),
                app: coach_core::judge::AppEval {
                    strong: None,
                    fit: Fit::Poor,
                    key_numbers: Vec::new(),
                    line_ko: "이 단계에 필요한 옵션이 없어요.".into(),
                    orb_odds: Vec::new(),
                    high_tier_ko: String::new(),
                    short_orb: None,
                    notes_ko: Vec::new(),
                },
                mods: Vec::new(),
                open_slots: coach_core::item::OpenSlots::default(),
                ai,
            }))
        };
        let answered = |reused| card(AiPart::Answered { verdict: verdict.clone(), reused });
        assert_eq!(card_text(&answered(false)), ("아이템 평가: 맞음".to_string(), "좋아요".to_string()));
        assert_eq!(card_text(&answered(true)).1, format!("좋아요\n{REUSED_NOTE}"));
        let quick = card_text(&card(AiPart::Off));
        assert_eq!(quick, ("✕ 패스해요".to_string(), format!("이 단계에 필요한 옵션이 없어요.\n{NO_SHORT_ORB}")));
    }
}
