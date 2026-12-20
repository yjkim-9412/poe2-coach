//! The character roster (`characters.json`, spec 6.1) and what a log line means for it (spec 6.3).

use crate::log::LogEvent;
use crate::progress::ActKey;
use serde::{Deserialize, Serialize};

/// How many unregistered names `seen` keeps.
const SEEN_LIMIT: usize = 20;

/// Said for an id no character has.
pub fn unknown_character() -> &'static str {
    tr!("그런 캐릭터가 없어요.", "Character not found.")
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CharacterRecord {
    pub id: String,
    /// `None` is a character whose name is not known yet.
    pub name: Option<String>,
    pub class: Option<String>,
    pub level: u8,
    pub act: Option<ActKey>,
    pub area_id: Option<String>,
    pub last_played: Option<i64>,
    pub archived: bool,
    /// The act at the last log line that carried a name (level-up or death).
    pub named_act: Option<ActKey>,
    /// The area at the last log line that carried a name.
    pub named_area_id: Option<String>,
}

/// A name seen in the log that is neither registered nor hidden.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeenRecord {
    pub name: String,
    pub class: Option<String>,
    pub level: u8,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Roster {
    /// Id of the character being played.
    pub current: Option<String>,
    pub auto_switch: bool,
    pub toast_on_switch: bool,
    pub characters: Vec<CharacterRecord>,
    pub seen: Vec<SeenRecord>,
    pub hidden: Vec<String>,
    /// The highest id number ever given (`c<N>`), so a deleted character's id is never given again. 0 in rosters
    /// from before it was kept: the ids in the list count then.
    pub last_number: u32,
}

impl Default for Roster {
    fn default() -> Self {
        Self {
            current: None,
            auto_switch: true,
            toast_on_switch: true,
            characters: Vec::new(),
            seen: Vec::new(),
            hidden: Vec::new(),
            last_number: 0,
        }
    }
}

/// What to do with one log line (spec 6.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Feed the line into the progress as usual.
    Apply,
    /// The current character has no name yet (spec 6.4 #6) and this name is not registered: feed the line into the
    /// progress as before characters were registered, and record the name with `note_seen` so it can be registered.
    ApplyAndNote,
    /// Make this character current, then apply the line.
    SwitchTo(String),
    /// Only update this character's level and last-played time.
    UpdateOnly(String),
    /// An unregistered name: the caller records it with `note_seen`.
    Seen,
    Ignore,
}

/// Decides what a log line means for the roster. Area lines carry no name and always apply.
pub fn decide(roster: &Roster, event: &LogEvent) -> Decision {
    let Some(name) = event.character() else { return Decision::Apply };
    if let Some(record) = roster.by_name(name) {
        if roster.current.as_deref() == Some(record.id.as_str()) {
            return Decision::Apply;
        }
        if record.archived || !roster.auto_switch {
            return Decision::UpdateOnly(record.id.clone());
        }
        return Decision::SwitchTo(record.id.clone());
    }
    if roster.hidden.iter().any(|h| h == name) {
        return Decision::Ignore;
    }
    let current = roster.current.as_deref().and_then(|id| roster.by_id(id));
    if current.is_none_or(|c| c.name.is_none()) {
        Decision::ApplyAndNote
    } else {
        Decision::Seen
    }
}

impl Roster {
    pub fn by_name(&self, name: &str) -> Option<&CharacterRecord> {
        self.characters.iter().find(|c| c.name.as_deref() == Some(name))
    }

    pub fn by_id(&self, id: &str) -> Option<&CharacterRecord> {
        self.characters.iter().find(|c| c.id == id)
    }

    pub fn by_id_mut(&mut self, id: &str) -> Option<&mut CharacterRecord> {
        self.characters.iter_mut().find(|c| c.id == id)
    }

    /// The highest id number in the list (`c<N>`); 0 without one.
    fn highest_listed(&self) -> u32 {
        self.characters.iter().filter_map(|c| c.id.strip_prefix('c')?.parse::<u32>().ok()).max().unwrap_or(0)
    }

    /// Keeps `last_number` past every id in the list: a roster from before it was kept, read again, then never gives
    /// a listed id's number again once that character is deleted.
    pub fn settle_last_number(&mut self) {
        self.last_number = self.last_number.max(self.highest_listed());
    }

