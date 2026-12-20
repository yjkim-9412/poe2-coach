//! The gear sync's model: equipped items from a PoB2 code or XML, resistances, and what changed.
//! `fixtures/pob/gear-monk.xml` is constructed in PoB2's XML layout (item text, item sets, `PlayerStat`)
//! with real base and unique names from the bundled data.

use base64::Engine;
use coach_core::gear::{
    read_gear, GearError, GearItem, GearSlot, GearStore, ResistSource, SyncOutcome, SyncSource,
};
use coach_core::item::{parse_item, AffixKind, Rarity};
use coach_core::mods::ModData;
use coach_core::reading::read_item;
use std::io::Write;

const XML: &str = include_str!("fixtures/pob/gear-monk.xml");

fn code_of(xml: &str) -> String {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(xml.as_bytes()).unwrap();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(z.finish().unwrap())
}

fn item(slot: GearSlot) -> GearItem {
    read_gear(XML).unwrap().items.remove(&slot).unwrap_or_else(|| panic!("{slot:?}"))
}

fn texts(item: &GearItem) -> Vec<&str> {
    item.explicits.iter().map(|m| m.text.as_str()).collect()
}

#[test]
fn the_active_item_set_fills_the_ten_slots() {
    let gear = read_gear(&code_of(XML)).unwrap();
    assert_eq!(gear.level, Some(45));
    let slots: Vec<GearSlot> = gear.items.keys().copied().collect();
    use GearSlot::*;
    assert_eq!(slots, vec![Weapon, Helmet, Body, Gloves, Boots, Amulet, RingLeft, RingRight, Belt], "no offhand");
    assert_eq!(gear.flasks.len(), 2);
    assert_eq!(gear.charms.len(), 1);
}

#[test]
fn slots_have_the_names_the_screen_uses() {
    let labels: Vec<&str> = GearSlot::ALL.iter().map(|s| s.label_ko()).collect();
    assert_eq!(labels, ["무기", "보조", "투구", "갑옷", "장갑", "신발", "목걸이", "반지 왼쪽", "반지 오른쪽", "허리띠"]);
}

#[test]
fn english_lines_become_the_korean_game_text() {
    let ring = item(GearSlot::RingLeft);
    assert_eq!(ring.rarity, Rarity::Rare);
    assert_eq!(ring.base, "사파이어 반지");
    assert_eq!(ring.name.as_deref(), Some("Doom Loop"));
    assert_eq!(ring.item_class.as_deref(), Some("Rings"));
    assert_eq!(ring.item_level, Some(43));
    assert_eq!(ring.implicits, ["냉기 저항 +25%"]);
    assert_eq!(texts(&ring), ["생명력 최대치 +58", "번개 저항 +38%", "화염 저항 +22%"]);
}

#[test]
fn tags_are_dropped_and_unknown_lines_stay_as_written() {
    assert_eq!(texts(&item(GearSlot::Helmet))[0], "생명력 최대치 +42");
    let weapon = item(GearSlot::Weapon);
    assert_eq!(texts(&weapon), ["번개 피해 12~148 추가", "공격 속도 14% 증가", "25% chance to Shock"]);
}

#[test]
fn a_magic_name_finds_its_base_and_a_unique_its_korean_name() {
    let amulet = item(GearSlot::Amulet);
    assert_eq!((amulet.rarity, amulet.base.as_str(), amulet.name.as_deref()), (Rarity::Magic, "호박 목걸이", None));
    assert_eq!(amulet.implicits, ["힘 +10"]);
    let weapon = item(GearSlot::Weapon);
    assert_eq!((weapon.name.as_deref(), weapon.base.as_str()), (Some("마챠"), "긴 육척봉"));
    assert!(weapon.two_handed);
    assert!(!item(GearSlot::Helmet).two_handed);
}

#[test]
fn rune_lines_count_for_resistances_but_are_not_the_items_own() {
    let body = item(GearSlot::Body);
    assert_eq!(body.added, ["화염 저항 +10%"]);
    assert_eq!(texts(&body)[0], "생명력 최대치 +61");
    assert_eq!(body.quality, Some(20));
}

#[test]
fn pob_calculated_resistances_come_first() {
    let gear = read_gear(XML).unwrap();
    let r = gear.resists();
    assert_eq!(r.source, ResistSource::Pob);
    assert_eq!((r.fire.total, r.cold.total, r.lightning.total, r.chaos.total), (68, 41, 87, 0));
    assert_eq!(r.lightning.max, 75);
}

#[test]
fn without_pob_values_the_gear_is_summed() {
    let xml: String = XML.lines().filter(|l| !l.contains("<PlayerStat")).collect::<Vec<_>>().join("\n");
    let r = read_gear(&xml).unwrap().resists();
    assert_eq!(r.source, ResistSource::GearOnly);
    // Fire: ring 22 + belt 30 + rune 10. Cold: body 24 + ring implicits 25 + 20. Lightning: 29 + 38 + 30.
    assert_eq!((r.fire.total, r.cold.total, r.lightning.total, r.chaos.total), (62, 69, 97, 0));
}

