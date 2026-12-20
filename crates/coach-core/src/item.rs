//! Item text the game puts on the clipboard (Ctrl+C, or Ctrl+Alt+C for the advanced copy).
//!
//! Korean labels come from the game's own strings as Exiled Exchange 2 ships them
//! (`renderer/public/data/ko/client_strings.js`); docs/game-checks.md lists what a real Kakao copy must confirm.

use crate::Lang;
use crate::strip_bom;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AffixKind {
    Prefix,
    Suffix,
}

impl AffixKind {
    pub fn label_ko(self) -> &'static str {
        self.label(Lang::Ko)
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            AffixKind::Prefix => lang.pick("접두", "Prefix"),
            AffixKind::Suffix => lang.pick("접미", "Suffix"),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            AffixKind::Prefix => "prefix",
            AffixKind::Suffix => "suffix",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModLine {
    pub text: String,
    pub affix: Option<AffixKind>,
    pub tier: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedItem {
    pub item_class: String,
    pub rarity: Rarity,
    pub name: Option<String>,
    pub base: String,
    pub item_level: Option<u8>,
    pub quality: Option<u8>,
    pub corrupted: bool,
    pub implicits: Vec<String>,
    pub explicits: Vec<ModLine>,
    /// An advanced copy (Ctrl+Alt+C) whose modifier headers were all understood, so its prefixes and
    /// suffixes can be counted.
    pub advanced: bool,
    /// An advanced copy, understood or not: each explicit line is one modifier with its own header.
    #[serde(skip)]
    pub has_headers: bool,
}

/// Free room per side; all `None` (the default) when it cannot be counted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenSlots {
    pub prefix: Option<u8>,
    pub suffix: Option<u8>,
    pub any: Option<u8>,
}

/// The words one client language uses in item text.
struct Labels {
    item_class: &'static str,
    rarity: &'static str,
    item_level: &'static str,
    quality: &'static str,
    corrupted: &'static str,
    rarities: [(&'static str, Rarity); 4],
    /// Words in an advanced-copy header that say what kind of modifier follows.
    prefix: &'static str,
    suffix: &'static str,
    implicit: [&'static str; 2],
    unique: &'static str,
    /// Header words for lines that are not the item's own modifiers (socketed runes, enchantments).
    not_own: [&'static str; 2],
}

const LANGS: [Labels; 2] = [
    Labels {
        item_class: "Item Class: ",
        rarity: "Rarity: ",
        item_level: "Item Level: ",
        quality: "Quality: ",
        corrupted: "Corrupted",
        rarities: [("Normal", Rarity::Normal), ("Magic", Rarity::Magic), ("Rare", Rarity::Rare), ("Unique", Rarity::Unique)],
        prefix: "Prefix",
        suffix: "Suffix",
        implicit: ["Implicit", "Corruption"],
        unique: "Unique",
        not_own: ["Rune", "Enchant"],
    },
    Labels {
        item_class: "아이템 종류: ",
        rarity: "아이템 희귀도: ",
        item_level: "아이템 레벨: ",
        quality: "퀄리티: ",
        corrupted: "타락",
        rarities: [("일반", Rarity::Normal), ("마법", Rarity::Magic), ("희귀", Rarity::Rare), ("고유", Rarity::Unique)],
        prefix: "접두어",
        suffix: "접미어",
        implicit: ["고정", "타락"],
        unique: "고유",
        not_own: ["룬", "인챈트"],
    },
];

const SEPARATOR: &str = "--------";
const IMPLICIT_MARK: &str = " (implicit)";
/// Lines that only carry a socketed rune's or an enchantment's effect: not the item's own modifiers.
const SOCKETED_MARKS: [&str; 2] = ["(rune)", "(enchant)"];

/// `{ Prefix Modifier "Healthy" (Tier: 6) — Life }`; Korean writes `(등급: 6)`.
static MOD_HEADER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\{ (?<kind>[^"(—{}]+?)(?: "[^"]*")?(?: \((?:Tier|등급): (?<tier>\d+)\))?(?: \((?:Rank|단계): \d+\))?(?: — .*)? \}$"#).unwrap()
});
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+").unwrap());

/// What a header line says about the modifier lines under it.
enum Group {
    Implicit,
    Explicit(Option<AffixKind>, Option<u8>),
    /// Rune and enchantment lines: not the item's own modifiers.
    Skip,
    /// A header this parser does not know. Its lines are kept as modifiers of unknown kind, and the
    /// free slots are then unknown.
    Unknown(Option<u8>),
}

fn header_group(labels: &Labels, line: &str) -> Group {
    let Some(caps) = MOD_HEADER.captures(line) else { return Group::Unknown(None) };
    let kind = &caps["kind"];
    let tier = caps.name("tier").and_then(|t| t.as_str().parse().ok());
    if kind.contains(labels.prefix) {
        Group::Explicit(Some(AffixKind::Prefix), tier)
    } else if kind.contains(labels.suffix) {
        Group::Explicit(Some(AffixKind::Suffix), tier)
    } else if labels.implicit.iter().any(|w| kind.contains(w)) {
        Group::Implicit
    } else if kind.contains(labels.unique) {
        Group::Explicit(None, tier)
    } else if labels.not_own.iter().any(|w| kind.contains(w)) {
        Group::Skip
    } else {
        Group::Unknown(tier)
    }
}

fn first_number<T: std::str::FromStr>(text: &str) -> Option<T> {
    NUMBER.find(text)?.as_str().parse().ok()
}

/// `Item Level: 52`, `Requires: Level 40`, `Armour: 100 (augmented)`: a property, not a modifier.
fn is_property(line: &str) -> bool {
    line.split_once(": ").is_some_and(|(key, _)| key.chars().count() <= 30 && !key.contains(|c: char| c.is_ascii_digit()))
}

/// Reminder text the game adds under some modifiers, in parentheses.
fn is_reminder(line: &str) -> bool {
    line.starts_with('(') && line.ends_with(')')
}

/// Returns `None` when the text is not an item copied from the game.
pub fn parse_item(text: &str) -> Option<ParsedItem> {
    let text = strip_bom(text).replace("\r\n", "\n");
    let mut sections = text.split(SEPARATOR).map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>());
    let header = sections.next()?;
    let labels = LANGS.iter().find(|l| header.first().is_some_and(|h| h.starts_with(l.item_class)))?;
    let item_class = header[0].strip_prefix(labels.item_class)?.to_string();
    let rarity_text = header.get(1)?.strip_prefix(labels.rarity)?;
    let rarity = labels.rarities.iter().find(|(word, _)| *word == rarity_text).map_or(Rarity::Other, |(_, r)| *r);
    let names = &header[2..];
    let base = names.last()?.to_string();
    let name = (names.len() >= 2).then(|| names[names.len() - 2].to_string());

    let mut item = ParsedItem {
        item_class,
        rarity,
        name,
        base,
        item_level: None,
        quality: None,
        corrupted: false,
        implicits: Vec::new(),
        explicits: Vec::new(),
        advanced: false,
        has_headers: false,
    };
    let mut explicit_section_seen = false;
    // Some(all understood) once a section with modifier headers is read.
    let mut headers: Option<bool> = None;
    for section in sections {
        if section.is_empty() {
            continue;
        }
        if section.iter().any(|l| l.starts_with('{')) {
            explicit_section_seen = true;
            let understood = read_advanced(labels, &section, &mut item);
            headers = Some(headers.unwrap_or(true) && understood);
            continue;
        }
        if section.iter().all(|l| *l == labels.corrupted || is_property(l)) {
            for line in &section {
                if *line == labels.corrupted {
                    item.corrupted = true;
                } else if let Some(v) = line.strip_prefix(labels.item_level) {
                    item.item_level = first_number(v);
                } else if let Some(v) = line.strip_prefix(labels.quality) {
                    item.quality = first_number(v);
                }
            }
            continue;
        }
        if section.iter().all(|l| l.ends_with(IMPLICIT_MARK)) {
            item.implicits.extend(section.iter().map(|l| l.trim_end_matches(IMPLICIT_MARK).to_string()));
            continue;
        }
        if section.iter().all(|l| SOCKETED_MARKS.iter().any(|m| l.ends_with(m))) {
            continue;
        }
        // The first plain section of modifiers; anything later is flavour text.
        if !explicit_section_seen {
            explicit_section_seen = true;
            item.explicits.extend(
                section.iter().filter(|l| !is_reminder(l)).map(|l| ModLine { text: l.to_string(), affix: None, tier: None }),
            );
        }
    }
    item.advanced = headers == Some(true);
    item.has_headers = headers.is_some();
    Some(item)
}

/// One section of an advanced copy: each `{ … }` header owns the lines under it (a hybrid modifier has several).
/// Returns false when a header was not understood.
fn read_advanced(labels: &Labels, section: &[&str], item: &mut ParsedItem) -> bool {
    let mut understood = true;
    let mut group: Option<Group> = None;
    let mut lines: Vec<&str> = Vec::new();
    let flush = |group: Option<Group>, lines: &mut Vec<&str>, item: &mut ParsedItem| {
        let text = lines.join("\n");
        lines.clear();
        match group {
            _ if text.is_empty() => {}
            Some(Group::Implicit) => item.implicits.push(text.trim_end_matches(IMPLICIT_MARK).to_string()),
            Some(Group::Explicit(affix, tier)) => item.explicits.push(ModLine { text, affix, tier }),
            Some(Group::Unknown(tier)) => item.explicits.push(ModLine { text, affix: None, tier }),
            Some(Group::Skip) | None => {}
        }
    };
    for line in section {
        if line.starts_with('{') {
            flush(group.take(), &mut lines, item);
            let g = header_group(labels, line);
            understood &= !matches!(g, Group::Unknown(_));
            group = Some(g);
        } else if *line == labels.corrupted {
            item.corrupted = true;
        } else if !is_reminder(line) {
            lines.push(line);
        }
    }
    flush(group, &mut lines, item);
    understood
}

/// Prefixes (and suffixes) a rarity holds (spec 6.6 #4): rare 3, magic 1, others none to add to.
pub fn max_per_side(rarity: Rarity) -> Option<u8> {
    match rarity {
        Rarity::Rare => Some(3),
        Rarity::Magic => Some(1),
        _ => None,
    }
}

/// Free room from each modifier's side; unknown when any side is.
pub fn count_slots(rarity: Rarity, sides: impl IntoIterator<Item = Option<AffixKind>>) -> OpenSlots {
    let Some(max) = max_per_side(rarity) else { return OpenSlots::default() };
    let mut used = [0u8; 2];
    for side in sides {
        match side {
            Some(AffixKind::Prefix) => used[0] += 1,
            Some(AffixKind::Suffix) => used[1] += 1,
            None => return OpenSlots::default(),
        }
    }
    let (prefix, suffix) = (max.saturating_sub(used[0]), max.saturating_sub(used[1]));
    OpenSlots { prefix: Some(prefix), suffix: Some(suffix), any: Some(prefix + suffix) }
}

/// Free room from the headers alone. Unknown without an understood advanced copy; `reading::read_item`
/// also counts plain copies whose sides the modifier data settles.
pub fn open_slots(item: &ParsedItem) -> OpenSlots {
    if !item.advanced {
        return OpenSlots::default();
    }
    count_slots(item.rarity, item.explicits.iter().map(|m| m.affix))
}
