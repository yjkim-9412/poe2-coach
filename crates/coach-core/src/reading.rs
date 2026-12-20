//! A copied item's modifier lines tied to the modifier data: which modifier each is, its prefix/suffix
//! side, its tier against the best tier at the item level, and the free room on each side
//! (design 2026-12-19-item-eval-tiers 5.4).

use crate::item::{count_slots, AffixKind, OpenSlots, ParsedItem};
use crate::mods::{BaseDef, ModData, ModDef, Pool};
use serde::Serialize;

/// One modifier of the item: the lines one advanced-copy header owns, or in a plain copy one line
/// (two when they can only be one hybrid modifier).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadMod {
    pub text: String,
    /// The stat numbers of its lines, as tied to the modifier. Kept out of the cards and records, like `group`.
    #[serde(skip_serializing)]
    pub stats: Vec<u32>,
    #[serde(skip_serializing)]
    pub group: Option<String>,
    pub affix: Option<AffixKind>,
    /// From the advanced copy; a plain copy does not say.
    pub tier: Option<u8>,
    /// The best tier of its group that can roll at the item level.
    pub best_tier: Option<u8>,
    /// Tied to a modifier that can roll on this base. Unknown modifiers are left out of the odds.
    pub known: bool,
}

#[derive(Debug, Clone)]
pub struct Reading<'a> {
    pub base: Option<&'a BaseDef>,
    pub pool: Option<Pool<'a>>,
    pub mods: Vec<ReadMod>,
    pub slots: OpenSlots,
}

impl Reading<'_> {
    pub fn unknown_count(&self) -> usize {
        self.mods.iter().filter(|m| !m.known).count()
    }
}

pub fn read_item<'a>(data: &'a ModData, item: &ParsedItem) -> Reading<'a> {
    let base = data.base_of(item);
    let pool = base.map(|b| data.pool(b));
    let item_level = item.item_level.unwrap_or(1);
    let read = |lines: &[&str], hashes: &[&[u32]], affix, tier| read_mod(pool.as_ref(), lines, hashes, affix, tier, item_level);
    let mut mods = Vec::new();
    let mut ambiguous = false;

    if item.has_headers {
        // Each header owns its lines, even one the parser did not understand: its side then comes from the data.
        for line in &item.explicits {
            let lines: Vec<&str> = line.text.lines().collect();
            let hashes: Vec<&[u32]> = lines.iter().map(|l| data.stats_for(l)).collect();
            mods.push(read(&lines, &hashes, line.affix, line.tier));
        }
    } else {
        // A plain copy has no headers: a hybrid modifier is two lines in a row.
        let lines: Vec<&str> = item.explicits.iter().flat_map(|l| l.text.lines()).collect();
        let hashes: Vec<&[u32]> = lines.iter().map(|l| data.stats_for(l)).collect();
        let fits = |h: &[&[u32]]| pool.as_ref().is_some_and(|p| !candidates(p, h, None).is_empty());
        let mut i = 0;
        while i < lines.len() {
            let step = match hashes.get(i..i + 2) {
                Some(pair) if fits(pair) => {
                    // Two modifiers or one hybrid: the plain copy cannot tell.
                    let either = fits(&pair[..1]) && fits(&pair[1..]);
                    ambiguous |= either;
                    if either { 1 } else { 2 }
                }
                _ => 1,
            };
            mods.push(read(&lines[i..i + step], &hashes[i..i + step], None, None));
            i += step;
        }
    }

    let slots = if ambiguous { OpenSlots::default() } else { count_slots(item.rarity, mods.iter().map(|m| m.affix)) };
    Reading { base, pool, mods, slots }
}

/// The modifiers on this base that write exactly these lines (`hashes`: each line's stat numbers), on the given side.
fn candidates<'p>(pool: &'p Pool, hashes: &[&[u32]], affix: Option<AffixKind>) -> Vec<&'p ModDef> {
    pool.mods
        .iter()
        .map(|m| m.def)
        .filter(|m| affix.is_none_or(|a| m.affix == a))
        .filter(|m| m.stats.len() == hashes.len() && hashes.iter().all(|line| line.iter().any(|h| m.stats.contains(h))))
        .collect()
}

fn read_mod(
    pool: Option<&Pool>,
    lines: &[&str],
    hashes: &[&[u32]],
    header_affix: Option<AffixKind>,
    tier: Option<u8>,
    item_level: u8,
) -> ReadMod {
    let text = lines.join("\n");
    let found = pool.map(|p| candidates(p, hashes, header_affix)).unwrap_or_default();
    let Some(first) = found.first() else {
        let stats = hashes.iter().filter_map(|h| h.first().copied()).collect();
        return ReadMod { text, stats, group: None, affix: header_affix, tier, best_tier: None, known: false };
    };
    // Every candidate is one group in practice; the data report counts the few stats on both sides.
    let affix = header_affix.or_else(|| found.iter().all(|m| m.affix == first.affix).then_some(first.affix));
    let best_tier = match (pool, affix) {
        (Some(p), Some(a)) => p.best_tier(&first.group, a, item_level),
        _ => None,
    };
    ReadMod { text, stats: first.stats.clone(), group: Some(first.group.clone()), affix, tier, best_tier, known: true }
}
