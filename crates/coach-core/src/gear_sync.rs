//! When to say "다시 동기화할 때예요" (design 2026-12-20): from the game log the app already reads, never from
//! the game itself. Every five levels since the last sync, and on entering a town or hideout when the last
//! sync is old enough. Nothing while the game is off or before a first sync.

use crate::gear::{GearSettings, SyncSource};
use crate::log::LogEvent;
use serde::Serialize;

/// Levels gained since the last sync (or the last level reminder) before the next reminder.
pub const NUDGE_LEVELS: u8 = 5;
/// A town reminder needs this long since the last sync and since the last reminder.
pub const NUDGE_GAP_SECS: i64 = 10 * 60;

const TITLE: &str = "다시 동기화할 때예요";
/// What to do now, by the chosen way of syncing.
fn hint(settings: &GearSettings) -> String {
    match settings.method {
        SyncSource::Code => tr!("빌드 코드를 복사하고 보조창에서 '지금 동기화'를 눌러요", "Copy your build code and click \"Sync Now\" in the Coach window"),
        SyncSource::File if settings.watch_auto => tr!("Path of Building에서 저장하면 앱이 저절로 다시 읽어요", "Save in Path of Building and the app will reload automatically"),
        SyncSource::File => tr!("Path of Building에서 저장하고 보조창에서 '지금 동기화'를 눌러요", "Save in Path of Building, then click \"Sync Now\" in the Coach window"),
        SyncSource::Item => tr!("F2로 평가한 아이템을 아이템 평가 탭에서 '내 장비로 저장'해요", "Evaluate items with F2 and click \"Save to My Gear\" on the Item Evaluation tab"),
    }
    .to_string()
}

/// A town (`G1_town`, `C_G2_town`, `G_Endgame_Town`) or a hideout (`HideoutFelled`).
pub fn is_town(area_id: &str) -> bool {
    let id = area_id.to_ascii_lowercase();
    id.contains("town") || id.starts_with("hideout")
}

fn is_hideout(area_id: &str) -> bool {
    area_id.to_ascii_lowercase().starts_with("hideout")
}

/// What the reminder needs to know about the last sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastSync {
    /// Unix seconds.
    pub at: i64,
    pub level: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NudgeWhy {
    /// Levels gained since the last sync.
    Level { gained: u8 },
    Town,
}

/// A short in-game toast without buttons, and the sync bar's "다시 동기화할 때예요" state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Nudge {
    pub why: NudgeWhy,
    pub title_ko: String,
    /// "레벨 50 · 마을에 들어왔어요".
    pub line_ko: String,
    pub hint_ko: String,
}

#[derive(Debug, Clone, Default)]
pub struct Nudger {
    /// The character's level, from level-up lines.
    level: Option<u8>,
    /// The level the last level reminder was at.
    nudged_level: Option<u8>,
    last_nudge_at: Option<i64>,
    pending: Option<Nudge>,
}

impl Nudger {
    /// The level the app already knows (the progress tracker's), for a reminder before any level-up line.
    pub fn set_level(&mut self, level: u8) {
        self.level = Some(level);
    }

    /// The reminder the sync bar shows until the next sync.
    pub fn pending(&self) -> Option<&Nudge> {
        self.pending.as_ref()
    }

    /// A sync happened: the reminder goes, and levels count from the new sync.
    pub fn synced(&mut self) {
        self.pending = None;
        self.nudged_level = None;
    }

    /// The level the next level reminder comes at. `None` before a first sync or when its level is unknown.
    pub fn next_level(&self, last: Option<LastSync>) -> Option<u8> {
        let since = last?.level?;
        Some(self.nudged_level.map_or(since, |n| n.max(since)).saturating_add(NUDGE_LEVELS))
    }

    /// Whether this log line brings a reminder while the game runs: the game window needs looking for only then.
    /// `last` is `None` before the first sync.
    pub fn is_due(&self, event: &LogEvent, now: i64, settings: &GearSettings, last: Option<LastSync>) -> bool {
        self.due(event, now, settings, last).is_some()
    }

    /// A reminder for this log line, if one is due and the game is running. `last` is `None` before the first sync.
    pub fn on_event(&mut self, event: &LogEvent, now: i64, game_running: bool, settings: &GearSettings, last: Option<LastSync>) -> Option<Nudge> {
        if let LogEvent::LevelUp { level, .. } = event {
            self.level = Some(*level);
        }
        let nudge = self.due(event, now, settings, last).filter(|_| game_running)?;
        if let LogEvent::LevelUp { level, .. } = event {
            self.nudged_level = Some(*level);
        }
        self.last_nudge_at = Some(now);
        // A level reminder stays the sync bar's reason over a later town one.
        if !matches!((&self.pending, nudge.why), (Some(p), NudgeWhy::Town) if matches!(p.why, NudgeWhy::Level { .. })) {
            self.pending = Some(nudge.clone());
        }
        Some(nudge)
    }

    /// The reminder this log line brings while the game runs; nothing is kept.
    fn due(&self, event: &LogEvent, now: i64, settings: &GearSettings, last: Option<LastSync>) -> Option<Nudge> {
        let last = last?;
        match event {
            LogEvent::LevelUp { level, .. } if settings.nudge_level => {
                let since = last.level?;
                if *level < self.next_level(Some(last))? {
                    return None;
                }
                let gained = level - since;
                Some(Nudge {
                    why: NudgeWhy::Level { gained },
                    title_ko: tr!(TITLE, "Time to sync again").into(),
                    line_ko: tr_count!(gained, "레벨 {level} · 동기화한 뒤 {gained} 올랐어요", "Lv. {level} · Gained {gained} level since last sync", "Lv. {level} · Gained {gained} levels since last sync"),
                    hint_ko: hint(settings),
                })
            }
            LogEvent::AreaEntered { area_id, .. } if settings.nudge_town && is_town(area_id) => {
                let old_sync = now - last.at >= NUDGE_GAP_SECS;
                let quiet = self.last_nudge_at.is_none_or(|t| now - t >= NUDGE_GAP_SECS);
                if !(old_sync && quiet) {
                    return None;
                }
                let place = if is_hideout(area_id) { tr!("은신처에 들어왔어요", "Entered Hideout") } else { tr!("마을에 들어왔어요", "Entered Town") };
                let line_ko = match self.level.or(last.level) {
                    Some(l) => tr_format!("레벨 {l} · {place}", "Lv. {l} · {place}"),
                    None => place.to_string(),
                };
                Some(Nudge { why: NudgeWhy::Town, title_ko: tr!(TITLE, "Time to sync again").into(), line_ko, hint_ko: hint(settings) })
            }
            _ => None,
        }
    }
}
