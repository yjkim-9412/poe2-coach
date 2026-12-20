//! Local comparison of explicit and implicit modifiers in separate groups. A missing reading is never a zero.
use crate::Lang;
use crate::gear::{GearItem, GearSlot};
use crate::item::{ParsedItem, Rarity};
use crate::mods::{stat_key, ModData, ROLL};
use crate::odds::WantedRank;
use crate::orbs::slots_for_item_class;
use crate::reading::{read_item, ReadMod};
use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    Gained,
    Lost,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Difference {
    pub kind: Change,
    pub text: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// A verified reference. No character, file, account or other slots travel with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Equipped {
    pub copied: bool,
    pub name: Option<String>,
    pub base: String,
    pub item_level: Option<u8>,
    pub rarity: Rarity,
    pub quality: Option<u8>,
    pub corrupted: bool,
    pub mods: Vec<String>,
    pub implicits: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Comparison {
    Deferred { reason: &'static str },
    Ready { slot: &'static str, saved_at: i64, current: Box<Equipped>, lines: Vec<Difference> },
}

pub fn slot_for(item: &ParsedItem) -> Result<GearSlot, &'static str> {
    match slots_for_item_class(&item.item_class).as_slice() {
        [kind] => Ok(GearSlot::from_kind(*kind)),
        [] => Err(tr!("장비 부위 확인 필요", "Unable to identify gear slot")),
        _ => Err(tr!("반지 위치 선택 필요", "Select which ring slot to compare")),
    }
}

/// An explicitly copied ring identifies the one to replace without choosing
/// a side in the saved inventory.
pub fn reference_slot(item: &ParsedItem) -> Result<&'static str, &'static str> {
    match slots_for_item_class(&item.item_class).as_slice() {
        [kind] => Ok(GearSlot::from_kind(*kind).label(Lang::current())),
        [crate::plan::SlotKind::Ring1, crate::plan::SlotKind::Ring2] => Ok(tr!("반지", "Ring")),
        _ => Err(tr!("장비 부위 확인 필요", "Unable to identify gear slot")),
    }
}

const INCOMPLETE: &str = "일부 옵션을 읽지 못했어요";
const HANDS: &str = "무기와 보조 장비 조합 확인 필요";

struct Line {
    stat: u32,
    text: String,
    priority: usize,
}

fn lines(mods: &[ReadMod], wanted: &[WantedRank]) -> Option<Vec<Line>> {
    let data = ModData::bundled();
    let mut out: Vec<Line> = Vec::new();
    for m in mods {
        // PoB can split a hybrid into two separate lines (e.g. accuracy and
        // light radius). A single unambiguous stat is enough to compare its
        // displayed roll, without inferring a prefix, suffix or tier.
        let unambiguous = m.stats.len() == 1 && data.stats_for(&m.text) == m.stats.as_slice();
        if ((!m.known || m.affix.is_none()) && !unambiguous) || m.stats.len() != m.text.lines().count() {
            return None;
        }
        let priority = wanted.iter().position(|r| r.matches_mod(m)).unwrap_or(usize::MAX);
        for raw in m.text.lines() {
            let mut candidates = data.stats_for(raw).iter().filter(|s| m.stats.contains(s));
            let stat = *candidates.next()?;
            // No summing hybrids, multiple rolls of one stat or ambiguous local/global values.
            if candidates.next().is_some()
                || out.iter().any(|l| l.stat == stat)
                || ROLL.captures_iter(raw).any(|c| c.get(1).is_none())
            {
                return None;
            }
            let text = crate::gear::localized_line(&ROLL.replace_all(raw, "$1"), Lang::current());
            out.push(Line { stat, text, priority });
        }
    }
    Some(out)
}

static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[+-]?\d+(?:\.\d+)?%?").unwrap());

fn changed(before: &str, after: &str) -> String {
    // Keep signs, decimals and both ends of a range. Abbreviate only a single roll.
    let mut numbers = NUMBER.find_iter(before);
    if let (Some(old), None, Some(new)) = (numbers.next(), numbers.next(), NUMBER.find(after)) {
        return format!("{}{} → {}{}", &before[..old.start()], old.as_str(), new.as_str(), &before[old.end()..]);
    }
    format!("{before} → {after}")
}

fn differences(old: &[Line], new: &[Line]) -> Option<Vec<Difference>> {
    let mut additions = Vec::new();
    let mut losses = Vec::new();
    for line in new {
        let diff = match old.iter().find(|o| o.stat == line.stat) {
            Some(o) if o.text == line.text => continue,
            Some(o) if stat_key(&o.text) == stat_key(&line.text) => {
                Difference {
                    kind: Change::Changed, text: changed(&o.text, &line.text),
                    before: Some(o.text.clone()), after: Some(line.text.clone()),
                }
            }
            Some(_) => return None,
            None => Difference { kind: Change::Gained, text: line.text.clone(), before: None, after: Some(line.text.clone()) },
        };
        additions.push((line.priority, diff));
    }
    for line in old.iter().filter(|o| !new.iter().any(|n| n.stat == o.stat)) {
        let text = line.text.to_ascii_lowercase();
        let defense = ["저항", "생명력", "보호막", "방어도", "회피", "resistance", "life", "energy shield", "armour", "evasion"]
            .iter().any(|word| text.contains(word));
        losses.push(((!defense, line.priority), Difference {
            kind: Change::Lost, text: line.text.clone(), before: Some(line.text.clone()), after: None,
        }));
    }
    additions.sort_by_key(|v| v.0);
    losses.sort_by_key(|v| v.0);
    let mut additions = additions.into_iter().map(|v| v.1);
    let mut losses = losses.into_iter().map(|v| v.1);
    // The first two rows form the quick preview. Keep all others for the detailed card.
    Some(additions.next().into_iter().chain(losses.next()).chain(additions).chain(losses).collect())
}

// Keep implicit lines separate from rolled affixes. Pair only a unique,
// identical wording and unit. A new property (e.g. chaining on a bow)
// can be displayed verbatim even when it has no affix in the mod pool.
fn implicit_rolls(raw: &[String]) -> Result<Vec<String>, &'static str> {
    raw.iter().flat_map(|s| s.lines()).map(|s| {
        if s.trim().is_empty() || ROLL.captures_iter(s).any(|c| c.get(1).is_none()) {
            return Err(tr!("고정 옵션 수치 확인 필요", "Check implicit modifier rolls manually"));
        }
        Ok(crate::gear::localized_line(&ROLL.replace_all(s.trim(), "$1"), Lang::current()))
    }).collect()
}

fn implicit_differences(before: &[String], after: &[String]) -> Vec<Difference> {
    let mut old: Vec<_> = before.iter().collect();
    let mut new = Vec::new();
    for line in after {
        if let Some(i) = old.iter().position(|s| *s == line) {
            old.remove(i);
        } else {
            new.push(line);
        }
    }
    let mut result = Vec::new();
    for line in new.iter().copied() {
        let key = NUMBER.replace_all(line, "#");
        let same = |s: &str| NUMBER.replace_all(s, "#") == key;
        let text = tr_format!("고정 · {line}", "Implicit · {line}");
        let mut matches = old.iter().enumerate().filter(|(_, s)| same(s));
        if let (Some((index, _)), None, 1) = (matches.next(), matches.next(), new.iter().filter(|s| same(s)).count()) {
            let previous = old.remove(index);
            result.push(Difference {
                kind: Change::Changed, text: tr_format!("고정 · {}", "Implicit · {}", changed(previous, line)),
                before: Some(tr_format!("고정 · {previous}", "Implicit · {previous}")), after: Some(text),
            });
        } else {
            result.push(Difference { kind: Change::Gained, text: text.clone(), before: None, after: Some(text) });
        }
    }
    for line in old {
        let text = tr_format!("고정 · {line}", "Implicit · {line}");
        result.push(Difference { kind: Change::Lost, text: text.clone(), before: Some(text), after: None });
    }
    result
}

/// Only a confirmed slot for the tracked character may be passed in. Different weapon setups,
/// unaccounted rune effects and incomplete copies have no trustworthy delta.
pub fn compare(
    item: &ParsedItem,
    mods: &[ReadMod],
    saved: &GearItem,
    saved_at: i64,
    wanted: &[WantedRank],
) -> Result<Comparison, &'static str> {
    compare_to(item, mods, saved, saved_at, wanted, false)
}

