//! 내 장비 (design 2026-12-20, "내 장비 상태창 · 동기화 · 개별 리뷰"): the player's equipped items as a PoB2
//! code or XML holds them (`<Items>`, `<Slot>`, `<PlayerStat>`), their resistances, what changed since the last
//! sync, and the file that keeps them (`gear.json`). Nothing here reads the game: gear comes from a code the
//! player copied, an XML file they chose, or an item they evaluated.

use crate::Lang;
use crate::item::{AffixKind, ModLine, ParsedItem, Rarity};
use crate::mods::{stat_key, BaseDef, ModData};
use crate::orbs::slots_for_item_class;
use crate::plan::SlotKind;
use crate::pob::{clean_code, xml_of, PobError};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::io;
use std::path::Path;
use std::sync::LazyLock;

/// The resistance cap without anything that raises it.
pub const RESIST_CAP: i32 = 75;

/// The ten places the 내 장비 tab shows, in the screen's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GearSlot {
    Weapon,
    Offhand,
    Helmet,
    Body,
    Gloves,
    Boots,
    Amulet,
    RingLeft,
    RingRight,
    Belt,
}

impl GearSlot {
    pub const ALL: [GearSlot; 10] = [
        GearSlot::Weapon,
        GearSlot::Offhand,
        GearSlot::Helmet,
        GearSlot::Body,
        GearSlot::Gloves,
        GearSlot::Boots,
        GearSlot::Amulet,
        GearSlot::RingLeft,
        GearSlot::RingRight,
        GearSlot::Belt,
    ];

    pub fn label_ko(self) -> &'static str {
        self.label(Lang::Ko)
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            GearSlot::Weapon => lang.pick("무기", "Weapon"),
            GearSlot::Offhand => lang.pick("보조", "Off-hand"),
            GearSlot::Helmet => lang.pick("투구", "Helmet"),
            GearSlot::Body => lang.pick("갑옷", "Body Armour"),
            GearSlot::Gloves => lang.pick("장갑", "Gloves"),
            GearSlot::Boots => lang.pick("신발", "Boots"),
            GearSlot::Amulet => lang.pick("목걸이", "Amulet"),
            GearSlot::RingLeft => lang.pick("반지 왼쪽", "Left Ring"),
            GearSlot::RingRight => lang.pick("반지 오른쪽", "Right Ring"),
            GearSlot::Belt => lang.pick("허리띠", "Belt"),
        }
    }

    /// The build plan's slot.
    pub fn kind(self) -> SlotKind {
        match self {
            GearSlot::Weapon => SlotKind::Weapon,
            GearSlot::Offhand => SlotKind::Offhand,
            GearSlot::Helmet => SlotKind::Helmet,
            GearSlot::Body => SlotKind::Body,
            GearSlot::Gloves => SlotKind::Gloves,
            GearSlot::Boots => SlotKind::Boots,
            GearSlot::Amulet => SlotKind::Amulet,
            GearSlot::RingLeft => SlotKind::Ring1,
            GearSlot::RingRight => SlotKind::Ring2,
            GearSlot::Belt => SlotKind::Belt,
        }
    }

    pub(crate) fn from_kind(kind: SlotKind) -> GearSlot {
        GearSlot::ALL.into_iter().find(|s| s.kind() == kind).expect("every plan slot is a gear slot")
    }

    /// PoB2's slot names: the first weapon set's, then the second's.
    fn pob_names(self) -> (&'static str, &'static str) {
        let one = |n| (n, n);
        match self {
            GearSlot::Weapon => ("Weapon 1", "Weapon 1 Swap"),
            GearSlot::Offhand => ("Weapon 2", "Weapon 2 Swap"),
            GearSlot::Helmet => one("Helmet"),
            GearSlot::Body => one("Body Armour"),
            GearSlot::Gloves => one("Gloves"),
            GearSlot::Boots => one("Boots"),
            GearSlot::Amulet => one("Amulet"),
            GearSlot::RingLeft => one("Ring 1"),
            GearSlot::RingRight => one("Ring 2"),
            GearSlot::Belt => one("Belt"),
        }
    }

    /// The slots an item can be worn in, from its item class.
    pub fn for_item(item: &GearItem) -> Vec<GearSlot> {
        item.item_class.as_deref().map(slots_for_item_class).unwrap_or_default().into_iter().map(GearSlot::from_kind).collect()
    }
}

