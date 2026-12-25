mod common;

use coach_core::agents::{self, EXAMPLE_PLAN_EN};
use coach_core::comparison::{compare, slot_for, Comparison};
use coach_core::gamedata::GameData;
use coach_core::gear::{line_resists, Element, GearItem};
use coach_core::item::AffixKind;
use coach_core::item_display::english_evaluation;
use coach_core::judge::{app_eval, guess_ranks};
use coach_core::mods::ModData;
use coach_core::orbs::applicable_orbs;
use coach_core::prompts::{self, ChatContext, ChatTurn, Fit};
use coach_core::{buildfile, plan, Lang};
use common::read;

const RING: &str = r#"Item Class: Rings
Rarity: Rare
Grim Loop
Ruby Ring
--------
Item Level: 52
--------
+25% to Fire Resistance (implicit)
--------
{ Prefix Modifier "Healthy" (Tier: 6) — Life }
+60(60-69) to maximum Life
{ Suffix Modifier "of the Kiln" (Tier: 4) — Elemental, Fire, Resistance }
+28(26-30)% to Fire Resistance
"#;

#[test]
fn english_client_mods_and_bases_are_recognized_in_either_ui_language() {
    let data = ModData::bundled();
    for lang in [Lang::Ko, Lang::En] {
        lang.with(|| {
            let (_, reading) = read(RING);
            assert_eq!(reading.base.unwrap().en, "Ruby Ring");
            assert_eq!(reading.unknown_count(), 0);
            assert_eq!(reading.mods[0].affix, Some(AffixKind::Prefix));
            assert_eq!(reading.mods[0].tier, Some(6));
            assert_eq!(reading.mods[1].affix, Some(AffixKind::Suffix));
            assert_eq!(
                data.stats_for("+60 to maximum Life"),
                data.stats_for("생명력 최대치 +60")
            );
            let (_, magic) =
                read("Item Class: Rings\nRarity: Magic\nHealthy Ruby Ring of the Kiln\n--------\nItem Level: 52\n");
            assert_eq!(magic.base.unwrap().en, "Ruby Ring");
            assert_eq!(line_resists("화염 저항 +28%"), vec![(Element::Fire, 28)]);
            assert_eq!(line_resists("+28% to Fire Resistance"), vec![(Element::Fire, 28)]);
        });
    }
}

#[test]
fn english_wishes_match_item_stats_and_yield_localized_odds() {
    Lang::En.with(|| {
        let (item, reading) = read(RING);
        let wanted = guess_ranks(
            ModData::bundled(),
            reading.pool.as_ref(),
            &["MAXIMUM life".into(), "Elemental Resistances".into()],
        );
        assert!(wanted[0].stats.contains(&3299347043));
        assert!(wanted[1]
            .stats
            .contains(&ModData::bundled().stats_for("+28% to Fire Resistance")[0]));
        let orbs = applicable_orbs(&item, &reading.slots);
        let app = app_eval(&item, &reading, &wanted, &[], &orbs);
        assert_eq!(app.fit, Fit::Fit);
        assert!(app.line_ko.contains("MAXIMUM life"), "{}", app.line_ko);
        assert!(app.high_tier_ko.starts_with("High Tier"));
        assert!(app
            .orb_odds
            .iter()
            .any(|o| o.name_ko.contains("Orb") && o.wanted.is_some()));
    });
}

