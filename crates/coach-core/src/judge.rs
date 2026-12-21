//! The app's own verdict on an item, without the AI (design 2026-12-19-item-eval-tiers 5.2 and 5.5):
//! does it carry the slot's wanted modifiers, is it a strong pick, and is a cheap orb worth it.

use crate::Lang;
use crate::item::{AffixKind, ParsedItem, Rarity};
use crate::item_display::english_label;
use crate::mods::{ModData, Pool, ROLL};
use crate::odds::{orb_odds, OrbOdds, WantedRank, HIGH_ROLL_SLACK};
use crate::orbs::OrbRule;
use crate::plan::{KeyKind, ResolvedPlan, SlotKind, SlotPlan};
use crate::prompts::Fit;
use crate::reading::{ReadMod, Reading};
use serde::Serialize;
use std::collections::BTreeSet;

/// "✓ 사용 추천" needs at least this chance of a wanted modifier (design 5.2).
pub const SHORT_ORB_MIN: f32 = 0.10;
/// Strong pick B: a wanted modifier counts as high when its tier is at most the best tier plus this.
pub const HIGH_TIER_SLACK: u8 = 2;
/// Strong pick B counts a modifier only when at least this many of its tiers can roll at the item level. With
/// fewer, every roll is within the slack of the best, so being near it says nothing (user's ruling 2026-12-20,
/// after a real item level 5 copy came out ★).
pub const STRONG_MIN_TIERS: usize = 4;

