//! Which basic orbs can go on an item (spec 6.6.1). The rules are data: `data/orbs.json`.

use crate::Lang;
use crate::item::{OpenSlots, ParsedItem, Rarity};
use crate::plan::SlotKind;
use crate::text::squash;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NeedsOpen {
    Nothing,
    Any,
    Prefix,
    Suffix,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrbRule {
    pub id: String,
    /// How precious the orb is, 1 = most common (design 2026-12-19-item-eval-tiers 5.7). Set by hand
    /// instead of prices; only the AI request uses it. Re-check each league.
    pub rarity_rank: u8,
    pub name_ko: String,
    pub name_en: String,
    pub rarities: Vec<Rarity>,
    pub needs_open: NeedsOpen,
    pub needs_explicit: bool,
    pub effect_ko: String,
    pub risk_ko: String,
    pub source_url: String,
    pub effect_en: String,
    pub risk_en: String,
    pub source_url_en: String,
}

impl OrbRule {
    pub fn name(&self, lang: Lang) -> &str { lang.pick(&self.name_ko, &self.name_en) }
    pub fn effect(&self, lang: Lang) -> &str { lang.pick(&self.effect_ko, &self.effect_en) }
    pub fn risk(&self, lang: Lang) -> &str { lang.pick(&self.risk_ko, &self.risk_en) }
    pub fn source_url(&self, lang: Lang) -> &str { lang.pick(&self.source_url, &self.source_url_en) }
}

pub fn orb_rules() -> &'static [OrbRule] {
    static RULES: OnceLock<Vec<OrbRule>> = OnceLock::new();
    RULES.get_or_init(|| serde_json::from_str(include_str!("../data/orbs.json")).expect("data/orbs.json"))
}

/// The orbs that can go on this item. A corrupted item takes none. An orb that needs free room is left
/// out while the room is unknown (no advanced copy), as spec 4.3 #3 asks.
pub fn applicable_orbs(item: &ParsedItem, slots: &OpenSlots) -> Vec<&'static OrbRule> {
    if item.corrupted {
        return Vec::new();
    }
    let has_room = |n: Option<u8>| n.is_some_and(|n| n > 0);
    orb_rules()
        .iter()
        .filter(|r| r.rarities.contains(&item.rarity))
        .filter(|r| !r.needs_explicit || !item.explicits.is_empty())
        .filter(|r| match r.needs_open {
            NeedsOpen::Nothing => true,
            NeedsOpen::Any => has_room(slots.any),
            NeedsOpen::Prefix => has_room(slots.prefix),
            NeedsOpen::Suffix => has_room(slots.suffix),
        })
        .collect()
}

type ItemClass = (&'static str, &'static str, &'static [SlotKind]);

/// `Item Class` names, English and Korean (the Korean ones as poe2db.tw/kr shows them; a Kakao copy
/// may space them differently, so spaces are ignored).
const ITEM_CLASSES: &[ItemClass] = &[
    ("Rings", "반지", &[SlotKind::Ring1, SlotKind::Ring2]),
    ("Amulets", "목걸이", &[SlotKind::Amulet]),
    ("Belts", "허리띠", &[SlotKind::Belt]),
    ("Gloves", "장갑", &[SlotKind::Gloves]),
    ("Boots", "장화", &[SlotKind::Boots]),
    ("Helmets", "투구", &[SlotKind::Helmet]),
    ("Body Armours", "갑옷", &[SlotKind::Body]),
    ("Shields", "방패", &[SlotKind::Offhand]),
    ("Bucklers", "버클러", &[SlotKind::Offhand]),
    ("Foci", "집중구", &[SlotKind::Offhand]),
    ("Quivers", "화살통", &[SlotKind::Offhand]),
    ("Quarterstaves", "육척봉", &[SlotKind::Weapon]),
    ("Bows", "활", &[SlotKind::Weapon]),
    ("Crossbows", "석궁", &[SlotKind::Weapon]),
    ("Wands", "마법봉", &[SlotKind::Weapon]),
    ("Staves", "지팡이", &[SlotKind::Weapon]),
    ("Sceptres", "셉터", &[SlotKind::Weapon]),
    ("Spears", "창", &[SlotKind::Weapon]),
    ("One Hand Maces", "한손 철퇴", &[SlotKind::Weapon]),
    ("Two Hand Maces", "양손 철퇴", &[SlotKind::Weapon]),
    ("Flails", "도리깨", &[SlotKind::Weapon]),
    ("Claws", "클로", &[SlotKind::Weapon]),
    ("Daggers", "단검", &[SlotKind::Weapon]),
    ("One Hand Swords", "한손 검", &[SlotKind::Weapon]),
    ("Two Hand Swords", "양손 검", &[SlotKind::Weapon]),
    ("One Hand Axes", "한손 도끼", &[SlotKind::Weapon]),
    ("Two Hand Axes", "양손 도끼", &[SlotKind::Weapon]),
    ("Talismans", "부적", &[SlotKind::Weapon]),
    ("Traps", "덫", &[SlotKind::Weapon]),
];

fn item_class_entry(item_class: &str) -> Option<&'static ItemClass> {
    let wanted = squash(item_class);
    ITEM_CLASSES.iter().find(|(en, ko, _)| squash(en) == wanted || squash(ko) == wanted)
}

pub(crate) fn english_item_class(item_class: &str) -> &str {
    item_class_entry(item_class).map_or(item_class, |(en, ..)| *en)
}

/// The plan slots an item of this class goes in; empty for things that are not worn.
pub fn slots_for_item_class(item_class: &str) -> Vec<SlotKind> {
    item_class_entry(item_class).map_or_else(Vec::new, |(_, _, slots)| slots.to_vec())
}