pub fn compare_to(
    item: &ParsedItem, mods: &[ReadMod], saved: &GearItem, saved_at: i64, wanted: &[WantedRank], copied: bool,
) -> Result<Comparison, &'static str> {
    let slot = reference_slot(item)?;
    let saved = saved.localized(Lang::current());
    let old_item = saved.to_parsed();
    if reference_slot(&old_item)? != slot {
        return Err(tr!("같은 부위의 장비 확인 필요", "Items must belong to the same slot"));
    }
    let data = ModData::bundled();
    let new_base = data.base_of(item).ok_or(tr!(INCOMPLETE, "Some modifiers could not be parsed"))?;
    let old = read_item(data, &old_item);
    let old_base = old.base.ok_or(tr!(INCOMPLETE, "Some modifiers could not be parsed"))?;
    if matches!(slot_for(item), Ok(GearSlot::Weapon | GearSlot::Offhand)) && old_base.class != new_base.class {
        return Err(tr!(HANDS, "Check weapon / off-hand setup manually"));
    }
    if !saved.added.is_empty() {
        return Err(tr!("룬이나 인챈트 확인 필요", "Check socketed runes or enchantments manually"));
    }
    for (i, read) in [(item, mods), (&old_item, old.mods.as_slice())] {
        if (i.has_headers && !i.advanced)
            || (i.rarity != Rarity::Normal && read.is_empty())
            || matches!(i.rarity, Rarity::Other | Rarity::Unique)
        {
            return Err(tr!(INCOMPLETE, "Some modifiers could not be parsed"));
        }
    }
    let before = lines(&old.mods, wanted).ok_or(tr!(INCOMPLETE, "Some modifiers could not be parsed"))?;
    let after = lines(mods, wanted).ok_or(tr!(INCOMPLETE, "Some modifiers could not be parsed"))?;
    let implicits = implicit_rolls(&saved.implicits)?;
    let mut lines = implicit_differences(&implicits, &implicit_rolls(&item.implicits)?);
    let mut explicit = differences(&before, &after).ok_or(tr!(INCOMPLETE, "Some modifiers could not be parsed"))?;
    if !lines.is_empty() {
        // Keep a lost roll in the two-line preview when the new implicit is a gain.
        let opposite = match lines[0].kind {
            Change::Gained => Change::Lost,
            Change::Lost | Change::Changed => Change::Gained,
        };
        if let Some(i) = explicit.iter().position(|d| d.kind == opposite) {
            lines.insert(1, explicit.remove(i));
        }
    }
    lines.extend(explicit);
    let current = Box::new(Equipped {
        copied, name: saved.name.clone(), base: Lang::current().pick(&old_base.ko, &old_base.en).clone(), item_level: saved.item_level,
        quality: saved.quality, corrupted: saved.corrupted, rarity: saved.rarity,
        mods: before.into_iter().map(|line| line.text).collect(), implicits,
    });
    Ok(Comparison::Ready { slot, saved_at, current, lines })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::parse_item;
    const BOW: &str = include_str!("../tests/fixtures/items/ko-magic-bow-advanced.txt");

    fn compare_bow(old: &str) -> Result<Comparison, &'static str> {
        let item = parse_item(BOW).unwrap();
        let saved = GearItem::from_evaluated(&serde_json::json!(parse_item(old).unwrap())).unwrap();
        compare(&item, &read_item(ModData::bundled(), &item).mods, &saved, 123, &[])
    }

    const SHORTBOW: &str = "아이템 종류: 활\n아이템 희귀도: 희귀\n이전 활\n단궁\n--------\n아이템 레벨: 8\n--------\n물리 피해 54% 증가\n물리 피해 5~7 추가\n정확도 +17\n공격 속도 5% 증가\n시야 반경 5% 증가\n";

    #[test]
    fn synced_shortbow_against_chain_bow_keeps_implicit_separate() {
        let candidate = parse_item(include_str!("../tests/fixtures/items/ko-rare-chain-bow-advanced.constructed.txt")).unwrap();
        assert_eq!(candidate.implicits.len(), 1);
        assert_eq!(candidate.explicits.len(), 5);
        let saved = GearItem::from_evaluated(&serde_json::json!(parse_item(SHORTBOW).unwrap())).unwrap();
        let reading = read_item(ModData::bundled(), &candidate);
        let Comparison::Ready { lines, .. } = compare(&candidate, &reading.mods, &saved, 123, &[]).unwrap() else { panic!() };
        assert_eq!(lines[0].text, "고정 · 투사체 공격 시 28% 확률로 연쇄");
        assert_eq!(lines[1].kind, Change::Lost);
        assert!(lines.iter().any(|l| l.text == "물리 피해 54% → 56% 증가"));
        assert!(lines.iter().any(|l| l.text == "정확도 +17 → +15"));
        assert!(!lines.iter().any(|l| l.text.contains("시야 반경")));
    }

    #[test]
    fn implicit_rolls_do_not_mix_with_affixes_or_invent_missing_values() {
        let old = implicit_rolls(&["화염 저항 +20(15-25)%".into()]).unwrap();
        let same = ["화염 저항 +20%".to_string()];
        assert!(implicit_differences(&old, &same).is_empty());
        let diff = implicit_differences(&old, &["화염 저항 +25%".into()]);
        assert_eq!(diff.len(), 1);
        assert_eq!(diff[0].text, "고정 · 화염 저항 +20% → +25%");
        assert_eq!(implicit_differences(&old, &[])[0].kind, Change::Lost);
        assert!(implicit_rolls(&["화염 저항 (15-25)%".into()]).is_err());
    }

    #[test]
    fn synced_shortbow_without_advanced_headers() {
        let Comparison::Ready { current, .. } = compare_bow(SHORTBOW).unwrap() else { panic!() };
        assert!(!current.copied);
        assert_eq!(current.mods.len(), 5);
        assert!(current.mods.contains(&"물리 피해 54% 증가".to_string()));
    }

    #[test]
    fn real_bow_keeps_both_rolls_and_drops_the_roll_ranges() {
        let old = "아이템 종류: 활\n아이템 희귀도: 마법\n조잡한 활\n--------\n아이템 레벨: 5\n--------\n공격 속도 8% 증가\n";
        let Comparison::Ready { slot, saved_at, lines, current } = compare_bow(old).unwrap() else { panic!() };
        assert_eq!((slot, saved_at), ("무기", 123));
        assert_eq!(current.mods, ["공격 속도 8% 증가"]);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].kind, Change::Gained);
        assert_eq!(lines[0].after.as_deref(), Some("화염 피해 1~5 추가"));
        assert!(lines[0].before.is_none());
        assert_eq!(lines[1].kind, Change::Lost);
        assert_eq!(lines[1].before.as_deref(), Some("공격 속도 8% 증가"));
        assert!(lines[1].after.is_none());
        assert!(matches!(compare_bow(BOW), Ok(Comparison::Ready { lines, .. }) if lines.is_empty()));
        let old = BOW.replace("13(10-16)", "11(10-16)");
        assert!(matches!(compare_bow(&old), Ok(Comparison::Ready { lines, .. })
            if lines.len() == 1 && lines[0].kind == Change::Changed && lines[0].text == "치명타 확률 11% → 13% 증가"));
    }

    #[test]
    fn unknowns_and_ambiguous_slots_are_deferred() {
        assert_eq!(compare_bow(&BOW.replace("치명타 확률", "모르는 값")), Err(INCOMPLETE));
        assert_eq!(
            compare_bow("아이템 종류: 육척봉\n아이템 희귀도: 마법\n싸맨 육척봉 - 위험\n--------\n치명타 확률 12% 증가\n"),
            Err(HANDS)
        );
        let mut ring = parse_item(BOW).unwrap();
        ring.item_class = "반지".into();
        assert_eq!(slot_for(&ring), Err("반지 위치 선택 필요"));
    }

    #[test]
    fn different_units_are_never_joined_and_defensive_losses_come_first() {
        let line = |stat, text: &str, priority| Line { stat, text: text.into(), priority };
        let old = [line(1, "최대 생명력 +20", 5), line(2, "민첩 +8", 0)];
        assert!(differences(&old, &[line(1, "최대 생명력 +20%", 0)]).is_none());
        let new = [line(3, "마나 +12", 2), line(4, "공격 속도 9% 증가", 1)];
        let diff = differences(&old, &new).unwrap();
        assert_eq!(diff[0].text, new[1].text);
        assert_eq!(diff[1].text, old[0].text);
        assert_eq!(changed("화염 저항 -12%", "화염 저항 +20%"), "화염 저항 -12% → +20%");
    }
}