#[test]
fn korean_history_translates_the_display_copy_and_keeps_mod_and_orb_links() {
    let (item, reading) = read(include_str!("fixtures/items/ko-rare-ring-advanced.constructed.txt"));
    let wanted = guess_ranks(ModData::bundled(), reading.pool.as_ref(), &["최대 생명력".into(), "화염 저항".into()]);
    let orbs = applicable_orbs(&item, &reading.slots);
    let app = app_eval(&item, &reading, &wanted, &[], &orbs);
    let saved = serde_json::json!({
        "stage": "1~3막", "item": item, "mods": reading.mods, "app": app,
        "verdict": { "orb": "카오스 오브", "orb_calls": [{"orb": "카오스 오브"}], "summary": "보존할 원문" }
    });
    let mut view = saved.clone();
    english_evaluation(&mut view);
    assert_eq!(view["stage"], "Acts 1–3");
    assert_eq!(view["item"]["itemClass"], "Rings");
    assert_eq!(view["item"]["base"], "Ruby Ring");
    assert_eq!(view["item"]["name"], "음산한 고리");
    assert_eq!(view["item"]["implicits"][0], "+25% to Fire Resistance");
    assert_eq!(view["mods"][0]["text"], "+60(60-69) to maximum Life");
    assert_eq!(view["mods"][1]["text"], "+28(26-30)% to Fire Resistance");
    assert_eq!(view["mods"][0]["tier"], 6);
    assert_eq!(view["item"]["explicits"][0]["text"], view["mods"][0]["text"]);
    assert_eq!(view["app"]["keyNumbers"][0]["line"], view["mods"][0]["text"]);
    assert_eq!(view["app"]["keyNumbers"][0]["labelKo"], "Maximum Life");
    assert!(view["app"]["lineKo"].as_str().unwrap().contains("Maximum Life, Fire Resistance"));
    assert_eq!(view["verdict"]["orb"], "Chaos Orb");
    assert_eq!(view["verdict"]["orb_calls"][0]["orb"], "Chaos Orb");
    assert!(view["app"]["orbOdds"].as_array().unwrap().iter().any(|o| o["nameKo"] == "Chaos Orb"));
    assert_eq!(view["verdict"]["summary"], "보존할 원문");
    assert_eq!(saved["item"]["base"], "루비 반지");
    let once = view.clone();
    english_evaluation(&mut view);
    assert_eq!(view, once);
    view["verdict"]["orb"] = serde_json::json!("없음");
    view["app"]["shortOrb"] = serde_json::json!({
        "nameKo": "확장의 오브",
        "lineKo": "확장의 오브를 사용해 보세요 — 원하는 옵션이 붙을 확률 12% (추정)"
    });
    english_evaluation(&mut view);
    assert_eq!(view["verdict"]["orb"], "None");
    assert_eq!(view["app"]["shortOrb"]["lineKo"], "Try Orb of Augmentation — 12% chance to hit a wanted mod (est.)");
}

#[test]
fn english_overlay_and_prompt_preserve_korean_client_rolls_and_directions() {
    Lang::En.with(|| {
        let (item, reading) = read(include_str!("fixtures/items/ko-magic-bow-advanced.txt"));
        let orbs = applicable_orbs(&item, &reading.slots);
        let app = app_eval(&item, &reading, &[], &[], &orbs);
        let plan = plan::check(EXAMPLE_PLAN_EN, GameData::bundled()).0.unwrap();
        let request = prompts::item_eval_request_detailed(&plan, 0, &item, &reading, &app, &orbs);
        assert!(request.user.contains("Base: Crude Bow"));
        assert!(request.user.contains("Adds 1(1-2) to 5(3-5) Fire Damage"));
        assert!(request.user.contains("13(10-16)% increased Critical Hit Chance"));
        assert!(!request.user.chars().any(|c| ('가'..='힣').contains(&c)), "{}", request.user);
        let mut card = serde_json::json!({
            "stageTitle": "4막~끝", "item": item, "mods": reading.mods, "app": app,
            "ai": { "state": "answered", "verdict": { "orb": "카오스 오브" } }
        });
        card["item"]["implicits"] = serde_json::json!([
            "공격 속도 10% 감소", "1초마다 생명력 2.8(2.1-3) 재생", "알 수 없는 문구"
        ]);
        english_evaluation(&mut card);
        assert_eq!(card["stageTitle"], "Act 4–End");
        assert_eq!(card["ai"]["verdict"]["orb"], "Chaos Orb");
        assert_eq!(card["item"]["itemClass"], "Bows");
        assert_eq!(card["item"]["base"], "Crude Bow");
        assert_eq!(card["item"]["implicits"][0], "10% reduced Attack Speed");
        assert_eq!(card["item"]["implicits"][1], "2.8(2.1-3) Life Regeneration per second");
        assert_eq!(card["item"]["implicits"][2], "알 수 없는 문구");
    });
}