/// One modifier as the item writes it. Side and tier are known only from an evaluated advanced copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GearMod {
    pub text: String,
    pub affix: Option<AffixKind>,
    pub tier: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GearItem {
    pub rarity: Rarity,
    /// A rare's own name, or a unique's (in Korean when the data knows it). `None` for magic and normal items.
    pub name: Option<String>,
    /// The base, in Korean when the data knows it.
    pub base: String,
    /// The item class as `orbs::slots_for_item_class` knows it ("Rings"), when the base is known.
    pub item_class: Option<String>,
    pub item_level: Option<u8>,
    pub quality: Option<u8>,
    pub corrupted: bool,
    pub implicits: Vec<String>,
    /// The item's own modifiers, in the Korean game text when the data knows the line.
    pub explicits: Vec<GearMod>,
    /// Socketed runes and enchantments: they count toward resistances, not as the item's modifiers.
    #[serde(default)]
    pub added: Vec<String>,
    /// Sides and tiers come from an understood advanced copy.
    #[serde(default)]
    pub advanced: bool,
    /// A two-handed weapon: the offhand stays empty (a bow's quiver is not counted as empty).
    #[serde(default)]
    pub two_handed: bool,
}

/// `25(20-29)`: the range an advanced copy writes after a roll.
static ROLL_RANGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\([+-]?\d+(?:\.\d+)?-[+-]?\d+(?:\.\d+)?\)").unwrap());
// An advanced roll and its range must move together when English changes the word order.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[+-]?\d+(?:\.\d+)?(?:\([+-]?\d+(?:\.\d+)?-[+-]?\d+(?:\.\d+)?\))?").unwrap()
});

