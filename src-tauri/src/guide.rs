//! Level-driven guide. Explicit checks update only the coach's build marks.
use coach_core::gem_goals::{board, Board, Goal};
use crate::commands::AppState;
use crate::store::CardMode;
use crate::watch::act_label;
use coach_core::plan::ResolvedPlan;
use coach_core::progress::{current_stage, next_target, ActKey, Marks};
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

const GUIDE_LIFETIME: Duration = Duration::from_secs(10);
const LEVEL_UP_LIFETIME: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Guide {
    title: String,
    now: String,
    next: Option<String>,
    target: Option<String>,
    target_order: Option<usize>,
    pinned: bool,
    key: String,
    level_up: bool,
    remaining_seconds: Option<u64>,
    gems: Option<Board>,
    gem_sync: crate::gem_sync::Status,
    selected: usize,
    undo: Option<String>,
    warning: Option<String>,
    next_key: String,
    done_key: String,
}

fn gem(g: &Goal) -> String {
    let label = |name: &str, level: Option<u8>| match level {
        Some(n) => tr_format!("{name} (젬 Lv.{n}+)", "{name} (Gem Lv.{n}+)"),
        None => name.to_owned(),
    };
    let name = if g.need_skill { label(&g.name, g.uncut_level) } else {
        tr_format!("{} 보조 · {}", "{} Supports · {}", g.name, g.supports.iter().map(|s| label(&s.name, s.uncut_level)).collect::<Vec<_>>().join(" / "))
    };
    format!("{name} · Lv.{}", g.level)
}

fn summary(plan: Option<&ResolvedPlan>, marks: &Marks, level: u8, act: Option<ActKey>) -> Guide {
    let mut guide = Guide {
        title: tr!("육성 가이드", "Leveling Guide").into(),
        now: tr!("코치 창에서 빌드를 골라 주세요.", "Select a build in the Coach window.").into(),
        next: None,
        target: None,
        target_order: None,
        pinned: false,
        key: String::new(),
        level_up: false,
        remaining_seconds: None,
        gems: None, gem_sync: Default::default(), selected: 0, undo: None, warning: None, next_key: String::new(), done_key: String::new(),
    };
    let Some(plan) = plan else {
        if level > 0 { guide.title = tr_format!("Lv.{level} · 육성 가이드", "Lv.{level} · Leveling Guide"); }
        return guide;
    };
    if level == 0 {
        guide.now = tr!("코치 설정에서 캐릭터 레벨을 확인해 주세요.", "Check your character level in Coach Settings.").into();
        return guide;
    }
    guide.title = format!("Lv.{level}{}", act.map(|a| format!(" · {}", act_label(a))).unwrap_or_default());
    let Some(index) = current_stage(plan, level) else {
        guide.now = tr!("이 레벨에 해당하는 빌드 단계가 없어요.", "No build stage matches this level.").into();
        return guide;
    };
    let stage = &plan.stages[index];
    guide.title.push_str(&format!(" · {}", stage.title_ko));
    if let Some(goals) = board(plan, marks, level) {
        guide.now = match goals.now.as_slice() {
            [] => tr!("지금 찍을 젬이 없어요.", "No gems to pick up right now.").to_string(),
            [first] => gem(first),
            [first, rest @ ..] => tr_format!("{} 외 {}개", "{} +{} more", gem(first), rest.len()),
        };
        guide.next = goals.soon.first().or(goals.later.as_ref()).map(gem);
        guide.gems = Some(goals);
    }
    // This is the same function that sets Roadmap.next_target, including the pasted tree.
    if let Some(target) = next_target(plan, level, marks) {
        guide.target = Some(coach_core::Lang::current().display(target.name_ko.as_deref(), &target.name_en).into());
        // Consecutive attribute nodes often share the same label. Match the roadmap's number.
        guide.target_order = plan.stages.iter().flat_map(|s| &s.targets)
            .position(|t| t.node_id == target.node_id).map(|i| i + 1);
    }
    guide
}