#[test]
fn translating_legacy_build_labels_does_not_change_the_stat_search() {
    let labels = ["최대 생명력".into(), "화염 저항".into()];
    let original = guess_ranks(ModData::bundled(), None, &labels);
    Lang::En.with(|| {
        let ranks = guess_ranks(ModData::bundled(), None, &labels);
        for (ko, en) in original.iter().zip(&ranks) {
            assert_eq!(ko.stats, en.stats);
        }
        assert_eq!(ranks[0].label_ko, "Maximum Life");
        let mut resolved = plan::check(agents::EXAMPLE_PLAN, GameData::bundled()).0.unwrap();
        resolved.stages[0].slots[0].wanted_stats.clear();
        let view = serde_json::json!(resolved);
        assert_eq!(resolved.stages[0].title_ko, "Acts 1–3");
        assert_eq!(view["stages"][0]["slots"][0]["base_types_ko"][0], "Quarterstaff");
        assert_eq!(view["stages"][0]["slots"][0]["wanted_mods_ko"][0], "Increased Physical Damage");
        assert_eq!(resolved.stages[0].slots[0].wanted_mods_ko[0], "물리 피해 증가");
        assert_eq!(resolved.plan.stages[0].title_ko, "1~3막");
        let export = buildfile::to_build_file(&resolved);
        assert!(export.inventory_slots[0].additional_text.contains("Increased Physical Damage"));
    });
}

