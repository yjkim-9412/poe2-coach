//! Following the character being played (spec 6.3, 6.4): switching from the game log, by hand and at start-up, and
//! keeping each character's level and last play in `characters.json`. Character names stay on this computer: the
//! events carry ids only, and nothing here makes a card (cards go into the history and the chat's context).

use crate::characters::{self, FIRST};
use crate::commands::{emit_progress, from_record, AppState, Slot, switching};
use crate::gear::{self, Gear};
use crate::overlay::{switch_notice, OverlayNotice};
use crate::store::{now, CardMode, DeathMark};
use coach_core::gear_sync::Nudge;
use coach_core::log::{LogEvent, Restored};
use coach_core::progress::{ActKey, Card, Progress};
use coach_core::roster::{decide, CharacterRecord, Decision, Roster, unknown_character};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Level and last-played changes reach `characters.json` at most this often (seconds); a switch and the app's exit
/// write at once.
const WRITE_EVERY: i64 = 60;

/// Said when a switch is asked for in a run whose move to character folders failed.
pub fn old_layout_switch() -> &'static str {
    tr!("기록을 캐릭터 폴더로 옮기지 못해서 지금은 캐릭터를 바꿀 수 없어요. 앱을 다시 켜 주세요.", "Cannot switch characters right now because record migration to per-character folders failed. Please restart the app.")
}

/// Why the app follows another character. Sent with `character-switched`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SwitchWhy {
    /// A level-up (with its level) or death line of the character.
    Log { level: Option<u8> },
    /// The player picked the character (`switch_character`, [되돌리기]).
    Manual,
    /// The log's last named line at start-up was this character's.
    Startup,
}

/// `character-switched`: ids only, never names. `from` is the character left, for [되돌리기].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Switched {
    pub id: String,
    pub from: Option<String>,
    pub why: SwitchWhy,
}

/// `startup-notice` (spec 6.4 #5): the app started with `current` and there are `count` characters (not archived).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StartupNotice {
    pub current: String,
    pub count: usize,
}

/// What the app started with (spec 6.4), for a companion window that was not listening yet: the start-up line, or the
/// start-up switch with its [되돌리기]. Ids only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Startup {
    pub notice: Option<StartupNotice>,
    pub switched: Option<Switched>,
}

/// Keeps what the app started with until the window reads it. Called before its event is sent, so a window reads it
/// either way.
pub(crate) fn keep_startup(state: &AppState, start: Startup) {
    *state.startup.lock().unwrap() = start;
}

/// What the app started with, once: it is cleared as it is read.
pub(crate) fn take_startup(state: &AppState) -> Startup {
    std::mem::take(&mut *state.startup.lock().unwrap())
}

/// The notice over the game for `switched` (spec 6.3): only for a switch from the log, with
/// "바꿀 때 게임 위에 짧게 알리기" on, while the character switched to is still the current one.
pub(crate) fn notice_for(state: &AppState, switched: &Switched) -> Option<OverlayNotice> {
    if !matches!(switched.why, SwitchWhy::Log { .. }) {
        return None;
    }
    let name = {
        let roster = state.roster.lock().unwrap();
        if !roster.toast_on_switch {
            return None;
        }
        roster.by_id(&switched.id)?.name.clone()?
    };
    let build = {
        let slot = state.slot.lock().unwrap();
        if slot.id != switched.id {
            return None;
        }
        slot.character.selected_build.clone()
    };
    let title = build.map(|b| state.builds.lock().unwrap().name(&b).unwrap_or(b));
    let key = state.settings.lock().unwrap().hotkey_eval.clone();
    Some(switch_notice(&name, title.as_deref(), &key))
}

/// Shows `notice` over the game, or in a Windows notification in toast mode, as the cards are.
fn show_notice(app: &AppHandle, notice: &OverlayNotice) {
    let mode = app.state::<AppState>().settings.lock().unwrap().card_mode;
    match mode {
        CardMode::Overlay => {
            let _ = app.emit_to("overlay", "character-switch-notice", notice);
        }
        CardMode::Toast => {
            let _ = app.notification().builder().title(&notice.title_ko).body(&notice.body_ko).show();
        }
    }
}

/// When the roster was last written, and whether it has changed since.
#[derive(Debug, Default)]
pub struct RosterWrites {
    dirty: bool,
    last: Option<i64>,
}

impl RosterWrites {
    /// Whether a write may happen at `now`: none yet, or the last one a minute ago (or later than now: a clock set back).
    fn due(&self, now: i64) -> bool {
        self.last.is_none_or(|t| !(t..t + WRITE_EVERY).contains(&now))
    }
}

/// The app's states a log line or a switch touches. The chat needs nothing: its conversations are kept by id.
pub(crate) struct Parts<'a> {
    pub state: &'a AppState,
    pub gear: &'a Gear,
}

impl<'a> Parts<'a> {
    pub fn of(app: &'a AppHandle) -> Parts<'a> {
        Parts { state: app.state::<AppState>().inner(), gear: app.state::<Gear>().inner() }
    }
}

/// What one log line led to; the caller shows and sends it.
#[derive(Debug, Default)]
pub(crate) struct Line {
    pub cards: Vec<Card>,
    /// The folder of the character the cards are for, read with its records: the history keeps them there.
    pub dir: PathBuf,
    pub nudge: Option<Nudge>,
    pub switched: Option<Switched>,
    /// Something the character list shows changed (a seen name, a level, an act), or the roster was written, which
    /// shows the last plays held back: `characters-changed`. A switch sends its own.
    pub roster_changed: bool,
}

/// What a restore of the log's end leads to (spec 6.4).
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Start {
    /// The character to switch to: the log's last named line was another registered one's.
    pub switch_to: Option<String>,
    pub notice: Option<StartupNotice>,
}

/// Makes `id` the current character and tells every window.
pub fn switch_to(app: &AppHandle, id: &str, why: SwitchWhy) -> Result<(), String> {
    if let Some(switched) = switch(&Parts::of(app), id, why, now())? {
        announce(app, &switched);
    }
    Ok(())
}

/// The events of a switch. The tabs reload on the events they already follow; a switch from the log also shows its
/// notice over the game when the player wants it. Then, outside the switch, the new character's confirmed PoB file is
/// read once when it was saved since its last import (spec 6.6), as while another character was current.
pub fn announce(app: &AppHandle, switched: &Switched) {
    // Another character's comparison card and gem guide do not stay open.
    gear::clear_comparison(app);
    crate::guide::close(app);
    emit_progress(app);
    let _ = app.emit("character-switched", switched);
    if let Some(notice) = notice_for(&app.state::<AppState>(), switched) {
        show_notice(app, &notice);
    }
    let _ = app.emit("characters-changed", ());
    let _ = app.emit("builds-changed", ());
    let _ = app.emit("history-changed", ());
    let _ = app.emit("items-changed", ());
    gear::emit_changed(app);
    gear::import_linked(app, &switched.id);
}

/// The app is closing: the current character's record is written now.
pub fn on_exit(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        flush_all(&state, now());
    }
}

/// Makes `id` the current character (spec 6.3). The switch gate is held from start to end, so two switches never
/// interleave; the other locks are taken one at a time:
/// 1. The new character's `character.json` (selected build, deaths), `state.json` and `gear.json` are read, with no
///    lock held.
/// 2. They are put in place with their folder in one step. A writer running before or after still saves data into
///    the folder it came from. The leaving character's `character.json` is saved from the records that left.
/// 3. The roster: the leaving record takes the progress's level and place (rolled back to its last named line when
///    the log switched), the new one becomes current, and the roster is written now with every change waiting.
/// 4. The progress follows the new character: the log's live place for a switch from the log or at start-up, the
///    character's saved act and area for one by hand.
///
/// `Ok(None)` when `id` is already current. Refused for an archived or unknown id, and in an old-layout run.
pub(crate) fn switch(p: &Parts, id: &str, why: SwitchWhy, now: i64) -> Result<Option<Switched>, String> {
    switch_with(p, id, why, now, &|_| {})
}

/// A point between the steps of a switch, where tests run what another thread could.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Read,
    Slot,
    Roster,
}

/// [`switch`], calling `between` after each step with no lock held but the gate.
pub(crate) fn switch_with(p: &Parts, id: &str, why: SwitchWhy, now: i64, between: &dyn Fn(Step)) -> Result<Option<Switched>, String> {
    let state = p.state;
    if state.old_layout() {
        return Err(old_layout_switch().into());
    }
    // Taken first with no other lock held: the one exception to the lock rule (`AppState`).
    let _gate = state.gate();
    {
        let roster = state.roster.lock().unwrap();
        let target = roster.by_id(id).ok_or(unknown_character())?;
        if target.archived {
            return Err(tr!("보관한 캐릭터예요. 되살린 뒤에 바꿀 수 있어요.", "This character is archived. Restore it before switching.").into());
        }
        if roster.current.as_deref() == Some(id) {
            return Ok(None);
        }
    }

    let slot = Slot::read(id, characters::char_dir(&state.data_dir, id));
    between(Step::Read);
    let old = state.take_slot(slot);
    between(Step::Slot);
    if let Err(e) = characters::save_character_file(&old.dir, &old.character) {
        eprintln!("{}", tr_format!("떠나는 캐릭터의 기록을 저장하지 못했어요: {e}", "Could not save outgoing character records: {e}"));
    }

    // Read inside the gate: no other switch has changed the progress since. Only the leaving character's own
    // progress goes into its record.
    let (level, act, area) = state.progress_if(&old.id).map(|p| (p.level, p.act, p.area_id)).unwrap_or_default();
    let (from, new) = {
        let mut roster = state.roster.lock().unwrap();
        if let Some(c) = roster.by_id_mut(&old.id).filter(|c| c.id != id) {
            leave(c, why, level, act, area);
        }
        if let (Some(new), SwitchWhy::Log { level }) = (roster.by_id_mut(id), why) {
            // The line that switched is the new character's: its level and time are known already.
            if let Some(level) = level {
                new.level = level;
            }
            new.last_played = Some(now);
        }
        let from = roster.current.replace(id.to_string());
        (from, roster.by_id(id).cloned().unwrap_or_default())
    };
    write_now(state, now);
    between(Step::Roster);

    {
        // The progress and its owner change together.
        let mut t = state.tracking.lock().unwrap();
        t.id = id.to_string();
        match why {
            // The log's place is the character left's; the new one is where it was saved, or unknown.
            SwitchWhy::Manual => from_record(&mut t.progress, new),
            SwitchWhy::Log { .. } | SwitchWhy::Startup => t.progress.switch_character(new.name, new.level, None),
        }
    }
    Ok(Some(Switched { id: id.to_string(), from, why }))
}