#[derive(Default)]
struct Session {
    shown: Option<Guide>,
    character: Option<String>,
    until: Option<Instant>,
    level_banner_until: Option<Instant>,
    plan: Option<(String, Arc<ResolvedPlan>)>,
    cursor: usize,
    /// The gem just marked, with its place in the list.
    undo: Option<(usize, Goal)>,
    warning: Option<String>,
    last_action: Option<Instant>,
    last_alert: Option<(String, Option<String>, u8)>,
}

impl Session {
    fn open_timer(&mut self, now: Instant, level_up: bool, pinned: bool) {
        let deadline = now + if level_up { LEVEL_UP_LIFETIME } else { GUIDE_LIFETIME };
        self.until = (!pinned).then_some(deadline);
        self.level_banner_until = level_up.then_some(deadline);
    }

    fn level_notice(&self, now: Instant) -> bool {
        self.level_banner_until.is_some_and(|end| now < end)
    }

    fn remaining_seconds(&self, now: Instant) -> Option<u64> {
        self.level_banner_until.filter(|end| *end > now).or(self.until).map(|end| {
            let remaining = end.saturating_duration_since(now);
            remaining.as_secs() + u64::from(remaining.subsec_nanos() != 0)
        })
    }

    fn on_action(&mut self, now: Instant) {
        // Navigation must not reset a level-up notice to the manual guide's timeout.
        if self.until.is_some() && !self.level_notice(now) { self.until = Some(now + GUIDE_LIFETIME); }
        self.last_action = Some(now);
    }

    fn expired(&self, now: Instant, in_front: bool, character: &Option<String>) -> bool {
        &self.character != character || self.until.is_some_and(|end| now >= end || !in_front)
    }

    fn clear(&mut self, app: &AppHandle) {
        if self.shown.take().is_some() {
            let _ = app.emit_to("overlay", "guide", ());
        }
        *self = Self { last_alert: self.last_alert.take(), ..Default::default() };
    }

    fn same_build(&self, plan: &Option<(String, Arc<ResolvedPlan>)>) -> bool {
        match (&self.plan, plan) {
            (Some((file, active)), Some((next, plan))) => file == next && Arc::ptr_eq(active, plan),
            (None, None) => true,
            _ => false,
        }
    }

    fn refresh(&mut self, app: &AppHandle, level_up: bool, opening: bool) {
        let state = app.state::<AppState>();
        let settings = state.settings.lock().unwrap().clone();
        let (character, level, act) = {
            let t = state.tracking.lock().unwrap();
            (t.progress.character.clone(), t.progress.level, t.progress.act)
        };
        let plan = state.selected_plan();
        let view = state.marks_view();
        let marks = view.progress.marks;
        let mut card = summary(plan.as_ref().map(|(_, p)| p.as_ref()), &marks, level, act);
        card.gem_sync = view.gem_sync;
        if opening || !self.same_build(&plan) || self.shown.as_ref().and_then(|c| c.gems.as_ref()).is_some_and(|g| g.level != level) {
            self.cursor = 0;
            self.undo = None;
            self.warning = None;
            self.last_action = None;
        }
        self.plan = plan;
        if let Some((file, _)) = &self.plan {
            self.last_alert = Some((file.clone(), character.clone(), level));
        }
        if self.undo.as_ref().is_some_and(|(_, g)| !g.complete(&marks)) { self.undo = None; }
        if let Some(gems) = &card.gems {
            self.cursor = self.cursor.min(gems.now.len().saturating_sub(1));
            card.selected = self.cursor;
        }
        card.undo = self.undo.as_ref().map(|(_, g)| g.gem_name().to_owned());
        card.warning.clone_from(&self.warning);
        card.next_key = settings.hotkey_gem_next.trim().into();
        card.done_key = settings.hotkey_gem_done.trim().into();
        if settings.card_mode == CardMode::Toast {
            if level_up {
                card.title = tr_format!("레벨업 · {}", "Level Up · {}", card.title);
            }
            let mut lines = vec![tr_format!("지금 확인 · {}", "Check Now · {}", card.now)];
            if let Some(gem) = card.next {
                lines.push(tr_format!("다음 젬 · {gem}", "Next Gem · {gem}"));
            }
            if let Some(node) = card.target {
                let order = card.target_order.map(|n| format!("#{n} ")).unwrap_or_default();
                lines.push(tr_format!("패시브 목표 · {order}{node}", "Passive Target · {order}{node}"));
            }
            let _ = app.notification().builder().title(card.title).body(lines.join("\n")).show();
            return;
        }
        let now = Instant::now();
        if opening {
            self.character = character;
            let pin = if level_up { self.shown.as_ref().is_some_and(|g| g.pinned) } else { settings.guide_pinned };
            self.open_timer(now, level_up, pin);
        }
        card.key = settings.hotkey_guide.trim().to_string();
        card.pinned = self.until.is_none();
        card.level_up = self.level_notice(now);
        card.remaining_seconds = self.remaining_seconds(now);
        if self.shown.as_ref() != Some(&card) {
            let _ = app.emit_to("overlay", "guide", &card);
            self.shown = Some(card);
        }
    }
}

