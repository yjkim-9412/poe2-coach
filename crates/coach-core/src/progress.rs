//! Where the player is (character, level, act) and which notification cards an event raises (spec 6.5).

use crate::item::{OpenSlots, ParsedItem};
use crate::judge::AppEval;
use crate::log::{LogEvent, Restored};
use crate::plan::{ResolvedPlan, ResolvedSkill, ResolvedTarget};
use crate::prompts::ItemVerdict;
use crate::reading::ReadMod;
use crate::roadmap::CharacterTree;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Deaths in one area that raise the survival card.
const DEATHS_FOR_CARD: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActKey {
    Act(u8),
    Interlude(u8),
    Endgame,
}

/// The act an area belongs to. Towns count with their act; hideouts and other shared areas have none.
pub fn act_of(area_id: &str) -> Option<ActKey> {
    let numbered = |prefix: char| {
        let rest = area_id.strip_prefix(prefix)?;
        let (n, _) = rest.split_once('_')?;
        n.parse::<u8>().ok()
    };
    if let Some(n) = numbered('G') {
        Some(ActKey::Act(n))
    } else if let Some(n) = numbered('P') {
        Some(ActKey::Interlude(n))
    } else if area_id.starts_with("Map") {
        Some(ActKey::Endgame)
    } else {
        None
    }
}

/// What the player marked as done in the side window.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Marks {
    /// Passive node ids.
    pub targets_done: HashSet<String>,
    /// Gem game ids.
    pub gems_done: HashSet<String>,
    /// A support linked to one skill says nothing about that same support on another skill.
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub supports_done: std::collections::HashMap<String, HashSet<String>>,
    /// The tree of the player's character from a pasted PoB code (spec 6.7.1).
    #[serde(default)]
    pub character: Option<CharacterTree>,
    /// Log-only observations may omit all earlier levels. Never persist this derived flag.
    #[serde(skip)]
    pub partial_tree: bool,
}

impl Marks {
    pub fn support_done(&self, skill: &str, support: &str) -> bool {
        self.supports_done.get(skill).is_some_and(|ids| ids.contains(support))
    }

    pub fn set_support(&mut self, skill: &str, support: &str, done: bool) {
        if done {
            self.supports_done.entry(skill.into()).or_default().insert(support.into());
        } else if let Some(ids) = self.supports_done.get_mut(skill) {
            ids.remove(support);
            if ids.is_empty() { self.supports_done.remove(skill); }
        }
    }

    /// Taken: checked by hand, or in the pasted tree.
    pub fn target_done(&self, node_id: &str) -> bool {
        self.targets_done.contains(node_id) || self.in_pasted_tree(node_id)
    }

    pub fn in_pasted_tree(&self, node_id: &str) -> bool {
        self.character.as_ref().is_some_and(|c| c.nodes.contains(node_id))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Card {
    LevelUp { level: u8, next_target: Option<ResolvedTarget>, gems: Vec<ResolvedSkill> },
    ActChanged { act: ActKey, stage_title: Option<String>, tips: Vec<String> },
    RepeatedDeath {
        area_id: String,
        count: u32,
        /// Claude's one or two sentences, added when they arrive (the card goes out first without them).
        #[serde(skip_serializing_if = "Option::is_none")]
        advice: Option<String>,
    },
    /// The evaluation key was pressed on an item.
    ItemResult(Box<ItemCard>),
    /// F2 was pressed but the clipboard holds no item.
    NoItem,
    Error { message_ko: String },
}

/// An item card (design 2026-12-19-item-eval-tiers 5.1): the app's verdict at once and, in the detailed
/// mode, the AI's after it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemCard {
    pub item: ParsedItem,
    pub stage_title: String,
    pub app: AppEval,
    /// The item's modifiers as the app read them: side, tier and the best tier at the item level.
    pub mods: Vec<ReadMod>,
    pub open_slots: OpenSlots,
    pub ai: AiPart,
}

/// What the AI adds to an item card.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AiPart {
    /// The quick mode: the app's verdict is the whole card.
    Off,
    /// The detailed mode, while the AI answers.
    Waiting,
    /// `reused`: the same question was answered before, so the saved answer is shown and the AI is not
    /// asked again.
    Answered { verdict: ItemVerdict, reused: bool },
    Failed { message_ko: String },
}

/// The index of the stage whose level range holds `level`.
pub fn current_stage(plan: &ResolvedPlan, level: u8) -> Option<usize> {
    plan.stages.iter().position(|s| (s.levels[0]..=s.levels[1]).contains(&level))
}

/// The stage to judge by when the level is unknown (0), between stages or past the plan:
/// the last stage that starts at or below the level, else the first. `None` only for a plan without stages.
pub fn nearest_stage(plan: &ResolvedPlan, level: u8) -> Option<usize> {
    if plan.stages.is_empty() {
        return None;
    }
    Some(plan.stages.iter().rposition(|s| s.levels[0] <= level).unwrap_or(0))
}