#[test]
fn english_comparison_and_prompt_use_an_english_baseline_and_schema() {
    Lang::En.with(|| {
        let (item, reading) = read(RING);
        let (previous, _) = read(&RING.replace("+60(", "+61(").replace("+25%", "+26%"));
        let saved = GearItem::from_evaluated(&serde_json::json!(previous)).unwrap();
        assert_eq!(slot_for(&item), Err("Select which ring slot to compare"));
        let comparison = compare(&item, &reading.mods, &saved, 123, &[]).unwrap();
        let Comparison::Ready {
            slot, current, lines, ..
        } = &comparison
        else {
            panic!()
        };
        assert_eq!(*slot, "Ring");
        assert_eq!(current.base, "Ruby Ring");
        assert!(lines.iter().any(|l| l.text.starts_with("Implicit · ")));
        assert!(lines.iter().any(|l| l.text.contains("maximum Life")));
        let plan = plan::check(EXAMPLE_PLAN_EN, GameData::bundled()).0.unwrap();
        let orbs = applicable_orbs(&item, &reading.slots);
        let app = app_eval(&item, &reading, &[], &[], &orbs);
        let request = prompts::item_eval_with_comparison(&plan, 0, &item, &reading, &app, &orbs, Some(&comparison));
        assert!(request.system.contains("Task: Evaluate whether"));
        assert!(request.user.contains(r#""maxLength":90"#));
        assert!(request.user.contains(r#""None""#));
        assert!(!request.user.contains("없음"));
    });
}

#[test]
fn english_plan_agent_files_and_prompts_follow_the_catalog() {
    let dir = tempfile::tempdir().unwrap();
    let cli = std::path::Path::new("coach.exe");
    Lang::En.with(|| {
        let text = include_str!("../../../docs/i18n/data/example-plan.en.json");
        let (plan, report) = plan::check(text, GameData::bundled());
        assert!(report.errors.is_empty(), "{report}");
        assert_eq!(report.warnings.len(), 1, "{report}");
        assert!(report.to_string().starts_with("No issues"));
        let plan = plan.unwrap();
        assert_eq!(buildfile::to_build_file(&plan).author, "AI Coach");
        let death = prompts::death_advice_request(&plan, 0, "G1_1", 3);
        assert!(death.system.contains("keeps dying"));
        let chat = prompts::chat_request(
            Some(&plan),
            &ChatContext::default(),
            &[ChatTurn::question("First")],
            "Second",
        );
        assert!(chat.system.starts_with("You are a coach"));
        assert!(chat.history.contains("First"));
        assert!(chat.question.contains("Second"));
        agents::write_agent_files(dir.path(), cli).unwrap();
        let file = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
        assert_eq!(file("example-plan.json"), text);
        assert_eq!(
            file("build-plan.schema.json"),
            include_str!("../../../docs/i18n/data/build-plan.schema.en.json")
        );
        assert_eq!(file("CLAUDE.md"), "Please follow AGENTS.md in this folder.\n");
        let instructions = file("AGENTS.md");
        for command in ["validate", "export", "find"] {
            assert!(instructions.contains(&format!("\"coach.exe\" --lang en {command}")));
        }
        assert!(!instructions.contains("{cli}"));
        assert!(plan::check(agents::EXAMPLE_PLAN, GameData::bundled()).0.is_some());
    });
    assert_eq!(Lang::current(), Lang::Ko);
}

#[test]
fn either_no_orb_marker_preserves_the_original_reason() {
    for marker in ["없음", "None"] {
        let verdict = serde_json::from_value(serde_json::json!({
            "verdict":"maybe", "orb":marker, "orb_reason":"No benefit", "summary":"Keep",
            "good_mods":[], "weak_mods":[]
        }))
        .unwrap();
        let result = Lang::En.with(|| prompts::sanitize_verdict(verdict, &[]));
        assert_eq!(result.orb, "None");
        assert_eq!(result.orb_reason, "No benefit");
        assert_eq!(prompts::sanitize_verdict(result, &[]).orb, "없음");
    }
}

#[test]
fn switching_languages_keeps_gear_identity_and_reformats_failures() {
    use coach_core::gear::{GearError, GearStore, SyncOutcome, SyncSource};
    let (item, reading) = read(RING);
    let saved = GearItem::from_evaluated(&serde_json::json!(item)).unwrap();
    let english = saved.localized(Lang::En);
    assert_eq!(english.key(), saved.key());
    assert_eq!(english.base, "Ruby Ring");
    let Comparison::Ready { lines, .. } = compare(&item, &reading.mods, &english, 123, &[]).unwrap() else {
        panic!()
    };
    assert!(lines.is_empty(), "{lines:?}");
    let mut store = GearStore::default();
    store.fail(&GearError::NotCode, SyncSource::Code, 10);
    let dir = tempfile::tempdir().unwrap();
    store.save(dir.path()).unwrap();
    let reloaded = GearStore::load(dir.path());
    let last = Lang::En.with(|| reloaded.last_result().unwrap());
    assert!(
        matches!(last.outcome, SyncOutcome::Failed { reason_ko, .. } if reason_ko == "No build code found on clipboard")
    );
}

#[test]
fn translated_rolls_round_trip_without_changing_the_equipment_key() {
    let (item, _) = read(include_str!("fixtures/items/ko-rare-ring-advanced.constructed.txt"));
    let mut gear = GearItem::from_evaluated(&serde_json::json!(item)).unwrap();
    gear.implicits = vec![
        "공격 속도 10% 감소".into(),
        "주문 피해 5% 감폭".into(),
        "처치한 적 하나당 생명력 3 상실".into(),
        "1초마다 생명력 2.8(2.1-3) 재생".into(),
    ];
    let english = gear.localized(Lang::En);
    assert_eq!(english.implicits, [
        "10% reduced Attack Speed", "5% less Spell Damage", "Lose 3 Life per enemy killed",
        "2.8(2.1-3) Life Regeneration per second",
    ]);
    assert_eq!(english.localized(Lang::Ko).implicits, gear.implicits);
    assert_eq!(english.key(), gear.key());
}

#[test]
fn english_added_damage_and_key_base_match_without_changing_the_client() {
    use coach_core::judge::{key_targets, Strong};
    use coach_core::plan::SlotKind;
    Lang::En.with(|| {
        let data = ModData::bundled();
        let ranks = guess_ranks(data, None, &["Added Lightning Damage".into()]);
        assert!(ranks[0].stats.contains(&3336890334));
        let plan = plan::check(EXAMPLE_PLAN_EN, GameData::bundled()).0.unwrap();
        assert!(key_targets(&plan, SlotKind::Weapon, 0).is_empty());
        let keys = key_targets(&plan, SlotKind::Weapon, 1);
        let base = &data.base_by_en("Long Quarterstaff").unwrap().ko;
        let (item, reading) = read(&format!(
            "아이템 종류: 육척봉\n아이템 희귀도: 일반\n{base}\n--------\n아이템 레벨: 80\n"
        ));
        let result = app_eval(&item, &reading, &[], &keys, &[]);
        assert!(matches!(result.strong, Some(Strong::KeyItem { name_ko, .. }) if name_ko == "Long Quarterstaff"));
    });
}

#[test]
fn english_pob_gear_and_reviews_are_rendered_from_the_same_saved_equipment() {
    use coach_core::gear::{read_gear, GearSlot, GearStore, SyncOutcome, SyncSource};
    use coach_core::gear_view::{gear_view, review_request};
    let xml = include_str!("fixtures/pob/gear-monk.xml");
    let mut store = GearStore::default();
    let read = read_gear(xml).unwrap();
    store.apply(read, SyncSource::Code, 1, None);
    Lang::En.with(|| {
        let plan = plan::check(EXAMPLE_PLAN_EN, GameData::bundled()).0.unwrap();
        let view = gear_view(&store, Some(&plan)).unwrap();
        let weapon = view.slots.iter().find(|s| s.slot == GearSlot::Weapon).unwrap();
        assert_eq!(weapon.part_ko, "Weapon");
        let item = weapon.item.as_ref().unwrap();
        assert_eq!(item.name.as_deref(), Some("Matsya"));
        assert_eq!(item.base, "Long Quarterstaff");
        assert!(item.all_lines().any(|s| s == "14% increased Attack Speed"));
        let ask = review_request(&store, &plan, GearSlot::Weapon).unwrap();
        assert!(ask.request.user.starts_with("Gear Slot: Weapon"));
        assert_eq!(
            store.apply(read_gear(xml).unwrap(), SyncSource::Code, 2, None),
            SyncOutcome::Unchanged
        );
    });
}

#[test]
fn gem_goals_use_official_english_names_and_recognize_spirit_hints() {
    use coach_core::{gem_goals, progress::Marks};
    let mut raw: serde_json::Value = serde_json::from_str(EXAMPLE_PLAN_EN).unwrap();
    raw["stages"][0]["skills"] = serde_json::json!([{
        "gem": "Herald of Thunder", "name": "천둥의 전령", "supports": ["Elemental Armament II"],
        "from_level": 10, "note": "Requires 30 SPIRIT. More details."
    }]);
    Lang::En.with(|| {
        let plan = plan::check(&raw.to_string(), GameData::bundled()).0.unwrap();
        let view = gem_goals::board(&plan, &Marks::default(), 12).unwrap();
        let skill = &view.now[0];
        assert_eq!(skill.name, "Herald of Thunder");
        assert_eq!(skill.hint.as_deref(), Some("Requires 30 SPIRIT"));
        assert_eq!(view.now[1].supports[0].name, "Elemental Armament II");
    });
}

#[test]
fn display_classes_are_bidirectional_and_keep_unknown_names() {
    use coach_core::classes::localize_class;
    for (ko, en) in [("몽크", "Monk"), ("심연의 리치", "Abyssal Lich")] {
        for name in [ko, en] {
            assert_eq!(localize_class(name, Lang::En), en);
            assert_eq!(localize_class(name, Lang::Ko), ko);
        }
    }
    assert_eq!(localize_class(" abyssal LICH ", Lang::Ko), "심연의 리치");
    assert_eq!(localize_class("Custom", Lang::En), "Custom");
}

#[test]
fn roster_errors_and_saved_missing_file_failures_follow_the_language() {
    use coach_core::gear::{GearError, GearStore, SyncOutcome, SyncSource};
    use coach_core::roster::{CharacterRecord, Roster};
    let mut gear = GearStore::default();
    Lang::Ko.with(|| gear.fail(&GearError::Missing, SyncSource::File, 1));
    let saved = serde_json::to_string(&gear).unwrap();
    Lang::En.with(|| {
        let mut roster = Roster::default();
        roster.characters.push(CharacterRecord { id: "c1".into(), ..Default::default() });
        roster.current = Some("c1".into());
        assert_eq!(roster.remove("c9"), Err("Character not found."));
        assert_eq!(roster.archive("c1"), Err("Cannot archive the active character. Switch to another character first."));
        assert_eq!(roster.remove("c1"), Err("Only archived characters can be deleted. Archive this character first."));
        let restored: GearStore = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.last_result().unwrap().outcome, SyncOutcome::Failed {
            reason_ko: "File not found".into(),
            hint_ko: "If you renamed or moved it in Path of Building, please choose another file · Your previous gear list was kept intact".into(),
        });
    });
}
