//! Korean↔English class and ascendancy names (spec 6.6, 6.7), so a Korean game log line can be matched with a
//! Path of Building file and a class picture chosen.
//!
//! Source of the Korean names: poe2db's Korean site, https://poe2db.tw/kr/Ascendancy_class (checked 2026-12-20);
//! `몽크` is also confirmed from a real Kakao client log. Every base class and ascendancy in
//! `data/ascendancies.json` is covered.

use crate::gamedata::GameData;
use crate::text::squash;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// (Korean, English) base classes.
const BASE_CLASSES: &[(&str, &str)] = &[
    ("레인저", "Ranger"),
    ("헌트리스", "Huntress"),
    ("쉐도우", "Shadow"),
    ("몽크", "Monk"),
    ("위치", "Witch"),
    ("소서리스", "Sorceress"),
    ("머라우더", "Marauder"),
    ("워리어", "Warrior"),
    ("듀얼리스트", "Duelist"),
    ("머서너리", "Mercenary"),
    ("템플러", "Templar"),
    ("드루이드", "Druid"),
];

/// (Korean, English) ascendancies.
const ASCENDANCIES: &[(&str, &str)] = &[
    ("데드아이", "Deadeye"),
    ("패스파인더", "Pathfinder"),
    ("아마존", "Amazon"),
    ("스피릿 워커", "Spirit Walker"),
    ("리추얼리스트", "Ritualist"),
    ("어쌔신", "Assassin"),
    ("인필트레이터", "Infiltrator"),
    ("마셜 아티스트", "Martial Artist"),
    ("인보커", "Invoker"),
    ("애컬라이트 오브 차율라", "Acolyte of Chayula"),
    ("인퍼널리스트", "Infernalist"),
    ("블러드 메이지", "Blood Mage"),
    ("리치", "Lich"),
    ("심연의 리치", "Abyssal Lich"),
    ("스톰위버", "Stormweaver"),
    ("크로노맨서", "Chronomancer"),
    ("디사이플 오브 바라시타", "Disciple of Varashta"),
    ("타이탄", "Titan"),
    ("워브링어", "Warbringer"),
    ("스미스 오브 키타바", "Smith of Kitava"),
    ("마스터 앳 암즈", "Master at Arms"),
    ("나이트", "Knight"),
    ("택티션", "Tactician"),
    ("위치헌터", "Witchhunter"),
    ("젬링 리저네어", "Gemling Legionnaire"),
    ("오라클", "Oracle"),
    ("샤먼", "Shaman"),
];

/// The picture to show for a character: the English base class and which ascendancy picture (0 = none).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassArt {
    pub class: String,
    pub index: u8,
}

/// A table's Korean and English names squashed once, each with its English name.
type Names = Vec<(String, String, &'static str)>;

fn squashed(table: &[(&str, &'static str)]) -> Names {
    table.iter().map(|(kr, en)| (squash(kr), squash(en), *en)).collect()
}

static BASE_NAMES: LazyLock<Names> = LazyLock::new(|| squashed(BASE_CLASSES));
static ASCENDANCY_NAMES: LazyLock<Names> = LazyLock::new(|| squashed(ASCENDANCIES));

fn english_of(names: &Names, name: &str) -> Option<&'static str> {
    let n = squash(name);
    names.iter().find(|(kr, en, _)| *kr == n || *en == n).map(|(.., en)| *en)
}

/// What a class or ascendancy name (either language) stands for: the English base class and, when the name is
/// an ascendancy, its game-data entry.
struct Resolved<'a> {
    base: String,
    ascendancy: Option<&'a crate::gamedata::Ascendancy>,
}

fn resolve<'a>(name: &str, data: &'a GameData) -> Option<Resolved<'a>> {
    if let Some(base) = english_of(&BASE_NAMES, name) {
        return Some(Resolved { base: base.to_string(), ascendancy: None });
    }
    let english = english_of(&ASCENDANCY_NAMES, name).unwrap_or(name.trim());
    let asc = data.ascendancy(english)?;
    Some(Resolved { base: asc.class.clone(), ascendancy: Some(asc) })
}

/// Whether the class a log line names is the class (or ascendancy) a PoB file was built for. Case and blanks do
/// not matter. A log ascendancy matches its base class.
pub fn class_matches(log_class: &str, pob_class: &str, pob_ascendancy: Option<&str>, data: &GameData) -> bool {
    let Some(log) = resolve(log_class, data) else {
        return !squash(log_class).is_empty() && squash(log_class) == squash(pob_class);
    };
    let pob_base = resolve(pob_class, data)
        .or_else(|| pob_ascendancy.and_then(|a| resolve(a, data)))
        .map(|r| r.base);
    match pob_base {
        Some(base) => squash(&base) == squash(&log.base),
        None => false,
    }
}

/// The class picture for a character. An ascendancy in the log wins; otherwise the confirmed PoB file's one.
pub fn class_art(log_class: &str, pob_ascendancy: Option<&str>, data: &GameData) -> Option<ClassArt> {
    let log = resolve(log_class, data)?;
    let asc = log.ascendancy.or_else(|| {
        let a = resolve(pob_ascendancy?, data)?.ascendancy?;
        (squash(&a.class) == squash(&log.base)).then_some(a)
    });
    let index = asc.map(|a| ascendancy_number(&a.id)).unwrap_or(0);
    Some(ClassArt { class: log.base, index })
}

/// `Monk2` → 2, `Witch3b` → 3.
fn ascendancy_number(id: &str) -> u8 {
    let digits: String = id
        .trim_end_matches(|c: char| c.is_ascii_alphabetic())
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ascendancy_has_a_korean_name() {
        let json: serde_json::Value = serde_json::from_str(include_str!("../data/ascendancies.json")).unwrap();
        for a in json.as_array().unwrap() {
            let name = a["name"].as_str().unwrap();
            assert!(ASCENDANCIES.iter().any(|(_, en)| *en == name), "no Korean name for {name}");
        }
    }

    #[test]
    fn ascendancy_numbers() {
        assert_eq!(ascendancy_number("Monk2"), 2);
        assert_eq!(ascendancy_number("Witch3b"), 3);
    }
}
