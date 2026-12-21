//! English display text for clipboard items. The original copy is still used for
//! parsing, comparisons, duplicate checks and saved records.
use crate::gear::{is_korean, localized_line};
use crate::item::Rarity;
use crate::mods::ModData;
use crate::orbs::{english_item_class, orb_rules};
use crate::Lang;
use serde_json::Value;

pub fn english_base(base: &str, rarity: Rarity) -> &str {
    if !is_korean(base) {
        return base;
    }
    ModData::bundled().find_base(base, rarity).map_or(base, |b| b.en.as_str())
}

pub(crate) fn english_name(name: &str, rarity: Rarity) -> &str {
    if rarity != Rarity::Unique || !is_korean(name) {
        return name;
    }
    ModData::bundled().uniques.iter().find(|u| u.ko == name).map_or(name, |u| u.en.as_str())
}

/// Common display labels from Korean plans. Other authors' custom wording is kept.
pub(crate) fn english_label(label: &str) -> &str {
    match label {
        "생명력" => "Life",
        "최대 생명력" | "생명력 최대치" => "Maximum Life",
        "최대 마나" | "마나 최대치" => "Maximum Mana",
        "원소 저항" => "Elemental Resistances",
        "모든 원소 저항" => "All Elemental Resistances",
        "화염 저항" => "Fire Resistance",
        "냉기 저항" => "Cold Resistance",
        "번개 저항" => "Lightning Resistance",
        "카오스 저항" => "Chaos Resistance",
        "물리 피해" => "Physical Damage",
        "물리 피해 증가" => "Increased Physical Damage",
        "주문 피해" => "Spell Damage",
        "번개·냉기·화염 피해 추가" | "원소 피해 추가" => "Added Elemental Damage",
        "번개 피해 추가" => "Added Lightning Damage",
        "냉기 피해 추가" => "Added Cold Damage",
        "화염 피해 추가" => "Added Fire Damage",
        "공격 속도" => "Attack Speed",
        "공격 속도 증가" => "Increased Attack Speed",
        "치명타 확률" => "Critical Hit Chance",
        "치명타 확률 증가" => "Increased Critical Hit Chance",
        "이동 속도" => "Movement Speed",
        "이동 속도 증가" => "Increased Movement Speed",
        "에너지 보호막" => "Energy Shield",
        "방어도" => "Armour",
        "회피" => "Evasion",
        _ => label,
    }
}

// Older evaluations only have rendered strings. Match the app's own messages,
// leaving player-written notes and AI replies intact.
fn saved_message(text: &str) -> String {
    for (ko, en) in [
        ("원하는 옵션이 붙어 있어요: ", "Wanted mods present"),
        ("원하는 옵션이 높은 등급으로 붙어 있어요: ", "High-tier wanted mods present"),
    ] {
        if let Some(labels) = text.strip_prefix(ko) {
            return format!("{en}: {}", labels.split(", ").map(english_label).collect::<Vec<_>>().join(", "));
        }
    }
    if let Some(range) = text.strip_prefix("상위 등급(").and_then(|s| s.strip_suffix("등급)")) {
        if let Some((first, last)) = range.split_once('~') {
            return format!("High Tier (T{first}–T{last})");
        }
    }
    if let Some(count) = text.strip_prefix("원하는 옵션은 보이지 않지만 확인되지 않은 옵션이 ")
        .and_then(|s| s.strip_suffix("개 있어요."))
    {
        return format!("No wanted mods found. {count} unrecognized {}.", if count == "1" { "mod" } else { "mods" });
    }
    if let Some(count) = text.strip_prefix("확인되지 않은 옵션 ").and_then(|s| s.strip_suffix("개는 확률 계산에서 제외했어요.")) {
        return format!("Excluded {count} unrecognized {} from the odds calculation.", if count == "1" { "mod" } else { "mods" });
    }
    for (ko, en) in [("접두", "Prefix"), ("접미", "Suffix")] {
        if let Some(label) = text.strip_prefix(ko).and_then(|s| s.strip_prefix(" 자리가 가득 차서 "))
            .and_then(|s| s.strip_suffix(" 붙을 수 없어요."))
            .and_then(|s| s.strip_suffix('은').or_else(|| s.strip_suffix('는')))
        {
            return format!("{en} slots are full, so {} cannot roll.", english_label(label));
        }
    }
    match text {
        "상위 등급(각 옵션의 최고 등급과 그다음 등급)" => "High Tier (top 2 tiers per mod)",
        "이 단계에 필요한 옵션이 없어요." => "No wanted mods for this build stage.",
        "빌드 핵심 베이스예요." => "Build key item base.",
        "⚠ 일반 복사로는 옵션 등급을 확인할 수 없어요." => "⚠ Standard copy cannot read mod tiers (use Ctrl+Alt+C).",
        "접두·접미 구분을 확인할 수 없어 오브 확률을 계산하지 못했어요." => "Could not separate prefixes and suffixes to calculate orb odds.",
        "이 아이템 종류는 가중치 데이터가 없어 옵션 개수로 계산했어요." => "No weights available for this item type. Odds are estimated by mod count.",
        _ => text,
    }.to_owned()
}

