//! Chances that an orb adds a wanted modifier, counted from the modifiers that can roll on the base
//! and the free room on each side (design 2026-12-19-item-eval-tiers 5.6). All chances are estimates
//! from community weights, except chaos and annulment's chance of losing a wanted modifier.

use crate::item::{max_per_side, AffixKind, ParsedItem, Rarity};
use crate::mods::{ModDef, Pool};
use crate::orbs::OrbRule;
use crate::reading::{ReadMod, Reading};
use serde::Serialize;

/// One rank of the build's wanted modifiers for a slot: any of its stats counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WantedRank {
    pub label_ko: String,
    pub stats: Vec<u32>,
    pub affix: Option<AffixKind>,
    /// From the plan's `wanted_stats`; false when guessed from the Korean words.
    pub exact: bool,
}

impl WantedRank {
    pub(crate) fn matches(&self, stats: &[u32], affix: Option<AffixKind>) -> bool {
        stats.iter().any(|s| self.stats.contains(s)) && (self.affix.is_none() || affix.is_none() || self.affix == affix)
    }

    pub fn matches_mod(&self, m: &ReadMod) -> bool {
        m.known && self.matches(&m.stats, m.affix)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankOdds {
    pub label_ko: String,
    pub chance: f32,
    /// Chance it lands in the top two tiers that can roll at the item level.
    pub high_tier: f32,
    /// It can roll on this base, but only on this side, which is full.
    pub blocked: Option<AffixKind>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrbOdds {
    pub orb_id: String,
    pub name_ko: String,
    /// Chance any wanted modifier is added. `None` when the free room or the base is unknown.
    pub wanted: Option<f32>,
    pub high_tier: Option<f32>,
    pub ranks: Vec<RankOdds>,
    /// Chaos and annulment: chance the removed modifier is wanted, if all affixes are countable and known.
    pub lose_good: Option<f32>,
}

/// Odds "high tier": at most this many tiers below the best that can roll at the item level (design 5.6).
pub(crate) const HIGH_ROLL_SLACK: u8 = 1;

/// Prefix and suffix room as an orb sees it.
#[derive(Debug, Clone)]
struct Room {
    max: u8,
    used: [u8; 2],
    groups: Vec<String>,
}

fn side(a: AffixKind) -> usize {
    match a {
        AffixKind::Prefix => 0,
        AffixKind::Suffix => 1,
    }
}

impl Room {
    /// The room of an item that becomes `after` with nothing on it.
    fn empty(after: Rarity) -> Room {
        Room { max: max_per_side(after).unwrap_or(0), used: [0, 0], groups: Vec::new() }
    }

    /// The item's room once it is `after`, from the free room the reading counted.
    fn of(item: &ParsedItem, reading: &Reading, after: Rarity) -> Option<Room> {
        let now = max_per_side(item.rarity)?;
        let used = [now - reading.slots.prefix?, now - reading.slots.suffix?];
        Some(Room { used, groups: reading.mods.iter().filter_map(|m| m.group.clone()).collect(), ..Room::empty(after) })
    }

    fn without(&self, m: &ReadMod) -> Room {
        let mut room = self.clone();
        if let Some(a) = m.affix {
            room.used[side(a)] = room.used[side(a)].saturating_sub(1);
        }
        if let Some(i) = m.group.as_ref().and_then(|g| room.groups.iter().position(|x| x == g)) {
            room.groups.remove(i);
        }
        room
    }

    fn open(&self, a: AffixKind) -> bool {
        self.used[side(a)] < self.max
    }
}

/// A chance and the part of it in the top tiers.
#[derive(Debug, Clone, Copy, Default)]
struct Hit {
    chance: f64,
    high: f64,
}

impl Hit {
    fn add(&mut self, w: f64, high: bool) {
        self.chance += w;
        if high {
            self.high += w;
        }
    }

    fn plus(self, o: Hit) -> Hit {
        Hit { chance: self.chance + o.chance, high: self.high + o.high }
    }

    fn map(self, f: impl Fn(f64) -> f64) -> Hit {
        Hit { chance: f(self.chance), high: f(self.high) }
    }
}

/// One random modifier added to the room: the chance of any wanted one, and per rank with the full
/// side it would need when it cannot land.
struct Draw {
    any: Hit,
    ranks: Vec<(Hit, Option<AffixKind>)>,
}

impl Draw {
    fn new(pool: &Pool, room: &Room, item_level: u8, wanted: &[WantedRank]) -> Draw {
        let rolls = |m: &ModDef| m.level <= item_level && !room.groups.contains(&m.group);
        let high = |m: &ModDef| {
            let best = pool.best_tier(&m.group, m.affix, item_level);
            matches!((pool.tier_of(m), best), (Some(t), Some(b)) if t <= b + HIGH_ROLL_SLACK)
        };
        let mut total = 0.0;
        let mut any = Hit::default();
        let mut ranks = vec![Hit::default(); wanted.len()];
        for pm in pool.mods.iter().filter(|pm| rolls(pm.def) && room.open(pm.def.affix)) {
            let (m, w) = (pm.def, f64::from(pm.weight));
            total += w;
            // Set once a rank matches, so the tier is only looked up for wanted modifiers.
            let mut is_high = None;
            for (r, hit) in wanted.iter().zip(&mut ranks) {
                if r.matches(&m.stats, Some(m.affix)) {
                    hit.add(w, *is_high.get_or_insert_with(|| high(m)));
                }
            }
            if let Some(h) = is_high {
                any.add(w, h);
            }
        }
        // A rank with no candidate on the open sides: say which full side it would need.
        let blocked = |r: &WantedRank| {
            let m = pool.mods.iter().map(|pm| pm.def).find(|m| rolls(m) && !room.open(m.affix) && r.matches(&m.stats, Some(m.affix)));
            m.map(|m| m.affix)
        };
        let share = |x: f64| if total > 0.0 { x / total } else { 0.0 };
        Draw {
            any: any.map(share),
            ranks: wanted.iter().zip(ranks).map(|(r, hit)| (hit.map(share), if hit.chance > 0.0 { None } else { blocked(r) })).collect(),
        }
    }

    /// The chance of at least one hit in `n` independent draws (alchemy adds several modifiers).
    fn repeated(self, n: i32) -> Draw {
        let at_least_one = |p: f64| 1.0 - (1.0 - p).powi(n);
        Draw { any: self.any.map(at_least_one), ranks: self.ranks.into_iter().map(|(h, b)| (h.map(at_least_one), b)).collect() }
    }

    fn mean(draws: Vec<Draw>) -> Option<Draw> {
        let n = draws.len() as f64;
        let mut it = draws.into_iter();
        let mut sum = it.next()?;
        for d in it {
            sum.any = sum.any.plus(d.any);
            for ((s, sb), (h, b)) in sum.ranks.iter_mut().zip(d.ranks) {
                *s = s.plus(h);
                // Chaos frees the removed side, so a rank is blocked only if every removal leaves it blocked.
                if b.is_none() {
                    *sb = None;
                }
            }
        }
        let avg = |x: f64| x / n;
        Some(Draw { any: sum.any.map(avg), ranks: sum.ranks.into_iter().map(|(h, b)| (h.map(avg), b)).collect() })
    }
}

/// Odds for each orb that has them, in the order given. Divine and Vaal orbs get none.
pub fn orb_odds(item: &ParsedItem, reading: &Reading, wanted: &[WantedRank], orbs: &[&OrbRule]) -> Vec<OrbOdds> {
    let item_level = item.item_level.unwrap_or(1);
    let draw = |room: Option<Room>| Some(Draw::new(reading.pool.as_ref()?, &room?, item_level, wanted));
    let room = |after| Room::of(item, reading, after);
    let lose_good = || {
        // An unrecognized affix might be wanted, and an ambiguous plain copy might
        // not even have the right modifier count. Do not present a lower bound as exact.
        if reading.unknown_count() > 0 || reading.slots.any.is_none() || wanted.is_empty() {
            return None;
        }
        let total = reading.mods.len();
        let good = reading.mods.iter().filter(|m| wanted.iter().any(|r| r.matches_mod(m))).count();
        (total > 0).then(|| good as f32 / total as f32)
    };
    orbs.iter()
        .filter_map(|orb| {
            let (draw, lose) = match orb.id.as_str() {
                "transmutation" => (draw(Some(Room::empty(Rarity::Magic))), None),
                "augmentation" => (draw(room(Rarity::Magic)), None),
                "regal" | "exalted" => (draw(room(Rarity::Rare)), None),
                "alchemy" => (draw(Some(Room::empty(Rarity::Rare))).map(|d| d.repeated(4)), None),
                "chaos" => {
                    let per_removal =
                        room(Rarity::Rare).and_then(|full| Draw::mean(reading.mods.iter().filter_map(|m| draw(Some(full.without(m)))).collect()));
                    (per_removal, lose_good())
                }
                "annulment" => (None, lose_good()),
                _ => return None,
            };
            let ranks = draw.as_ref().map_or_else(Vec::new, |d| {
                wanted
                    .iter()
                    .zip(&d.ranks)
                    .map(|(r, (hit, blocked))| RankOdds {
                        label_ko: r.label_ko.clone(),
                        chance: hit.chance as f32,
                        high_tier: hit.high as f32,
                        blocked: *blocked,
                    })
                    .collect()
            });
            Some(OrbOdds {
                orb_id: orb.id.clone(),
                name_ko: orb.name(crate::Lang::current()).to_owned(),
                wanted: draw.as_ref().map(|d| d.any.chance as f32),
                high_tier: draw.as_ref().map(|d| d.any.high as f32),
                ranks,
                lose_good: lose,
            })
        })
        .collect()
}
