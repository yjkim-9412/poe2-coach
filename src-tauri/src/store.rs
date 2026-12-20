//! What the app keeps between runs, in its data folder (`%APPDATA%\com.poe2coach.app`):
//! `settings.json`, `state.json` and `history/events-YYYY-MM-DD.jsonl`.

use coach_core::Lang;
use crate::ai::Provider;
use crate::overlay::Corner;
use coach_core::progress::Marks;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardMode {
    /// Cards over the game window.
    #[default]
    Overlay,
    /// Windows notifications, for when the overlay cannot show over the game (spec 4.3 #4).
    Toast,
}

/// Which AI answers the chat (spec 2026-12-20 5.4). Auto asks Claude, Codex, then agy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatAi {
    #[default]
    Auto,
    Claude,
    Codex,
    Agy,
}

impl ChatAi {
    /// The AI picked by hand, or `None` on auto.
    pub fn provider(self) -> Option<Provider> {
        match self {
            ChatAi::Auto => None,
            ChatAi::Claude => Some(Provider::Claude),
            ChatAi::Codex => Some(Provider::Codex),
            ChatAi::Agy => Some(Provider::Agy),
        }
    }
}

/// Which evaluation a press of the evaluation key gets (design 2026-12-19-item-eval-tiers 5.1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemEvalMode {
    /// Quick in the story, detailed from the endgame (maps) on.
    #[default]
    Auto,
    /// Detailed from `eval_level` on.
    Level,
    /// Always quick: the app alone, no AI.
    Short,
    /// Always detailed: the app's figures, then the AI.
    Detailed,
}

/// Where the detailed evaluation starts by level: the level mode's default, and the auto mode's line when the
/// area is unknown (design 2026-12-19-item-eval-tiers 5.1).
pub const DEFAULT_EVAL_LEVEL: u8 = 65;

/// Missing fields take their defaults, so older settings files keep working.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Lang,
    pub log_path: PathBuf,
    pub corner: Corner,
    pub hotkey_eval: String,
    /// Evaluates one item in the detailed mode, whatever `item_eval_mode` says.
    pub hotkey_eval_detailed: String,
    pub hotkey_toggle: String,
    pub hotkey_reference: String,
    pub hotkey_guide: String,
    pub guide_pinned: bool,
    pub guide_on_level: bool,
    pub gem_alerts: bool,
    pub hotkey_gem_next: String,
    pub hotkey_gem_done: String,
    pub item_eval_mode: ItemEvalMode,
    /// The level the `Level` mode turns detailed at.
    pub eval_level: u8,
    pub card_mode: CardMode,
    /// Read from an old settings file for the move into the first character's folder (spec 6.8). Kept
    /// in the file until the move has committed, then cleared; the roster's current character is followed now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character: Option<String>,
    /// Read from an old settings file for the same move, kept and cleared the same way; the choice now lives in the character's `character.json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_build: Option<String>,
    /// Set from the chat tab only.
    pub chat_ai: ChatAi,
    /// Which default key layout the file was saved under. Files from before the field are layout 1.
    #[serde(default = "legacy_keys")]
    pub keys_version: u8,
    /// This run moved old default keys to the new ones: the overlay says so once.
    #[serde(skip)]
    pub moved_keys: bool,
}

/// The default key layout: F2 item, F3 guide, F4 hide (design 2026-12-20 overlay keys, plan A).
pub const KEYS_VERSION: u8 = 2;

fn legacy_keys() -> u8 { 1 }

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: Lang::Ko,
            log_path: crate::paths::default_log(Lang::Ko),
            corner: Corner::default(),
            hotkey_eval: "F2".into(),
            hotkey_eval_detailed: "Shift+F2".into(),
            hotkey_toggle: "F4".into(),
            hotkey_reference: "Ctrl+F2".into(),
            hotkey_guide: "F3".into(),
            guide_pinned: false,
            guide_on_level: true,
            gem_alerts: true,
            hotkey_gem_next: "Shift+F3".into(),
            hotkey_gem_done: "Ctrl+F3".into(),
            item_eval_mode: ItemEvalMode::default(),
            eval_level: DEFAULT_EVAL_LEVEL,
            card_mode: CardMode::default(),
            character: None,
            selected_build: None,
            chat_ai: ChatAi::Auto,
            keys_version: KEYS_VERSION,
            moved_keys: false,
        }
    }
}

type Key = tauri_plugin_global_shortcut::Shortcut;

fn key(text: &str) -> Option<Key> {
    text.trim().parse().ok()
}