#[derive(Default)]
pub struct GuideState(Mutex<Session>);

pub fn close(app: &AppHandle) {
    app.state::<GuideState>().0.lock().unwrap().clear(app);
}

pub fn toggle(app: &AppHandle) {
    let hidden = app.state::<crate::OverlayState>().user_hidden.swap(false, Ordering::Relaxed);
    if hidden {
        let _ = app.emit_to("overlay", "overlay-feedback", ());
    }
    let state = app.state::<GuideState>();
    let mut session = state.0.lock().unwrap();
    if session.shown.is_none() {
        session.refresh(app, false, true);
    } else if !hidden {
        session.clear(app);
    }
}

pub fn level_up(app: &AppHandle) -> bool {
    let settings = app.state::<AppState>().settings.lock().unwrap().clone();
    if !settings.guide_on_level {
        let state = app.state::<AppState>();
        if !settings.gem_alerts || settings.card_mode != CardMode::Overlay { return false; }
        let level = state.tracking.lock().unwrap().progress.level;
        let Some((_, plan)) = state.selected_plan() else { return false; };
        if !board(&plan, &state.selected_marks(), level).is_some_and(|b| b.approaching()) { return false; }
    }
    // Hidden: let the plain level-up card through, so the overlay can count it as missed and show it on return.
    if settings.card_mode == CardMode::Overlay && app.state::<crate::OverlayState>().user_hidden.load(Ordering::Relaxed) {
        return false;
    }
    app.state::<GuideState>().0.lock().unwrap().refresh(app, true, true);
    true
}

pub fn tick(app: &AppHandle, in_front: bool) {
    let state = app.state::<GuideState>();
    let mut session = state.0.lock().unwrap();
    if session.shown.is_none() {
        // Log replay on launch restores the level without a level-up event. Show
        // one nearby milestone on first focus, never on each Alt+Tab or timeout.
        if in_front && !app.state::<crate::OverlayState>().user_hidden.load(Ordering::Relaxed) {
            let app_state = app.state::<AppState>();
            let enabled = {
                let s = app_state.settings.lock().unwrap();
                s.gem_alerts && s.card_mode == CardMode::Overlay
            };
            let file = app_state.slot.lock().unwrap().character.selected_build.clone();
            if !enabled || file.is_none() { return; }
            let (character, level) = {
                let t = app_state.tracking.lock().unwrap();
                (t.progress.character.clone(), t.progress.level)
            };
            if level == 0 { return; }
            let stamp = (file.unwrap(), character, level);
            if session.last_alert.as_ref() == Some(&stamp) { return; }
            let Some((_, plan)) = app_state.selected_plan() else { return; };
            session.last_alert = Some(stamp);
            if board(&plan, &app_state.selected_marks(), level).is_some_and(|b| b.approaching()) {
                session.refresh(app, false, true);
            }
        }
        return;
    }
    let character = app.state::<AppState>().tracking.lock().unwrap().progress.character.clone();
    if session.expired(Instant::now(), in_front, &character) {
        session.clear(app);
    } else if in_front {
        session.refresh(app, false, false);
    }
}

/// Never act on a folded, expired, or hidden card.
pub fn interactive(app: &AppHandle) -> bool {
    if app.state::<crate::OverlayState>().user_hidden.load(Ordering::Relaxed) || crate::hotkeys::item_in_front(app) {
        return false;
    }
    let state = app.state::<GuideState>();
    let session = state.0.lock().unwrap();
    session.shown.as_ref().is_some_and(|g| g.undo.is_some() || g.gems.as_ref().is_some_and(|b| !b.now.is_empty()))
}

