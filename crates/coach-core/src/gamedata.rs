//! Bundled game data: passive tree nodes (GGG export), gems (PoB2 table), ascendancies.
//! Regenerate with `node tools/gen-data.mjs`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Small,
    Notable,
    Keystone,
    Other,
}

impl NodeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            NodeKind::Small => "small",
            NodeKind::Notable => "notable",
            NodeKind::Keystone => "keystone",
            NodeKind::Other => "other",
        }
    }

    /// Notables and keystones: the nodes a plan names as targets.
    pub fn is_named(self) -> bool {
        matches!(self, NodeKind::Notable | NodeKind::Keystone)
    }
}

/// Most hits `GameData::search` returns (the CLI `find` command and AGENTS.md say the same).
pub const FIND_LIMIT: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassiveNode {
    pub id: String,
    pub hash: u32,
    pub name: String,
    pub kind: NodeKind,
    #[serde(default)]
    pub ascendancy: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gem {
    pub game_id: String,
    pub pob_key: String,
    pub name: String,
    pub support: bool,
    /// Minimum uncut gem level. Tier-zero and unlisted entries have no value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uncut_level: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ascendancy {
    pub id: String,
    pub name: String,
    pub class: String,
    /// Its place in the tree export's list for the class, unreleased ascendancies counted (1 = first): the class
    /// picture sheet holds the base class and then one picture for each, in that order.
    pub picture: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub id: String,
    pub kind: &'static str,
    pub name: String,
}

pub struct GameData {
    passives: Vec<PassiveNode>,
    gems: Vec<Gem>,
    ascendancies: Vec<Ascendancy>,
    passive_by_id: HashMap<String, usize>,
    passive_by_hash: HashMap<u32, usize>,
    passive_by_name: HashMap<String, Vec<usize>>,
    gem_by_key: HashMap<String, Vec<usize>>,
}

impl GameData {
    pub fn bundled() -> &'static GameData {
        static DATA: OnceLock<GameData> = OnceLock::new();
        DATA.get_or_init(|| {
            GameData::from_json(
                include_str!("../data/passives.json"),
                include_str!("../data/gems.json"),
                include_str!("../data/ascendancies.json"),
            )
            .expect("bundled game data is valid JSON")
        })
    }

    pub fn from_json(passives: &str, gems: &str, ascendancies: &str) -> serde_json::Result<Self> {
        let passives: Vec<PassiveNode> = serde_json::from_str(passives)?;
        let gems: Vec<Gem> = serde_json::from_str(gems)?;
        let ascendancies: Vec<Ascendancy> = serde_json::from_str(ascendancies)?;
        let mut passive_by_id = HashMap::new();
        let mut passive_by_hash = HashMap::new();
        let mut passive_by_name: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, n) in passives.iter().enumerate() {
            passive_by_id.insert(n.id.clone(), i);
            passive_by_hash.insert(n.hash, i);
            if n.kind.is_named() {
                passive_by_name.entry(n.name.to_lowercase()).or_default().push(i);
            }
        }
        let mut gem_by_key: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, g) in gems.iter().enumerate() {
            for key in [g.name.to_lowercase(), g.game_id.to_lowercase(), g.pob_key.to_lowercase()] {
                let list = gem_by_key.entry(key).or_default();
                if !list.contains(&i) {
                    list.push(i);
                }
            }
        }
        Ok(GameData {
            passives,
            gems,
            ascendancies,
            passive_by_id,
            passive_by_hash,
            passive_by_name,
            gem_by_key,
        })
    }

    pub fn passive_by_id(&self, id: &str) -> Option<&PassiveNode> {
        self.passive_by_id.get(id).map(|&i| &self.passives[i])
    }

    pub fn passive_by_hash(&self, hash: u32) -> Option<&PassiveNode> {
        self.passive_by_hash.get(&hash).map(|&i| &self.passives[i])
    }

    /// The node with this exact id, or else the notables and keystones (ascendancy ones included)
    /// whose English name matches, ignoring case.
    pub fn find_passives(&self, name_or_id: &str) -> Vec<&PassiveNode> {
        let q = name_or_id.trim();
        if let Some(n) = self.passive_by_id(q) {
            return vec![n];
        }
        self.passive_by_name
            .get(&q.to_lowercase())
            .map(|v| v.iter().map(|&i| &self.passives[i]).collect())
            .unwrap_or_default()
    }

    /// Gems whose English name, game id or PoB key matches, ignoring case.
    pub fn find_gems(&self, name_or_id: &str) -> Vec<&Gem> {
        self.gem_by_key
            .get(&name_or_id.trim().to_lowercase())
            .map(|v| v.iter().map(|&i| &self.gems[i]).collect())
            .unwrap_or_default()
    }

    pub fn ascendancy(&self, id_or_name: &str) -> Option<&Ascendancy> {
        let q = id_or_name.trim();
        self.ascendancies
            .iter()
            .find(|a| a.id.eq_ignore_ascii_case(q) || a.name.eq_ignore_ascii_case(q))
    }

    /// Substring search over notable/keystone names and gem names, for `poe2-coach-cli find`.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let passives = self
            .passives
            .iter()
            .filter(|n| n.kind.is_named())
            .filter(|n| n.id.eq_ignore_ascii_case(&q) || n.name.to_lowercase().contains(&q))
            .map(|n| SearchHit { id: n.id.clone(), kind: n.kind.as_str(), name: n.name.clone() });
        let gems = self
            .gems
            .iter()
            .filter(|g| g.game_id.eq_ignore_ascii_case(&q) || g.name.to_lowercase().contains(&q))
            .map(|g| SearchHit {
                id: g.game_id.clone(),
                kind: if g.support { "support_gem" } else { "skill_gem" },
                name: g.name.clone(),
            });
        // Ids are unique in the generated data, so no hit can repeat.
        passives.chain(gems).take(limit).collect()
    }
}