impl Settings {
    fn keys(&self) -> [&String; 7] {
        [&self.hotkey_toggle, &self.hotkey_eval, &self.hotkey_eval_detailed, &self.hotkey_reference,
            &self.hotkey_guide, &self.hotkey_gem_next, &self.hotkey_gem_done]
    }

    /// Whether `text` is a key no action uses.
    fn free(&self, text: &str) -> bool {
        let wanted = key(text);
        wanted.is_some() && !self.keys().iter().any(|k| key(k) == wanted)
    }

    /// Moves the keys still on layout 1's defaults to layout 2's, unless that would take a key the player
    /// gave another action. Returns whether anything the player used moved.
    fn move_default_keys(&mut self) -> bool {
        if self.keys_version >= KEYS_VERSION { return false; }
        self.keys_version = KEYS_VERSION;
        let mut moved = false;
        if key(&self.hotkey_toggle) == key("F3") && self.free("F4") {
            self.hotkey_toggle = "F4".into();
            moved = true;
        }
        if key(&self.hotkey_gem_done) == key("Ctrl+Shift+F3") && self.free("Ctrl+F3") {
            self.hotkey_gem_done = "Ctrl+F3".into();
            moved = true;
        }
        // A missing field already took the new default; give way to the player's own keys.
        if key(&self.hotkey_gem_done) == key("Ctrl+F3") && key(&self.hotkey_guide) == key("Ctrl+F3") {
            self.hotkey_gem_done = "Ctrl+Shift+F3".into();
        }
        if key(&self.hotkey_guide) == key("F3") && key(&self.hotkey_toggle) == key("F3") {
            self.hotkey_guide.clear();
        }
        if self.hotkey_guide.trim().is_empty() && self.free("F3") {
            self.hotkey_guide = "F3".into();
            moved = true;
        }
        moved
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// What the player marked as done, per build file name.
    pub marks: HashMap<String, Marks>,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub passive_bases: HashMap<String, crate::passives::Baseline>,
}

/// How many deaths a character keeps.
pub const DEATH_MARKS_KEPT: usize = 200;

/// One death, to count the deaths of the current stage (the level range of the selected build's stage).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeathMark {
    pub level: u8,
    /// Unix seconds.
    pub at: i64,
}

/// Why the tree in a character's PoB file was not kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum TreeFailure {
    /// Nothing to keep it with: no build selected, or another character or build in place by then.
    Skipped,
    /// It does not fit the selected build (the reason a paste gets), or the file holds no tree. Reading the same file
    /// again cannot help.
    Unfit(coach_core::roadmap::TreeError),
    /// `state.json` could not be saved; nothing changed, in memory either. Trying again may help.
    Unsaved(String),
    /// Older character files stored the full Korean error string.
    #[serde(untagged)]
    Legacy(String),
}

impl TreeFailure {
    pub fn message(&self) -> Option<String> {
        match self {
            Self::Skipped => None,
            Self::Unfit(error) => Some(error.to_string()),
            Self::Unsaved(e) => Some(tr_format!("패시브 트리를 저장하지 못했어요: {e}", "Could not save passive tree: {e}")),
            Self::Legacy(text) => Some(Lang::current().display(Some(text), "").to_owned()),
        }
    }
}

/// The Path of Building file a character is linked to (spec 6.6). Found files are linked unconfirmed and never read
/// into the gear or tree before the player confirms them ([맞아요]); a file the player chose is confirmed at once.
/// `path` is compared as Windows names files (`pob_pick::same_file`), so a file linked to one character is not offered
/// to another by another name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PobLink {
    pub path: String,
    pub confirmed: bool,
    pub chosen_by_user: bool,
    /// The file's modified time (Unix milliseconds) when it was last read into the gear and tree: a file whose time
    /// differs is read again (when it changes, when the character becomes current, at start-up).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imported: Option<i64>,
    /// While the confirmed file is missing: another file found for the character, asked about ("이 파일이 맞나요?")
    /// and read only once confirmed. The missing one stays linked until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<String>,
    /// Why the tree in the file was not kept at the last read (it does not fit the selected build, or it could not be
    /// saved), shown on the sync line until the file is read again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tree_error: Option<TreeFailure>,
}

impl PobLink {
    /// A file found for the character, waiting for [맞아요].
    pub fn found(path: String) -> PobLink {
        PobLink { path, confirmed: false, chosen_by_user: false, imported: None, proposed: None, tree_error: None }
    }

