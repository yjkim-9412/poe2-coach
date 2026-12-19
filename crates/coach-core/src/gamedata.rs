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
}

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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ascendancy {
    pub id: String,
    pub name: String,
    pub class: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub id: String,
    pub kind: String,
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
            if matches!(n.kind, NodeKind::Notable | NodeKind::Keystone) {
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

    /// Notables and keystones (ascendancy notables included) whose English name matches, ignoring case.
    pub fn find_passives(&self, name: &str) -> Vec<&PassiveNode> {
        self.passive_by_name
            .get(&name.trim().to_lowercase())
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

    pub fn gem_by_pob_key(&self, key: &str) -> Option<&Gem> {
        self.gems.iter().find(|g| g.pob_key == key)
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
            .filter(|n| matches!(n.kind, NodeKind::Notable | NodeKind::Keystone))
            .filter(|n| n.name.to_lowercase().contains(&q) || n.id.to_lowercase() == q)
            .map(|n| SearchHit { id: n.id.clone(), kind: n.kind.as_str().to_string(), name: n.name.clone() });
        let gems = self
            .gems
            .iter()
            .filter(|g| g.name.to_lowercase().contains(&q) || g.game_id.to_lowercase() == q)
            .map(|g| SearchHit {
                id: g.game_id.clone(),
                kind: if g.support { "support_gem" } else { "skill_gem" }.to_string(),
                name: g.name.clone(),
            });
        let mut hits: Vec<SearchHit> = Vec::new();
        for h in passives.chain(gems) {
            if !hits.contains(&h) {
                hits.push(h);
            }
            if hits.len() >= limit {
                break;
            }
        }
        hits
    }
}
