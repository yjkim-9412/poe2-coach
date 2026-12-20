mod common;

use coach_core::item::AffixKind;
use coach_core::odds::{orb_odds, OrbOdds, WantedRank};
use coach_core::orbs::{orb_rules, OrbRule};
use common::{fixture, read, ring};

fn orb(id: &str) -> &'static OrbRule {
    orb_rules().iter().find(|o| o.id == id).unwrap()
}

fn rank(label: &str, line: &str) -> WantedRank {
    common::rank(label, &[line])
}

fn odds_for(text: &str, wanted: &[WantedRank], orb_id: &str) -> OrbOdds {
    let (item, reading) = read(text);
    orb_odds(&item, &reading, wanted, &[orb(orb_id)]).remove(0)
}

const PREFIX: &str = "접두어";
const SUFFIX: &str = "접미어";

#[test]
fn exalted_on_a_full_prefix_side_adds_only_suffixes() {
    let text = ring("희귀", &[(PREFIX, 1, "가짜 옵션 1"), (PREFIX, 1, "가짜 옵션 2"), (PREFIX, 1, "가짜 옵션 3"), (SUFFIX, 1, "가짜 옵션 4")]);
    let wanted = [rank("생명력", "생명력 최대치 +60"), rank("냉기 저항", "냉기 저항 +30%")];
    let o = odds_for(&text, &wanted, "exalted");
    assert_eq!((o.ranks[0].chance, o.ranks[0].blocked), (0.0, Some(AffixKind::Prefix)));
    assert!(o.ranks[1].chance > 0.0 && o.ranks[1].blocked.is_none());
    assert_eq!(o.wanted, Some(o.ranks[1].chance));
    assert!(o.high_tier.unwrap() <= o.wanted.unwrap());
}

#[test]
fn augmentation_on_a_magic_item_with_a_suffix_adds_only_prefixes() {
    let text = fixture("ko-magic-quarterstaff-advanced.txt");
    let wanted = [rank("물리 피해 증가", "물리 피해 30% 증가"), rank("공격 속도", "공격 속도 10% 증가")];
    let o = odds_for(&text, &wanted, "augmentation");
    assert!(o.ranks[0].chance > 0.0);
    assert_eq!((o.ranks[1].chance, o.ranks[1].blocked), (0.0, Some(AffixKind::Suffix)));
}

#[test]
fn chaos_on_a_full_rare_counts_what_it_may_remove() {
    let text = ring(
        "희귀",
        &[
            (PREFIX, 1, "생명력 최대치 +60"),
            (PREFIX, 1, "가짜 옵션 2"),
            (PREFIX, 1, "가짜 옵션 3"),
            (SUFFIX, 1, "냉기 저항 +30%"),
            (SUFFIX, 1, "가짜 옵션 5"),
            (SUFFIX, 1, "가짜 옵션 6"),
        ],
    );
    let wanted = [rank("생명력", "생명력 최대치 +60"), rank("냉기 저항", "냉기 저항 +30%")];
    let o = odds_for(&text, &wanted, "chaos");
    // Two wanted of six: unknown modifiers count in the total.
    assert_eq!(o.lose_good, Some(2.0 / 6.0));
    // Removing the life modifier frees its group and side, so life can roll again.
    assert!(o.ranks[0].chance > 0.0);
    let annul = odds_for(&text, &wanted, "annulment");
    assert_eq!((annul.lose_good, annul.wanted), (Some(2.0 / 6.0), None));
}

#[test]
fn unknown_room_gives_no_chances() {
    let text = "아이템 종류: 반지\n아이템 희귀도: 희귀\n이름\n사파이어 반지\n--------\n아이템 레벨: 60\n--------\n생명력 최대치 +60\n알 수 없는 옵션 +5\n";
    let o = odds_for(text, &[rank("생명력", "생명력 최대치 +60")], "exalted");
    assert_eq!((o.wanted, o.high_tier), (None, None));
    assert!(o.ranks.is_empty());
}

#[test]
fn transmutation_and_alchemy_on_a_normal_item() {
    let text = "아이템 종류: 반지\n아이템 희귀도: 일반\n사파이어 반지\n--------\n아이템 레벨: 60\n";
    let wanted = [rank("생명력", "생명력 최대치 +60")];
    let trans = odds_for(text, &wanted, "transmutation");
    let alch = odds_for(text, &wanted, "alchemy");
    let (t, a) = (trans.wanted.unwrap(), alch.wanted.unwrap());
    assert!(t > 0.0 && t < 1.0);
    // Four modifiers instead of one.
    assert!((a - (1.0 - (1.0 - t).powi(4))).abs() < 1e-4);
}

#[test]
fn orbs_without_numbers_are_left_out() {
    let (item, reading) = read("아이템 종류: 반지\n아이템 희귀도: 희귀\n이름\n사파이어 반지\n--------\n생명력 최대치 +60\n");
    assert!(orb_odds(&item, &reading, &[], &[orb("divine"), orb("vaal")]).is_empty());
}