#[test]
fn resistance_lines_in_both_languages_and_for_several_elements_add_up() {
    let xml = XML.replace(
        "+45 to maximum Life\n+30% to Fire Resistance",
        "+12% to all Elemental Resistances\n+8% to Fire and Chaos Resistances\n모든 원소 저항 +5%\n카오스 저항 +7%\n+1% to Maximum Fire Resistance",
    );
    let xml: String = xml.lines().filter(|l| !l.contains("<PlayerStat")).collect::<Vec<_>>().join("\n");
    let r = read_gear(&xml).unwrap().resists();
    assert_eq!(r.fire.total, 22 + 10 + 12 + 8 + 5);
    assert_eq!(r.chaos.total, 8 + 7);
    assert_eq!(r.cold.total, 69 + 12 + 5);
}

#[test]
fn the_second_weapon_set_is_used_when_pob_says_so() {
    let xml = XML.replace(r#"title="Now" useSecondWeaponSet="false""#, r#"title="Now" useSecondWeaponSet="true""#);
    let weapon = read_gear(&xml).unwrap().items.remove(&GearSlot::Weapon).unwrap();
    assert_eq!(weapon.base, "싸맨 육척봉");
}

#[test]
fn slots_written_straight_under_items_are_read_too() {
    let start = XML.find("<ItemSet id=\"1\"").unwrap();
    let end = XML.find("</Items>").unwrap();
    let xml = format!("{}<Slot itemId=\"5\" name=\"Ring 2\"/>\n{}", &XML[..start], &XML[end..]);
    let gear = read_gear(&xml).unwrap();
    assert_eq!(gear.items.keys().copied().collect::<Vec<_>>(), vec![GearSlot::RingRight]);
}

#[test]
fn a_code_without_gear_or_no_code_at_all_is_said_so() {
    let empty = include_str!("fixtures/pob/monk.txt");
    assert_eq!(read_gear(empty).unwrap_err(), GearError::NoItems);
    assert_eq!(read_gear("아이템 종류: 반지\n아이템 희귀도: 희귀").unwrap_err(), GearError::NotCode);
    assert_eq!(read_gear("").unwrap_err(), GearError::NotCode);
    assert!(matches!(read_gear("<Broken"), Err(GearError::Broken(_))));
}

#[test]
fn korean_item_lines_are_kept() {
    let xml = XML.replace("+30% to Fire Resistance", "화염 저항 +30%");
    let belt = read_gear(&xml).unwrap().items.remove(&GearSlot::Belt).unwrap();
    assert_eq!(texts(&belt), ["생명력 최대치 +45", "화염 저항 +30%"]);
}

/// The judge reads a synced item like a plain copy: sides come from the modifier data.
#[test]
fn a_synced_item_reads_like_a_copied_one() {
    let parsed = item(GearSlot::RingLeft).to_parsed();
    let reading = read_item(ModData::bundled(), &parsed);
    assert!(reading.base.is_some());
    let sides: Vec<Option<AffixKind>> = reading.mods.iter().map(|m| m.affix).collect();
    assert_eq!(sides, [Some(AffixKind::Prefix), Some(AffixKind::Suffix), Some(AffixKind::Suffix)]);
    assert_eq!((reading.slots.prefix, reading.slots.suffix), (Some(2), Some(1)));
}

#[test]
fn an_item_has_one_key_however_its_rolls_are_written() {
    let a = item(GearSlot::Belt);
    let mut b = a.clone();
    b.explicits[0].text = "생명력 최대치 +45(40-49)".into();
    b.explicits.reverse();
    assert_eq!(a.key(), b.key());
    b.explicits[0].text = "화염 저항 +31%".into();
    assert_ne!(a.key(), b.key());
}

/// ③: an evaluated item (the item evaluation's saved JSON) can be worn in a slot.
#[test]
fn an_evaluated_item_becomes_gear_with_its_sides() {
    let text = "아이템 종류: 반지\n아이템 희귀도: 희귀\n운명 고리\n자수정 반지\n--------\n아이템 레벨: 40\n--------\n{ 접두어 속성 부여 \"건강한\" (등급: 4) }\n생명력 최대치 +49\n{ 접미어 속성 부여 \"x\" (등급: 3) }\n카오스 저항 +13%\n";
    let json = serde_json::to_value(parse_item(text).unwrap()).unwrap();
    let gear = GearItem::from_evaluated(&json).unwrap();
    assert_eq!((gear.base.as_str(), gear.item_class.as_deref()), ("자수정 반지", Some("Rings")));
    assert!(gear.advanced);
    assert_eq!(gear.explicits[1].affix, Some(AffixKind::Suffix));
    assert_eq!(gear.explicits[1].tier, Some(3));
    assert_eq!(GearSlot::for_item(&gear), vec![GearSlot::RingLeft, GearSlot::RingRight]);
    assert!(GearItem::from_evaluated(&serde_json::json!({"x": 1})).is_none());
}

#[test]
fn the_store_says_what_changed_and_keeps_what_was_there() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = GearStore::load(dir.path());
    assert!(store.current.is_none());

    assert_eq!(store.apply(read_gear(XML).unwrap(), SyncSource::Code, 1000, Some(45)), SyncOutcome::First);
    assert_eq!(store.apply(read_gear(XML).unwrap(), SyncSource::Code, 2000, Some(46)), SyncOutcome::Unchanged);

    let swapped = XML.replace(r#"<Slot itemId="6" itemPbURL="" name="Ring 2"/>"#, r#"<Slot itemId="0" itemPbURL="" name="Ring 2"/>"#)
        .replace("+20 to Accuracy Rating\n+7 to Dexterity", "+18% to Cold Resistance");
    let outcome = store.apply(read_gear(&swapped).unwrap(), SyncSource::File, 3000, Some(47));
    assert_eq!(outcome, SyncOutcome::Changed { slots: vec![GearSlot::Gloves, GearSlot::RingRight] });
    assert_eq!(store.before[&GearSlot::RingRight].as_ref().unwrap().name.as_deref(), Some("Rune Band"));
    assert_eq!(texts(store.before[&GearSlot::Gloves].as_ref().unwrap()), ["정확도 +20", "민첩 +7"]);
    let current = store.current.as_ref().unwrap();
    assert_eq!((current.synced_at, current.level, current.source), (3000, Some(47), SyncSource::File));

    store.save(dir.path()).unwrap();
    let again = GearStore::load(dir.path());
    assert_eq!(again.current, store.current);
    assert_eq!(again.before, store.before);
    assert_eq!(again.last, store.last);

    // A sync without changes keeps the last changes to compare with.
    assert_eq!(store.apply(read_gear(&swapped).unwrap(), SyncSource::File, 4000, None), SyncOutcome::Unchanged);
    assert!(store.before.contains_key(&GearSlot::RingRight));
    assert_eq!(store.current.as_ref().unwrap().level, Some(45), "PoB's level when the log has none");
}

#[test]
fn a_failed_sync_keeps_the_gear() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = GearStore::load(dir.path());
    store.apply(read_gear(XML).unwrap(), SyncSource::Code, 1000, Some(45));
    store.fail(&GearError::NotCode, SyncSource::Code, 2000);
    assert!(store.current.is_some());
    let last = store.last.as_ref().unwrap();
    assert_eq!(last.at, 2000);
    assert!(matches!(&last.outcome, SyncOutcome::Failed { reason_ko, .. } if reason_ko == "클립보드에 빌드 코드가 없어요"));
}

