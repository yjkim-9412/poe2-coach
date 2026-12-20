// Each test file uses only some of these.
#![allow(dead_code)]

use coach_core::agents::EXAMPLE_PLAN;
use coach_core::item::{parse_item, ParsedItem};
use coach_core::mods::ModData;
use coach_core::odds::WantedRank;
use coach_core::plan::BuildPlan;
use coach_core::reading::{read_item, Reading};

/// The bundled example plan after `edit` changes its JSON.
pub fn example_with(edit: impl FnOnce(&mut serde_json::Value)) -> BuildPlan {
    let mut v: serde_json::Value = serde_json::from_str(EXAMPLE_PLAN).unwrap();
    edit(&mut v);
    serde_json::from_value(v).unwrap()
}

pub fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/items/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// A copied item and the app's reading of it.
pub fn read(text: &str) -> (ParsedItem, Reading<'static>) {
    let item = parse_item(text).unwrap();
    let reading = read_item(ModData::bundled(), &item);
    (item, reading)
}

/// An advanced copy of a sapphire ring at item level 60: (side header word, tier, line) per modifier.
pub fn ring(rarity: &str, mods: &[(&str, u8, &str)]) -> String {
    let mut text = format!("아이템 종류: 반지\n아이템 희귀도: {rarity}\n이름\n사파이어 반지\n--------\n아이템 레벨: 60\n--------\n");
    for (i, (side, tier, line)) in mods.iter().enumerate() {
        text += &format!("{{ {side} 속성 부여 \"옵션{i}\" (등급: {tier}) }}\n{line}\n");
    }
    text
}

/// A wanted rank from the build file: any stat of these modifier lines counts.
pub fn rank(label: &str, lines: &[&str]) -> WantedRank {
    let data = ModData::bundled();
    let stats = lines.iter().flat_map(|l| data.stats_for(l).to_vec()).collect::<Vec<_>>();
    assert!(lines.iter().all(|l| !data.stats_for(l).is_empty()), "no stat for {lines:?}");
    WantedRank { label_ko: label.into(), stats, affix: None, exact: true }
}