/// The gem keys move through or mark the shown gems. On a closed guide either one only opens it,
/// so a key never silently does nothing; on a hidden, folded or plain guide they still do nothing.
pub fn interact(app: &AppHandle, confirm: bool) {
    if !interactive(app) {
        let hidden = app.state::<crate::OverlayState>().user_hidden.load(Ordering::Relaxed);
        if hidden || crate::hotkeys::item_in_front(app) { return; }
        let state = app.state::<GuideState>();
        let mut session = state.0.lock().unwrap();
        if session.shown.is_none() { session.refresh(app, false, true); }
        return;
    }
    let state = app.state::<GuideState>();
    let mut session = state.0.lock().unwrap();
    let app_state = app.state::<AppState>();
    let now = Instant::now();
    let character = app_state.tracking.lock().unwrap().progress.character.clone();
    if session.expired(now, true, &character) || !session.same_build(&app_state.selected_plan()) {
        session.clear(app);
        return;
    }
    if session.last_action.is_some_and(|last| now.duration_since(last) < Duration::from_millis(180)) { return; }
    // The companion or a log event might have changed the list after the user saw it.
    let before = session.shown.as_ref().and_then(|g| g.gems.clone());
    session.refresh(app, false, false);
    let Some(board) = before else { return; };
    if session.shown.as_ref().and_then(|c| c.gems.as_ref()) != Some(&board) { return; }
    session.on_action(now);
    session.warning = None;
    let mut saved = false;
    // The done key always marks the gem on show, so pressing it gem after gem never takes one back.
    // Right after a mark the next key undoes it; otherwise it moves on.
    let undoing = if confirm { None } else { session.undo.clone() };
    let step = undoing.clone().or_else(|| confirm.then(|| board.now.get(session.cursor).cloned().map(|g| (session.cursor, g))).flatten());
    match (step, &session.plan) {
        (Some((at, goal)), Some((file, _))) => {
            let done = undoing.is_none();
            match crate::commands::edit_marks(&app_state, Some(file), |m| goal.mark(m, done)) {
                Ok(()) => {
                    // The next gem moves into the marked one's place; after the last one, back to the first left.
                    session.cursor = if done && at + 1 >= board.now.len() { 0 } else { at };
                    session.undo = done.then_some((at, goal));
                    saved = true;
                },
                Err(_) => session.warning = Some(tr!("저장 실패 · 완료 표시를 바꾸지 않았어요.", "Save failed · Marks were not changed.").into()),
            }
        }
        _ if !confirm => session.cursor = (session.cursor + 1) % board.now.len().max(1),
        _ => {}
    }
    session.refresh(app, false, false);
    drop(session);
    if saved { crate::commands::emit_progress(app); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coach_core::gamedata::GameData;
    use coach_core::plan::{check, ResolvedSkill, ResolvedTarget};
    use coach_core::roadmap::{roadmap, CharacterTree};

    fn plan() -> ResolvedPlan {
        let mut p = check(coach_core::agents::EXAMPLE_PLAN, GameData::bundled()).0.unwrap();
        let skill = |name: &str, from_level| ResolvedSkill {
            game_id: name.into(),
            name_ko: Some(name.into()),
            name_en: String::new(),
            from_level,
            uncut_level: None,
            supports: vec![],
            note_ko: None,
        };
        p.stages[0].skills = vec![skill("화살", 1), skill("포화", 6), skill("보조", 6), skill("전령", 10)];
        p.stages[1].skills = vec![skill("다음 단계", 32)];
        p.stages[0].targets = ["공격 피해", "생명력", "가속"]
            .into_iter()
            .map(|s| ResolvedTarget { node_id: s.into(), name_en: s.into(), name_ko: None, note_ko: None })
            .collect();
        p
    }

    #[test]
    fn level_six_uses_plan_order_marks_and_the_roadmaps_tree() {
        let p = plan();
        let mut marks = Marks::default();
        let guide = summary(Some(&p), &marks, 6, Some(ActKey::Act(1)));
        assert!(guide.title.starts_with("Lv.6 · 1막"));
        assert_eq!(guide.now, "포화 · Lv.6 외 2개");
        assert_eq!(guide.next.as_deref(), Some("전령 · Lv.10"));
        assert_eq!(guide.target, roadmap(&p, &marks, 6).next_target);
        marks.targets_done.insert("공격 피해".into());
        marks.character = Some(CharacterTree { nodes: ["생명력".into()].into(), unknown: 0, level: None, at: None });
        marks.gems_done.extend(["포화".into(), "전령".into()]);
        let guide = summary(Some(&p), &marks, 6, None);
        assert_eq!(guide.now, "보조 · Lv.6 외 1개");
        assert_eq!(guide.next.as_deref(), Some("다음 단계 · Lv.32"));
        assert_eq!(guide.target.as_deref(), Some("가속"));
        assert_eq!(guide.target_order, Some(3));
        assert_eq!(guide.target, roadmap(&p, &marks, 6).next_target);
    }

    #[test]
    fn confirmed_tree_does_not_skip_earlier_targets_at_higher_levels() {
        let p = plan();
        let mut marks = Marks::default();
        assert_eq!(summary(Some(&p), &marks, 21, None).target_order, Some(3));
        marks.character = Some(CharacterTree { nodes: ["공격 피해".into()].into(), unknown: 0, level: Some(5), at: None });
        assert_eq!(summary(Some(&p), &marks, 21, None).target_order, Some(2));
        assert_eq!(roadmap(&p, &marks, 21).next_target.as_deref(), Some("생명력"));
        marks.partial_tree = true;
        assert_eq!(summary(Some(&p), &marks, 21, None).target_order, Some(3));
    }

    #[test]
    fn missing_data_is_not_guessed() {
        let marks = Marks::default();
        assert!(summary(None, &marks, 6, None).now.contains("빌드"));
        assert!(summary(Some(&plan()), &marks, 0, None).now.contains("레벨"));
    }

    #[test]
    fn level_notice_counts_down_for_twenty_seconds_even_when_navigating() {
        let start = Instant::now();
        let mut session = Session::default();
        session.open_timer(start, true, false);
        assert_eq!(session.remaining_seconds(start), Some(20));
        session.on_action(start + Duration::from_secs(3));
        assert_eq!(session.remaining_seconds(start + Duration::from_secs(10)), Some(10));
        session.on_action(start + Duration::from_secs(18));
        let last = start + Duration::from_millis(19_999);
        assert!(session.level_notice(last) && !session.expired(last, true, &None));
        assert_eq!(session.remaining_seconds(last), Some(1));
        let end = start + Duration::from_secs(20);
        assert!(!session.level_notice(end) && session.expired(end, true, &None));
    }

    #[test]
    fn another_level_restarts_the_notice_and_pinning_only_keeps_the_guide() {
        let start = Instant::now();
        let mut session = Session::default();
        session.open_timer(start, true, false);
        session.open_timer(start + Duration::from_secs(8), true, false);
        assert_eq!(session.remaining_seconds(start + Duration::from_secs(20)), Some(8));
        session.open_timer(start, true, true);
        assert_eq!(session.remaining_seconds(start), Some(20));
        assert!(!session.expired(start + LEVEL_UP_LIFETIME, true, &None));
        assert_eq!(session.remaining_seconds(start + LEVEL_UP_LIFETIME), None);
        session.open_timer(start, false, false);
        assert_eq!(session.remaining_seconds(start), Some(10));
        session.on_action(start + Duration::from_secs(3));
        assert_eq!(session.remaining_seconds(start + Duration::from_secs(5)), Some(8));
    }

    #[test]
    fn only_pinned_guides_survive_loss_of_focus_and_neither_survives_character_switch() {
        let now = Instant::now();
        let mut session = Session { until: Some(now + GUIDE_LIFETIME), ..Default::default() };
        assert!(!session.expired(now + Duration::from_secs(9), true, &None));
        assert!(session.expired(now + Duration::from_secs(10), true, &None));
        assert!(session.expired(now, false, &None));
        assert!(session.expired(now, true, &Some("other".into())));
        session.until = None;
        assert!(!session.expired(now + GUIDE_LIFETIME, false, &None));
        assert!(session.expired(now, true, &Some("other".into())));
    }
}