    /// Registers `name` and returns the character's id. A name already registered returns its id unchanged.
    /// `current`, the character being played, takes the name while it has none (spec 6.4 #6); otherwise a new id is
    /// made, past every id given before and every id `taken` says has a folder already.
    pub fn register(&mut self, name: &str, class: Option<&str>, level: u8, current: Option<&str>, taken: impl Fn(&str) -> bool) -> String {
        if let Some(existing) = self.by_name(name) {
            return existing.id.clone();
        }
        self.seen.retain(|s| s.name != name);
        let class = class.map(str::to_string);
        if let Some(unnamed) = self.characters.iter_mut().find(|c| c.name.is_none() && current == Some(c.id.as_str())) {
            unnamed.name = Some(name.to_string());
            if class.is_some() {
                unnamed.class = class;
            }
            if level > 0 {
                unnamed.level = level;
            }
            return unnamed.id.clone();
        }
        let id = format!("c{}", self.next_number(taken));
        self.characters.push(CharacterRecord {
            id: id.clone(),
            name: Some(name.to_string()),
            class,
            level,
            ..CharacterRecord::default()
        });
        id
    }

    /// The number of a new id, kept as `last_number`: past the highest ever given and every id in the list, so a
    /// deleted character's id is never given again, and past any id whose folder is `taken` (a leftover).
    fn next_number(&mut self, taken: impl Fn(&str) -> bool) -> u32 {
        let mut next = self.last_number.max(self.highest_listed()) + 1;
        while taken(&format!("c{next}")) {
            next += 1;
        }
        self.last_number = next;
        next
    }

    /// Remembers an unregistered name from the log. Registered and hidden names are skipped; the latest 20 stay.
    /// Whether the list shows something new: a name, its place in the list, its class or its level.
    pub fn note_seen(&mut self, name: &str, class: Option<&str>, level: Option<u8>, at: i64) -> bool {
        if self.by_name(name).is_some() || self.hidden.iter().any(|h| h == name) {
            return false;
        }
        let previous = self.seen.iter().position(|s| s.name == name).map(|i| (i, self.seen.remove(i)));
        let was_last = previous.as_ref().is_some_and(|(i, _)| *i == self.seen.len());
        let (old_class, old_level) = previous.map(|(_, p)| (p.class, p.level)).unwrap_or_default();
        let record = SeenRecord { name: name.to_string(), class: class.map(str::to_string).or(old_class.clone()), level: level.unwrap_or(old_level), at };
        let changed = !was_last || record.class != old_class || record.level != old_level;
        self.seen.push(record);
        if self.seen.len() > SEEN_LIMIT {
            let extra = self.seen.len() - SEEN_LIMIT;
            self.seen.drain(..extra);
        }
        changed
    }

    /// Stops showing `name` as a new name.
    pub fn hide(&mut self, name: &str) {
        self.seen.retain(|s| s.name != name);
        if !self.hidden.iter().any(|h| h == name) {
            self.hidden.push(name.to_string());
        }
    }

    pub fn archive(&mut self, id: &str) -> Result<(), &'static str> {
        if self.current.as_deref() == Some(id) {
            return Err(tr!("지금 하는 캐릭터는 보관할 수 없어요. 다른 캐릭터로 바꾼 뒤 보관해 주세요.", "Cannot archive the active character. Switch to another character first."));
        }
        if let Some(c) = self.by_id_mut(id) {
            c.archived = true;
        }
        Ok(())
    }

    pub fn unarchive(&mut self, id: &str) {
        if let Some(c) = self.by_id_mut(id) {
            c.archived = false;
        }
    }

    /// Deletes a character. Only an archived one can go. Its id's number stays given (`last_number`).
    pub fn remove(&mut self, id: &str) -> Result<(), &'static str> {
        let Some(index) = self.characters.iter().position(|c| c.id == id) else {
            return Err(unknown_character());
        };
        if !self.characters[index].archived {
            return Err(tr!("보관한 캐릭터만 지울 수 있어요. 먼저 보관해 주세요.", "Only archived characters can be deleted. Archive this character first."));
        }
        self.settle_last_number();
        self.characters.remove(index);
        Ok(())
    }
}