/// ③ puts one item in a slot. The PoB values then move by what the item adds or takes away.
#[test]
fn one_saved_item_replaces_its_slot_and_moves_the_pob_values() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = GearStore::load(dir.path());
    store.apply(read_gear(XML).unwrap(), SyncSource::Code, 1000, Some(45));
    let mut gloves = item(GearSlot::Gloves);
    gloves.explicits[0].text = "냉기 저항 +18%".into();
    let outcome = store.put_item(GearSlot::Gloves, gloves, 2000);
    assert_eq!(outcome, SyncOutcome::Changed { slots: vec![GearSlot::Gloves] });
    let r = store.current.as_ref().unwrap().resists();
    assert_eq!((r.source, r.cold.total), (ResistSource::Pob, 41 + 18));
}

/// Every base in the data has a class name the slot rules know, so an item never lands nowhere.
#[test]
fn every_base_class_names_a_slot() {
    use coach_core::gear::item_class_of;
    use coach_core::orbs::slots_for_item_class;
    let missing: Vec<String> = ModData::bundled()
        .bases
        .iter()
        .map(item_class_of)
        .filter(|c| slots_for_item_class(c).is_empty())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// The settings alone read as the whole store has them.
#[test]
fn the_settings_alone_are_the_stores() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(GearStore::load_settings(dir.path()), GearStore::load(dir.path()).settings, "no file");
    let mut store = GearStore::load(dir.path());
    store.apply(read_gear(XML).unwrap(), SyncSource::Code, 1000, Some(45));
    store.settings.method = SyncSource::File;
    store.settings.watch_path = Some(r"C:\PoB\a.xml".into());
    store.settings.nudge_town = false;
    store.save(dir.path()).unwrap();
    assert_eq!(GearStore::load_settings(dir.path()), store.settings);
    std::fs::write(dir.path().join("gear.json"), "not json").unwrap();
    assert_eq!(GearStore::load_settings(dir.path()), GearStore::load(dir.path()).settings, "a broken file");
}