/// What the leaving character's record keeps of the progress.
fn leave(old: &mut CharacterRecord, why: SwitchWhy, level: u8, act: Option<ActKey>, area: Option<String>) {
    match why {
        SwitchWhy::Log { .. } => {
            if level > 0 {
                old.level = level;
            }
            // The area lines since its last named line may be the new character's: they carry no name (spec 6.3).
            if old.named_act.is_some() || old.named_area_id.is_some() {
                old.act = old.named_act;
                old.area_id = old.named_area_id.clone();
            }
        }
        SwitchWhy::Manual => keep(old, level, act, area),
        // The progress came from a log the new character wrote while the app was off: nothing in it is the old one's.
        SwitchWhy::Startup => {}
    }
}

/// One log line (spec 6.3): applied to the current character, switching first when it is another registered one's;
/// only a level and last-played time for a character not switched to; a new name noted (and, while the current
/// character has no name, also applied as before characters, spec 6.4 #6); a hidden name ignored. A card, a death
/// mark and a gear reminder come only from lines the progress takes, never from a party member's once the character
/// is known.
pub(crate) fn on_line(p: &Parts, event: &LogEvent, now: i64, game_running: &dyn Fn() -> bool) -> Line {
    let state = p.state;
    let mut line = Line::default();
    let decision = if state.old_layout() { old_layout_decision(state, event) } else { decide(&state.roster.lock().unwrap(), event) };
    match decision {
        Decision::Apply => {}
        // The current character has no name yet: the app follows the log as before, and lists the name (spec 6.4 #6).
        Decision::ApplyAndNote => line.roster_changed = note_seen(state, event, now),
        Decision::SwitchTo(id) => match switch(p, &id, SwitchWhy::Log { level: event.level() }, now) {
            Ok(switched) => line.switched = switched,
            Err(e) => {
                eprintln!("{}", tr_format!("캐릭터를 바꾸지 못했어요: {e}", "Could not switch characters: {e}"));
                line.roster_changed = update_only(state, &id, event, now);
                return line;
            }
        },
        Decision::UpdateOnly(id) => {
            line.roster_changed = update_only(state, &id, event, now);
            return line;
        }
        Decision::Seen => {
            line.roster_changed = note_seen(state, event, now);
            return line;
        }
        Decision::Ignore => return line,
    }
    apply(p, event, now, game_running, line)
}

/// An old-layout run has no roster to decide by: the progress follows its own character (the settings' one, or the
/// first to level up) and other names are only seen, in memory.
fn old_layout_decision(state: &AppState, event: &LogEvent) -> Decision {
    let Some(name) = event.character() else { return Decision::Apply };
    let followed = state.tracking.lock().unwrap().progress.character.clone();
    if followed.is_none_or(|f| f == name) {
        Decision::Apply
    } else {
        Decision::Seen
    }
}

/// Another character's level and last play. Whether the character list shows something new: the level, or the last
/// plays once written.
fn update_only(state: &AppState, id: &str, event: &LogEvent, now: i64) -> bool {
    let shown = {
        let mut roster = state.roster.lock().unwrap();
        roster.by_id_mut(id).is_some_and(|c| {
            let before = c.level;
            if let Some(level) = event.level() {
                c.level = level;
            }
            c.last_played = Some(now);
            c.level != before
        })
    };
    let written = touched(state, now);
    shown || written
}

/// An unregistered name for '로그에서 본 이름'. Whether the list shows something new: the name, its class or level, or
/// the last plays once written.
fn note_seen(state: &AppState, event: &LogEvent, now: i64) -> bool {
    let shown = event.character().is_some_and(|name| state.roster.lock().unwrap().note_seen(name, event.class(), event.level(), now));
    let written = touched(state, now);
    shown || written
}

/// Feeds a line of the current character into the progress, and keeps its record, deaths and gear reminder. A named
/// line the progress does not take (another name once an unnamed character's log name is known) leaves no death
/// mark and no reminder.
fn apply(p: &Parts, event: &LogEvent, now: i64, game_running: &dyn Fn() -> bool, line: Line) -> Line {
    apply_with(p, event, now, game_running, line, &|_| {})
}

/// A point in [`apply`] where tests run what another thread could.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Applied {
    /// The character in place is read.
    Read,
    /// The progress took the line.
    Progress,
}

/// [`apply`], calling `between` at each [`Applied`] point with no lock held.
fn apply_with(p: &Parts, event: &LogEvent, now: i64, game_running: &dyn Fn() -> bool, mut line: Line, between: &dyn Fn(Applied)) -> Line {
    let state = p.state;
    // The character in place, its build and checks, read together.
    let (id, build, marks) = {
        let slot = state.slot.lock().unwrap();
        let build = slot.character.selected_build.clone();
        let marks = build.as_ref().and_then(|b| slot.stored.marks.get(b)).cloned().unwrap_or_default();
        line.dir = slot.dir.clone();
        (slot.id.clone(), build, marks)
    };
    let plan = build.and_then(|b| state.plan_of(b)).map(|(_, plan)| plan);
    between(Applied::Read);
    let (cards, level, act, area, taken) = {
        let mut t = state.tracking.lock().unwrap();
        // The progress is another character's by now (a switch came in between): the line goes nowhere, so neither
        // character's record, reminder or history takes a value of the other.
        if t.id != id {
            return line;
        }
        // As the progress decides it: a named line is its character's, or anyone's until a character is known.
        let taken = event.character().is_none_or(|n| t.progress.character.as_deref().is_none_or(|c| c == n));
        let cards = t.progress.apply(event, plan.as_deref(), &marks);
        (cards, t.progress.level, t.progress.act, t.progress.area_id.clone(), taken)
    };
    between(Applied::Progress);
    let named = event.character().is_some();
    let shown = {
        let mut roster = state.roster.lock().unwrap();
        roster.by_id_mut(&id).map(|c| {
            let before = (c.level, c.act);
            keep(c, level, act, area.clone());
            c.last_played = Some(now);
            if named && taken {
                c.named_act = act;
                c.named_area_id = area;
            }
            (c.level, c.act) != before
        })
    };
    if let Some(shown) = shown {
        let written = touched(state, now);
        line.roster_changed |= shown || written;
    }
    if !taken {
        return line;
    }
    if let LogEvent::Death { .. } = event {
        // Saved with the records it goes into, in their folder; not at all if a switch put another character in place.
        let added = state.change_character_of(&id, |c| {
            c.add_death(DeathMark { level, at: now });
            Ok(())
        });
        match added {
            Err(e) if e != switching() => eprintln!("{}", tr_format!("죽은 기록을 저장하지 못했어요 · {e}", "Could not save death count · {e}")),
            _ => {}
        }
    }
    line.nudge = gear::nudge_for(state, p.gear, &id, event, level, now, game_running);
    line.cards = cards;
    line
}

/// At each restore of the log's end (spec 6.4): registered characters take the log's higher levels, unregistered
/// names are noted, and the progress starts from the current character's record at the log's place. Says whether to
/// switch to the character of the log's last named line, else whether to show the start-up line.
pub(crate) fn on_restore(state: &AppState, restored: &Restored, now: i64) -> Start {
    on_restore_with(state, restored, now, &|| {})
}