    /// A file the player chose: confirmed, and never replaced by what is found.
    pub fn chosen(path: String) -> PobLink {
        PobLink { confirmed: true, chosen_by_user: true, ..PobLink::found(path) }
    }
}

/// What belongs to one character beyond `state.json` and `gear.json` (spec 6.2): `character.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CharacterFile {
    /// File name in the agent folder's `builds`.
    pub selected_build: Option<String>,
    /// The latest `DEATH_MARKS_KEPT` deaths, oldest first.
    pub deaths: Vec<DeathMark>,
    pub pob: Option<PobLink>,
    /// The player chose "빌드 코드로 동기화" for this character: no PoB file is looked for (spec 6.6 #5). Cleared when
    /// they confirm or choose a file.
    pub code_chosen: bool,
}

impl CharacterFile {
    /// Keeps only the latest `DEATH_MARKS_KEPT` deaths.
    pub fn add_death(&mut self, mark: DeathMark) {
        self.deaths.push(mark);
        if self.deaths.len() > DEATH_MARKS_KEPT {
            let extra = self.deaths.len() - DEATH_MARKS_KEPT;
            self.deaths.drain(..extra);
        }
    }

    /// Deaths at levels `from..=to`.
    pub fn deaths_in(&self, from: u8, to: u8) -> usize {
        self.deaths.iter().filter(|d| (from..=to).contains(&d.level)).count()
    }
}

const SETTINGS_FILE: &str = "settings.json";
const STATE_FILE: &str = "state.json";

/// A missing or unreadable file gives the defaults.
pub(crate) fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Writes a temporary file and renames it, so a crash never leaves half a file.
pub(crate) fn save_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(value)?)?;
    std::fs::rename(&tmp, path)
}

pub fn load_settings(dir: &Path) -> Settings {
    let path = dir.join(SETTINGS_FILE);
    let json: serde_json::Value = load_json(&path);
    let has_log = json.get("log_path").is_some();
    let mut s: Settings = serde_json::from_value(json).unwrap_or_default();
    if !has_log {
        s.log_path = crate::paths::default_log(s.language);
    }
    if s.keys_version < KEYS_VERSION && path.exists() {
        s.moved_keys = s.move_default_keys();
        // Save at once, so the move and its notice happen once. A failed save only repeats them next run.
        if let Err(e) = save_json(&path, &s) {
            s.language.with(|| eprintln!("{}", tr_format!("바뀐 기본 단축키를 저장하지 못했어요: {e}", "Could not save migrated default hotkeys: {e}")));
        }
    }
    // An older configuration may already use the new default for another action.
    if let Ok(reference) = s.hotkey_reference.trim().parse::<tauri_plugin_global_shortcut::Shortcut>() {
        if [&s.hotkey_toggle, &s.hotkey_eval, &s.hotkey_eval_detailed, &s.hotkey_guide]
            .iter().any(|k| k.trim().parse().ok() == Some(reference))
        {
            s.hotkey_reference.clear();
        }
    }
    let mut taken: Vec<tauri_plugin_global_shortcut::Shortcut> =
        [&s.hotkey_toggle, &s.hotkey_eval, &s.hotkey_eval_detailed, &s.hotkey_guide, &s.hotkey_reference]
            .iter().filter_map(|k| k.trim().parse().ok()).collect();
    for field in [&mut s.hotkey_gem_next, &mut s.hotkey_gem_done] {
        if let Ok(key) = field.trim().parse() {
            if taken.contains(&key) { field.clear(); } else { taken.push(key); }
        }
    }
    // Older versions could persist a level outside the playable range.
    if !(1..=100).contains(&s.eval_level) {
        s.eval_level = DEFAULT_EVAL_LEVEL;
    }
    s
}

pub fn save_settings(dir: &Path, s: &Settings) -> io::Result<()> {
    if !(1..=100).contains(&s.eval_level) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, tr!("상세 평가 시작 레벨은 1부터 100까지예요.", "Detailed evaluation start level must be between 1 and 100.")));
    }
    save_json(&dir.join(SETTINGS_FILE), s)
}

pub fn load_state(dir: &Path) -> State {
    load_json(&dir.join(STATE_FILE))
}

pub fn save_state(dir: &Path, s: &State) -> io::Result<()> {
    save_json(&dir.join(STATE_FILE), s)
}

/// How history files name a day.
const DAY: &str = "%Y-%m-%d";

/// Now, Unix seconds.
pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Today's date in local time (`YYYY-MM-DD`).
pub fn today() -> String {
    chrono::Local::now().format(DAY).to_string()
}

