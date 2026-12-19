// Values come from the data generated on 2026-12-19 (see data/SOURCES.md).
// If regenerated data changes them, update these from the data.
use coach_core::gamedata::{GameData, NodeKind};

#[test]
fn finds_notable_by_name_ignoring_case() {
    let hits = GameData::bundled().find_passives("mystic stance");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "energy_shield_recovery12");
    assert_eq!(hits[0].kind, NodeKind::Notable);
}

#[test]
fn duplicate_notable_names_return_all() {
    assert_eq!(GameData::bundled().find_passives("Avalanche").len(), 2);
}

#[test]
fn pob_hash_maps_to_string_id() {
    assert_eq!(
        GameData::bundled().passive_by_hash(63064).unwrap().id,
        "energy_shield_recovery12"
    );
}

#[test]
fn gem_game_id_can_differ_from_pob_key() {
    let g = GameData::bundled()
        .gem_by_pob_key("Metadata/Items/Gems/SkillGemCompressedDurationSupport")
        .unwrap();
    assert_eq!(g.game_id, "Metadata/Items/Gems/SupportGemFastForward");
    assert!(g.support);
}

#[test]
fn ascendancy_by_name_or_id() {
    let d = GameData::bundled();
    assert_eq!(d.ascendancy("Acolyte of Chayula").unwrap().id, "Monk3");
    assert_eq!(d.ascendancy("monk3").unwrap().name, "Acolyte of Chayula");
}
