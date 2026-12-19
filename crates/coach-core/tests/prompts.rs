mod common;

use coach_core::gamedata::GameData;
use coach_core::item::{open_slots, parse_item, ParsedItem};
use coach_core::orbs::applicable_orbs;
use coach_core::plan::{validate, ResolvedPlan, SlotKind};
use coach_core::prompts::{
    death_advice_request, item_eval_request, sanitize_verdict, slot_criteria, Effort, ItemEvalRequest, ItemVerdict,
    SYSTEM_RULES_KO,
};

/// The example plan with ring rules in both stages: stage 1 wants life, stage 2 wants critical chance.
fn plan_with_rings() -> ResolvedPlan {
    let plan = common::example_with(|v| {
        v["stages"][0]["slots"].as_array_mut().unwrap().push(serde_json::json!({
            "slot": "ring1", "base_types_ko": ["루비 반지"], "wanted_mods_ko": ["1단계 반지 생명력"], "avoid_ko": ["1단계 반지 마나"]
        }));
        v["stages"][1]["slots"].as_array_mut().unwrap().push(serde_json::json!({
            "slot": "ring2", "base_types_ko": ["사파이어 반지"], "wanted_mods_ko": ["2단계 반지 치명타"]
        }));
    });
    let (r, rep) = validate(&plan, GameData::bundled());
    r.unwrap_or_else(|| panic!("{rep}"))
}

fn ring() -> ParsedItem {
    parse_item(include_str!("fixtures/items/en-rare-ring-advanced.txt")).unwrap()
}

fn ring_request(stage: usize) -> ItemEvalRequest {
    let item = ring();
    let slots = open_slots(&item);
    item_eval_request(&plan_with_rings(), stage, &item, &slots, &applicable_orbs(&item, &slots))
}

fn verdict_with_orb(orb: &str) -> ItemVerdict {
    serde_json::from_value(serde_json::json!({
        "verdict": "maybe", "good_mods": [{"mod_text": "+60 to maximum Life", "reason": "생명력"}],
        "weak_mods": [], "orb": orb, "orb_reason": "자리가 남아요", "summary": "쓸 만해요"
    }))
    .unwrap()
}

#[test]
fn eval_request_uses_current_stage_slot_criteria() {
    let first = ring_request(0);
    assert!(first.user.contains("1단계 반지 생명력") && first.user.contains("1단계 반지 마나"));
    assert!(!first.user.contains("2단계 반지 치명타"));
    assert!(first.user.contains("+60(60-69) to maximum Life"));
    let second = ring_request(1);
    assert!(second.user.contains("2단계 반지 치명타") && !second.user.contains("1단계 반지 생명력"));
    assert_eq!(first.effort, Effort::Medium);
}

#[test]
fn slot_criteria_matches_the_item_class() {
    let plan = plan_with_rings();
    let found = slot_criteria(&plan.stages[0], &ring());
    assert_eq!(found.iter().map(|s| s.slot).collect::<Vec<_>>(), vec![SlotKind::Ring1]);
    let boots = parse_item(include_str!("fixtures/items/en-rare-boots-full-advanced.txt")).unwrap();
    assert!(slot_criteria(&plan.stages[0], &boots).is_empty());
}

#[test]
fn eval_request_lists_only_applicable_orbs() {
    let item = ring();
    let slots = open_slots(&item);
    let orbs = applicable_orbs(&item, &slots);
    let r = item_eval_request(&plan_with_rings(), 0, &item, &slots, &orbs);
    assert_eq!(r.allowed_orbs, orbs.iter().map(|o| o.name_ko.clone()).collect::<Vec<_>>());
    assert!(r.allowed_orbs.contains(&"엑잘티드 오브".to_string()));
    assert!(!r.allowed_orbs.contains(&"진화의 오브".to_string()));
    for o in &orbs {
        assert!(r.user.contains(&o.effect_ko), "{}", o.id);
    }
    assert!(r.user.contains("접두 1자리") && r.user.contains("접미 2자리"));
}

#[test]
fn eval_request_has_no_character_name() {
    for r in [ring_request(0), ring_request(1)] {
        for text in [&r.system, &r.build_context, &r.user] {
            assert!(!text.contains("TestChar"));
        }
    }
    let d = death_advice_request(&plan_with_rings(), 0, "G1_4", 3);
    assert!(![&d.system, &d.build_context, &d.user].iter().any(|t| t.contains("TestChar")));
}

#[test]
fn orb_outside_list_becomes_none() {
    let allowed = vec!["카오스 오브".to_string()];
    let v = sanitize_verdict(verdict_with_orb("신성한 오브"), &allowed);
    assert_eq!(v.orb, "없음");
    assert!(v.orb_reason.is_empty());
    assert_eq!(sanitize_verdict(verdict_with_orb("카오스 오브"), &allowed).orb, "카오스 오브");
    assert_eq!(sanitize_verdict(verdict_with_orb("없음"), &allowed).orb, "없음");
}

#[test]
fn rules_are_in_system_prompt() {
    let r = ring_request(0);
    assert!(r.system.contains("받은 정보만"));
    assert!(r.system.contains(SYSTEM_RULES_KO));
    assert_eq!(SYSTEM_RULES_KO.lines().count(), 4);
    let d = death_advice_request(&plan_with_rings(), 0, "G1_4", 3);
    assert!(d.system.contains(SYSTEM_RULES_KO));
}

#[test]
fn build_context_holds_the_stage_and_comes_before_the_item() {
    let r = ring_request(0);
    assert!(r.build_context.contains("1~3막") && r.build_context.contains("번개 내려치기로 사냥하는"));
    assert!(!r.build_context.contains("+60(60-69)"));
}

#[test]
fn death_request_is_short_and_low_effort() {
    let d = death_advice_request(&plan_with_rings(), 0, "G1_4", 3);
    assert_eq!(d.effort, Effort::Low);
    assert!(d.user.contains("3번째") && d.user.contains("G1_4"));
}