/// Appends one JSON line to a history file.
fn append_line(path: &Path, line: &serde_json::Value) -> io::Result<()> {
    std::fs::create_dir_all(path.parent().expect("history files have a folder"))?;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{line}")
}

fn events_file(dir: &Path, day: &str) -> PathBuf {
    dir.join("history").join(format!("events-{day}.jsonl"))
}

/// Appends one event, stamped with the local time, to today's file.
pub fn append_event(dir: &Path, event: &serde_json::Value) -> io::Result<()> {
    let now = chrono::Local::now();
    let line = serde_json::json!({ "at": now.to_rfc3339(), "event": event });
    append_line(&events_file(dir, &now.format(DAY).to_string()), &line)
}

/// The events of one day (`YYYY-MM-DD`), oldest first. Lines that do not parse are skipped.
pub fn list_events(dir: &Path, day: &str) -> Vec<serde_json::Value> {
    std::fs::read_to_string(events_file(dir, day))
        .map(|t| t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect())
        .unwrap_or_default()
}

/// Item evaluations, newest last (spec 6.9).
fn items_file(dir: &Path) -> PathBuf {
    dir.join("history").join("items.jsonl")
}

/// Appends one item evaluation, stamped with the local time.
pub fn append_item_eval(dir: &Path, eval: &serde_json::Value) -> io::Result<()> {
    let mut line = eval.clone();
    line["at"] = serde_json::json!(chrono::Local::now().to_rfc3339());
    append_line(&items_file(dir), &line)
}

/// The last `limit` item evaluations, newest first. Lines that do not parse are skipped.
pub fn list_item_evals(dir: &Path, limit: usize) -> Vec<serde_json::Value> {
    let text = std::fs::read_to_string(items_file(dir)).unwrap_or_default();
    // A quick card can be promoted to AI. Keep the file append-only and expose
    // only the latest revision of that press. Legacy records have no evalId.
    let mut seen = std::collections::HashSet::new();
    text.lines().rev().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|r| r["evalId"].as_str().is_none_or(|id| seen.insert(id.to_owned())))
        .take(limit).collect()
}

/// Past item evaluations, newest first and at most `limit`, given to `each` until it says to stop (`false`).
pub fn scan_item_evals(dir: &Path, limit: usize, mut each: impl FnMut(serde_json::Value) -> bool) {
    let Ok(text) = std::fs::read_to_string(items_file(dir)) else { return };
    for eval in text.lines().rev().filter_map(|l| serde_json::from_str(l).ok()).take(limit) {
        if !each(eval) {
            return;
        }
    }
}