fn english_orb(name: &str) -> &str {
    if crate::prompts::is_no_orb(name) {
        return crate::prompts::no_orb(Lang::En);
    }
    orb_rules().iter().find(|o| o.name_ko == name).map_or(name, |o| o.name_en.as_str())
}

fn saved_orb_advice(text: &str) -> String {
    if text == crate::judge::NO_SHORT_ORB {
        return "No basic orb recommended.".into();
    }
    if let Some((orb, chance)) = text.strip_suffix("% (추정)")
        .and_then(|s| s.split_once(" 사용해 보세요 — 원하는 옵션이 붙을 확률 "))
    {
        if let Some(name) = orb.strip_suffix('을').or_else(|| orb.strip_suffix('를')) {
            return format!("Try {} — {chance}% chance to hit a wanted mod (est.)", english_orb(name));
        }
    }
    text.to_string()
}

fn translate(value: &mut Value, key: &str, render: impl FnOnce(&str) -> String) {
    if let Some(Value::String(text)) = value.get_mut(key) {
        if is_korean(text) {
            *text = render(text);
        }
    }
}

fn rows<'a>(value: &'a mut Value, key: &str) -> impl Iterator<Item = &'a mut Value> {
    value.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten()
}

/// Item cards and historical evaluations share these fields. Localize only the
/// outgoing view, including the keys used to join ranked mods and orb calls.
pub fn english_evaluation(view: &mut Value) {
    translate(view, "stage", crate::plan::english_stage);
    translate(view, "stageTitle", crate::plan::english_stage);
    let Some(item) = view.get_mut("item") else { return };
    let rarity = serde_json::from_value(item["rarity"].clone()).unwrap_or(Rarity::Other);
    translate(item, "itemClass", |s| english_item_class(s).to_owned());
    translate(item, "base", |s| english_base(s, rarity).to_owned());
    translate(item, "name", |s| english_name(s, rarity).to_owned());
    let line = |s: &str| localized_line(s, Lang::En);
    for implicit in rows(item, "implicits") {
        if let Value::String(text) = implicit {
            *text = line(text);
        }
    }
    for m in rows(item, "explicits") {
        translate(m, "text", line);
    }
    for m in rows(view, "mods") {
        translate(m, "text", line);
    }
    let orb = |s: &str| english_orb(s).to_owned();
    if let Some(app) = view.get_mut("app") {
        translate(app, "lineKo", saved_message);
        translate(app, "highTierKo", saved_message);
        for note in rows(app, "notesKo") {
            if let Value::String(text) = note {
                *text = saved_message(text);
            }
        }
        for key in rows(app, "keyNumbers") {
            translate(key, "labelKo", |s| english_label(s).to_owned());
            translate(key, "line", line);
        }
        for odds in rows(app, "orbOdds") {
            translate(odds, "nameKo", orb);
            for rank in rows(odds, "ranks") {
                translate(rank, "labelKo", |s| english_label(s).to_owned());
            }
        }
        if let Some(short) = app.get_mut("shortOrb") {
            translate(short, "nameKo", orb);
            translate(short, "lineKo", saved_orb_advice);
        }
    }
    // History keeps the verdict at the top level, live overlay cards under ai.
    let verdict = if view.get("verdict").is_some() {
        view.get_mut("verdict")
    } else {
        view.pointer_mut("/ai/verdict")
    };
    if let Some(verdict) = verdict {
        translate(verdict, "orb", orb);
        for call in rows(verdict, "orb_calls") {
            translate(call, "orb", orb);
        }
    }
}
