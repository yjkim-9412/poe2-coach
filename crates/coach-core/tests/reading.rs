mod common;

use coach_core::item::{AffixKind, OpenSlots};
use coach_core::mods::stat_key;
use coach_core::reading::Reading;
use common::fixture;

fn read(text: &str) -> Reading<'static> {
    common::read(text).1
}

/// A rare sapphire ring copied with plain Ctrl+C: no headers, so sides come from the data.
fn plain_ring(lines: &str) -> String {
    format!("아이템 종류: 반지\n아이템 희귀도: 희귀\n음산한 고리\n사파이어 반지\n--------\n아이템 레벨: 52\n--------\n냉기 저항 +20% (implicit)\n--------\n{lines}\n")
}


#[test]
fn line_keys_drop_ranges_signs_and_notes() {
    assert_eq!(stat_key("치명타 확률 12(10-16)% 증가"), "치명타 확률 #% 증가");
    assert_eq!(stat_key("생명력 최대치 +60(60-69)"), "생명력 최대치 #");
    assert_eq!(stat_key("냉기 저항 -10%"), "냉기 저항 #%");
    assert_eq!(stat_key("회피 +25 (augmented)"), "회피 #");
}

#[test]
fn rare_body_armour_copied_from_the_kakao_client() {
    // A real Ctrl+Alt+C copy: an "(augmented)" defence line, the requirements line, three prefixes and two suffixes.
    let (item, r) = common::read(&fixture("ko-rare-body-advanced.txt"));
    assert_eq!((item.item_class.as_str(), item.name.as_deref(), item.item_level), ("갑옷", Some("경악의 겉옷"), Some(5)));
    assert_eq!(item.explicits.len(), 5);
    assert_eq!(r.base.unwrap().ko, "깃털 로브");
    let (p, s) = (Some(AffixKind::Prefix), Some(AffixKind::Suffix));
    let got: Vec<_> = r.mods.iter().map(|m| (m.known, m.affix, m.tier, m.best_tier)).collect();
    assert_eq!(
        got,
        [(true, p, Some(8), Some(8)), (true, p, Some(13), Some(13)), (true, p, Some(7), Some(7)), (true, s, Some(8), Some(8)), (true, s, Some(10), Some(10))]
    );
    assert_eq!(r.slots, OpenSlots { prefix: Some(0), suffix: Some(1), any: Some(1) });
}

#[test]
fn magic_quarterstaff_advanced_copy() {
    let r = read(&fixture("ko-magic-quarterstaff-advanced.txt"));
    assert_eq!(r.base.unwrap().ko, "싸맨 육척봉");
    assert_eq!(r.mods.len(), 1);
    let m = &r.mods[0];
    assert!(m.known, "{m:?}");
    assert_eq!((m.affix, m.tier), (Some(AffixKind::Suffix), Some(6)));
    // The local crit stat, not the global one with the same Korean text.
    assert_eq!(m.stats, vec![2375316951]);
    assert!(m.best_tier.is_some());
    assert_eq!(r.slots, OpenSlots { prefix: Some(1), suffix: Some(0), any: Some(1) });
}

#[test]
fn plain_copy_takes_sides_from_the_data() {
    let r = read(&plain_ring("생명력 최대치 +60\n냉기 저항 +30%"));
    assert_eq!(r.mods.iter().map(|m| m.affix).collect::<Vec<_>>(), vec![Some(AffixKind::Prefix), Some(AffixKind::Suffix)]);
    assert!(r.mods.iter().all(|m| m.tier.is_none() && m.known));
    assert_eq!(r.slots, OpenSlots { prefix: Some(2), suffix: Some(2), any: Some(4) });
}

#[test]
fn unknown_line_in_a_plain_copy_leaves_the_room_unknown() {
    let r = read(&plain_ring("생명력 최대치 +60\n알 수 없는 옵션 +5"));
    assert!(!r.mods[1].known);
    assert_eq!(r.unknown_count(), 1);
    assert_eq!(r.slots, OpenSlots::default());
}

#[test]
fn unknown_line_in_an_advanced_copy_still_counts_by_its_header() {
    let text = fixture("ko-magic-quarterstaff-advanced.txt") + "{ 접두어 속성 부여 \"수수께끼\" (등급: 1) }\n알 수 없는 옵션 +5\n";
    let r = read(&text);
    assert_eq!(r.mods.len(), 2);
    assert!(!r.mods[1].known);
    assert_eq!(r.mods[1].affix, Some(AffixKind::Prefix));
    assert_eq!(r.slots, OpenSlots { prefix: Some(0), suffix: Some(0), any: Some(0) });
}

#[test]
fn a_hybrid_in_a_plain_copy_is_one_modifier() {
    // Light radius and mana regeneration only roll together on rings.
    let r = read(&plain_ring("시야 반경 10% 증가\n마나 재생 속도 20% 증가"));
    assert_eq!(r.mods.len(), 1, "{:?}", r.mods);
    assert_eq!(r.mods[0].stats.len(), 2);
    assert_eq!(r.mods[0].affix, Some(AffixKind::Suffix));
}

#[test]
fn advanced_ring_reads_tiers_against_the_best_at_its_level() {
    let r = read(&fixture("ko-rare-ring-advanced.constructed.txt"));
    let life = &r.mods[0];
    assert_eq!((life.group.as_deref(), life.tier), (Some("IncreasedLife"), Some(6)));
    // Item level 52: life tiers roll from level 1, 6, 16, 24, 33, 38, 46, 54 and up, so the best is level 46.
    let pool = r.pool.as_ref().unwrap();
    let best = pool.mods.iter().find(|m| m.def.id == "IncreasedLife7").unwrap().def;
    assert_eq!(life.best_tier, pool.tier_of(best));
}

#[test]
fn unknown_base_reads_nothing_as_known() {
    let r = read("아이템 종류: 반지\n아이템 희귀도: 희귀\n이상한 고리\n미등록 테스트 베이스\n--------\n생명력 최대치 +60\n");
    assert!(r.base.is_none());
    assert!(!r.mods[0].known);
}

#[test]
fn a_header_the_parser_does_not_know_keeps_the_other_headers() {
    // "수상한" is no side word, so this header is not understood; its side comes from the data.
    let text = common::ring("희귀", &[("접두어", 3, "생명력 최대치 +60"), ("수상한", 2, "화염 저항 +20%")]);
    let (item, r) = common::read(&text);
    assert!(!item.advanced && item.has_headers);
    assert_eq!((r.mods[0].affix, r.mods[0].tier), (Some(AffixKind::Prefix), Some(3)));
    assert_eq!((r.mods[1].affix, r.mods[1].tier), (Some(AffixKind::Suffix), Some(2)));
    assert_eq!(r.slots, OpenSlots { prefix: Some(2), suffix: Some(2), any: Some(4) });
}