/// [`on_restore`], calling `between` after the roster is read and before the progress is set, with no lock held but
/// the gate, where tests run what another thread could.
fn on_restore_with(state: &AppState, restored: &Restored, now: i64, between: &dyn Fn()) -> Start {
    if state.old_layout() {
        let followed = state.settings.lock().unwrap().character.clone();
        state.tracking.lock().unwrap().progress = Progress::from_restored(restored, followed.as_deref());
        return Start::default();
    }
    // Taken first with no other lock held, to the end: a switch by hand cannot come between the roster read and the
    // progress, which would leave the progress owned by the character that left (the lock rule, `AppState`).
    let _gate = state.gate();
    let (owner, name, level, follow_log, start) = {
        let mut roster = state.roster.lock().unwrap();
        // Oldest first, so the latest name ends last in `seen`.
        for seen in restored.names.iter().rev() {
            match roster.characters.iter_mut().find(|c| c.name.as_deref() == Some(seen.name.as_str())) {
                Some(c) => {
                    if let Some(level) = seen.level.filter(|l| *l > c.level) {
                        c.level = level;
                    }
                }
                None => {
                    roster.note_seen(&seen.name, seen.class.as_deref(), seen.level, now);
                }
            }
        }
        let (name, level) = current_mut(&mut roster).map(|c| (c.name.clone(), c.level)).unwrap_or_default();
        // An unnamed character follows the log's last character, as before characters (spec 6.4 #6), unless that
        // one is registered or hidden.
        let follow_log = name.is_none()
            && restored.character.as_deref().is_none_or(|n| roster.by_name(n).is_none() && !roster.hidden.iter().any(|h| h == n));
        let current = roster.current.clone();
        let last = restored.last_named.as_deref().and_then(|n| roster.by_name(n));
        let switch_to = last
            .filter(|c| roster.auto_switch && !c.archived && current.as_deref() != Some(c.id.as_str()))
            .map(|c| c.id.clone());
        let count = roster.characters.iter().filter(|c| !c.archived).count();
        let notice = match (&switch_to, current) {
            (None, Some(current)) if count >= 2 => Some(StartupNotice { current, count }),
            _ => None,
        };
        // The progress is built from this record: it belongs to that character.
        let owner = roster.current.clone().unwrap_or_else(|| FIRST.to_string());
        (owner, name, level, follow_log, Start { switch_to, notice })
    };
    between();
    let mut progress = Progress::from_restored(restored, None);
    if !follow_log {
        progress.switch_character(name, level, None);
    } else if progress.level == 0 {
        progress.level = level;
    }
    {
        let mut t = state.tracking.lock().unwrap();
        t.id = owner;
        t.progress = progress;
    }
    touched(state, now);
    start
}

fn current_mut(roster: &mut Roster) -> Option<&mut CharacterRecord> {
    let id = roster.current.clone()?;
    roster.by_id_mut(&id)
}

/// What the progress knows into a record: a known level, and the act and area once known.
fn keep(c: &mut CharacterRecord, level: u8, act: Option<ActKey>, area: Option<String>) {
    if level > 0 {
        c.level = level;
    }
    if act.is_some() {
        c.act = act;
    }
    if area.is_some() {
        c.area_id = area;
    }
}

/// The roster changed: written now when the last write is a minute old, else later. Whether it was written now.
fn touched(state: &AppState, now: i64) -> bool {
    let due = {
        let mut writes = state.roster_writes.lock().unwrap();
        writes.dirty = true;
        writes.due(now)
    };
    due && write_now(state, now)
}

/// Writes the roster with every change waiting for the minute. A failed write waits for the next minute. Whether it
/// was written (a read-only roster counts: it is as written as it can be).
fn write_now(state: &AppState, now: i64) -> bool {
    {
        let mut writes = state.roster_writes.lock().unwrap();
        writes.dirty = false;
        writes.last = Some(now);
    }
    match state.save_roster() {
        Ok(()) => true,
        Err(e) => {
            eprintln!("{e}");
            state.roster_writes.lock().unwrap().dirty = true;
            false
        }
    }
}

/// A change the player made to the roster (spec 6.5), written now with every change waiting
/// ([`AppState::change_roster`]): kept only once written. Refused or not written, the roster in memory stays as it
/// was and the changes that were waiting still wait.
pub(crate) fn change_now<R>(state: &AppState, now: i64, change: impl FnOnce(&mut Roster) -> Result<R, String>) -> Result<R, String> {
    let waiting = std::mem::take(&mut state.roster_writes.lock().unwrap().dirty);
    let out = state.change_roster(change);
    let mut writes = state.roster_writes.lock().unwrap();
    match &out {
        Ok(_) => writes.last = Some(now),
        Err(_) => writes.dirty |= waiting,
    }
    out
}

/// Writes waiting changes once their minute is up; called as the log is read. Whether it wrote: the last plays held
/// back are then shown (`characters-changed`).
pub(crate) fn flush_due(state: &AppState, now: i64) -> bool {
    let due = {
        let writes = state.roster_writes.lock().unwrap();
        writes.dirty && writes.due(now)
    };
    due && write_now(state, now)
}

