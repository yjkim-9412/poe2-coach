mod common;

use coach_core::item::parse_item;
use coach_core::judge::{app_eval, guess_ranks, particle, roll_pct, AppEval, KeyTarget, Strong};
use coach_core::mods::ModData;
use coach_core::odds::WantedRank;
use coach_core::orbs::applicable_orbs;
use coach_core::prompts::Fit;
use common::{rank, read, ring};

fn ranks() -> Vec<WantedRank> {
    vec![
        rank("생명력", &["생명력 최대치 +1"]),
        rank("원소 저항", &["화염 저항 +1%", "냉기 저항 +1%", "번개 저항 +1%"]),
        rank("마나", &["마나 최대치 +1"]),
    ]
}

fn eval(text: &str, wanted: &[WantedRank], keys: &[KeyTarget]) -> AppEval {
    let (item, reading) = read(text);
    let orbs = applicable_orbs(&item, &reading.slots);
    app_eval(&item, &reading, wanted, keys, &orbs)
}

/// The best tier at item level 60 for a ring's life and cold resistance, as the data ranks them.
fn best(side: &str, line: &str) -> u8 {
    read(&ring("희귀", &[(side, 1, line)])).1.mods[0].best_tier.unwrap()
}

#[test]
fn two_of_the_top_three_near_the_best_tier_is_a_strong_pick() {
    let (life, cold) = (best("접두어", "생명력 최대치 +1"), best("접미어", "냉기 저항 +1%"));
    let near = ring("희귀", &[("접두어", life + 2, "생명력 최대치 +100"), ("접미어", cold, "냉기 저항 +30%")]);
    let e = eval(&near, &ranks(), &[]);
    assert_eq!(e.strong, Some(Strong::HighTier));
    assert_eq!(e.fit, Fit::Fit);

    let far = ring("희귀", &[("접두어", life + 3, "생명력 최대치 +100"), ("접미어", cold, "냉기 저항 +30%")]);
    assert_eq!(eval(&far, &ranks(), &[]).strong, None);
}

#[test]
fn at_a_low_item_level_the_best_tier_is_no_strong_pick() {
    // A real Kakao copy at item level 5: only the lowest tiers can roll, so life and lightning resistance sit at
    // the best tier there without being a good roll.
    let e = eval(&common::fixture("ko-rare-body-advanced.txt"), &ranks(), &[]);
    assert_eq!(e.strong, None);
    assert_eq!(e.fit, Fit::Fit);
    assert_eq!(e.line_ko, "원하는 옵션이 붙어 있어요: 생명력, 원소 저항");
}

#[test]
fn a_rank_counts_once_at_its_best_tier() {
    let cold = best("접미어", "냉기 저항 +1%");
    let text = ring("희귀", &[("접미어", cold + 5, "화염 저항 +10%"), ("접미어", cold, "냉기 저항 +30%")]);
    let e = eval(&text, &ranks(), &[]);
    // Two resistance lines are one rank: only one of the top three is near, so no strong pick.
    assert_eq!(e.strong, None);
    assert_eq!(e.key_numbers[1].line.as_deref(), Some("냉기 저항 +30%"));
    assert_eq!(e.key_numbers[0].line, None);
}

#[test]
fn guessed_ranks_never_make_a_strong_pick() {
    let (life, cold) = (best("접두어", "생명력 최대치 +1"), best("접미어", "냉기 저항 +1%"));
    let text = ring("희귀", &[("접두어", life, "생명력 최대치 +100"), ("접미어", cold, "냉기 저항 +30%")]);
    let mut guessed = ranks();
    guessed.iter_mut().for_each(|r| r.exact = false);
    assert_eq!(eval(&text, &guessed, &[]).strong, None);
}

#[test]
fn key_unique_and_key_normal_base() {
    let key = |unique, ko: &str, min| KeyTarget { unique, ko: ko.into(), why_ko: "빌드 핵심".into(), min_item_level: min };
    let unique = "아이템 종류: 반지\n아이템 희귀도: 고유\n빛의 고리\n사파이어 반지\n--------\n{ 고유 속성 부여 }\n생명력 최대치 +40(30-50)\n";
    let e = eval(unique, &ranks(), &[key(true, "빛의 고리", None)]);
    assert_eq!(e.strong, Some(Strong::KeyItem { name_ko: "빛의 고리".into(), why_ko: "빌드 핵심".into(), roll_pct: Some(50) }));

    let normal = "아이템 종류: 반지\n아이템 희귀도: 일반\n사파이어 반지\n--------\n아이템 레벨: 60\n";
    assert!(matches!(eval(normal, &ranks(), &[key(false, "사파이어 반지", Some(55))]).strong, Some(Strong::KeyItem { .. })));
    assert_eq!(eval(normal, &ranks(), &[key(false, "사파이어 반지", Some(65))]).strong, None);

    // A rare of a key base is not a strong pick by itself, but says it is the key base.
    let rare = ring("희귀", &[("접미어", 9, "화염 저항 +10%")]);
    let e = eval(&rare, &ranks(), &[key(false, "사파이어 반지", None)]);
    assert_eq!(e.strong, None);
    assert!(e.notes_ko.contains(&"빌드 핵심 베이스예요.".to_string()));
}