/// A known character tree takes precedence over the level-based estimate.
pub fn next_target<'a>(plan: &'a ResolvedPlan, level: u8, marks: &Marks) -> Option<&'a ResolvedTarget> {
    let stage = &plan.stages[current_stage(plan, level)?];
    let [start, end] = stage.levels.map(usize::from);
    let passed = if marks.character.is_some() && !marks.partial_tree { 0 } else {
        (usize::from(level) - start) * stage.targets.len() / (end - start + 1)
    };
    stage.targets[passed..].iter().find(|t| !marks.target_done(&t.node_id))
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Progress {
    pub character: Option<String>,
    /// 0 while unknown.
    pub level: u8,
    pub area_id: Option<String>,
    pub act: Option<ActKey>,
    /// Deaths per area since the app started.
    #[serde(skip)]
    deaths: HashMap<String, u32>,
    /// The act is a saved one, not the log's: the next area line of an act raises no act card.
    #[serde(skip)]
    act_is_saved: bool,
}

impl Progress {
    /// Starts from the end of the log. A chosen character other than the log's latest one has no known level.
    pub fn from_restored(r: &Restored, chosen_character: Option<&str>) -> Self {
        let character = chosen_character.map(str::to_string).or_else(|| r.character.clone());
        let level = if character == r.character { r.level.unwrap_or(0) } else { 0 };
        Progress {
            act: r.area_id.as_deref().and_then(act_of),
            area_id: r.area_id.clone(),
            character,
            level,
            deaths: HashMap::new(),
            act_is_saved: false,
        }
    }

    /// Follows another character from here (spec 6.3). `saved_act` is `None` for a switch from the log: the area and
    /// act stay the log's, since the same game session goes on. `Some` for a switch by hand: the character's saved act
    /// is used, and the next area line of an act is taken without an act card. Deaths per area start over.
    pub fn switch_character(&mut self, character: Option<String>, level: u8, saved_act: Option<ActKey>) {
        self.character = character;
        self.level = level;
        self.deaths.clear();
        if let Some(act) = saved_act {
            self.act = Some(act);
            self.act_is_saved = true;
        }
    }

    /// Lines about other characters (party members) are ignored. Until a character is known,
    /// the first one to level up becomes it.
    fn is_mine(&mut self, character: &str, claim: bool) -> bool {
        match &self.character {
            Some(c) => c == character,
            None if claim => {
                self.character = Some(character.to_string());
                true
            }
            None => true,
        }
    }

    pub fn apply(&mut self, ev: &LogEvent, plan: Option<&ResolvedPlan>, marks: &Marks) -> Vec<Card> {
        match ev {
            LogEvent::Passive { .. } => Vec::new(),
            LogEvent::AreaEntered { area_id, .. } => {
                self.area_id = Some(area_id.clone());
                let Some(act) = act_of(area_id) else { return Vec::new() };
                let previous = self.act.replace(act);
                // No card when the act was unknown (the app has just started, not the act) or a saved one (the
                // player switched by hand: this line is where the character really is).
                let saved = std::mem::take(&mut self.act_is_saved);
                if saved || previous.is_none_or(|p| p == act) {
                    return Vec::new();
                }
                let stage = plan.and_then(|p| Some(&p.stages[current_stage(p, self.level)?]));
                vec![Card::ActChanged {
                    act,
                    stage_title: stage.map(|s| s.title_ko.clone()),
                    tips: stage.map(|s| s.tips_ko.clone()).unwrap_or_default(),
                }]
            }
            LogEvent::LevelUp { character, level, .. } => {
                if !self.is_mine(character, true) {
                    return Vec::new();
                }
                self.level = *level;
                // A gem listed in several stages carries its first level, so it is named once.
                let mut gems: Vec<ResolvedSkill> = Vec::new();
                for k in plan.iter().flat_map(|p| &p.stages).flat_map(|s| &s.skills) {
                    let new = k.from_level == *level && !marks.gems_done.contains(&k.game_id);
                    if new && !gems.iter().any(|g| g.game_id == k.game_id) {
                        gems.push(k.clone());
                    }
                }
                let next_target = plan.and_then(|p| next_target(p, *level, marks)).cloned();
                vec![Card::LevelUp { level: *level, next_target, gems }]
            }
            LogEvent::Death { character } => {
                if !self.is_mine(character, false) {
                    return Vec::new();
                }
                let Some(area_id) = &self.area_id else { return Vec::new() };
                let count = self.deaths.entry(area_id.clone()).or_default();
                *count += 1;
                if *count == DEATHS_FOR_CARD {
                    vec![Card::RepeatedDeath { area_id: area_id.clone(), count: *count, advice: None }]
                } else {
                    Vec::new()
                }
            }
        }
    }
}