/// A line without its roll range and with single spaces.
fn plain(line: &str) -> String {
    ROLL_RANGE.replace_all(line, "").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// FNV-1a, 64 bits, in hex: a stable name for some text across runs and builds.
fn fnv(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

impl GearItem {
    /// Render old snapshots without rewriting saved history. Unknown lines and
    /// player-generated rare names are always kept as copied.
    pub fn localized(&self, lang: Lang) -> Self {
        let mut result = self.clone();
        let data = ModData::bundled();
        if let Some(b) = data.find_base(&self.base, self.rarity) {
            result.base = lang.pick(&b.ko, &b.en).clone();
        }
        if let (Rarity::Unique, Some(name)) = (self.rarity, &self.name) {
            if let Some(u) = data.uniques.iter().find(|u| u.ko == *name || u.en.eq_ignore_ascii_case(name)) {
                result.name = Some(lang.pick(&u.ko, &u.en).clone());
            }
        }
        for line in result.implicits.iter_mut().chain(&mut result.added).chain(result.explicits.iter_mut().map(|m| &mut m.text)) {
            *line = localized_line(line, lang);
        }
        result
    }

    /// The same item, however it was read: rarity, base and the sorted modifier lines without roll ranges.
    /// Its saved AI review is found by this.
    pub fn key(&self) -> String {
        let sorted = |lines: Vec<String>| {
            let mut lines = lines;
            lines.sort();
            lines.join("\n")
        };
        // Persist the original Korean key across UI and game-client language changes.
        let data = ModData::bundled();
        let base = data.find_base(&self.base, self.rarity).map_or(&self.base, |b| &b.ko);
        let canonical = |line: &str| localized_line(&plain(line), Lang::Ko);
        let implicits = sorted(self.implicits.iter().map(|l| canonical(l)).collect());
        let explicits = sorted(self.explicits.iter().map(|m| canonical(&m.text)).collect());
        fnv(&format!("{:?}\n{}\n{}\n{implicits}\n{explicits}", self.rarity, base, self.corrupted))
    }

    /// The item as the item evaluation reads a copy of it.
    pub fn to_parsed(&self) -> ParsedItem {
        ParsedItem {
            item_class: self.item_class.clone().unwrap_or_default(),
            rarity: self.rarity,
            name: self.name.clone(),
            base: self.base.clone(),
            item_level: self.item_level,
            quality: self.quality,
            corrupted: self.corrupted,
            implicits: self.implicits.clone(),
            explicits: self.explicits.iter().map(|m| ModLine { text: m.text.clone(), affix: m.affix, tier: m.tier }).collect(),
            advanced: self.advanced,
            has_headers: self.advanced,
        }
    }

    /// ③: an item the evaluation key read, from the `item` of its saved record (a serialized `ParsedItem`).
    pub fn from_evaluated(json: &serde_json::Value) -> Option<GearItem> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Saved {
            item_class: String,
            rarity: Rarity,
            name: Option<String>,
            base: String,
            item_level: Option<u8>,
            quality: Option<u8>,
            corrupted: bool,
            implicits: Vec<String>,
            explicits: Vec<GearMod>,
            #[serde(default)]
            advanced: bool,
        }
        let s: Saved = serde_json::from_value(json.clone()).ok()?;
        let data = ModData::bundled();
        let base = data.find_base(&s.base, s.rarity);
        Some(GearItem {
            rarity: s.rarity,
            name: if matches!(s.rarity, Rarity::Rare | Rarity::Unique) { s.name } else { None },
            base: base.map_or(s.base, |b| Lang::current().pick(&b.ko, &b.en).clone()),
            item_class: Some(base.map_or(s.item_class, item_class_of)),
            item_level: s.item_level,
            quality: s.quality,
            corrupted: s.corrupted,
            implicits: s.implicits,
            explicits: s.explicits,
            added: Vec::new(),
            advanced: s.advanced,
            two_handed: base.is_some_and(two_handed),
        }.localized(Lang::current()))
    }

    /// Implicits, the item's own modifiers, then runes and enchantments.
    pub fn all_lines(&self) -> impl Iterator<Item = &str> {
        self.implicits.iter().map(String::as_str).chain(self.explicits.iter().map(|m| m.text.as_str())).chain(self.added.iter().map(String::as_str))
    }
}

/// The item class name `orbs::slots_for_item_class` knows for a base ("Ring" → "Rings").
pub fn item_class_of(base: &BaseDef) -> String {
    match base.class.as_str() {
        "Staff" => "Staves".into(),
        "Warstaff" => "Quarterstaves".into(),
        "Focus" => "Foci".into(),
        "Gloves" | "Boots" => base.class.clone(),
        c => format!("{c}s"),
    }
}

fn two_handed(base: &BaseDef) -> bool {
    base.tags.iter().any(|t| t == "twohand") && base.class != "Bow"
}

pub(crate) fn is_korean(text: &str) -> bool {
    text.chars().any(|c| ('가'..='힣').contains(&c))
}

/// Render known stat templates in the UI language. Preserve unknown and custom lines.
pub(crate) fn localized_line(line: &str, lang: Lang) -> String {
    if line.contains('\n') {
        return line.lines().map(|part| localized_line(part, lang)).collect::<Vec<_>>().join("\n");
    }
    if is_korean(line) == (lang == Lang::Ko) {
        return line.to_owned();
    }
    let data = ModData::bundled();
    let Some(stat) = data.stats_for(line).first().and_then(|&hash| data.stat(hash)) else {
        return line.to_owned();
    };
    let template = match lang {
        Lang::En => stat.english_for(line),
        Lang::Ko => {
            let key = stat_key(line);
            stat.ko.iter().find(|ko| stat.english_for(ko).eq_ignore_ascii_case(&key))
                .or_else(|| stat.ko.first()).unwrap_or(&stat.en).clone()
        }
    };
    let mut numbers: Vec<&str> = NUMBER.find_iter(line).map(|m| m.as_str()).collect();
    // "1초마다" is already expressed by "per second" in the English template.
    if lang == Lang::En && line.contains("1초마다") && numbers.first() == Some(&"1")
        && template.to_ascii_lowercase().contains("per second")
    {
        numbers.remove(0);
    } else if lang == Lang::Ko && template.contains("#초마다") && line.to_ascii_lowercase().contains("per second") {
        numbers.insert(0, "1");
    }
    if template.matches('#').count() != numbers.len() {
        return line.to_string();
    }
    let mut out = String::new();
    let mut numbers = numbers.into_iter();
    for part in template.split_inclusive('#') {
        match part.strip_suffix('#') {
            Some(before) => {
                out.push_str(before);
                out.push_str(numbers.next().unwrap_or_default());
            }
            None => out.push_str(part),
        }
    }
    out
}

/// `{crafted}{tags:life}+42 to maximum Life`: PoB's marks in front of a line, and the line.
fn split_marks(line: &str) -> (Vec<&str>, &str) {
    let mut marks = Vec::new();
    let mut rest = line;
    while let Some(after) = rest.strip_prefix('{') {
        let Some(end) = after.find('}') else { break };
        marks.push(&after[..end]);
        rest = &after[end + 1..];
    }
    (marks, rest.trim())
}

/// Lines PoB writes for item states, not modifiers.
const FLAGS: &[&str] = &["Corrupted", "Mirrored", "Unidentified", "Split", "Sanctified", "Fractured Item", "Synthesised Item"];

fn rarity_of(word: &str) -> Rarity {
    match word.trim().to_ascii_uppercase().as_str() {
        "NORMAL" => Rarity::Normal,
        "MAGIC" => Rarity::Magic,
        "RARE" => Rarity::Rare,
        "UNIQUE" | "RELIC" => Rarity::Unique,
        _ => Rarity::Other,
    }
}

/// `Item Level: 44`: a property line PoB writes before the modifiers.
fn property(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(": ")?;
    (key.chars().count() <= 30 && !key.contains(|c: char| c.is_ascii_digit()) && !key.starts_with(['+', '-'])).then_some((key, value))
}

/// One `<Item>`'s text as PoB2 writes it (`Item.lua` `BuildRaw`). `None` without a rarity line.
fn parse_pob_item(text: &str) -> Option<(GearItem, String)> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let rarity = rarity_of(lines.first()?.strip_prefix("Rarity: ")?);
    let mut i = 1;
    let mut names = Vec::new();
    while i < lines.len() && names.len() < 2 && property(lines[i]).is_none() && !FLAGS.contains(&lines[i]) {
        names.push(lines[i]);
        i += 1;
    }
    let shown = names.join(" ");
    let (title, base_line) = match names.as_slice() {
        [title, base] => (Some(*title), *base),
        [base] => (None, *base),
        _ => return None,
    };

    let mut item_level = None;
    let mut quality = None;
    let mut variant: Option<String> = None;
    let mut implicit_count: Option<usize> = None;
    while i < lines.len() {
        let Some((key, value)) = property(lines[i]) else { break };
        i += 1;
        match key {
            "Item Level" => item_level = value.trim().parse().ok(),
            "Quality" => quality = value.trim().trim_start_matches('+').trim_end_matches('%').parse().ok(),
            "Selected Variant" => variant = Some(value.trim().to_string()),
            "Implicits" => {
                implicit_count = value.trim().parse().ok();
                break;
            }
            _ => {}
        }
    }

    let mut implicits = Vec::new();
    let mut explicits = Vec::new();
    let mut added = Vec::new();
    let mut corrupted = false;
    let mut left_implicit = implicit_count.unwrap_or(0);
    for line in &lines[i..] {
        if FLAGS.contains(line) {
            corrupted |= *line == "Corrupted";
            continue;
        }
        let (marks, rest) = split_marks(line);
        let implicit = left_implicit > 0;
        left_implicit = left_implicit.saturating_sub(1);
        let other_variant = marks.iter().filter_map(|m| m.strip_prefix("variant:")).any(|v| variant.as_deref().is_some_and(|sel| !v.split(',').any(|x| x == sel)));
        if rest.is_empty() || other_variant {
            continue;
        }
        let text = localized_line(rest, Lang::current());
        if marks.iter().any(|m| *m == "rune" || *m == "enchant") {
            added.push(text);
        } else if implicit || marks.contains(&"implicit") {
            implicits.push(text);
        } else {
            explicits.push(GearMod { text, affix: None, tier: None });
        }
    }

    let data = ModData::bundled();
    let base = data.find_base(base_line, rarity);
    let name = match (rarity, title) {
        (Rarity::Unique, Some(t)) => Some(data.unique_by_en(t).map_or(t.to_string(), |u| Lang::current().pick(&u.ko, &u.en).clone())),
        (_, Some(t)) => Some(t.to_string()),
        _ => None,
    };
    let item = GearItem {
        rarity,
        name,
        base: base.map_or(base_line.to_string(), |b| Lang::current().pick(&b.ko, &b.en).clone()),
        item_class: base.map(item_class_of),
        item_level,
        quality,
        corrupted,
        implicits,
        explicits,
        added,
        advanced: false,
        two_handed: base.is_some_and(two_handed),
    };
    Some((item, shown))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResistSource {
    /// PoB's calculated values (`PlayerStat`): passives and gems included.
    Pob,
    /// Only the gear's modifiers added up: "장비만 · 패시브 빠짐".
    GearOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resist {
    /// Before the cap: what is over `max` is wasted.
    pub total: i32,
    pub max: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resists {
    pub source: ResistSource,
    pub fire: Resist,
    pub cold: Resist,
    pub lightning: Resist,
    pub chaos: Resist,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Element {
    Fire,
    Cold,
    Lightning,
    Chaos,
}

impl Element {
    pub const ALL: [Element; 4] = [Element::Fire, Element::Cold, Element::Lightning, Element::Chaos];

    pub fn label_ko(self) -> &'static str {
        self.label(Lang::Ko)
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Element::Fire => lang.pick("화염", "Fire"),
            Element::Cold => lang.pick("냉기", "Cold"),
            Element::Lightning => lang.pick("번개", "Lightning"),
            Element::Chaos => lang.pick("카오스", "Chaos"),
        }
    }

    fn pob_stat(self) -> &'static str {
        match self {
            Element::Fire => "FireResist",
            Element::Cold => "ColdResist",
            Element::Lightning => "LightningResist",
            Element::Chaos => "ChaosResist",
        }
    }

    fn from_word(word: &str) -> Option<Element> {
        Element::ALL.into_iter().find(|e| word == e.label_ko() || word.eq_ignore_ascii_case(&format!("{e:?}")))
    }
}

impl Resists {
    pub fn get(&self, e: Element) -> Resist {
        match e {
            Element::Fire => self.fire,
            Element::Cold => self.cold,
            Element::Lightning => self.lightning,
            Element::Chaos => self.chaos,
        }
    }

    fn get_mut(&mut self, e: Element) -> &mut Resist {
        match e {
            Element::Fire => &mut self.fire,
            Element::Cold => &mut self.cold,
            Element::Lightning => &mut self.lightning,
            Element::Chaos => &mut self.chaos,
        }
    }

    fn gear_only(items: &BTreeMap<GearSlot, GearItem>) -> Resists {
        let zero = Resist { total: 0, max: RESIST_CAP };
        let mut r = Resists { source: ResistSource::GearOnly, fire: zero, cold: zero, lightning: zero, chaos: zero };
        for item in items.values() {
            for (e, v) in item_resists(item) {
                r.get_mut(e).total += v;
            }
        }
        r
    }
}

/// Fire, cold and lightning: what "all elemental resistances" raises, and what the tab watches most.
pub const ELEMENTAL: [Element; 3] = [Element::Fire, Element::Cold, Element::Lightning];

static RESIST_LINES: LazyLock<[Regex; 6]> = LazyLock::new(|| {
    [
        r"^(?<v>[+-]?\d+)% to (?<a>Fire|Cold|Lightning|Chaos) Resistance$",
        r"^(?<v>[+-]?\d+)% to (?<a>Fire|Cold|Lightning|Chaos) and (?<b>Fire|Cold|Lightning|Chaos) Resistances$",
        r"^(?<v>[+-]?\d+)% to all Elemental Resistances$",
        r"^(?<a>화염|냉기|번개|카오스) 저항 (?<v>[+-]?\d+)%$",
        r"^(?<a>화염|냉기|번개|카오스) 및 (?<b>화염|냉기|번개|카오스) 저항 (?<v>[+-]?\d+)%$",
        r"^모든 원소 저항 (?<v>[+-]?\d+)%$",
    ]
    .map(|re| Regex::new(re).unwrap())
});

/// The resistances one line gives, English or Korean.
pub fn line_resists(line: &str) -> Vec<(Element, i32)> {
    let line = plain(line);
    for re in RESIST_LINES.iter() {
        let Some(c) = re.captures(&line) else { continue };
        let Ok(v) = c["v"].parse::<i32>() else { return Vec::new() };
        let named: Vec<Element> = ["a", "b"].iter().filter_map(|k| c.name(k)).filter_map(|m| Element::from_word(m.as_str())).collect();
        let elements = if named.is_empty() { ELEMENTAL.to_vec() } else { named };
        return elements.into_iter().map(|e| (e, v)).collect();
    }
    Vec::new()
}

pub fn item_resists(item: &GearItem) -> Vec<(Element, i32)> {
    item.all_lines().flat_map(line_resists).collect()
}

/// PoB's calculated resistances, when the XML has any of them.
fn pob_resists(doc: &roxmltree::Document) -> Option<Resists> {
    let stats: HashMap<&str, f64> = doc
        .descendants()
        .filter(|n| n.has_tag_name("PlayerStat"))
        .filter_map(|n| Some((n.attribute("stat")?, n.attribute("value")?.trim().parse::<f64>().ok()?)))
        .collect();
    if !Element::ALL.iter().any(|e| stats.contains_key(e.pob_stat())) {
        return None;
    }
    let read = |e: Element| {
        let value = stats.get(e.pob_stat()).copied().unwrap_or(0.0).round() as i32;
        let over = stats.get(format!("{}OverCap", e.pob_stat()).as_str()).copied().unwrap_or(0.0).round() as i32;
        Resist { total: value + over.max(0), max: if over > 0 { value } else { value.max(RESIST_CAP) } }
    };
    Some(Resists { source: ResistSource::Pob, fire: read(Element::Fire), cold: read(Element::Cold), lightning: read(Element::Lightning), chaos: read(Element::Chaos) })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GearError {
    /// What was read is not a PoB code or XML.
    NotCode,
    Broken(PobError),
    /// A code without any equipped item: not loaded from a character.
    NoItems,
    /// The watched file could not be read.
    File(String),
    /// The watched file is gone: deleted, moved or renamed (spec 6.6: the sync line says it, and no other file is
    /// taken in its place).
    Missing,
    /// "지금 동기화" with the file method but no file chosen.
    NoFile,
    Save(String),
}

impl fmt::Display for GearError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.title_ko(SyncSource::Code))
    }
}