#[test]
fn short_mode_orb_and_full_side_note() {
    // A magic ring with a suffix: augmentation can only add a prefix.
    let text = ring("마법", &[("접미어", 3, "냉기 저항 +30%")]);
    let wanted = [rank("냉기 저항", &["냉기 저항 +1%"]), rank("생명력", &["생명력 최대치 +1"]), rank("화염 저항", &["화염 저항 +1%"])];
    let e = eval(&text, &wanted, &[]);
    assert_eq!(e.fit, Fit::Fit);
    let orb = e.short_orb.unwrap();
    assert_eq!(orb.orb_id, "augmentation");
    assert!(orb.apply, "{}", orb.line_ko);
    assert!(orb.line_ko.starts_with("확장의 오브를 사용해 보세요"), "{}", orb.line_ko);
    assert!(e.notes_ko.contains(&"접미 자리가 가득 차서 화염 저항은 붙을 수 없어요.".to_string()), "{:?}", e.notes_ko);
}

#[test]
fn a_plain_copy_says_what_it_cannot_tell() {
    let text = "아이템 종류: 반지\n아이템 희귀도: 희귀\n이름\n사파이어 반지\n--------\n아이템 레벨: 60\n--------\n알 수 없는 옵션 +5\n";
    let e = eval(text, &ranks(), &[]);
    assert_eq!(e.fit, Fit::Maybe);
    assert_eq!(e.line_ko, "원하는 옵션은 보이지 않지만 확인되지 않은 옵션이 1개 있어요.");
    assert!(e.notes_ko.iter().any(|n| n == "⚠ 일반 복사로는 옵션 등급을 확인할 수 없어요."));
    assert!(e.notes_ko.iter().any(|n| n == "접두·접미 구분을 확인할 수 없어 오브 확률을 계산하지 못했어요."));
}

#[test]
fn kakao_bow_fire_damage_counts_towards_the_combined_elemental_wish() {
    let text = common::fixture("ko-magic-bow-advanced.txt");
    let (_, reading) = read(&text);
    let ranks = guess_ranks(ModData::bundled(), reading.pool.as_ref(),
        &["물리 피해 추가".into(), "번개·냉기·화염 피해 추가".into()]);
    let score = eval(&text, &ranks, &[]);
    assert_eq!(score.fit, Fit::Fit);
    assert_eq!(score.key_numbers[0].line, None);
    assert!(score.key_numbers[1].line.as_deref().unwrap().starts_with("화염 피해"));
    assert!(!ranks[1].exact);
    assert_eq!(score.strong, None);
}

#[test]
fn old_build_files_guess_ranks_from_words() {
    let data = ModData::bundled();
    let (_, reading) = read(&ring("희귀", &[]));
    let r = guess_ranks(data, reading.pool.as_ref(), &["최대 생명력".into(), "원소 저항".into()]);
    assert!(r[0].stats.contains(&3299347043), "{:?}", r[0]);
    assert!(r[1].stats.len() >= 3);
    assert!(!r[0].exact);
}

#[test]
fn particles_follow_the_last_syllable() {
    assert_eq!(particle("화염 저항", "은", "는"), "은");
    assert_eq!(particle("마나", "은", "는"), "는");
    assert_eq!(particle("진화의 오브", "을", "를"), "를");
}

#[test]
fn roll_share_needs_ranges() {
    assert_eq!(roll_pct(&parse_item("아이템 종류: 반지\n아이템 희귀도: 고유\n이름\n반지\n--------\n생명력 최대치 +40\n").unwrap()), None);
}

#[test]
fn the_high_tier_range_follows_the_best_tier_at_the_item_level() {
    let life = best("접두어", "생명력 최대치 +1");
    let text = ring("마법", &[("접두어", life, "생명력 최대치 +100")]);
    let only_life = [rank("생명력", &["생명력 최대치 +1"])];
    assert_eq!(eval(&text, &only_life, &[]).high_tier_ko, format!("상위 등급({life}~{}등급)", life + 1));
    // Life and the resistances need not share a best tier: the range is then said in words.
    let mixed = eval(&text, &ranks(), &[]).high_tier_ko;
    assert!(mixed.starts_with("상위 등급("), "{mixed}");
}
