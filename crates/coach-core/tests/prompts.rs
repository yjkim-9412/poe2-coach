mod common;

use coach_core::gamedata::GameData;
use coach_core::item::{open_slots, parse_item, ParsedItem};
use coach_core::orbs::applicable_orbs;
use coach_core::plan::{validate, ResolvedPlan, SlotKind};
use coach_core::prompts::{
    death_advice_request, item_eval_request, parse_verdict, sanitize_verdict, slot_criteria, verdict_schema,
    ItemEvalRequest, ItemVerdict, SYSTEM_RULES_KO,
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
}

#[test]
fn eval_request_asks_for_one_json_object_with_only_listed_orbs() {
    let r = ring_request(0);
    let schema = verdict_schema(&r.allowed_orbs);
    let mut names: Vec<String> = r.allowed_orbs.clone();
    names.push("없음".into());
    assert_eq!(schema["properties"]["orb"]["enum"], serde_json::json!(names));
    assert!(r.user.contains("JSON") && r.user.contains(&serde_json::to_string(&schema).unwrap()));
}

#[test]
fn parse_verdict_finds_the_json_in_the_answer() {
    let json = r#"{"verdict":"fit","good_mods":[{"mod_text":"+60 to maximum Life","reason":"생명력"}],"weak_mods":["마나"],"orb":"없음","orb_reason":"","summary":"좋아요"}"#;
    for text in [json.to_string(), format!("```json\n{json}\n```"), format!("평가예요.\n{json}\n끝")] {
        let v = parse_verdict(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
        assert_eq!(v.weak_mods, vec!["마나".to_string()]);
    }
    assert!(parse_verdict("잘 모르겠어요").is_err());
    assert!(parse_verdict(&json.replace("\"fit\"", "\"great\"")).is_err());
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
    assert_eq!(SYSTEM_RULES_KO.lines().count(), 5);
    assert!(r.system.contains("플레이어에게는 친절하고 자연스러운 해요체로 답한다."));
    let d = death_advice_request(&plan_with_rings(), 0, "G1_4", 3);
    assert!(d.system.contains(SYSTEM_RULES_KO));
}

#[test]
fn build_context_holds_the_stage_and_comes_before_the_item() {
    let r = ring_request(0);
    assert!(r.build_context.contains("1~3막") && r.build_context.contains("낙뢰로 사냥하는"));
    assert!(!r.build_context.contains("+60(60-69)"));
}

#[test]
fn death_request_names_the_area_and_count() {
    let d = death_advice_request(&plan_with_rings(), 0, "G1_4", 3);
    assert!(d.user.contains("3번째") && d.user.contains("G1_4"));
}

mod chat {
    use super::plan_with_rings;
    use coach_core::orbs::orb_rules;
    use coach_core::prompts::{chat_request, ChatContext, ChatTurn, Role, WEB_SEARCH_DOMAINS};

    fn ctx() -> ChatContext {
        ChatContext {
            stage: Some(0),
            level: 12,
            area_id: Some("G1_4".into()),
            recent_events: vec!["레벨 12".into(), "같은 지역에서 3번째 사망".into()],
            recent_evals: vec!["Suede Bracers: 애매함 — 생명력은 좋아요".into()],
        }
    }

    fn turn(role: Role, n: usize) -> ChatTurn {
        ChatTurn { role, text: format!("말 {n}") }
    }

    #[test]
    fn chat_allows_only_poe2_sites() {
        let r = chat_request(Some(&plan_with_rings()), &ctx(), &[], "보스 공략 알려줘");
        assert_eq!(
            WEB_SEARCH_DOMAINS,
            ["poe2db.tw", "poe2wiki.net", "pathofexile.com", "poe.kakaogames.com", "maxroll.gg", "poe.ninja"]
        );
        // The command-line tools cannot be held to these sites, so the rules name them.
        for d in WEB_SEARCH_DOMAINS {
            assert!(r.system.contains(d), "{d} missing");
        }
    }

    #[test]
    fn chat_system_asks_for_sources_and_patch_caveat() {
        let s = chat_request(None, &ctx(), &[], "q").system;
        assert!(s.contains("플레이어에게는 친절하고 자연스러운 해요체로 답한다."));
        assert!(s.contains("출처") && s.contains("https://") && s.contains("패치로 바뀌었을 수 있어요"));
    }

    #[test]
    fn chat_context_includes_orb_rules() {
        for plan in [None, Some(plan_with_rings())] {
            let r = chat_request(plan.as_ref(), &ctx(), &[], "카오스 오브 써도 될까요?");
            for o in orb_rules() {
                assert!(r.build_context.contains(&o.name_ko), "{} missing", o.name_ko);
            }
        }
        let with_plan = chat_request(Some(&plan_with_rings()), &ctx(), &[], "q").build_context;
        assert!(with_plan.contains(&plan_with_rings().plan.name));
    }

    #[test]
    fn chat_keeps_last_20_turns() {
        let history: Vec<ChatTurn> = (0..30).map(|n| turn(if n % 2 == 0 { Role::User } else { Role::Assistant }, n)).collect();
        let r = chat_request(None, &ctx(), &history, "새 질문");
        assert_eq!(r.messages.len(), 21);
        assert_eq!(r.messages[0], history[10]);
        let last = r.messages.last().unwrap();
        assert_eq!(last.role, Role::User);
        assert!(last.text.ends_with("새 질문"));
    }

    #[test]
    fn chat_never_starts_with_an_answer() {
        let history: Vec<ChatTurn> = (0..21).map(|n| turn(if n % 2 == 0 { Role::User } else { Role::Assistant }, n)).collect();
        let r = chat_request(None, &ctx(), &history, "q");
        assert_eq!(r.messages[0].role, Role::User);
    }

    #[test]
    fn chat_question_carries_the_current_situation() {
        let r = chat_request(Some(&plan_with_rings()), &ctx(), &[], "다음에 뭐 해?");
        let q = &r.messages.last().unwrap().text;
        assert!(q.contains("레벨 12") && q.contains("G1_4") && q.contains("3번째 사망") && q.contains("Suede Bracers"));
        // The build context stays the same while the situation changes, so it can be cached.
        let later = ChatContext { level: 13, recent_events: vec![], ..ctx() };
        assert_eq!(chat_request(Some(&plan_with_rings()), &later, &[], "q").build_context, r.build_context);
    }
}

#[test]
fn orb_calls_outside_the_list_are_dropped_and_the_schema_lists_the_orbs() {
    let v: ItemVerdict = serde_json::from_value(serde_json::json!({
        "verdict": "fit", "good_mods": [], "weak_mods": [], "orb": "없음", "orb_reason": "", "summary": "",
        "orb_calls": [{"orb": "확장의 오브", "apply": true, "reason": "자리가 남아요"}, {"orb": "지어낸 오브", "apply": true, "reason": ""}]
    }))
    .unwrap();
    let allowed = vec!["확장의 오브".to_string()];
    let v = sanitize_verdict(v, &allowed);
    assert_eq!(v.orb_calls.len(), 1);
    let schema = verdict_schema(&allowed);
    assert_eq!(schema.pointer("/$defs/OrbCall/properties/orb/enum").unwrap(), &serde_json::json!(allowed));
    // Older answers without orb_calls still parse.
    assert!(verdict_with_orb("없음").orb_calls.is_empty());
}

#[test]
fn detailed_request_carries_tiers_odds_and_orb_order() {
    use coach_core::judge::{app_eval, wanted_ranks};
    use coach_core::mods::ModData;
    use coach_core::prompts::item_eval_request_detailed;
    use coach_core::reading::read_item;

    let plan = plan_with_rings();
    let item = parse_item(include_str!("fixtures/items/ko-rare-ring-advanced.constructed.txt")).unwrap();
    let data = ModData::bundled();
    let reading = read_item(data, &item);
    let slot = &plan.stages[0].slots.iter().find(|s| s.slot == SlotKind::Ring1).unwrap();
    let wanted = wanted_ranks(data, reading.pool.as_ref(), slot);
    let orbs = applicable_orbs(&item, &reading.slots);
    let app = app_eval(&item, &reading, &wanted, &[], &orbs);
    let r = item_eval_request_detailed(&plan, 0, &item, &reading, &app, &orbs);
    // Each modifier once, tagged with what the app read: side, tier and the best tier at this level.
    let life = r.user.lines().find(|l| l.ends_with("생명력 최대치 +60(60-69)")).unwrap_or_else(|| panic!("{}", r.user));
    assert!(life.starts_with("- [접두, 등급 6 / 이 아이템 레벨의 최고 "), "{life}");
    assert_eq!(r.user.matches("생명력 최대치 +60(60-69)").count(), 1);
    assert!(r.user.contains("앱이 계산한 오브별 확률"));
    assert!(r.user.contains("- 엑잘티드 오브: "));
    assert!(r.user.contains("진화의 오브 < 확장의 오브"));
    // The JSON instruction stays last.
    assert!(r.user.trim_end().ends_with('}'));
}
