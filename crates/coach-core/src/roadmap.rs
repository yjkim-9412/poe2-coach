//! The player's own passive tree against the plan (spec 6.7.1): a pasted PoB code of the character,
//! and how far each stage has come. Both the 빌드 가이드 and the 패시브 로드맵 tab show these figures; the
//! roadmap screen only adds what needs the tree's shape (routes it draws, points still needed).

use crate::gamedata::GameData;
use crate::plan::ResolvedPlan;
use crate::pob::decode;
use crate::progress::{current_stage, next_target, Marks};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};

/// The player's tree, pasted or read from the character's PoB file, kept with the build's marks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CharacterTree {
    /// Passive node ids.
    pub nodes: BTreeSet<String>,
    pub level: Option<u8>,
    /// Nodes of the code the bundled game data does not know (changed by a patch).
    #[serde(default)]
    pub unknown: usize,
    /// How recent the tree is, Unix milliseconds: when it was pasted, or when its PoB file was saved. Of a pasted
    /// tree and the file's, the more recent is kept (spec 6.6). `None`: kept before this was known, the oldest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
}

/// Keep the cause of a file import failure so changing languages needs no file access.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TreeError {
    Decode(crate::pob::PobError),
    Class { actual: String, expected: String },
    Ascendancy(String),
    NoTree,
}

impl std::fmt::Display for TreeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::classes::localize_class;
        let lang = crate::Lang::current();
        match self {
            Self::Decode(error) => error.fmt(f),
            Self::Class { actual, expected } => f.write_str(&tr_format!(
                "이 코드의 직업({})이 빌드의 직업({})과 달라요.",
                "This code's class ({}) does not match the build's class ({}).",
                localize_class(actual, lang), localize_class(expected, lang),
            )),
            Self::Ascendancy(name) => {
                let name = localize_class(name, lang);
                f.write_str(&tr_format!("이 코드의 전직({name})이 빌드의 전직과 달라요.", "This code's Ascendancy ({name}) does not match the build's Ascendancy."))
            }
            Self::NoTree => f.write_str(tr!("이 코드에는 패시브 트리가 없어요.", "This code does not contain a passive tree.")),
        }
    }
}

/// A pasted code reports its error immediately, in the current language.
pub fn character_tree(code: &str, plan: &ResolvedPlan, data: &GameData) -> Result<CharacterTree, String> {
    read_character_tree(code, plan, data).map_err(|error| error.to_string())
}

/// Reads the active tree from either a PoB code or the XML of the character's PoB file.
pub fn read_character_tree(code: &str, plan: &ResolvedPlan, data: &GameData) -> Result<CharacterTree, TreeError> {
    let build = decode(code).map_err(TreeError::Decode)?;
    if let Some(asc) = data.ascendancy(&plan.ascendancy_id) {
        if !build.class_name.eq_ignore_ascii_case(&asc.class) {
            return Err(TreeError::Class { actual: build.class_name, expected: asc.class.clone() });
        }
    }
    if let Some(name) = &build.ascendancy_name {
        if data.ascendancy(name).map(|a| a.id.as_str()) != Some(plan.ascendancy_id.as_str()) {
            return Err(TreeError::Ascendancy(name.clone()));
        }
    }
    let tree = build.trees.get(build.active_tree).ok_or(TreeError::NoTree)?;
    let known: Vec<String> =
        tree.node_hashes.iter().filter_map(|h| data.passive_by_hash(*h)).map(|n| n.id.clone()).collect();
    Ok(CharacterTree {
        unknown: tree.node_hashes.len() - known.len(),
        nodes: known.into_iter().collect(),
        level: build.level,
        ..CharacterTree::default()
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageProgress {
    pub targets_done: usize,
    pub targets_total: usize,
    /// Nodes of the stage's `pob_tree` taken; both 0 for a stage without one.
    pub path_taken: usize,
    pub path_total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetProgress {
    pub node_id: String,
    /// Checked by hand or in the pasted tree.
    pub taken: bool,
    /// In the pasted tree, so a check box cannot undo it.
    pub in_tree: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Roadmap {
    pub stages: Vec<StageProgress>,
    /// Every target of the plan, stage by stage in plan order.
    pub targets: Vec<TargetProgress>,
    /// Taken nodes that no stage's path or targets name, sorted. Only with a pasted tree and a plan that has a
    /// path in some stage: without paths every small node would look off-plan.
    pub off_plan: Option<Vec<String>>,
    /// The character's level the next fields are for; 0 while unknown.
    pub level: u8,
    /// The stage whose level range holds the level.
    pub current_stage: Option<usize>,
    /// The target the level-up card names at this level (spec 6.5).
    pub next_target: Option<String>,
    /// The target the card will name at the next level-up; none while the level is unknown.
    pub next_at_level_up: Option<String>,
    /// [equipped, all] of the plan's gems, stage by stage (a gem in two stages counts twice, as the gem view lists
    /// it): equipped is checked, or from a level the character has passed.
    pub gems: [usize; 2],
    /// The gem view's socket board, stage by stage.
    pub gem_stages: Vec<crate::gem_goals::StageGems>,
}

impl Roadmap {
    /// [taken, all] of the plan's targets: the roadmap tab's "목표 노드".
    pub fn targets_taken(&self) -> [usize; 2] {
        [self.targets.iter().filter(|t| t.taken).count(), self.targets.len()]
    }
}

pub fn roadmap(plan: &ResolvedPlan, marks: &Marks, level: u8) -> Roadmap {
    let stages = plan
        .stages
        .iter()
        .map(|s| StageProgress {
            targets_done: s.targets.iter().filter(|t| marks.target_done(&t.node_id)).count(),
            targets_total: s.targets.len(),
            path_taken: s.tree_nodes.iter().filter(|n| marks.target_done(n)).count(),
            path_total: s.tree_nodes.len(),
        })
        .collect();
    let has_paths = plan.stages.iter().any(|s| !s.tree_nodes.is_empty());
    let off_plan = marks.character.as_ref().filter(|_| has_paths).map(|tree| {
        let planned: HashSet<&str> = plan
            .stages
            .iter()
            .flat_map(|s| s.tree_nodes.iter().map(String::as_str).chain(s.targets.iter().map(|t| t.node_id.as_str())))
            .collect();
        // A PoB export can include the free class origin even when stage paths omit it.
        let starts = include_str!("../data/class-starts.txt");
        tree.nodes.iter().filter(|n| !planned.contains(n.as_str()) && !starts.lines().any(|s| s == n.as_str())).cloned().collect()
    });
    let targets = plan
        .stages
        .iter()
        .flat_map(|s| &s.targets)
        .map(|t| TargetProgress {
            node_id: t.node_id.clone(),
            taken: marks.target_done(&t.node_id),
            in_tree: marks.in_pasted_tree(&t.node_id),
        })
        .collect();
    let next_at = |level: u8| next_target(plan, level, marks).map(|t| t.node_id.clone());
    let gems: Vec<bool> =
        plan.stages.iter().flat_map(|s| &s.skills).map(|k| marks.gems_done.contains(&k.game_id) || k.from_level < level).collect();
    Roadmap {
        gem_stages: crate::gem_goals::stage_gems(plan, marks, level),
        stages,
        targets,
        off_plan,
        level,
        current_stage: current_stage(plan, level),
        next_target: next_at(level),
        next_at_level_up: (level > 0).then(|| next_at(level.saturating_add(1))).flatten(),
        gems: [gems.iter().filter(|done| **done).count(), gems.len()],
    }
}