impl std::error::Error for GearError {}

/// Said under every failure: a failed sync never touches the saved gear.
const KEPT: &str = "지난 장비 목록은 그대로 있어요";

impl GearError {
    /// The sync bar's headline for this failure.
    pub fn title_ko(&self, source: SyncSource) -> String {
        let file = source == SyncSource::File;
        match self {
            GearError::NotCode if file => tr!("이 파일은 PoB 빌드 파일이 아니에요", "This file is not a PoB build file").into(),
            GearError::NotCode => tr!("클립보드에 빌드 코드가 없어요", "No build code found on clipboard").into(),
            GearError::Broken(_) if file => tr!("XML 파일을 읽지 못했어요", "Could not read the XML file").into(),
            GearError::Broken(_) => tr!("빌드 코드를 읽지 못했어요", "Could not decode the build code").into(),
            GearError::NoItems if file => tr!("XML 파일에 장비가 없어요", "No equipped items found in the XML file").into(),
            GearError::NoItems => tr!("빌드 코드에 장비가 없어요", "No equipped items found in the build code").into(),
            GearError::File(_) => tr!("XML 파일을 읽지 못했어요", "Could not read the XML file").into(),
            GearError::Save(_) => tr!("내 장비를 저장하지 못했어요", "Could not save My Gear").into(),
            GearError::NoFile => tr!("지켜볼 XML 파일을 아직 고르지 않았어요", "No XML file selected to watch yet").into(),
            GearError::Missing => tr!("파일을 못 찾았어요", "File not found").into(),
        }
    }