/// The app's exit: the record of the character the progress belongs to takes it (a level set by hand too), and the
/// roster is written now. Part-way through a switch that is still the character being left.
pub(crate) fn flush_all(state: &AppState, now: i64) {
    // The progress's level, act and area with the id of the character they belong to, read in one guard.
    let (id, level, act, area) = {
        let t = state.tracking.lock().unwrap();
        (t.id.clone(), t.progress.level, t.progress.act, t.progress.area_id.clone())
    };
    if let Some(c) = state.roster.lock().unwrap().by_id_mut(&id) {
        keep(c, level, act, area);
    }
    write_now(state, now);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{ChatAnswer, Provider};
    use crate::chat::ChatState;
    use crate::characters::{self, char_dir, Records};
    use crate::store::{self, CharacterFile};
    use coach_core::gear::{GearSnapshot, GearStore, SyncSource};
    use coach_core::gear_sync::NudgeWhy;
    use coach_core::log::SeenName;
    use coach_core::progress::{ActKey, Marks};
    use coach_core::prompts::chat_request;
    use coach_core::roster::{CharacterRecord, Roster};
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    const A: &str = "번개몽크";
    const B: &str = "얼음워리어";

    /// An app with registered characters `c1`, `c2`… in a temporary data folder; `c1` is current and the progress
    /// is at its level.
    struct World {
        _dir: tempfile::TempDir,
        data: PathBuf,
        state: AppState,
        gear: Gear,
        chat: ChatState,
    }

    impl World {
        fn new(characters: &[(&str, u8)]) -> World {
            World::build(characters, |_| {})
        }

        /// `files` writes into the data folder before the app reads it.
        fn build(characters: &[(&str, u8)], files: impl FnOnce(&Path)) -> World {
            let dir = tempfile::tempdir().unwrap();
            let data = dir.path().to_path_buf();
            let mut roster = Roster::default();
            for (i, (name, level)) in characters.iter().enumerate() {
                let id = format!("c{}", i + 1);
                std::fs::create_dir_all(char_dir(&data, &id)).unwrap();
                roster.characters.push(CharacterRecord { id, name: Some(name.to_string()), level: *level, ..CharacterRecord::default() });
            }
            roster.current = Some("c1".into());
            characters::save_roster(&data, &roster).unwrap();
            files(&data);
            let state = AppState::new(data.clone(), None, Records::Characters { roster, read_only: false });
            let restored = Restored { character: Some(characters[0].0.into()), level: Some(characters[0].1), ..Restored::default() };
            state.tracking.lock().unwrap().progress = Progress::from_restored(&restored, None);
            let gear = Gear::default();
            World { _dir: dir, data, state, gear, chat: ChatState::default() }
        }

        fn parts(&self) -> Parts<'_> {
            Parts { state: &self.state, gear: &self.gear }
        }

        fn line(&self, event: LogEvent, now: i64) -> Line {
            on_line(&self.parts(), &event, now, &|| true)
        }

        fn progress(&self) -> Progress {
            self.state.tracking.lock().unwrap().progress.clone()
        }

        fn record(&self, id: &str) -> CharacterRecord {
            self.state.roster.lock().unwrap().characters.iter().find(|c| c.id == id).unwrap().clone()
        }

        fn disk(&self) -> Roster {
            characters::load_roster(&self.data).expect("characters.json")
        }

        fn disk_record(&self, id: &str) -> CharacterRecord {
            self.disk().characters.into_iter().find(|c| c.id == id).unwrap()
        }

        fn selected_build(&self) -> Option<String> {
            self.state.slot.lock().unwrap().character.selected_build.clone()
        }
    }

    fn level_up(name: &str, level: u8) -> LogEvent {
        LogEvent::LevelUp { character: name.into(), class: "몽크".into(), level }
    }

    fn death(name: &str) -> LogEvent {
        LogEvent::Death { character: name.into() }
    }

    fn area(id: &str) -> LogEvent {
        LogEvent::AreaEntered { level: 1, area_id: id.into() }
    }

    fn done(marks: &Marks) -> Vec<String> {
        let mut ids: Vec<String> = marks.targets_done.iter().cloned().collect();
        ids.sort();
        ids
    }

    fn saved_done(data: &Path, id: &str, build: &str) -> Vec<String> {
        done(store::load_state(&char_dir(data, id)).marks.get(build).expect("the build's marks"))
    }

    /// `c1` picked `a.json` with node `n-a` checked and watches `a.xml`; `c2` the same with `b`.
    fn two_builds(data: &Path) {
        for (id, build, node, xml) in [("c1", "a.json", "n-a", "a.xml"), ("c2", "b.json", "n-b", "b.xml")] {
            let dir = char_dir(data, id);
            characters::save_character_file(&dir, &CharacterFile { selected_build: Some(build.into()), ..CharacterFile::default() }).unwrap();
            let mut marks = Marks::default();
            marks.targets_done.insert(node.into());
            store::save_state(&dir, &store::State { marks: HashMap::from([(build.to_string(), marks)]), ..store::State::default() }).unwrap();
            let mut gear = GearStore::default();
            gear.settings.watch_path = Some(xml.into());
            gear.save(&dir).unwrap();
        }
    }

    #[test]
    fn log_switch_saves_the_old_character_then_loads_the_new_one() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        w.line(death(A), 1000);
        let line = w.line(level_up(B, 31), 1010);
        let switched = line.switched.expect("B's level-up switches to B");
        assert_eq!(switched, Switched { id: "c2".into(), from: Some("c1".into()), why: SwitchWhy::Log { level: Some(31) } });
        assert_eq!(w.state.char_dir(), char_dir(&w.data, "c2"));
        assert_eq!(w.selected_build().as_deref(), Some("b.json"));
        assert_eq!(done(&w.state.selected_marks()), ["n-b"]);
        assert_eq!(w.state.gear_now().settings.watch_path.as_deref(), Some("b.xml"));
        assert!(w.state.slot.lock().unwrap().character.deaths.is_empty(), "A's death is not B's");
        // A's records were saved in A's folder and stay A's.
        let a_file = characters::load_character_file(&char_dir(&w.data, "c1"));
        assert_eq!(a_file.selected_build.as_deref(), Some("a.json"));
        assert_eq!(a_file.deaths.len(), 1);
        // A check made now is B's.
        crate::commands::mark(&w.state, &w.state.current_id(), |m| {
            m.targets_done.insert("n-b2".into());
        })
        .unwrap();
        assert_eq!(saved_done(&w.data, "c2", "b.json"), ["n-b", "n-b2"]);
        assert_eq!(saved_done(&w.data, "c1", "a.json"), ["n-a"]);
        assert!(!store::load_state(&char_dir(&w.data, "c1")).marks.contains_key("b.json"));
        // A's line brings A's build, checks and gear back.
        let back = w.line(level_up(A, 21), 1020).switched.expect("A's level-up switches back");
        assert_eq!(back.from.as_deref(), Some("c2"));
        assert_eq!(w.selected_build().as_deref(), Some("a.json"));
        assert_eq!(done(&w.state.selected_marks()), ["n-a"]);
        assert_eq!(w.state.gear_now().settings.watch_path.as_deref(), Some("a.xml"));
        assert_eq!(w.state.slot.lock().unwrap().character.deaths.len(), 1);
    }

    fn keys(state: &store::State) -> Vec<String> {
        let mut keys: Vec<String> = state.marks.keys().cloned().collect();
        keys.sort();
        keys
    }

    /// A check made while a switch is part-way (another thread, a page) is saved with the records it was made on, into
    /// their own folder: each folder keeps only its build's checks, and the new character's checks in memory are the
    /// ones on disk.
    #[test]
    fn a_mark_during_a_switch_lands_in_the_folder_of_the_data_it_came_from() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        let between = |step: Step| {
            crate::commands::mark(&w.state, &w.state.current_id(), |m| {
                m.targets_done.insert(format!("n-{step:?}"));
            })
            .unwrap();
        };
        switch_with(&w.parts(), "c2", SwitchWhy::Log { level: Some(31) }, 1000, &between).unwrap();
        let a = store::load_state(&char_dir(&w.data, "c1"));
        let b = store::load_state(&char_dir(&w.data, "c2"));
        assert_eq!((keys(&a), keys(&b)), (vec!["a.json".to_string()], vec!["b.json".to_string()]));
        assert_eq!(done(&w.state.selected_marks()), done(&b.marks["b.json"]), "B's checks in memory are B's file");
        let mut all = [done(&a.marks["a.json"]), done(&b.marks["b.json"])].concat();
        all.sort();
        assert_eq!(all, ["n-Read", "n-Roster", "n-Slot", "n-a", "n-b"], "every check kept once");
    }

    /// A gear sync (the watched file, or the button) while a switch is part-way saves the gear it changed into that
    /// gear's own folder: each `gear.json` keeps its own watched file.
    #[test]
    fn a_gear_sync_during_a_switch_never_writes_into_the_other_folder() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        let between = |_: Step| {
            let (id, _) = w.state.gear_settings();
            gear::sync_store(&w.state, &w.gear, &id, SyncSource::File, Err(coach_core::gear::GearError::NoFile), 1000, false);
        };
        switch_with(&w.parts(), "c2", SwitchWhy::Log { level: Some(31) }, 1000, &between).unwrap();
        let watched = |id: &str| GearStore::load(&char_dir(&w.data, id)).settings.watch_path;
        assert_eq!((watched("c1").as_deref(), watched("c2").as_deref()), (Some("a.xml"), Some("b.xml")));
        assert_eq!(w.state.gear_now().settings.watch_path.as_deref(), Some("b.xml"));
    }

    /// Two switches never interleave (the gate is held from a switch's start to its end), so back-to-back switches
    /// leave each record and each folder its own.
    #[test]
    fn switches_are_serialized_and_back_to_back_switches_keep_both_records() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        w.line(area("G2_1"), 990);
        let gate_held = std::cell::Cell::new(true);
        let between = |_: Step| gate_held.set(gate_held.get() && w.state.switch_gate.try_lock().is_err());
        switch_with(&w.parts(), "c2", SwitchWhy::Log { level: Some(31) }, 1000, &between).unwrap();
        w.line(area("G3_1"), 1001);
        switch_with(&w.parts(), "c1", SwitchWhy::Log { level: Some(21) }, 1002, &between).unwrap();
        assert!(gate_held.get(), "a switch holds the gate from its start to its end");
        let record = |r: &CharacterRecord| (r.level, r.act, r.last_played);
        for roster in [w.state.roster.lock().unwrap().clone(), w.disk()] {
            assert_eq!(roster.current.as_deref(), Some("c1"));
            assert_eq!(record(&roster.characters[0]), (21, Some(ActKey::Act(2)), Some(1002)));
            assert_eq!(record(&roster.characters[1]), (31, Some(ActKey::Act(3)), Some(1001)));
        }
        // Back and forth from two threads at once: the pairs in memory and the folders stay each character's own.
        std::thread::scope(|s| {
            for id in ["c2", "c1"] {
                let (state, gear) = (&w.state, &w.gear);
                s.spawn(move || {
                    for t in 0..25 {
                        let _ = switch(&Parts { state, gear }, id, SwitchWhy::Manual, 2000 + t);
                    }
                });
            }
        });
        let current = w.state.current_id();
        assert_eq!(w.state.roster.lock().unwrap().current.as_deref(), Some(current.as_str()));
        assert_eq!(w.state.char_dir(), char_dir(&w.data, &current));
        let (build, xml) = if current == "c1" { ("a.json", "a.xml") } else { ("b.json", "b.xml") };
        assert_eq!(w.selected_build().as_deref(), Some(build));
        assert_eq!(w.state.gear_now().settings.watch_path.as_deref(), Some(xml));
        for (id, build, xml) in [("c1", "a.json", "a.xml"), ("c2", "b.json", "b.xml")] {
            let dir = char_dir(&w.data, id);
            assert_eq!(characters::load_character_file(&dir).selected_build.as_deref(), Some(build));
            assert_eq!(keys(&store::load_state(&dir)), [build]);
            assert_eq!(GearStore::load(&dir).settings.watch_path.as_deref(), Some(xml));
        }
    }

    const BODY: &str = "Item Class: Body Armours
