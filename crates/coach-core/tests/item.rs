use coach_core::item::{open_slots, parse_item, AffixKind, OpenSlots, Rarity};
use coach_core::orbs::{applicable_orbs, orb_rules, slots_for_item_class};
use coach_core::plan::SlotKind;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/items/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn orb_ids(text: &str) -> Vec<String> {
    let item = parse_item(text).unwrap();
    applicable_orbs(&item, &open_slots(&item)).iter().map(|r| r.id.clone()).collect()
}

#[test]
fn non_item_text_is_none() {
    assert!(parse_item("hello").is_none());
    assert!(parse_item("").is_none());
}

#[test]
fn advanced_copy_counts_affixes_and_groups_hybrid_lines() {
    let i = parse_item(include_str!("fixtures/items/en-rare-ring-advanced.txt")).unwrap();
    assert_eq!(i.explicits.len(), 3);
    assert_eq!(open_slots(&i), OpenSlots { prefix: Some(1), suffix: Some(2), any: Some(3) });
    let hybrid = &i.explicits[1];
    assert_eq!(hybrid.text, "+20 to maximum Life\n+15 to maximum Mana");
    assert_eq!((hybrid.affix, hybrid.tier), (Some(AffixKind::Prefix), Some(3)));
    assert_eq!(i.explicits[2].affix, Some(AffixKind::Suffix));
}

#[test]
fn header_fields_are_read() {
    let i = parse_item(&fixture("en-rare-boots-full-advanced.txt")).unwrap();
    assert_eq!(i.item_class, "Boots");
    assert_eq!(i.rarity, Rarity::Rare);
    assert_eq!(i.name.as_deref(), Some("Storm Track"));
    assert_eq!(i.base, "Laced Boots");
    assert_eq!((i.item_level, i.quality), (Some(61), Some(12)));
    assert!(i.advanced && !i.corrupted);
    let ring = parse_item(&fixture("en-rare-ring-advanced.txt")).unwrap();
    assert_eq!(ring.implicits, vec!["+25% to Fire Resistance".to_string()]);
}

#[test]
fn basic_copy_leaves_slots_unknown() {
    let i = parse_item(&fixture("en-rare-ring-basic.txt")).unwrap();
    assert!(!i.advanced);
    assert_eq!(i.explicits.len(), 4); // a hybrid mod is two lines and cannot be told apart
    assert!(i.explicits.iter().all(|m| m.affix.is_none() && m.tier.is_none()));
    assert_eq!(open_slots(&i), OpenSlots { prefix: None, suffix: None, any: None });
    assert_eq!(i.implicits.len(), 1);
}

#[test]
fn korean_advanced_copy_is_parsed() {
    let i = parse_item(&fixture("ko-rare-ring-advanced.constructed.txt")).unwrap();
    assert!(i.advanced);
    assert_eq!((i.item_class.as_str(), i.rarity), ("반지", Rarity::Rare));
    assert_eq!((i.name.as_deref(), i.base.as_str()), (Some("음산한 고리"), "루비 반지"));
    assert_eq!((i.item_level, i.quality), (Some(52), Some(5)));
    assert_eq!(i.implicits.len(), 1);
    assert_eq!(open_slots(&i), OpenSlots { prefix: Some(2), suffix: Some(2), any: Some(4) });
    assert_eq!(i.explicits[0].tier, Some(6));
}

#[test]
fn corrupted_item_gets_no_orbs() {
    let i = parse_item(&fixture("en-rare-gloves-corrupted.txt")).unwrap();
    assert!(i.corrupted);
    assert!(applicable_orbs(&i, &open_slots(&i)).is_empty());
}

#[test]
fn exalted_needs_an_open_slot() {
    let full = orb_ids(&fixture("en-rare-boots-full-advanced.txt"));
    assert!(!full.contains(&"exalted".to_string()));
    assert!(full.contains(&"chaos".to_string()));
    let open = orb_ids(&fixture("en-rare-ring-advanced.txt"));
    assert!(open.contains(&"exalted".to_string()));
    assert!(!open.contains(&"transmutation".to_string())); // wrong rarity
}

#[test]
fn unknown_slots_exclude_orbs_that_need_space() {
    let i = parse_item(&fixture("en-rare-ring-basic.txt")).unwrap();
    let orbs = applicable_orbs(&i, &open_slots(&i));
    assert!(!orbs.is_empty());
    assert!(orbs.iter().all(|r| r.needs_open == coach_core::orbs::NeedsOpen::Nothing));
}

#[test]
fn every_orb_rule_has_korean_name_and_source() {
    assert!(orb_rules().len() >= 9);
    for r in orb_rules() {
        assert!(!r.name_ko.is_empty() && r.source_url.starts_with("https://"), "{}", r.id);
        assert!(!r.rarities.is_empty() && !r.effect_ko.is_empty() && !r.risk_ko.is_empty(), "{}", r.id);
    }
}

#[test]
fn item_classes_map_to_plan_slots() {
    assert_eq!(slots_for_item_class("Rings"), vec![SlotKind::Ring1, SlotKind::Ring2]);
    assert_eq!(slots_for_item_class("반지"), vec![SlotKind::Ring1, SlotKind::Ring2]);
    assert_eq!(slots_for_item_class("Quarterstaves"), vec![SlotKind::Weapon]);
    assert_eq!(slots_for_item_class("양손 철퇴"), vec![SlotKind::Weapon]);
    assert_eq!(slots_for_item_class("Foci"), vec![SlotKind::Offhand]);
    assert_eq!(slots_for_item_class("장화"), vec![SlotKind::Boots]);
    assert_eq!(slots_for_item_class("Body Armours"), vec![SlotKind::Body]);
    assert!(slots_for_item_class("Stackable Currency").is_empty());
}

#[test]
fn an_unrecognised_modifier_header_leaves_the_free_slots_unknown() {
    let known = parse_item(&fixture("ko-rare-ring-advanced.constructed.txt")).unwrap();
    let i = parse_item(&fixture("ko-rare-ring-advanced.constructed.txt").replace("접두어", "접두사")).unwrap();
    assert_eq!(open_slots(&i), OpenSlots { prefix: None, suffix: None, any: None });
    assert_eq!(i.explicits.len(), known.explicits.len(), "the lines under it are still read");
}

/// A real copy from the Kakao client (Ctrl+Alt+C on a magic quarterstaff, 2026-12-19).
#[test]
fn a_real_korean_magic_weapon_copy_is_parsed() {
    let i = parse_item(&fixture("ko-magic-quarterstaff-advanced.txt")).unwrap();
    assert!(i.advanced);
    assert_eq!((i.item_class.as_str(), i.rarity), ("육척봉", Rarity::Magic));
    assert_eq!(i.item_level, Some(6));
    assert_eq!(i.explicits.len(), 1);
    assert_eq!(i.explicits[0].tier, Some(6));
    assert_eq!(open_slots(&i), OpenSlots { prefix: Some(1), suffix: Some(0), any: Some(1) });
    assert_eq!(slots_for_item_class(&i.item_class), vec![SlotKind::Weapon]);
}