    /// What to do next, under the headline.
    pub fn hint_ko(&self, source: SyncSource) -> String {
        let file = source == SyncSource::File;
        let what = match self {
            GearError::NotCode if file => tr!("Path of Building에서 저장한 .xml 파일을 골라 주세요", "Choose a .xml file saved from Path of Building").to_string(),
            GearError::NotCode => tr!("pob.co.kr에서 '코드 복사'를 누른 뒤 다시 해 주세요", "Copy your character build code from Path of Building 2 or Solved Exile, then try again").to_string(),
            GearError::Broken(_) if file => tr!("Path of Building에서 다시 저장해 보세요", "Try saving the build again in Path of Building").to_string(),
            GearError::Broken(e) => tr_format!("코드가 잘렸을 수 있어요. 다시 복사해 주세요 ({e})", "The code may be truncated. Please copy it again ({e})"),
            GearError::NoItems if file => tr!("Path of Building에서 캐릭터를 불러온 뒤 저장해 주세요", "Import your character in Path of Building, then save the file").to_string(),
            GearError::NoItems => tr!("pob.co.kr에서 내 캐릭터를 불러온 뒤 코드를 복사해 주세요", "Import your character first before copying the build code").to_string(),
            GearError::File(e) => e.clone(),
            GearError::Save(e) => return e.clone(),
            GearError::NoFile => return tr!("설정 › 장비 동기화에서 파일을 골라 주세요", "Select a file under Settings › Gear Sync").into(),
            GearError::Missing => tr!("PoB에서 이름을 바꾸거나 옮겼다면 다른 파일을 골라 주세요", "If you renamed or moved it in Path of Building, please choose another file").to_string(),
        };
        format!("{what} · {}", tr!(KEPT, "Your previous gear list was kept intact"))
    }
}