/// A key item from the build file, with its Korean name looked up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyTarget {
    pub unique: bool,
    pub ko: String,
    pub why_ko: String,
    pub min_item_level: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Strong {
    /// A unique the build names, or a normal item of a base it names.
    #[serde(rename_all = "camelCase")]
    KeyItem {
        /// The key item's Korean name as the plan resolves it, so the build tab can tell which one was found.
        name_ko: String,
        why_ko: String,
        /// For a unique: how high its rolls sit in their ranges, 0–100 (advanced copy only).
        roll_pct: Option<u8>,
    },
    /// Two of the top three wanted modifiers are near the best tier at the item level.
    HighTier,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyNumber {
    pub label_ko: String,
    /// The item's line for this rank, or `None` ("없음").
    pub line: Option<String>,
    pub affix: Option<AffixKind>,
    pub tier: Option<u8>,
    pub best_tier: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortOrb {
    pub orb_id: String,
    pub name_ko: String,
    pub apply: bool,
    pub line_ko: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppEval {
    pub strong: Option<Strong>,
    pub fit: Fit,
    pub key_numbers: Vec<KeyNumber>,
    pub line_ko: String,
    pub orb_odds: Vec<OrbOdds>,
    /// What the odds call a high tier, such as "상위 등급(3~4등급)".
    pub high_tier_ko: String,
    /// The short mode's orb advice: transmutation or augmentation only. `None` when neither applies.
    pub short_orb: Option<ShortOrb>,
    pub notes_ko: Vec<String>,
}

/// `은`/`는` (or `을`/`를`, `이`/`가`) for a Korean word, by whether its last syllable ends in a consonant.
pub fn particle<'a>(word: &str, with: &'a str, without: &'a str) -> &'a str {
    let last = word.chars().rev().find(|c| !c.is_whitespace() && !matches!(c, ')' | '%'));
    match last {
        Some(c @ '가'..='힣') if (c as u32 - 0xAC00).is_multiple_of(28) => without,
        _ => with,
    }
}

/// Words that name several stats at once in build files.
const ALIASES: &[(&str, &[&str])] = &[
    ("Elemental Resistances", &["Fire Resistance", "Cold Resistance", "Lightning Resistance", "all Elemental Resistances"]),
    ("Added Elemental Damage", &["Adds Lightning Damage", "Adds Cold Damage", "Adds Fire Damage"]),
    ("원소 저항", &["화염 저항", "냉기 저항", "번개 저항", "모든 원소 저항"]),
    ("번개·냉기·화염 피해 추가", &["번개 피해 추가", "냉기 피해 추가", "화염 피해 추가"]),
];

/// Older plans without wanted_stats can describe modifiers in either client language.
/// These matches are deliberately inexact, so they never trigger strong pick B.
pub fn guess_ranks(data: &ModData, pool: Option<&Pool>, wanted_ko: &[String]) -> Vec<WantedRank> {
    let in_pool = |hash: u32| pool.is_none_or(|p| p.mods.iter().any(|m| m.def.stats.contains(&hash)));
    wanted_ko
        .iter()
        .map(|wish| {
            let phrases = ALIASES.iter().find(|(k, _)| k.eq_ignore_ascii_case(wish.trim()))
                .map_or_else(|| vec![wish.as_str()], |(_, v)| v.to_vec());
            let terms: Vec<Vec<_>> = phrases.iter().filter(|p| !p.trim().is_empty())
                .map(|p| p.split_whitespace().map(str::to_ascii_lowercase).collect()).collect();
            let stats = data
                .stats
                .iter()
                .filter(|s| in_pool(s.hash))
                .filter(|s| s.ko.iter().chain([&s.en]).any(|line| {
                    let line = line.to_ascii_lowercase();
                    terms.iter().any(|words| words.iter().all(|word| {
                        line.contains(word) || (word == "added" && line.contains("adds"))
                    }))
                }))
                .map(|s| s.hash)
                .collect();
            WantedRank { label_ko: display_wish(wish), stats, affix: None, exact: false }
        })
        .collect()
}

// Translate the label after matching. Older plans rely on the original text to infer stats.
fn display_wish(label: &str) -> String {
    Lang::current().pick(label, english_label(label)).to_owned()
}

/// A slot's wanted ranks: from `wanted_stats` when the build file has them, else guessed from the words.
pub fn wanted_ranks(data: &ModData, pool: Option<&Pool>, slot: &SlotPlan) -> Vec<WantedRank> {
    if slot.wanted_stats.is_empty() {
        return guess_ranks(data, pool, &slot.wanted_mods_ko);
    }
    slot.wanted_mods_ko
        .iter()
        .zip(&slot.wanted_stats)
        .map(|(label, w)| WantedRank { label_ko: display_wish(label), stats: w.stats.clone(), affix: w.affix, exact: true })
        .collect()
}

/// The build's key items for a slot, from the stage they start at (`stage` counts from 0).
pub fn key_targets(plan: &ResolvedPlan, slot: SlotKind, stage: usize) -> Vec<KeyTarget> {
    plan.key_items
        .iter()
        .filter(|k| k.item.slot == slot && k.item.from_stage.is_none_or(|from| stage + 1 >= usize::from(from)))
        .map(|k| KeyTarget {
            unique: k.item.kind == KeyKind::Unique,
            ko: Lang::current().pick(&k.name_ko, &k.item.item_ref).clone(),
            why_ko: k.item.why_ko.clone(),
            min_item_level: k.item.min_item_level,
        })
        .collect()
}

/// The item's modifier for a rank: the best tier when several match.
fn best_match<'m>(reading: &'m Reading, rank: &WantedRank) -> Option<&'m ReadMod> {
    reading.mods.iter().filter(|m| rank.matches_mod(m)).min_by_key(|m| m.tier.unwrap_or(u8::MAX))
}

/// How high the rolls sit in their ranges, 0–100, from an advanced copy's `12(10-16)` values.
pub fn roll_pct(item: &ParsedItem) -> Option<u8> {
    let shares: Vec<f64> = item
        .explicits
        .iter()
        .flat_map(|m| ROLL.captures_iter(&m.text))
        .filter_map(|c| {
            let [v, lo, hi] = [c.get(1)?, c.get(2)?, c.get(3)?].map(|m| m.as_str().parse::<f64>().unwrap_or(0.0));
            (hi > lo).then(|| ((v - lo) / (hi - lo)).clamp(0.0, 1.0))
        })
        .collect();
    (!shares.is_empty()).then(|| (shares.iter().sum::<f64>() / shares.len() as f64 * 100.0).round() as u8)
}

fn key_item(item: &ParsedItem, reading: &Reading, keys: &[KeyTarget]) -> Option<Strong> {
    let data = ModData::bundled();
    keys.iter().find_map(|k| {
        let hit = if k.unique {
            item.rarity == Rarity::Unique && item.name.as_deref().is_some_and(|name| {
                name.eq_ignore_ascii_case(&k.ko) || data.uniques.iter().any(|u|
                    (u.ko == k.ko || u.en.eq_ignore_ascii_case(&k.ko)) && (u.ko == name || u.en.eq_ignore_ascii_case(name)))
            })
        } else {
            item.rarity == Rarity::Normal
                && reading.base.is_some_and(|b| b.ko == k.ko || b.en.eq_ignore_ascii_case(&k.ko))
                && k.min_item_level.is_none_or(|min| item.item_level.is_some_and(|l| l >= min))
        };
        hit.then(|| Strong::KeyItem { name_ko: k.ko.clone(), why_ko: k.why_ko.clone(), roll_pct: if k.unique { roll_pct(item) } else { None } })
    })
}

/// Strong pick B, for rares: of the top three exact ranks, two near the best tier (both when there
/// are only two), each from a group with `STRONG_MIN_TIERS` tiers at the item level. Tiers come only from
/// an advanced copy. `found` is each rank's modifier.
fn high_tier(item: &ParsedItem, reading: &Reading, wanted: &[WantedRank], found: &[Option<&ReadMod>]) -> bool {
    if item.rarity != Rarity::Rare || wanted.iter().any(|r| !r.exact) || wanted.len() < 2 {
        return false;
    }
    let (Some(pool), Some(level)) = (&reading.pool, item.item_level) else { return false };
    let near = found.iter().take(3).flatten().filter(|m| match (m.tier, m.best_tier, &m.group, m.affix) {
        (Some(t), Some(b), Some(group), Some(affix)) => {
            t <= b + HIGH_TIER_SLACK && pool.tiers_at(group, affix, level) >= STRONG_MIN_TIERS
        }
        _ => false,
    });
    near.count() >= 2
}

/// The quick mode's line when neither transmutation nor augmentation is worth it.
pub const NO_SHORT_ORB: &str = "추천할 기초 오브가 없어요.";

fn short_orb(fit: Fit, odds: &[OrbOdds]) -> Option<ShortOrb> {
    let o = odds.iter().find(|o| o.orb_id == "transmutation" || o.orb_id == "augmentation")?;
    let chance = o.wanted.unwrap_or(0.0);
    let apply = fit == Fit::Fit && chance >= SHORT_ORB_MIN;
    let line_ko = if apply {
        match Lang::current() {
            Lang::Ko => format!("{}{} 사용해 보세요 — 원하는 옵션이 붙을 확률 {}% (추정)", o.name_ko, particle(&o.name_ko, "을", "를"), pct(chance)),
            Lang::En => format!("Try {} — {}% chance to hit a wanted mod (est.)", o.name_ko, pct(chance)),
        }
    } else {
        tr!(NO_SHORT_ORB, "No basic orb recommended.").to_string()
    };
    Some(ShortOrb { orb_id: o.orb_id.clone(), name_ko: o.name_ko.clone(), apply, line_ko })
}

pub fn pct(p: f32) -> String {
    let v = p * 100.0;
    if v > 0.0 && v < 1.0 { format!("{v:.1}") } else { format!("{v:.0}") }
}

/// What the odds call a high tier (design 5.6): the best tier at the item level and the next, as
/// "상위 등급(3~4등급)" when every wanted modifier has the same best tier.
fn high_tier_ko(reading: &Reading, wanted: &[WantedRank], item_level: u8) -> String {
    let mut bests = BTreeSet::new();
    if let Some(pool) = &reading.pool {
        // Each wanted group once: its tiers share one best tier.
        let mut groups: Vec<(&str, AffixKind)> = Vec::new();
        for m in pool.mods.iter().map(|pm| pm.def) {
            let group = (m.group.as_str(), m.affix);
            if m.level <= item_level && !groups.contains(&group) && wanted.iter().any(|r| r.matches(&m.stats, Some(m.affix))) {
                groups.push(group);
            }
        }
        bests.extend(groups.into_iter().filter_map(|(g, affix)| pool.best_tier(g, affix, item_level)));
    }
    match bests.first() {
        Some(b) if bests.len() == 1 => tr_format!("상위 등급({b}~{}등급)", "High Tier (T{b}–T{})", b + HIGH_ROLL_SLACK),
        _ => tr!("상위 등급(각 옵션의 최고 등급과 그다음 등급)", "High Tier (top 2 tiers per mod)").to_string(),
    }
}

/// The app's verdict. `wanted` is the slot's ranks in build order; `keys` the key items for this slot
/// and stage; `orbs` the orbs that can go on the item.
pub fn app_eval(item: &ParsedItem, reading: &Reading, wanted: &[WantedRank], keys: &[KeyTarget], orbs: &[&OrbRule]) -> AppEval {
    let found: Vec<Option<&ReadMod>> = wanted.iter().map(|r| best_match(reading, r)).collect();
    let matched: Vec<&WantedRank> = wanted.iter().zip(&found).filter(|(_, m)| m.is_some()).map(|(r, _)| r).collect();
    let unknown = reading.unknown_count();
    let fit = if !matched.is_empty() {
        Fit::Fit
    } else if unknown > 0 {
        Fit::Maybe
    } else {
        Fit::Poor
    };
    let strong = key_item(item, reading, keys).or_else(|| high_tier(item, reading, wanted, &found).then_some(Strong::HighTier));
    let key_numbers = wanted
        .iter()
        .zip(&found)
        .take(3)
        .map(|(r, &m)| {
            KeyNumber {
                label_ko: r.label_ko.clone(),
                line: m.map(|m| m.text.clone()),
                affix: m.and_then(|m| m.affix),
                tier: m.and_then(|m| m.tier),
                best_tier: m.and_then(|m| m.best_tier),
            }
        })
        .collect();
    let odds = orb_odds(item, reading, wanted, orbs);

    let labels = |rs: &[&WantedRank]| rs.iter().map(|r| r.label_ko.as_str()).collect::<Vec<_>>().join(", ");
    let line_ko = match (&strong, fit) {
        (Some(Strong::KeyItem { why_ko, .. }), _) => why_ko.clone(),
        (Some(Strong::HighTier), _) => tr_format!("원하는 옵션이 높은 등급으로 붙어 있어요: {}", "High-tier wanted mods present: {}", labels(&matched)),
        (None, Fit::Fit) => tr_format!("원하는 옵션이 붙어 있어요: {}", "Wanted mods present: {}", labels(&matched)),
        (None, Fit::Maybe) => tr_count!(unknown, "원하는 옵션은 보이지 않지만 확인되지 않은 옵션이 {unknown}개 있어요.", "No wanted mod spotted, but {unknown} mod could not be recognized.", "No wanted mods spotted, but {unknown} mods could not be recognized."),
        (None, Fit::Poor) => tr!("이 단계에 필요한 옵션이 없어요.", "No wanted mods for this build stage.").to_string(),
    };

    let notes_ko = notes(item, reading, wanted, &found, keys, &odds);
    let high_tier_ko = high_tier_ko(reading, wanted, item.item_level.unwrap_or(1));
    AppEval { strong, fit, key_numbers, line_ko, short_orb: short_orb(fit, &odds), orb_odds: odds, high_tier_ko, notes_ko }
}

/// What the card adds under its line: a key base, what the copy could not show, and full sides.
fn notes(item: &ParsedItem, reading: &Reading, wanted: &[WantedRank], found: &[Option<&ReadMod>], keys: &[KeyTarget], odds: &[OrbOdds]) -> Vec<String> {
    let unknown = reading.unknown_count();
    let magic_or_rare = matches!(item.rarity, Rarity::Magic | Rarity::Rare);
    let mut notes_ko = Vec::new();
    let base_is_key = keys.iter().any(|k| !k.unique && reading.base.is_some_and(|b| b.ko == k.ko || b.en.eq_ignore_ascii_case(&k.ko)));
    if base_is_key && magic_or_rare {
        notes_ko.push(tr!("빌드 핵심 베이스예요.", "Build key item base.").to_string());
    }
    if magic_or_rare && !item.has_headers {
        notes_ko.push(tr!("⚠ 일반 복사로는 옵션 등급을 확인할 수 없어요.", "⚠ Standard copy cannot read mod tiers (use Ctrl+Alt+C).").to_string());
    }
    if magic_or_rare && reading.slots.any.is_none() {
        notes_ko.push(tr!("접두·접미 구분을 확인할 수 없어 오브 확률을 계산하지 못했어요.", "Could not separate prefixes/suffixes, so orb odds were not calculated.").to_string());
    }
    if unknown > 0 && odds.iter().any(|o| o.wanted.is_some()) {
        notes_ko.push(tr_count!(unknown, "확인되지 않은 옵션 {unknown}개는 확률 계산에서 제외했어요.", "Excluded {unknown} unrecognized mod from odds calculation.", "Excluded {unknown} unrecognized mods from odds calculation."));
    }
    if reading.pool.as_ref().is_some_and(|p| p.by_count) && odds.iter().any(|o| o.wanted.is_some()) {
        notes_ko.push(tr!("이 아이템 종류는 가중치 데이터가 없어 옵션 개수로 계산했어요.", "No weight data for this item type; odds are estimated by mod count.").to_string());
    }
    // What is still missing, and whether the free room can take it (design 5.5 B): only an orb that
    // adds to the item as it is (augmentation, exalted) can find a side full.
    for (i, r) in wanted.iter().enumerate().filter(|(i, _)| found[*i].is_none()) {
        if let Some(side) = odds.iter().find_map(|o| o.ranks.get(i)?.blocked) {
            notes_ko.push(match Lang::current() {
                Lang::Ko => format!("{} 자리가 가득 차서 {}{} 붙을 수 없어요.", side.label(Lang::current()), r.label_ko, particle(&r.label_ko, "은", "는")),
                Lang::En => format!("{} slots are full, so {} cannot roll.", side.label(Lang::current()), r.label_ko),
            });
        }
    }
    notes_ko
}
