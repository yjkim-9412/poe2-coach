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
    // Four unrecognized modifiers: the removal risk cannot be known.
    assert_eq!(o.lose_good, None);
    // Removing the life modifier frees its group and side, so life can roll again.
    assert!(o.ranks[0].chance > 0.0);
    let annul = odds_for(&text, &wanted, "annulment");
    assert_eq!((annul.lose_good, annul.wanted), (None, None));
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

#[test]
fn removal_risk_does_not_treat_unrecognized_affixes_as_unwanted() {
    let wanted = [rank("생명력", "생명력 최대치 +60")];
    let known = ring("희귀", &[(SUFFIX, 1, "냉기 저항 +30%"), (PREFIX, 1, "생명력 최대치 +60")]);
    let unknown = ring("희귀", &[(SUFFIX, 1, "냉기 저항 +30%"), (PREFIX, 1, "가짜 옵션 999")]);
    assert_eq!(read(&known).1.unknown_count(), 0);
    assert_eq!(read(&unknown).1.unknown_count(), 1);
    let wanted_and_unknown = ring("희귀", &[(PREFIX, 1, "생명력 최대치 +60"), (SUFFIX, 1, "가짜 옵션 999")]);
    let neither_wanted = ring("희귀", &[(SUFFIX, 1, "냉기 저항 +30%"), (SUFFIX, 1, "화염 저항 +28%")]);
    assert_eq!(read(&neither_wanted).1.unknown_count(), 0);
    for id in ["chaos", "annulment"] {
        assert_eq!(odds_for(&known, &wanted, id).lose_good, Some(0.5), "{id}: control");
        let actual = odds_for(&unknown, &wanted, id);
        assert_eq!(actual.lose_good, None, "{id}: unknown is not safe");
        assert!(serde_json::to_value(actual).unwrap()["loseGood"].is_null());
        assert_eq!(odds_for(&wanted_and_unknown, &wanted, id).lose_good, None);
        assert_eq!(odds_for(&neither_wanted, &wanted, id).lose_good, Some(0.0));
        assert_eq!(odds_for(&known, &[], id).lose_good, None);
    }
}


#[test]
fn incomplete_removal_risk_is_unknown_in_bilingual_detailed_prompt() {
    use coach_core::{agents::EXAMPLE_PLAN, gamedata::GameData, judge::app_eval, plan, prompts, Lang};
    let item_text = ring("희귀", &[(SUFFIX, 1, "냉기 저항 +30%"), (PREFIX, 1, "가짜 옵션 999")]);
    let (item, reading) = read(&item_text);
    let wanted = [rank("생명력", "생명력 최대치 +60")];
    let orbs = [orb("chaos"), orb("annulment")];
    let plan = plan::check(EXAMPLE_PLAN, GameData::bundled()).0.unwrap();
    for lang in [Lang::Ko, Lang::En] {
        lang.with(|| {
            let app = app_eval(&item, &reading, &wanted, &[], &orbs);
            assert!(app.orb_odds.iter().all(|o| o.lose_good.is_none()));
            let request = prompts::item_eval_request_detailed(&plan, 0, &item, &reading, &app, &orbs);
            let warning = if lang == Lang::Ko { "좋은 옵션 제거 위험: 계산 불가" } else { "Wanted mod removal risk: unknown" };
            assert_eq!(request.user.matches(warning).count(), 2);
        });
    }
}