/// The newest item evaluation saved under `key`, the hash of the question Claude was asked.
pub fn find_item_eval(dir: &Path, key: &str) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(items_file(dir)).ok()?;
    // The key is a 64-digit hash: only the lines holding it are parsed.
    text.lines()
        .rev()
        .filter(|l| l.contains(key))
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find(|eval| eval["key"] == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_fill_missing_fields_with_defaults() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), r#"{"corner":"top_left"}"#).unwrap();
        let s = load_settings(dir.path());
        assert_eq!(s.corner, Corner::TopLeft);
        assert_eq!(s.hotkey_eval, "F2");
        assert_eq!(s.hotkey_toggle, "F4");
        assert_eq!(s.hotkey_eval_detailed, "Shift+F2");
        assert_eq!(s.hotkey_reference, "Ctrl+F2");
        assert!(s.gem_alerts);
        assert_eq!(s.hotkey_gem_next, "Shift+F3");
        assert_eq!(s.hotkey_gem_done, "Ctrl+F3");
        assert_eq!(s.hotkey_guide, "F3");
        assert!(!s.guide_pinned && s.guide_on_level);
        assert!(!s.moved_keys, "nothing of the old defaults was stored");
        assert_eq!(s.item_eval_mode, ItemEvalMode::Auto);
        assert_eq!(s.eval_level, 65);
        assert_eq!(s.log_path, PathBuf::from(r"C:\Kakaogames\Path of Exile2\logs\KakaoClient.txt"));
        assert_eq!(s.card_mode, CardMode::Overlay);
    }

    #[test]
    fn existing_shortcuts_take_priority_over_the_new_reference_default() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), r#"{"hotkey_eval":"control+f2","hotkey_guide":"Ctrl+F3"}"#).unwrap();
        let mut s = load_settings(dir.path());
        assert_eq!(s.hotkey_eval, "control+f2");
        assert!(s.hotkey_reference.is_empty());
        assert!(crate::hotkeys::Bindings::parse(&s).is_ok());
        assert_eq!(s.hotkey_gem_done, "Ctrl+Shift+F3", "the new done default gives way to the guide key they chose");
        for key in ["Ctrl+F2", "F4", "Shift+F2", "ctrl+f3", "BadKey"] {
            s.hotkey_reference = key.into();
            assert!(crate::hotkeys::Bindings::parse(&s).is_err());
        }
    }

    #[test]
    fn every_level_is_default_for_older_profiles_but_an_explicit_opt_out_survives() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        std::fs::write(&file, r#"{"hotkey_guide":"Ctrl+F3"}"#).unwrap();
        assert!(load_settings(dir.path()).guide_on_level);
        std::fs::write(&file, r#"{"guide_on_level":false,"gem_alerts":true}"#).unwrap();
        let s = load_settings(dir.path());
        assert!(!s.guide_on_level && s.gem_alerts);
    }

    #[test]
    fn existing_keys_can_take_both_default_gem_shortcuts() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"),
            r#"{"hotkey_eval":"shift+F3","hotkey_guide":"control+shift+f3","gem_alerts":false}"#).unwrap();
        let s = load_settings(dir.path());
        assert!(s.hotkey_gem_next.is_empty());
        assert_eq!(s.hotkey_gem_done, "Ctrl+F3");
        assert!(!s.gem_alerts);
        assert_eq!(s.hotkey_eval, "shift+F3");
        assert_eq!(s.hotkey_guide, "control+shift+f3");
        assert!(crate::hotkeys::Bindings::parse(&s).is_ok());
    }

    #[test]
    fn language_supplies_a_missing_log_path_but_never_replaces_a_user_choice() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        std::fs::write(&file, r#"{"language":"en"}"#).unwrap();
        assert!(load_settings(dir.path()).log_path.ends_with("Client.txt"));
        std::fs::write(&file, r#"{"language":"en","log_path":"mine/KakaoClient.txt"}"#).unwrap();
        assert_eq!(load_settings(dir.path()).log_path, PathBuf::from("mine/KakaoClient.txt"));
    }

    #[test]
    fn the_old_default_keys_move_once_and_chosen_keys_stay() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        std::fs::write(&file, r#"{"corner":"top_right","hotkey_toggle":"F3","hotkey_guide":"","hotkey_gem_next":"Shift+F3","hotkey_gem_done":"Ctrl+Shift+F3"}"#).unwrap();
        let s = load_settings(dir.path());
        assert_eq!((s.hotkey_toggle.as_str(), s.hotkey_guide.as_str(), s.hotkey_gem_done.as_str()), ("F4", "F3", "Ctrl+F3"));
        assert!(s.moved_keys);
        assert_eq!(s.corner, Corner::TopRight, "a stored corner stays");
        let again = load_settings(dir.path());
        assert_eq!(again.hotkey_toggle, "F4");
        assert!(!again.moved_keys, "moved once, told once");
        assert!(crate::hotkeys::Bindings::parse(&again).is_ok());

        std::fs::write(&file, r#"{"hotkey_toggle":"F8","hotkey_guide":"Ctrl+F5","hotkey_gem_done":"Ctrl+Shift+F3"}"#).unwrap();
        let s = load_settings(dir.path());
        assert_eq!((s.hotkey_toggle.as_str(), s.hotkey_guide.as_str()), ("F8", "Ctrl+F5"));
        assert_eq!(s.hotkey_gem_done, "Ctrl+F3");

        // F4 already evaluates: the hide key stays on F3 and the guide stays off rather than clash.
        std::fs::write(&file, r#"{"hotkey_toggle":"F3","hotkey_eval":"F4","hotkey_guide":""}"#).unwrap();
        let s = load_settings(dir.path());
        assert_eq!((s.hotkey_toggle.as_str(), s.hotkey_eval.as_str(), s.hotkey_guide.as_str()), ("F3", "F4", ""));
        assert!(!s.moved_keys);
        assert!(crate::hotkeys::Bindings::parse(&s).is_ok());
    }

    #[test]
    fn a_new_profile_starts_in_the_middle_right() {
        assert_eq!(Settings::default().corner, Corner::MiddleRight);
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_settings(dir.path()).corner, Corner::MiddleRight);
    }

    #[test]
    fn older_settings_default_chat_ai_to_auto() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), r#"{"corner":"top_left"}"#).unwrap();
        assert_eq!(load_settings(dir.path()).chat_ai, ChatAi::Auto);
        std::fs::write(dir.path().join("settings.json"), r#"{"chat_ai":"codex"}"#).unwrap();
        assert_eq!(load_settings(dir.path()).chat_ai, ChatAi::Codex);
    }

    #[test]
    fn settings_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings { eval_level: 70, card_mode: CardMode::Toast, ..Settings::default() };
        save_settings(dir.path(), &s).unwrap();
        assert_eq!(load_settings(dir.path()), s);
    }

    #[test]
    fn settings_write_the_old_character_and_build_only_while_they_are_set() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Settings { character: Some("A".into()), selected_build: Some("b.json".into()), ..Settings::default() };
        save_settings(dir.path(), &s).unwrap();
        let json = |dir: &Path| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
        assert_eq!(json(dir.path())["character"], "A");
        assert_eq!(json(dir.path())["selected_build"], "b.json");
        assert_eq!(load_settings(dir.path()), s);
        // Once the move committed they are cleared and the keys go.
        s.character = None;
        s.selected_build = None;
        save_settings(dir.path(), &s).unwrap();
        assert!(json(dir.path()).get("character").is_none());
        assert!(json(dir.path()).get("selected_build").is_none());
    }

    #[test]
    fn deaths_keep_the_latest_200_and_count_by_level_range() {
        let mut file = CharacterFile::default();
        for i in 0..250 {
            file.add_death(DeathMark { level: (i % 100) as u8 + 1, at: i });
        }
        assert_eq!(file.deaths.len(), DEATH_MARKS_KEPT);
        assert_eq!(file.deaths[0].at, 50);
        assert_eq!(file.deaths_in(1, 1), file.deaths.iter().filter(|d| d.level == 1).count());
    }

    #[test]
    fn evaluation_levels_are_checked_on_save_and_repaired_on_load() {
        let dir = tempfile::tempdir().unwrap();
        for eval_level in [1, 100] {
            let s = Settings { eval_level, ..Settings::default() };
            save_settings(dir.path(), &s).unwrap();
            assert_eq!(load_settings(dir.path()), s);
        }
        for eval_level in [0, 101, u8::MAX] {
            let s = Settings { eval_level, hotkey_eval: "F4".into(), ..Settings::default() };
            assert!(save_settings(dir.path(), &s).is_err());
            save_json(&dir.path().join(SETTINGS_FILE), &s).unwrap();
            let loaded = load_settings(dir.path());
            assert_eq!(loaded.eval_level, DEFAULT_EVAL_LEVEL);
            assert_eq!(loaded.hotkey_eval, "F4");
        }
    }

    #[test]
    fn events_append_one_line_each() {
        let dir = tempfile::tempdir().unwrap();
        append_event(dir.path(), &serde_json::json!({"kind": "card"})).unwrap();
        append_event(dir.path(), &serde_json::json!({"kind": "card", "n": 2})).unwrap();
        let text = std::fs::read_to_string(events_file(dir.path(), &today())).unwrap();
        assert_eq!(text.lines().count(), 2);
        let events = list_events(dir.path(), &today());
        assert_eq!(events.len(), 2);
        assert_eq!(events[1]["event"]["n"], 2);
        assert!(events[0]["at"].is_string());
    }

    #[test]
    fn an_item_eval_is_found_by_its_key_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        assert!(find_item_eval(dir.path(), "a").is_none());
        for (key, n) in [(Some("a"), 1), (Some("b"), 2), (Some("a"), 3), (None, 4)] {
            let mut record = serde_json::json!({ "n": n });
            if let Some(key) = key {
                record["key"] = serde_json::json!(key);
            }
            append_item_eval(dir.path(), &record).unwrap();
        }
        assert_eq!(find_item_eval(dir.path(), "a").unwrap()["n"], 3);
        assert_eq!(find_item_eval(dir.path(), "b").unwrap()["n"], 2);
        assert!(find_item_eval(dir.path(), "c").is_none());
    }

    #[test]
    fn item_evals_come_back_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        assert!(list_item_evals(dir.path(), 10).is_empty());
        for n in 1..=3 {
            append_item_eval(dir.path(), &serde_json::json!({ "n": n })).unwrap();
        }
        std::fs::OpenOptions::new().append(true).open(items_file(dir.path())).unwrap();
        let evals = list_item_evals(dir.path(), 2);
        assert_eq!(evals.iter().map(|e| e["n"].as_i64().unwrap()).collect::<Vec<_>>(), vec![3, 2]);
        assert!(evals[0]["at"].is_string());
    }
}