/// What one code or file says the character wears.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GearRead {
    /// Read from the same active export. GearSnapshot deliberately stores no gem data.
    pub gems: Option<crate::gem_sync::CharacterGems>,
    /// The level PoB was set to.
    pub level: Option<u8>,
    pub items: BTreeMap<GearSlot, GearItem>,
    /// Listed only, never judged.
    pub flasks: Vec<String>,
    pub charms: Vec<String>,
    pub pob: Option<Resists>,
}

impl GearRead {
    pub fn resists(&self) -> Resists {
        self.pob.unwrap_or_else(|| Resists::gear_only(&self.items))
    }
}

/// Reads the equipped items of a PoB2 code or XML: the active item set, its second weapon set when PoB uses it.
pub fn read_gear(code: &str) -> Result<GearRead, GearError> {
    if clean_code(code).is_empty() {
        return Err(GearError::NotCode);
    }
    let xml = xml_of(code).map_err(|e| match e {
        PobError::Base64 | PobError::Inflate => GearError::NotCode,
        e => GearError::Broken(e),
    })?;
    let doc = roxmltree::Document::parse(&xml).map_err(|e| GearError::Broken(PobError::Xml(e.to_string())))?;
    let level = doc.descendants().find(|n| n.has_tag_name("Build")).and_then(|b| b.attribute("level")?.parse().ok());
    let items_el = doc.descendants().find(|n| n.has_tag_name("Items")).ok_or(GearError::NoItems)?;

    let texts: HashMap<&str, String> = items_el
        .children()
        .filter(|n| n.has_tag_name("Item"))
        .filter_map(|n| Some((n.attribute("id")?, n.children().filter_map(|c| c.text()).collect::<String>())))
        .collect();
    let sets: Vec<roxmltree::Node> = items_el.children().filter(|n| n.has_tag_name("ItemSet")).collect();
    let active = items_el.attribute("activeItemSet");
    let holder = sets.iter().find(|s| s.attribute("id") == active).or(sets.first()).copied().unwrap_or(items_el);
    let second = holder.attribute("useSecondWeaponSet").or(items_el.attribute("useSecondWeaponSet")) == Some("true");
    let placed: Vec<(&str, &str)> = holder
        .children()
        .filter(|n| n.has_tag_name("Slot"))
        .filter_map(|n| Some((n.attribute("name")?, n.attribute("itemId")?)))
        .filter(|(_, id)| *id != "0")
        .collect();
    let item_in = |slot_name: &str| {
        let (_, id) = placed.iter().find(|(name, _)| *name == slot_name)?;
        parse_pob_item(texts.get(id)?)
    };

    let mut items = BTreeMap::new();
    for slot in GearSlot::ALL {
        let (first, swap) = slot.pob_names();
        if let Some((item, _)) = item_in(if second { swap } else { first }) {
            items.insert(slot, item);
        }
    }
    let listed = |prefix: &str| {
        let mut names: Vec<&str> = placed.iter().map(|(n, _)| *n).filter(|n| n.starts_with(prefix)).collect();
        names.sort();
        names.into_iter().filter_map(|n| item_in(n).map(|(_, shown)| shown)).collect::<Vec<_>>()
    };
    let (flasks, charms) = (listed("Flask "), listed("Charm "));
    if items.is_empty() {
        return Err(GearError::NoItems);
    }
    let gems = crate::gem_sync::read(&doc, crate::gamedata::GameData::bundled());
    Ok(GearRead { level, items, flasks, charms, pob: pob_resists(&doc), gems })
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncSource {
    /// ① A build code read from the clipboard on "지금 동기화".
    #[default]
    Code,
    /// ② A PoB `.xml` file the player chose.
    File,
    /// ③ One evaluated item saved to a slot.
    Item,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AfterSync {
    /// The app's instant verdict on changed items; AI only when asked, item by item.
    #[default]
    App,
    /// An AI review for each changed item right after the sync.
    Ai,
}

/// 설정 › 장비 동기화.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GearSettings {
    pub method: SyncSource,
    pub watch_path: Option<String>,
    /// Re-read the watched file as soon as it changes.
    pub watch_auto: bool,
    /// Say "다시 동기화할 때예요" every 5 levels since the last sync.
    pub nudge_level: bool,
    /// Say it on entering a town or hideout.
    pub nudge_town: bool,
    pub after: AfterSync,
}

impl Default for GearSettings {
    fn default() -> Self {
        GearSettings { method: SyncSource::Code, watch_path: None, watch_auto: true, nudge_level: true, nudge_town: true, after: AfterSync::App }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GearSnapshot {
    pub source: SyncSource,
    /// Unix seconds.
    pub synced_at: i64,
    /// The level at the sync: the log's, else PoB's.
    pub level: Option<u8>,
    pub items: BTreeMap<GearSlot, GearItem>,
    pub flasks: Vec<String>,
    pub charms: Vec<String>,
    /// PoB's calculated resistances, moved by items saved one at a time since.
    pub pob: Option<Resists>,
}

impl GearSnapshot {
    /// `level` is the log's; without it, the level PoB was set to.
    fn from_read(read: GearRead, source: SyncSource, now: i64, level: Option<u8>) -> GearSnapshot {
        GearSnapshot {
            source,
            synced_at: now,
            level: level.or(read.level),
            items: read.items,
            flasks: read.flasks,
            charms: read.charms,
            pob: read.pob,
        }
    }

    pub fn resists(&self) -> Resists {
        self.pob.unwrap_or_else(|| Resists::gear_only(&self.items))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SyncOutcome {
    /// The first gear the app has.
    First,
    Unchanged,
    Changed { slots: Vec<GearSlot> },
    Failed { reason_ko: String, hint_ko: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub at: i64,
    pub source: SyncSource,
    pub outcome: SyncOutcome,
}

/// `gear.json` in the app's data folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GearStore {
    pub settings: GearSettings,
    pub current: Option<GearSnapshot>,
    /// The slots the latest sync with changes changed, with what was there before (`None`: it was empty).
    pub before: BTreeMap<GearSlot, Option<GearItem>>,
    pub last: Option<SyncResult>,
    /// Stored separately so older gear.json files and the frontend wire format stay valid.
    #[serde(skip_serializing_if = "Option::is_none")]
    last_error: Option<GearError>,
}

const STORE_FILE: &str = "gear.json";

impl GearStore {
    pub fn last_result(&self) -> Option<SyncResult> {
        let mut last = self.last.clone()?;
        if let (SyncOutcome::Failed { .. }, Some(error)) = (&last.outcome, &self.last_error) {
            last.outcome = SyncOutcome::Failed {
                reason_ko: error.title_ko(last.source),
                hint_ko: error.hint_ko(last.source),
            };
        }
        Some(last)
    }

    pub fn localized(&self, lang: Lang) -> Self {
        let mut copy = self.clone();
        for item in copy.current.iter_mut().flat_map(|s| s.items.values_mut()).chain(copy.before.values_mut().flatten()) {
            *item = item.localized(lang);
        }
        copy
    }

    /// A missing or unreadable file gives an empty store.
    pub fn load(dir: &Path) -> GearStore {
        std::fs::read_to_string(dir.join(STORE_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    /// The sync settings in `dir`'s file, its gear not read into memory; the default ones without a readable file.
    pub fn load_settings(dir: &Path) -> GearSettings {
        #[derive(Deserialize)]
        struct SettingsOnly {
            #[serde(default)]
            settings: GearSettings,
        }
        let text = std::fs::read_to_string(dir.join(STORE_FILE)).ok();
        text.and_then(|t| serde_json::from_str::<SettingsOnly>(&t).ok()).map(|s| s.settings).unwrap_or_default()
    }

    /// Writes a temporary file and renames it, so a crash never leaves half a file.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join("gear.json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, dir.join(STORE_FILE))
    }

    /// Takes a whole sync. `level` is the log's level, when it knows one.
    pub fn apply(&mut self, read: GearRead, source: SyncSource, now: i64, level: Option<u8>) -> SyncOutcome {
        let next = GearSnapshot::from_read(read, source, now, level);
        let outcome = match &self.current {
            None => {
                self.before.clear();
                SyncOutcome::First
            }
            Some(old) => {
                let key = |items: &BTreeMap<GearSlot, GearItem>, s| items.get(&s).map(GearItem::key);
                let slots: Vec<GearSlot> = GearSlot::ALL.into_iter().filter(|&s| key(&old.items, s) != key(&next.items, s)).collect();
                if slots.is_empty() {
                    SyncOutcome::Unchanged
                } else {
                    self.before = slots.iter().map(|&s| (s, old.items.get(&s).cloned())).collect();
                    SyncOutcome::Changed { slots }
                }
            }
        };
        self.current = Some(next);
        self.last_error = None;
        self.last = Some(SyncResult { at: now, source, outcome: outcome.clone() });
        outcome
    }

    /// ③ One item into one slot. PoB's resistances move by what the item adds and the old one took away.
    pub fn put_item(&mut self, slot: GearSlot, item: GearItem, now: i64) -> SyncOutcome {
        let current = self.current.get_or_insert_with(|| GearSnapshot::from_read(GearRead::default(), SyncSource::Item, now, None));
        let old = current.items.get(&slot);
        let outcome = if old.map(GearItem::key) == Some(item.key()) {
            SyncOutcome::Unchanged
        } else {
            if let Some(pob) = &mut current.pob {
                for (e, v) in item_resists(&item) {
                    pob.get_mut(e).total += v;
                }
                for (e, v) in old.map(item_resists).unwrap_or_default() {
                    pob.get_mut(e).total -= v;
                }
            }
            self.before = BTreeMap::from([(slot, old.cloned())]);
            current.items.insert(slot, item);
            SyncOutcome::Changed { slots: vec![slot] }
        };
        self.last_error = None;
        self.last = Some(SyncResult { at: now, source: SyncSource::Item, outcome: outcome.clone() });
        outcome
    }

    /// A failed sync: said on the sync bar, the gear stays as it was.
    pub fn fail(&mut self, error: &GearError, source: SyncSource, now: i64) {
        let outcome = SyncOutcome::Failed { reason_ko: error.title_ko(source), hint_ko: error.hint_ko(source) };
        self.last_error = Some(error.clone());
        self.last = Some(SyncResult { at: now, source, outcome });
    }
}
