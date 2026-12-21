//! Item modifier data (`data/mods.json`, `data/items.json`, made by `tools/gen-mods.mjs`): which
//! modifiers can roll on a base, their prefix/suffix side, level and weight, and the Korean text of
//! each stat, so a copied item's lines can be tied to them (design 2026-12-19-item-eval-tiers 5.4–5.6).

use crate::item::{AffixKind, ParsedItem, Rarity};
use regex::Regex;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

#[derive(Debug, Clone, Deserialize)]
pub struct ModDef {
    pub id: String,
    /// Modifiers of one group cannot both be on an item; its tiers are its members by level.
    pub group: String,
    pub affix: AffixKind,
    pub level: u8,
    /// Trade stat numbers, one per line the modifier writes.
    pub stats: Vec<u32>,
    /// Base tags in the game's order: the first tag the base has decides the weight (0 = cannot roll).
    spawn: Vec<(String, u32)>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BaseDef {
    pub ko: String,
    pub en: String,
    pub class: String,
    pub tags: Vec<String>,
    /// The poe2db.tw page whose weights apply.
    pub page: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UniqueDef {
    pub ko: String,
    pub en: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StatText {
    pub hash: u32,
    pub en: String,
    /// Korean forms with numbers as `#` (an increase and a decrease form, for example).
    pub ko: Vec<String>,
}

impl StatText {
    /// One trade stat can cover both increases and reductions. Keep both client
    /// spellings searchable so a translated line still identifies the same stat.
    pub(crate) fn english_for(&self, ko: &str) -> String {
        if ko.contains("감소") {
            self.en.replace("increased", "reduced")
        } else if ko.contains("증가") {
            self.en.replace("reduced", "increased")
        } else if ko.contains("감폭") {
            self.en.replace("more", "less")
        } else if ko.contains("상실") {
            self.en.replace("Gain ", "Lose ")
        } else {
            self.en.clone()
        }
    }
}

#[derive(Deserialize)]
struct ModFile {
    mods: Vec<ModDef>,
    stats: Vec<StatText>,
    weights: HashMap<String, HashMap<String, u32>>,
}

#[derive(Deserialize)]
struct ItemFile {
    bases: Vec<BaseDef>,
    uniques: Vec<UniqueDef>,
}

pub struct ModData {
    pub mods: Vec<ModDef>,
    pub stats: Vec<StatText>,
    pub bases: Vec<BaseDef>,
    pub uniques: Vec<UniqueDef>,
    weights: HashMap<String, HashMap<String, u32>>,
    by_key: HashMap<String, Vec<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatHit {
    pub hash: u32,
    pub en: String,
    pub ko: String,
    pub sides: Vec<AffixKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemHit {
    pub en: String,
    pub ko: String,
    pub unique: bool,
}

/// One modifier that can roll on a base, with the weight the odds use.
#[derive(Debug, Clone, Copy)]
pub struct PoolMod<'a> {
    pub def: &'a ModDef,
    pub weight: u32,
}

/// Everything that can roll on one base.
#[derive(Debug, Clone)]
pub struct Pool<'a> {
    pub mods: Vec<PoolMod<'a>>,
    /// No weights are known for this kind of base, so every modifier counts the same.
    pub by_count: bool,
}

static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[+-]?(\d+(\.\d+)?|#)").unwrap());
/// `12(10-16)`: a value and the roll range an advanced copy writes after it (value, low, high).
pub(crate) static ROLL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([+-]?\d+(?:\.\d+)?)?\(([+-]?\d+(?:\.\d+)?)-([+-]?\d+(?:\.\d+)?)\)").unwrap());
/// `(augmented)`, `(crafted)`: a word in parentheses at the end of a line.
static TRAILING_NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\([^()\d]*\)$").unwrap());

/// The form a stat line is looked up by: ranges and end notes gone, every number `#`, its sign gone.
/// The data's Korean stat texts are keyed through it too, so `tools/gen-mods.mjs` need not match it.
pub fn stat_key(line: &str) -> String {
    let line = ROLL.replace_all(line.trim(), "${1}");
    let line = TRAILING_NOTE.replace(&line, "");
    NUMBER.replace_all(&line, "#").split_whitespace().collect::<Vec<_>>().join(" ")
}

impl ModData {
    pub fn bundled() -> &'static ModData {
        static DATA: OnceLock<ModData> = OnceLock::new();
        DATA.get_or_init(|| {
            let mods: ModFile = serde_json::from_str(include_str!("../data/mods.json")).expect("data/mods.json");
            let items: ItemFile = serde_json::from_str(include_str!("../data/items.json")).expect("data/items.json");
            let mut by_key: HashMap<String, Vec<u32>> = HashMap::new();
            for s in &mods.stats {
                let variants: Vec<_> = s.ko.iter().map(|ko| s.english_for(ko)).collect();
                for text in s.ko.iter().chain([&s.en]).chain(&variants) {
                    let hashes = by_key.entry(stat_key(text).to_ascii_lowercase()).or_default();
                    if !hashes.contains(&s.hash) {
                        hashes.push(s.hash);
                    }
                }
            }
            ModData { mods: mods.mods, stats: mods.stats, bases: items.bases, uniques: items.uniques, weights: mods.weights, by_key }
        })
    }

    /// The stat numbers a line of item text can be. Several when the same text is a local and a global stat.
    pub fn stats_for(&self, line: &str) -> &[u32] {
        self.by_key.get(&stat_key(line).to_ascii_lowercase()).map_or(&[], Vec::as_slice)
    }

    pub fn stat(&self, hash: u32) -> Option<&StatText> {
        self.stats.iter().find(|s| s.hash == hash)
    }

    /// The item's base. A magic item's name line also carries its affix names (`싸맨 육척봉 - 위험`),
    /// so for magic and normal items the longest base name inside the line wins; a rare or unique
    /// copy has the base on a line of its own.
    pub fn base_of(&self, item: &ParsedItem) -> Option<&BaseDef> {
        self.find_base(&item.base, item.rarity)
    }

    pub(crate) fn find_base(&self, line: &str, rarity: Rarity) -> Option<&BaseDef> {
        let line = line.trim();
        let exact = self.bases.iter().find(|b| b.ko == line || b.en.eq_ignore_ascii_case(line));
        if exact.is_some() || !matches!(rarity, Rarity::Magic | Rarity::Normal) {
            return exact;
        }
        let lower = line.to_ascii_lowercase();
        self.bases.iter()
            .flat_map(|b| [(&b.ko, b), (&b.en, b)])
            .filter(|(name, _)| !name.is_empty() && lower.contains(&name.to_ascii_lowercase()))
            .max_by_key(|(name, _)| name.chars().count())
            .map(|(_, base)| base)
    }

    pub fn base_by_en(&self, en: &str) -> Option<&BaseDef> {
        self.bases.iter().find(|b| b.en.eq_ignore_ascii_case(en))
    }

    pub fn unique_by_en(&self, en: &str) -> Option<&UniqueDef> {
        self.uniques.iter().find(|u| u.en.eq_ignore_ascii_case(en))
    }

    /// The sides any modifier with one of these stats rolls on.
    pub fn sides_of(&self, stats: &[u32]) -> Vec<AffixKind> {
        let mut sides = Vec::new();
        for m in self.mods.iter().filter(|m| m.stats.iter().any(|s| stats.contains(s))) {
            if !sides.contains(&m.affix) {
                sides.push(m.affix);
            }
        }
        sides
    }

    /// Stats whose English or Korean text holds the query (for `poe2-coach-cli find stat`).
    pub fn find_stats(&self, query: &str, limit: usize) -> Vec<StatHit> {
        let q = stat_key(&query.to_lowercase());
        if q.is_empty() {
            return Vec::new();
        }
        self.stats
            .iter()
            .filter(|s| stat_key(&s.en.to_lowercase()).contains(&q) || s.ko.iter().any(|k| k.contains(&q)))
            .take(limit)
            .map(|s| StatHit { hash: s.hash, en: s.en.clone(), ko: s.ko[0].clone(), sides: self.sides_of(&[s.hash]) })
            .collect()
    }

    /// Uniques and bases whose English or Korean name holds the query (for `poe2-coach-cli find item`).
    pub fn find_items(&self, query: &str, limit: usize) -> Vec<ItemHit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let hit = |en: &str, ko: &str| en.to_lowercase().contains(&q) || ko.contains(q.as_str());
        let uniques = self.uniques.iter().filter(|u| hit(&u.en, &u.ko)).map(|u| ItemHit { en: u.en.clone(), ko: u.ko.clone(), unique: true });
        let mut seen = std::collections::HashSet::new();
        let bases = self
            .bases
            .iter()
            .filter(|b| hit(&b.en, &b.ko) && seen.insert(b.en.as_str()))
            .map(|b| ItemHit { en: b.en.clone(), ko: b.ko.clone(), unique: false });
        uniques.chain(bases).take(limit).collect()
    }

    /// The modifiers that can roll on a base. A modifier missing from a weighted page gets the median
    /// of the known weights in the pool (design 5.6).
    pub fn pool<'a>(&'a self, base: &'a BaseDef) -> Pool<'a> {
        let rolls = |m: &ModDef| m.spawn.iter().find(|(tag, _)| base.tags.contains(tag)).is_some_and(|(_, w)| *w > 0);
        let defs: Vec<&ModDef> = self.mods.iter().filter(|m| rolls(m)).collect();
        let page = self.weights.get(&base.page);
        let known = |m: &ModDef| page.and_then(|p| p.get(&m.id)).copied();
        let mut weights: Vec<u32> = defs.iter().filter_map(|m| known(m)).collect();
        weights.sort_unstable();
        let median = weights.get(weights.len() / 2).copied();
        let by_count = median.is_none();
        let mods = defs
            .into_iter()
            .map(|def| PoolMod { def, weight: known(def).or(median).unwrap_or(1) })
            .collect();
        Pool { mods, by_count }
    }
}

impl Pool<'_> {
    /// The tier of a modifier: 1 for the highest-level member of its group and side on this base.
    pub fn tier_of(&self, def: &ModDef) -> Option<u8> {
        let higher = self.group(&def.group, def.affix).filter(|m| m.level > def.level).count();
        self.group(&def.group, def.affix).any(|m| m.id == def.id).then(|| higher as u8 + 1)
    }

    /// The best tier of a group and side that can roll at this item level.
    pub fn best_tier(&self, group: &str, affix: AffixKind, item_level: u8) -> Option<u8> {
        let best = self.group(group, affix).filter(|m| m.level <= item_level).max_by_key(|m| m.level)?;
        self.tier_of(best)
    }

    /// How many tiers of a group and side can roll at this item level.
    pub fn tiers_at(&self, group: &str, affix: AffixKind, item_level: u8) -> usize {
        self.group(group, affix).filter(|m| m.level <= item_level).count()
    }

    fn group<'s>(&'s self, group: &'s str, affix: AffixKind) -> impl Iterator<Item = &'s ModDef> + 's {
        self.mods.iter().map(|m| m.def).filter(move |m| m.group == group && m.affix == affix)
    }
}