Rarity: Rare
Gale Shell
Waxed Jacket
--------
Item Level: 20
--------
{ Prefix Modifier \"Healthy\" (Tier: 8) — Life }
+25(20-29) to maximum Life
";

    /// An F2 (or gear review) answer that comes after a switch is kept where the question was asked from: A's folder,
    /// with A's build. B's records are untouched. The chat's context names the character it was read for.
    #[test]
    fn an_answer_after_a_switch_is_kept_in_the_folder_it_was_asked_from() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        let asked = w.state.origin();
        let (chat_id, _, _) = crate::chat::context(&w.state);
        assert_eq!((asked.id.as_str(), chat_id.id.as_str()), ("c1", "c1"));
        switch(&w.parts(), "c2", SwitchWhy::Manual, 1000).unwrap();
        let (plan, report) = coach_core::plan::check(coach_core::agents::EXAMPLE_PLAN, coach_core::gamedata::GameData::bundled());
        let plan = plan.unwrap_or_else(|| panic!("{report}"));
        let crate::hotkeys::Prepared::Ready(eval) = crate::hotkeys::prepare(BODY, Some(&plan), 10, true) else { panic!("a card") };
        crate::hotkeys::append_record(&asked.dir, asked.build.as_deref().unwrap_or_default(), &eval.card, "Claude", Some("k"), None).unwrap();
        let items = |id: &str| store::list_item_evals(&char_dir(&w.data, id), 10);
        let a = items("c1");
        assert_eq!((a.len(), a[0]["key"].as_str(), a[0]["build"].as_str()), (1, Some("k"), Some("a.json")));
        assert!(items("c2").is_empty(), "B's items.jsonl is untouched");
    }

    /// A PoB file to watch: `gear-monk.xml`, set to level 45.
    const POB_XML: &str = include_str!("../../crates/coach-core/tests/fixtures/pob/gear-monk.xml");

    /// `a.json` and `b.json` (the example plan) in the build catalog.
    fn with_plans(w: &World) {
        let dir = w.data.join("builds");
        std::fs::create_dir_all(&dir).unwrap();
        for file in ["a.json", "b.json"] {
            std::fs::write(dir.join(file), coach_core::agents::EXAMPLE_PLAN).unwrap();
        }
        w.state.builds.lock().unwrap().scan(&dir, coach_core::gamedata::GameData::bundled());
    }

    /// B's `gear.json`: synced long ago at level 30, with nothing in it, watching `b.xml`.
    fn b_synced(w: &World) {
        let mut gear = synced_at_level(30);
        gear.settings.watch_path = Some("b.xml".into());
        gear.save(&char_dir(&w.data, "c2")).unwrap();
    }

    /// The reviewer's case: the watch reads A's settings and A's file, a switch puts B's records and gear in place,
    /// then the sync comes. A's items never go into B's gear, and no review starts.
    #[test]
    fn a_file_read_for_a_is_not_synced_into_b() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        b_synced(&w);
        let file = w.data.join("a-pob.xml");
        std::fs::write(&file, POB_XML).unwrap();
        let read = std::cell::RefCell::new(None);
        let synced = std::cell::RefCell::new(None);
        let between = |step: Step| match step {
            Step::Read => {
                let (id, settings) = w.state.gear_settings();
                assert_eq!((id.as_str(), settings.watch_path.as_deref()), ("c1", Some("a.xml")));
                *read.borrow_mut() = Some((id, std::fs::read_to_string(&file).unwrap()));
            }
            Step::Slot => {
                let (id, text) = read.borrow_mut().take().expect("read at Step::Read");
                *synced.borrow_mut() = Some(gear::sync_store(&w.state, &w.gear, &id, SyncSource::File, Ok(&text), 1000, false));
            }
            _ => {}
        };
        switch_with(&w.parts(), "c2", SwitchWhy::Manual, 1000, &between).unwrap();
        let (outcome, _) = synced.into_inner().expect("synced at Step::Slot");
        assert_eq!(outcome, None, "refused: no outcome, so no review starts");
        let b = GearStore::load(&char_dir(&w.data, "c2"));
        let b_items = b.current.as_ref().map(|s| s.items.len());
        assert_eq!((b_items, b.settings.watch_path.as_deref()), (Some(0), Some("b.xml")), "B's gear.json keeps its own");
        assert_eq!(w.state.gear_now().current.map(|s| s.items.len()), Some(0), "and so does B's gear in place");
        assert!(GearStore::load(&char_dir(&w.data, "c1")).current.is_none(), "A's gear was not in place: not changed");
    }

    /// A sync takes the log's level only while the progress is its character's: B's sync after the switch put B's
    /// gear in place, but before the progress follows B, takes PoB's level, not A's.
    #[test]
    fn a_sync_takes_the_logs_level_only_from_its_own_characters_progress() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        let between = |step: Step| {
            if step == Step::Roster {
                let (id, _) = w.state.gear_settings();
                assert_eq!(id, "c2");
                gear::sync_store(&w.state, &w.gear, &id, SyncSource::File, Ok(POB_XML), 1000, false);
            }
        };
        switch_with(&w.parts(), "c2", SwitchWhy::Manual, 1000, &between).unwrap();
        let level = |store: GearStore| store.current.expect("synced").level;
        assert_eq!(level(GearStore::load(&char_dir(&w.data, "c2"))), Some(45), "PoB's, not A's 20 from the progress");
        let (id, _) = w.state.gear_settings();
        gear::sync_store(&w.state, &w.gear, &id, SyncSource::File, Ok(POB_XML), 1001, false);
        assert_eq!(level(w.state.gear_now()), Some(30), "the log's, once the progress is B's");
    }

    /// F2 judges by the level of the character it was pressed for: the progress's while it is that character's, else
    /// the character's record.
    #[test]
    fn f2_takes_the_level_of_the_character_it_was_pressed_for() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        let seen = std::cell::Cell::new(0);
        let between = |step: Step| {
            if step == Step::Roster {
                let origin = w.state.origin();
                assert_eq!(origin.id, "c2");
                seen.set(w.state.progress_for(&origin.id).level);
            }
        };
        switch_with(&w.parts(), "c2", SwitchWhy::Manual, 1000, &between).unwrap();
        assert_eq!(seen.get(), 30, "B's record, not A's progress at 20");
        w.state.tracking.lock().unwrap().progress.level = 33;
        assert_eq!((w.state.progress_for("c2").level, w.state.progress_for("c1").level), (33, 20));
    }

    /// A line of A whose progress step comes after a by-hand switch to B: the progress is B's by then, so the line
    /// changes nothing of A's (record, reminder, history) and nothing of B's.
    #[test]
    fn a_line_for_a_applied_after_a_switch_to_b_changes_nothing() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        b_synced(&w);
        w.line(area("G2_1"), 990);
        {
            let mut roster = w.state.roster.lock().unwrap();
            let b = roster.characters.iter_mut().find(|c| c.id == "c2").unwrap();
            b.act = Some(ActKey::Act(3));
            b.area_id = Some("G3_1".into());
        }
        let a_before = w.record("c1");
        let now = 1000 + 100_000;
        let switch_to_b = |at: Applied| {
            if at == Applied::Read {
                switch(&w.parts(), "c2", SwitchWhy::Manual, now).unwrap();
            }
        };
        let line = apply_with(&w.parts(), &area("G1_town"), now + 1, &|| true, Line::default(), &switch_to_b);
        let a = w.record("c1");
        assert_eq!((a.level, a.act, a.area_id), (a_before.level, a_before.act, a_before.area_id), "A keeps its own");
        assert!(line.nudge.is_none(), "no reminder for A at B's level: {:?}", line.nudge);
        assert!(line.cards.is_empty(), "no card for A's history: {:?}", line.cards);
        let b = w.record("c2");
        assert_eq!((b.level, b.act, b.area_id.as_deref()), (30, Some(ActKey::Act(3)), Some("G3_1")), "B keeps its own");
        let p = w.progress();
        assert_eq!((p.level, p.act, p.area_id.as_deref()), (30, Some(ActKey::Act(3)), Some("G3_1")), "the progress stays B's");
    }

    /// `switch_character` from the companion while the log thread is part-way through A's line: the switch to B comes
    /// after the progress took A's line. A's line then writes nothing of A's into B: not its level, act or last play
    /// into B's record, not its death into B's `character.json`, and no reminder worked out with B's gear.
    #[test]
    fn a_manual_switch_racing_a_log_line_keeps_a_and_b_apart() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        let mut b_gear = synced_at_level(10);
        b_gear.settings.watch_path = Some("b.xml".into());
        b_gear.save(&char_dir(&w.data, "c2")).unwrap();
        w.line(area("G2_1"), 990);
        {
            let mut roster = w.state.roster.lock().unwrap();
            let b = roster.characters.iter_mut().find(|c| c.id == "c2").unwrap();
            b.act = Some(ActKey::Act(3));
            b.area_id = Some("G3_1".into());
        }
        let b_before = w.record("c2");
        let now = 1000 + 100_000;
        let switch_to_b = |at: Applied| {
            if at == Applied::Progress {
                switch(&w.parts(), "c2", SwitchWhy::Manual, now).unwrap();
            }
        };
        for (i, event) in [level_up(A, 21), death(A)].into_iter().enumerate() {
            switch(&w.parts(), "c1", SwitchWhy::Manual, now).unwrap();
            let line = apply_with(&w.parts(), &event, now + 1 + i as i64, &|| true, Line::default(), &switch_to_b);
            assert!(line.nudge.is_none(), "no reminder for A worked out with B's gear: {:?}", line.nudge);
            assert_eq!(line.dir, char_dir(&w.data, "c1"), "A's cards go to A's history");
            assert_eq!(w.state.current_id(), "c2");
            for b in [w.record("c2"), w.disk_record("c2")] {
                assert_eq!((b.level, b.act, b.area_id.as_ref(), b.last_played), (30, b_before.act, b_before.area_id.as_ref(), None), "B keeps its own");
            }
            let p = w.progress();
            assert_eq!((p.character.as_deref(), p.level, p.act), (Some(B), 30, Some(ActKey::Act(3))), "the progress is B's");
        }
        assert!(w.state.slot.lock().unwrap().character.deaths.is_empty(), "A's death is not B's");
        assert!(characters::load_character_file(&char_dir(&w.data, "c2")).deaths.is_empty());
        assert_eq!(w.record("c1").level, 21, "A's level-up is A's");
    }

    /// A reminder is worked out with the gear of the character the line is for: none while another character is
    /// current.
    #[test]
    fn a_reminder_is_never_worked_out_with_another_characters_gear() {
        let w = World::new(&[(A, 20), (B, 30)]);
        switch(&w.parts(), "c2", SwitchWhy::Manual, 999).unwrap();
        w.state.set_gear(synced_at_level(10));
        assert_eq!(gear::nudge_for(&w.state, &w.gear, "c1", &level_up(A, 21), 21, 1000, &|| true), None);
        let b = gear::nudge_for(&w.state, &w.gear, "c2", &level_up(B, 31), 31, 1001, &|| true);
        assert!(matches!(b, Some(Nudge { why: NudgeWhy::Level { gained: 21 }, .. })), "B's own line: {b:?}");
    }

    /// Fix round 1, M4: a roster change that cannot be written leaves the changes already waiting for the minute's
    /// write still waiting, and adds none of its own.
    #[test]
    fn a_failed_roster_change_leaves_the_waiting_changes_waiting() {
        let w = World::new(&[(A, 10), (B, 20)]);
        characters::archive_in(&w.state, "c2", 1000).unwrap();
        assert!(!w.state.roster_writes.lock().unwrap().dirty, "written");
        w.state.roster.lock().unwrap().characters[0].level = 11;
        w.state.roster_writes.lock().unwrap().dirty = true;
        let roster_file = w.data.join("characters.json");
        std::fs::remove_file(&roster_file).unwrap();
        std::fs::create_dir_all(&roster_file).unwrap();
        let never = |_: &Path| -> std::io::Result<()> { panic!("no folder is deleted") };
        assert!(characters::delete_in(&w.state, "c2", 1001, &never, &never, &|| {}).is_err());
        assert!(w.state.roster_writes.lock().unwrap().dirty, "c1's level still waits");
        assert_eq!(w.record("c1").level, 11);
        assert!(w.state.has_character("c2"));
        std::fs::remove_dir(&roster_file).unwrap();
        assert!(flush_due(&w.state, 1001 + WRITE_EVERY));
        let disk = characters::load_roster(&w.data).unwrap();
        assert_eq!((disk.characters[0].level, disk.characters.len()), (11, 2));
    }

    /// A restore of the log's end holds the switch gate from its roster read to setting the progress, so a manual
    /// switch cannot come in between and leave the progress owned by A while B's records are in place (every B line
    /// would then be dropped).
    #[test]
    fn a_restore_holds_the_switch_gate_until_the_progress_is_set() {
        let w = World::new(&[(A, 10), (B, 20)]);
        let gate_held = std::cell::Cell::new(None);
        let between = || gate_held.set(Some(w.state.switch_gate.try_lock().is_err()));
        on_restore_with(&w.state, &restored(A, 12, "G2_4", &[(A, 12)], A), 2000, &between);
        assert_eq!(gate_held.get(), Some(true), "no switch can come in between");
        assert!(w.state.switch_gate.try_lock().is_ok(), "and it is let go once the restore is done");
        let t = w.state.tracking.lock().unwrap();
        assert_eq!((t.id.as_str(), t.progress.level), ("c1", 12));
    }

    /// The app closing part-way through a switch, after the roster names B but before the progress follows B: the
    /// progress is still A's, so A's record takes it and B's keeps its own.
    #[test]
    fn closing_during_a_switch_keeps_the_progress_with_its_own_character() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        w.line(level_up(A, 21), 990);
        w.line(area("G2_1"), 991);
        let between = |step: Step| {
            if step == Step::Roster {
                flush_all(&w.state, 995);
            }
        };
        switch_with(&w.parts(), "c2", SwitchWhy::Manual, 1000, &between).unwrap();
        for b in [w.record("c2"), w.disk_record("c2")] {
            assert_eq!((b.level, b.act, b.area_id), (30, None, None), "B keeps its own");
        }
        let a = w.disk_record("c1");
        assert_eq!((a.level, a.act, a.area_id.as_deref()), (21, Some(ActKey::Act(2)), Some("G2_1")));
    }

    /// "내 장비로 저장" takes an evaluation of the current character into its own gear: A's evaluation is not found
    /// while B is current, and goes into A's gear only once A is current again.
    #[test]
    fn an_evaluated_item_is_saved_into_its_own_characters_gear_only() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        let at = an_evaluation_of_a(&w);
        switch(&w.parts(), "c2", SwitchWhy::Manual, 1000).unwrap();
        assert_eq!(gear::save_evaluated(&w.state, &at, 1000), Err("저장할 평가를 찾지 못했어요.".to_string()), "A's evaluation is not B's");
        assert_eq!((worn(&w, "c1"), worn(&w, "c2")), (false, false));
        assert!(w.state.gear_now().current.is_none(), "nor B's gear in place");
        switch(&w.parts(), "c1", SwitchWhy::Manual, 1001).unwrap();
        gear::save_evaluated(&w.state, &at, 1002).unwrap();
        assert_eq!((worn(&w, "c1"), worn(&w, "c2")), (true, false), "into A's gear only");
    }

    /// A's evaluation is found while A is current, then a switch puts B in place before it is saved: refused, and
    /// neither gear changes.
    #[test]
    fn an_evaluated_item_found_before_a_switch_is_not_saved_after_it() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        let at = an_evaluation_of_a(&w);
        let between = || {
            switch(&w.parts(), "c2", SwitchWhy::Manual, 1000).unwrap();
        };
        assert_eq!(gear::save_evaluated_with(&w.state, &at, 1000, &between), Err(switching().to_string()));
        assert_eq!((worn(&w, "c1"), worn(&w, "c2")), (false, false));
        assert!(w.state.gear_now().current.is_none(), "nor B's gear in place");
    }

    /// An F2 evaluation kept in A's records, with plans read; its `at`.
    fn an_evaluation_of_a(w: &World) -> String {
        with_plans(w);
        let (_, plan) = w.state.plan_of("a.json".into()).expect("a.json in the catalog");
        let crate::hotkeys::Prepared::Ready(eval) = crate::hotkeys::prepare(BODY, Some(&plan), 10, true) else { panic!("a card") };
        let origin = w.state.origin();
        crate::hotkeys::append_record(&origin.dir, origin.build.as_deref().unwrap_or_default(), &eval.card, "app", None, None).unwrap();
        store::list_item_evals(&char_dir(&w.data, "c1"), 1)[0]["at"].as_str().unwrap().to_string()
    }

    /// Whether character `id`'s saved gear has items.
    fn worn(w: &World, id: &str) -> bool {
        GearStore::load(&char_dir(&w.data, id)).current.is_some_and(|s| !s.items.is_empty())
    }

    /// A pasted tree is kept with the build of the character it was read for: refused once a switch put another
    /// character in place, so B's checks are not touched.
    #[test]
    fn a_tree_read_for_a_is_not_kept_with_b() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        with_plans(&w);
        let code = include_str!("../../crates/coach-core/tests/fixtures/pob/solvedexile-monk-empty.txt");
        let asked = w.state.origin();
        switch(&w.parts(), "c2", SwitchWhy::Manual, 1000).unwrap();
        assert_eq!(crate::commands::import_tree(&w.state, &asked, code, 1000), Err(crate::commands::switching().to_string()));
        let tree = |id: &str, build: &str| store::load_state(&char_dir(&w.data, id)).marks.get(build).is_some_and(|m| m.character.is_some());
        assert_eq!((tree("c1", "a.json"), tree("c2", "b.json")), (false, false));
        assert!(w.state.selected_marks().character.is_none(), "nor B's checks in memory");
        crate::commands::import_tree(&w.state, &w.state.origin(), code, 1001).unwrap();
        assert_eq!((tree("c1", "a.json"), tree("c2", "b.json")), (false, true), "asked for B, kept with B's build");
    }

    #[test]
    fn log_switch_rolls_back_the_old_characters_area_to_its_last_named_line() {
        let w = World::new(&[(A, 20), (B, 30)]);
        w.line(area("G2_1"), 1000);
        w.line(level_up(A, 21), 1001);
        // B logged in: area lines carry no name, so the app still counts them for A.
        w.line(area("G3_1"), 1002);
        w.line(area("G3_2"), 1003);
        assert_eq!(w.record("c1").area_id.as_deref(), Some("G3_2"));
        w.line(level_up(B, 31), 1004);
        for a in [w.record("c1"), w.disk_record("c1")] {
            assert_eq!((a.act, a.area_id.as_deref(), a.level), (Some(ActKey::Act(2)), Some("G2_1"), 21));
        }
        // B goes on where the log is.
        let p = w.progress();
        assert_eq!((p.character.as_deref(), p.level, p.area_id.as_deref(), p.act), (Some(B), 31, Some("G3_2"), Some(ActKey::Act(3))));
        let b = w.record("c2");
        assert_eq!((b.named_act, b.named_area_id.as_deref()), (Some(ActKey::Act(3)), Some("G3_2")));
    }

    #[test]
    fn rapid_switches_keep_both_levels_and_last_played() {
        let w = World::new(&[(A, 10), (B, 5)]);
        w.line(level_up(A, 11), 1000);
        w.line(level_up(B, 6), 1010); // A → B
        w.line(level_up(B, 7), 1015);
        assert_eq!(w.disk_record("c2").level, 6, "B's own line waits for the minute");
        w.line(level_up(A, 12), 1020); // B → A within the minute: B's waiting write happens now
        let disk = w.disk();
        let rec = |id: &str| disk.characters.iter().find(|c| c.id == id).unwrap().clone();
        assert_eq!(disk.current.as_deref(), Some("c1"));
        assert_eq!((rec("c2").level, rec("c2").last_played), (7, Some(1015)));
        assert_eq!((rec("c1").level, rec("c1").last_played), (12, Some(1020)));
        // A's next line waits again: written a minute after the last write, or when the app closes.
        w.line(level_up(A, 13), 1030);
        flush_due(&w.state, 1079);
        assert_eq!(w.disk_record("c1").level, 12);
        flush_due(&w.state, 1080);
        assert_eq!((w.disk_record("c1").level, w.disk_record("c1").last_played), (13, Some(1030)));
        w.line(level_up(A, 14), 1090);
        flush_all(&w.state, 1091);
        assert_eq!(w.disk_record("c1").level, 14);
        assert_eq!(w.disk_record("c2").level, 7);
    }

    #[test]
    fn party_member_level_up_does_not_nudge_gear() {
        let w = World::new(&[(A, 12)]);
        w.state.set_gear(synced_at_level(10));
        let friend = w.line(level_up("TestChar", 40), 5000);
        assert!(friend.nudge.is_none(), "{:?}", friend.nudge);
        assert_eq!(w.progress().level, 12);
        assert_eq!(w.progress().character.as_deref(), Some(A));
        assert!(w.state.roster.lock().unwrap().seen.iter().any(|s| s.name == "TestChar" && s.level == 40));
        // The character's own level-up still counts: 5 levels since the sync at 10.
        let mine = w.line(level_up(A, 15), 5001);
        assert!(matches!(mine.nudge, Some(Nudge { why: NudgeWhy::Level { gained: 5 }, .. })), "{:?}", mine.nudge);
    }

    /// Gear synced at t=1000 at `level`.
    fn synced_at_level(level: u8) -> GearStore {
        let snapshot = GearSnapshot {
            source: SyncSource::Code,
            synced_at: 1000,
            level: Some(level),
            items: Default::default(),
            flasks: Vec::new(),
            charms: Vec::new(),
            pob: None,
        };
        let mut store = GearStore::default();
        store.current = Some(snapshot);
        store
    }

    /// Spec 6.4 #6: until a name is registered, the unnamed first character follows the log as the app did before
    /// characters, and the names are listed for registering.
    #[test]
    fn unnamed_first_character_follows_the_log_and_notes_the_name() {
        let w = World::new(&[(A, 1)]);
        {
            let mut roster = w.state.roster.lock().unwrap();
            roster.characters[0].name = None;
            roster.hidden.push("HiddenChar".into());
        }
        let start = on_restore(&w.state, &restored("TestChar", 12, "G1_4", &[("TestChar", 12)], "TestChar"), 1000);
        assert_eq!(start, Start::default());
        let p = w.progress();
        assert_eq!((p.character.as_deref(), p.level), (Some("TestChar"), 12), "the log's character, as before");
        w.state.set_gear(synced_at_level(5));
        let line = w.line(level_up("TestChar", 13), 2000);
        assert!(!line.cards.is_empty(), "the level-up card");
        assert!(matches!(line.nudge, Some(Nudge { why: NudgeWhy::Level { gained: 8 }, .. })), "{:?}", line.nudge);
        assert!(line.roster_changed);
        assert_eq!(w.progress().level, 13);
        let c1 = w.record("c1");
        assert_eq!((c1.name, c1.level), (None, 13), "the records still go to c1, which keeps no name until registered");
        let seen = |name: &str| w.state.roster.lock().unwrap().seen.iter().find(|s| s.name == name).map(|s| s.level);
        assert_eq!(seen("TestChar"), Some(13), "listed in '로그에서 본 이름'");
        w.line(death("TestChar"), 2001);
        assert_eq!(w.state.slot.lock().unwrap().character.deaths.len(), 1);
        // Hidden names stay ignored.
        w.line(level_up("HiddenChar", 40), 2002);
        assert_eq!((w.progress().level, seen("HiddenChar")), (13, None));
        // Another name once the log's character is known: listed, but the progress keeps following TestChar, so it
        // makes no reminder and no death mark.
        let friend = w.line(level_up("Friend", 50), 2003);
        assert!(friend.nudge.is_none(), "{:?}", friend.nudge);
        w.line(death("Friend"), 2004);
        assert_eq!((w.progress().level, seen("Friend")), (13, Some(50)));
        assert_eq!(w.state.slot.lock().unwrap().character.deaths.len(), 1);
    }

    /// `characters-changed` is sent for what the character list shows; a last play only once it is written.
    #[test]
    fn characters_changed_only_when_the_list_shows_something_new() {
        let w = World::new(&[(A, 10), (B, 20)]);
        w.state.roster.lock().unwrap().auto_switch = false;
        let shown = |event: LogEvent, now: i64| w.line(event, now).roster_changed;
        assert!(shown(area("G1_1"), 1000), "an act, and the first write of the last play");
        assert!(!shown(area("G1_2"), 1010), "a last play held back is not shown yet");
        assert!(!shown(death(A), 1015));
        assert!(shown(level_up(A, 11), 1020), "a level");
        assert!(shown(area("G2_1"), 1025), "an act");
        assert!(shown(level_up("TestChar", 5), 1030), "a newly seen name");
        assert!(!shown(level_up("TestChar", 5), 1031), "the same name and level again");
        assert!(shown(level_up(B, 21), 1035), "another character's level");
        assert!(!shown(death(B), 1036), "another character's last play, held back");
        assert!(!flush_due(&w.state, 1059));
        assert!(flush_due(&w.state, 1060), "the held-back write shows the last plays");
        assert!(!flush_due(&w.state, 1061), "nothing left to write");
    }

    fn answer(text: &str) -> ChatAnswer {
        ChatAnswer { text: text.into(), sources: Vec::new(), model: "Claude", provider: Provider::Claude, skips: Vec::new() }
    }

    fn texts(w: &World, id: &str) -> Vec<String> {
        turns(w, id).into_iter().map(|t| t.text).collect()
    }

    fn turns(w: &World, id: &str) -> Vec<coach_core::prompts::ChatTurn> {
        w.chat.turns(id, &char_dir(&w.data, id))
    }

    fn remember(w: &World, id: &str, question: &str, answer: &ChatAnswer) {
        w.chat.remember(id, &char_dir(&w.data, id), question, answer);
    }

    #[test]
    fn chat_history_is_kept_per_character() {
        let w = World::new(&[(A, 20), (B, 30)]);
        remember(&w, &w.state.current_id(), "A의 질문", &answer("A에게 한 답"));
        w.line(level_up(B, 31), 1000);
        assert!(turns(&w, &w.state.current_id()).is_empty(), "B starts with no conversation");
        remember(&w, &w.state.current_id(), "B의 질문", &answer("B에게 한 답"));
        w.line(level_up(A, 21), 1001);
        assert_eq!(texts(&w, &w.state.current_id()), ["A의 질문", "A에게 한 답"]);
        assert_eq!(texts(&w, "c2"), ["B의 질문", "B에게 한 답"]);
    }

    fn restored(character: &str, level: u8, area: &str, names: &[(&str, u8)], last_named: &str) -> Restored {
        Restored {
            character: Some(character.into()),
            level: Some(level),
            area_id: Some(area.into()),
            names: names.iter().map(|(n, l)| SeenName { name: n.to_string(), class: Some("몽크".into()), level: Some(*l) }).collect(),
            last_named: Some(last_named.into()),
        }
    }

    #[test]
    fn startup_switches_to_the_last_named_registered_character() {
        let w = World::build(&[(A, 10), (B, 20)], two_builds);
        // While the app was off, A reached 11 and then B was played up to 24.
        let start = on_restore(&w.state, &restored(B, 24, "G3_2", &[(B, 24), (A, 11)], B), 2000);
        assert_eq!(start, Start { switch_to: Some("c2".into()), notice: None });
        assert_eq!(w.record("c1").level, 11, "the log's higher level is taken");
        let switched = switch(&w.parts(), "c2", SwitchWhy::Startup, 2000).unwrap().expect("a switch");
        assert_eq!(switched, Switched { id: "c2".into(), from: Some("c1".into()), why: SwitchWhy::Startup });
        let p = w.progress();
        assert_eq!((p.character.as_deref(), p.level, p.area_id.as_deref(), p.act), (Some(B), 24, Some("G3_2"), Some(ActKey::Act(3))));
        assert_eq!(w.selected_build().as_deref(), Some("b.json"));
        let disk = w.disk();
        assert_eq!(disk.current.as_deref(), Some("c2"));
        assert_eq!(disk.characters.iter().map(|c| c.level).collect::<Vec<_>>(), [11, 24]);
        // A's saved place is not taken from the log, which was B's.
        assert_eq!((w.record("c1").act, w.record("c1").area_id), (None, None));
    }

    #[test]
    fn startup_keeps_current_when_last_named_is_unregistered() {
        let w = World::new(&[(A, 10), (B, 20)]);
        let start = on_restore(&w.state, &restored(A, 12, "G2_4", &[("TestChar", 5), (A, 12)], "TestChar"), 2000);
        assert_eq!(start, Start { switch_to: None, notice: Some(StartupNotice { current: "c1".into(), count: 2 }) });
        assert_eq!(w.state.current_id(), "c1");
        let p = w.progress();
        assert_eq!((p.character.as_deref(), p.level, p.area_id.as_deref()), (Some(A), 12, Some("G2_4")));
        for roster in [w.state.roster.lock().unwrap().clone(), w.disk()] {
            assert_eq!(roster.characters[0].level, 12);
            assert_eq!(roster.seen.iter().map(|s| (s.name.as_str(), s.level)).collect::<Vec<_>>(), [("TestChar", 5)]);
        }
    }

    #[test]
    fn startup_does_not_switch_to_an_archived_character_or_with_auto_switch_off() {
        let w = World::new(&[(A, 10), (B, 20), ("TestChar", 5)]);
        w.state.roster.lock().unwrap().characters[1].archived = true;
        let start = on_restore(&w.state, &restored(B, 24, "G3_2", &[(B, 24)], B), 2000);
        assert_eq!(start, Start { switch_to: None, notice: Some(StartupNotice { current: "c1".into(), count: 2 }) });
        assert_eq!(w.record("c2").level, 24, "an archived character's level is still kept up");
        w.state.roster.lock().unwrap().auto_switch = false;
        let start = on_restore(&w.state, &restored("TestChar", 6, "G1_2", &[("TestChar", 6)], "TestChar"), 2001);
        assert_eq!(start.switch_to, None);
        let one = World::new(&[(A, 10)]);
        assert_eq!(on_restore(&one.state, &restored(A, 10, "G1_2", &[(A, 10)], A), 2000), Start::default(), "one character: no notice");
    }

    #[test]
    fn manual_switch_takes_the_characters_saved_act() {
        let w = World::new(&[(A, 20), (B, 30)]);
        {
            let mut roster = w.state.roster.lock().unwrap();
            roster.characters[1].act = Some(ActKey::Act(3));
            roster.characters[1].area_id = Some("G3_5".into());
        }
        w.line(area("G2_1"), 1000);
        let switched = switch(&w.parts(), "c2", SwitchWhy::Manual, 1001).unwrap().expect("a switch");
        assert_eq!(switched.why, SwitchWhy::Manual);
        let p = w.progress();
        assert_eq!((p.character.as_deref(), p.level, p.act, p.area_id.as_deref()), (Some(B), 30, Some(ActKey::Act(3)), Some("G3_5")));
        let a = w.disk_record("c1");
        assert_eq!((a.act, a.area_id.as_deref()), (Some(ActKey::Act(2)), Some("G2_1")), "A keeps where it was");
        assert!(w.line(area("G1_1"), 1002).cards.is_empty(), "the next area line makes no act card");
        assert_eq!(switch(&w.parts(), "c2", SwitchWhy::Manual, 1003), Ok(None), "already current");
        w.state.roster.lock().unwrap().characters[0].archived = true;
        assert!(switch(&w.parts(), "c1", SwitchWhy::Manual, 1004).is_err(), "an archived character is not switched to");
        assert!(switch(&w.parts(), "c9", SwitchWhy::Manual, 1005).is_err());
    }

    #[test]
    fn switch_notice_never_enters_cards_or_chat_context() {
        let w = World::new(&[(A, 22), (B, 22)]);
        remember(&w, "c2", "질문", &answer("답"));
        let line = w.line(level_up(B, 23), 3000);
        let switched = line.switched.as_ref().expect("B's level-up switches to B");
        assert!(!line.cards.is_empty());
        for card in &line.cards {
            crate::watch::record_card(&line.dir, card).unwrap();
        }
        let mut texts = vec![serde_json::to_string(switched).unwrap()];
        for id in ["c1", "c2"] {
            texts.push(serde_json::to_string(&store::list_events(&char_dir(&w.data, id), &store::today())).unwrap());
        }
        let (_, plan, ctx) = crate::chat::context(&w.state);
        assert!(ctx.recent_events.iter().any(|e| e.contains("23")), "today's cards are in the context: {:?}", ctx.recent_events);
        let request = chat_request(plan.as_deref(), &ctx, &turns(&w, &w.state.current_id()), "지금 뭘 하면 돼요?");
        texts.extend([request.system, request.build_context, request.history, request.question]);
        for text in &texts {
            for name in [A, B] {
                assert!(!text.contains(name), "{name} in {text}");
            }
        }
    }

    #[test]
    fn refusals_to_switch_are_localized() {
        let w = World::new(&[(A, 40), (B, 20)]);
        w.state.roster.lock().unwrap().archive("c2").unwrap();
        coach_core::Lang::En.with(|| {
            assert_eq!(switch(&w.parts(), "c2", SwitchWhy::Manual, 1000),
                Err("This character is archived. Restore it before switching.".into()));
            assert_eq!(switch(&w.parts(), "c9", SwitchWhy::Manual, 1000), Err("Character not found.".into()));
            assert_eq!(old_layout_switch(), "Cannot switch characters right now because record migration to per-character folders failed. Please restart the app.");
            assert_eq!(switching(), "A character switch was in progress. Please try again.");
        });
    }

    #[test]
    fn old_layout_never_switches_registers_or_makes_character_folders() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().to_path_buf();
        std::fs::write(data.join("settings.json"), format!(r#"{{"character":"{A}"}}"#)).unwrap();
        let state = AppState::new(data.clone(), None, Records::OldLayout);
        let gear = Gear::default();
        let parts = Parts { state: &state, gear: &gear };
        let start = on_restore(&state, &restored(A, 10, "G1_2", &[(B, 30), (A, 10)], B), 1000);
        assert_eq!(start, Start::default());
        assert_eq!(switch(&parts, "c2", SwitchWhy::Manual, 1001), Err(old_layout_switch().to_string()));
        let line = on_line(&parts, &level_up(B, 31), 1002, &|| true);
        assert!(line.switched.is_none());
        on_line(&parts, &level_up(A, 11), 1003, &|| true);
        on_line(&parts, &death(A), 1004, &|| true);
        let p = state.tracking.lock().unwrap().progress.clone();
        assert_eq!((p.character.as_deref(), p.level), (Some(A), 11), "the old run follows the settings' character");
        assert!(state.roster.lock().unwrap().seen.iter().any(|s| s.name == B), "seen in memory only");
        flush_all(&state, 1005);
        assert!(!data.join("characters").exists());
        assert!(!data.join("characters.json").exists());
        assert_eq!(characters::load_character_file(&data).deaths.len(), 1, "the old layout's own character.json");
    }

    /// A page rendered for A writes nothing into B once B is current (Task 11): each write a page makes carries the
    /// id it was rendered for and is refused with the switching text, and B stays as it was.
    #[test]
    fn a_page_for_a_writes_nothing_into_b_once_b_is_current() {
        use crate::commands::{import_tree_for, mark, set_level_of, switching};
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        with_plans(&w);
        switch(&w.parts(), "c2", SwitchWhy::Manual, 1000).unwrap();
        let refused = Err(switching().to_string());
        assert_eq!(mark(&w.state, "c1", |m| { m.targets_done.insert("n-x".into()); }), refused, "mark_target / mark_gem");
        assert_eq!(mark(&w.state, "c1", |m| m.character = None), refused, "clear_character_tree");
        let code = include_str!("../../crates/coach-core/tests/fixtures/pob/solvedexile-monk-empty.txt");
        assert_eq!(import_tree_for(&w.state, "c1", code, 1001), refused, "import_character_tree");
        assert_eq!(set_level_of(&w.state, "c1", 77), refused, "set_level");
        assert_eq!(w.state.gear_settings_of("c1").map(|_| ()), refused, "gear_sync_now");
        assert_eq!(done(&w.state.selected_marks()), vec!["n-b".to_string()], "B's checks in memory");
        assert_eq!(saved_done(&w.data, "c2", "b.json"), vec!["n-b".to_string()], "B's checks on disk");
        assert_eq!(saved_done(&w.data, "c1", "a.json"), vec!["n-a".to_string()], "A's checks on disk");
        assert!(w.state.selected_marks().character.is_none(), "no tree with B");
        assert_eq!(w.progress().level, 30, "B's level");
        // The same writes with B's id go through.
        mark(&w.state, "c2", |m| { m.targets_done.insert("n-x".into()); }).unwrap();
        set_level_of(&w.state, "c2", 31).unwrap();
        assert_eq!(w.progress().level, 31);
        assert!(w.state.gear_settings_of("c2").is_ok());
    }

    /// A build picked for a character goes into that character's records only: B's in memory while B is current,
    /// A's folder while it is not (settings › 캐릭터 picks a build on any row, and a build tab left open for A writes
    /// A, never B).
    #[test]
    fn a_build_picked_for_a_goes_into_a_and_never_into_b() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        switch(&w.parts(), "c2", SwitchWhy::Manual, 1000).unwrap();
        assert_eq!(characters::select_build_in(&w.state, "c1", "x.json"), Ok(false), "A is not current");
        assert_eq!(w.selected_build().as_deref(), Some("b.json"), "B keeps its build");
        assert_eq!(characters::load_character_file(&char_dir(&w.data, "c2")).selected_build.as_deref(), Some("b.json"));
        assert_eq!(characters::load_character_file(&char_dir(&w.data, "c1")).selected_build.as_deref(), Some("x.json"));
        assert_eq!(characters::select_build_in(&w.state, "c2", "y.json"), Ok(true), "B is current");
        assert_eq!(w.selected_build().as_deref(), Some("y.json"));
        assert_eq!(characters::load_character_file(&char_dir(&w.data, "c2")).selected_build.as_deref(), Some("y.json"));
        assert!(characters::select_build_in(&w.state, "c9", "z.json").is_err(), "no such character");
        switch(&w.parts(), "c1", SwitchWhy::Manual, 1001).unwrap();
        assert_eq!(w.selected_build().as_deref(), Some("x.json"), "A comes back with the build picked for it");
    }

    /// The start-up line and switch can be sent before the window listens: they wait to be read once.
    #[test]
    fn the_start_up_notice_waits_to_be_read_once() {
        let w = World::new(&[(A, 20), (B, 30)]);
        assert_eq!(take_startup(&w.state), Startup::default(), "nothing yet");
        let notice = StartupNotice { current: "c1".into(), count: 2 };
        keep_startup(&w.state, Startup { notice: Some(notice.clone()), switched: None });
        assert_eq!(take_startup(&w.state), Startup { notice: Some(notice), switched: None });
        assert_eq!(take_startup(&w.state), Startup::default(), "read once");
        let switched = Switched { id: "c2".into(), from: Some("c1".into()), why: SwitchWhy::Startup };
        keep_startup(&w.state, Startup { notice: None, switched: Some(switched.clone()) });
        let json = serde_json::to_value(take_startup(&w.state)).unwrap();
        assert_eq!(json, serde_json::json!({ "notice": null, "switched": switched }));
    }

    /// The notice over the game (spec 6.3): only for a switch from the log, only with "바꿀 때 게임 위에 짧게 알리기"
    /// on; it names the character and its build, and is never a card.
    #[test]
    fn the_game_notice_comes_only_for_a_log_switch_with_the_setting_on() {
        let w = World::build(&[(A, 20), (B, 30)], two_builds);
        with_plans(&w);
        let line = w.line(level_up(B, 31), 1000);
        let switched = line.switched.clone().expect("B's level-up switches to B");
        let title = w.state.builds.lock().unwrap().name("b.json").expect("b.json is read");
        let notice = notice_for(&w.state, &switched).expect("a notice");
        assert_eq!(notice.title_ko, format!("캐릭터: {B}"));
        assert_eq!(notice.body_ko, format!("F2 평가는 이 캐릭터의 빌드({title})로 해요"));
        assert!(line.cards.iter().all(|c| !serde_json::to_string(c).unwrap().contains(B)), "not a card");
        for why in [SwitchWhy::Manual, SwitchWhy::Startup] {
            assert_eq!(notice_for(&w.state, &Switched { why, ..switched.clone() }), None, "{why:?}");
        }
        w.state.roster.lock().unwrap().toast_on_switch = false;
        assert_eq!(notice_for(&w.state, &switched), None, "the setting is off");
    }
}
