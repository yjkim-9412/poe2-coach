//! What the 내 장비 tab shows (design 2026-12-20): each slot's instant verdict from the app's own item
//! judgement (`judge::app_eval`, no AI), the resistance table, what to change first, and the question an
//! "이 장비 AI 리뷰 받기" sends. The question carries the item, the build's wanted modifiers and the
//! resistances: never a character name, an account or the build code.

use crate::Lang;
use crate::gear::{item_resists, line_resists, Element, GearItem, ELEMENTAL, GearSlot, GearStore, ResistSource, Resists, SyncOutcome, SyncSource};
use crate::item::{AffixKind, OpenSlots, ParsedItem, Rarity};
use crate::judge::{app_eval, key_targets, particle, wanted_ranks, AppEval, Strong};
use crate::mods::ModData;
use crate::orbs::{applicable_orbs, OrbRule};
use crate::plan::{KeyKind, ResolvedPlan, SlotKind, SlotPlan};
use crate::progress::nearest_stage;
use crate::prompts::{item_eval_request_detailed, ItemEvalRequest};
use crate::reading::{read_item, ReadMod, Reading};
use serde::Serialize;
use std::collections::BTreeSet;

/// A resistance this far below its maximum is "△ 거의 찼어요"; further is "✕ 모자라요".
pub const ALMOST_GAP: i32 = 10;
/// "먼저 바꿀 곳" lists at most this many slots.
pub const PRIORITY_COUNT: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    /// A key item from the build file.
    Key,
    /// The build's top wanted modifiers are all there.
    Fit,
    /// Some are there, or the app could not read every line.
    Maybe,
    /// The build's first wish is missing.
    Poor,
    /// The offhand of a two-handed weapon.
    TwoHanded,
    Empty,
    /// No build chosen, or the build says nothing about this slot at this level.
    NoCriteria,
}

impl Verdict {
    pub fn label_ko(self) -> &'static str {
        self.label(Lang::Ko)
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Verdict::Key => lang.pick("★ 핵심 아이템", "★ Key Item"),
            Verdict::Fit => lang.pick("✓ 맞아요", "✓ Good Fit"),
            Verdict::Maybe => lang.pick("△ 쓸 만해요", "△ Usable"),
            Verdict::Poor => lang.pick("✕ 바꾸세요", "✕ Replace"),
            Verdict::TwoHanded => lang.pick("양손 무기", "Two-Handed"),
            Verdict::Empty => lang.pick("비어 있음", "Empty"),
            Verdict::NoCriteria => lang.pick("기준 없음", "No Criteria"),
        }
    }

    /// Lower is better; slots without a judgement come last.
    fn rank(self) -> u8 {
        match self {
            Verdict::Key => 0,
            Verdict::Fit => 1,
            Verdict::Maybe => 2,
            Verdict::Poor => 3,
            _ => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModRow {
    pub text: String,
    /// 기본 (implicit), 접두, 접미, 고유, 룬 (rune or enchantment), or "—" when unknown.
    pub side_ko: String,
    /// "4 / 최고 2", "? / 최고 2" when only the best tier is known, or "—".
    pub tier_ko: String,
    /// One of the build's wanted modifiers.
    pub wanted: bool,
}

/// Prefix and suffix room on a magic or rare item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub prefix_used: u8,
    pub prefix_max: u8,
    pub suffix_used: u8,
    pub suffix_max: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotView {
    pub slot: GearSlot,
    pub part_ko: String,
    pub item: Option<GearItem>,
    /// "마챠", "희귀 사파이어 반지", "비어 있음".
    pub name_ko: String,
    /// "아이템 레벨 43", "고유 긴 육척봉 · 빌드 파일의 핵심 아이템", "… · 이번 동기화에서 바뀜".
    pub meta_ko: String,
    pub verdict: Verdict,
    pub verdict_ko: String,
    pub reason_ko: String,
    /// The in-game toast's word on a changed item: "✕ 이전 것이 나아요", "✕ 생명력이 없어요", "✓ 맞아요".
    pub short_ko: String,
    pub mods: Vec<ModRow>,
    pub room: Option<Room>,
    /// Changed by the latest sync with changes.
    pub changed: bool,
    /// The item worn before the sync was the better one.
    pub better_before: bool,
    /// "동기화 전에 끼던 것 — …" for a changed slot.
    pub previous_ko: Option<String>,
    /// The build's wanted modifiers this item lacks: what to look for in a replacement.
    pub look_for_ko: Vec<String>,
    /// An item the AI can review.
    pub can_review: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mark {
    Enough,
    Almost,
    Short,
    /// The elemental resistance furthest from its maximum.
    Urgent,
    /// Chaos below its maximum: it can wait.
    Later,
}

impl Mark {
    pub fn label_ko(self) -> &'static str {
        self.label(Lang::Ko)
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Mark::Enough => lang.pick("✓ 충분해요", "✓ Capped"),
            Mark::Almost => lang.pick("△ 거의 찼어요", "△ Almost Capped"),
            Mark::Short => lang.pick("✕ 모자라요", "✕ Low"),
            Mark::Urgent => lang.pick("✕ 가장 급해요", "✕ Urgent"),
            Mark::Later => lang.pick("나중에 챙겨요", "Later"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResistRow {
    pub element: Element,
    pub label_ko: String,
    /// What counts: the value up to its maximum.
    pub shown: i32,
    pub total: i32,
    pub max: i32,
    /// "7% 모자라요", "다 찼어요 · 12% 넘침", "—".
    pub gap_ko: String,
    pub mark: Mark,
    pub mark_ko: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResistTable {
    pub source: ResistSource,
    pub source_ko: String,
    pub rows: Vec<ResistRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Priority {
    pub slot: GearSlot,
    pub part_ko: String,
    pub text_ko: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GearView {
    pub source: SyncSource,
    pub synced_at: i64,
    pub level: Option<u8>,
    /// The build stage the verdicts follow.
    pub stage_ko: Option<String>,
    pub slots: Vec<SlotView>,
    pub flasks: Vec<String>,
    pub charms: Vec<String>,
    pub resists: ResistTable,
    pub priorities: Vec<Priority>,
    /// "★ 빌드 핵심 아이템 2개 중 1개 착용 · 마챠". `None` without a build or key items.
    pub key_items_ko: Option<String>,
}

impl GearView {
    /// [fit, slots]: the slots judged "△ 쓸 만해요" or better, of the slots that can hold an item (the offhand of a
    /// two-handed weapon cannot).
    pub fn fit_count(&self) -> [usize; 2] {
        let slots = self.slots.iter().filter(|s| s.verdict != Verdict::TwoHanded);
        let fit = slots.clone().filter(|s| s.verdict.rank() <= Verdict::Maybe.rank()).count();
        [fit, slots.count()]
    }
}

/// An "이 장비 AI 리뷰 받기" question.
#[derive(Debug, Clone)]
pub struct GearAsk {
    pub request: ItemEvalRequest,
    /// `request.user` without the resistances and the old item, which change when other slots do: a saved
    /// answer is found by the question with this in place of `request.user`.
    pub plain_user: String,
    /// What the item evaluation keeps with an answer (history/items.jsonl), so the item tab lists it too.
    pub item: ParsedItem,
    pub mods: Vec<ReadMod>,
    pub open_slots: OpenSlots,
    pub app: AppEval,
    pub stage_ko: String,
    /// `GearItem::key`: a saved review of the same item under other rules is shown as "예전 기준".
    pub item_key: String,
}

/// The build's rules for a slot at a stage: the right ring's fall back to the left ring's and back.
fn slot_plan(plan: &ResolvedPlan, stage: usize, slot: GearSlot) -> Option<&SlotPlan> {
    let slots = &plan.stages[stage].slots;
    let find = |kind: SlotKind| slots.iter().find(|s| s.slot == kind);
    find(slot.kind()).or_else(|| match slot.kind() {
        SlotKind::Ring1 => find(SlotKind::Ring2),
        SlotKind::Ring2 => find(SlotKind::Ring1),
        _ => None,
    })
}

fn rarity_ko(r: Rarity) -> &'static str {
    match r {
        Rarity::Normal => tr!("일반", "Normal"),
        Rarity::Magic => tr!("마법", "Magic"),
        Rarity::Rare => tr!("희귀", "Rare"),
        Rarity::Unique => tr!("고유", "Unique"),
        Rarity::Other => "",
    }
}

/// "마챠" for a unique, "희귀 사파이어 반지" for the rest.
pub fn item_name_ko(item: &GearItem) -> String {
    match (&item.name, item.rarity) {
        (Some(name), Rarity::Unique) => name.clone(),
        (_, Rarity::Normal | Rarity::Other) => item.base.clone(),
        (_, r) => format!("{} {}", rarity_ko(r), item.base),
    }
}

fn joined(words: &[String]) -> String {
    words.join(", ")
}

/// What the app decided about one item.
struct Judged {
    verdict: Verdict,
    eval: Option<AppEval>,
    matched: Vec<String>,
    missing: Vec<String>,
    rows: Vec<ModRow>,
    room: Option<Room>,
}

/// One item read and judged by the item evaluation's rules: the tab's verdict and the AI question both start here.
struct Evaluated {
    parsed: ParsedItem,
    reading: Reading<'static>,
    orbs: Vec<&'static OrbRule>,
    app: AppEval,
    /// The build has a rule or a key item for this slot at this stage.
    has_criteria: bool,
}

fn evaluate(item: &GearItem, plan: Option<(&ResolvedPlan, usize)>, slot: GearSlot) -> Evaluated {
    let data = ModData::bundled();
    let parsed = item.to_parsed();
    let reading = read_item(data, &parsed);
    let rule = plan.and_then(|(p, stage)| slot_plan(p, stage, slot));
    let keys = plan.map(|(p, stage)| key_targets(p, slot.kind(), stage)).unwrap_or_default();
    let wanted = rule.map(|r| wanted_ranks(data, reading.pool.as_ref(), r)).unwrap_or_default();
    let orbs = applicable_orbs(&parsed, &reading.slots);
    let app = app_eval(&parsed, &reading, &wanted, &keys, &orbs);
    Evaluated { has_criteria: rule.is_some() || !keys.is_empty(), parsed, reading, orbs, app }
}

fn judge(item: &GearItem, plan: Option<(&ResolvedPlan, usize)>, slot: GearSlot) -> Judged {
    let Evaluated { reading, app, has_criteria, .. } = evaluate(item, plan, slot);
    let judged = has_criteria.then_some(app);

    let lines_wanted: BTreeSet<String> =
        judged.iter().flat_map(|e| e.key_numbers.iter().filter_map(|k| k.line.clone())).collect();
    let tier_ko = |tier: Option<u8>, best: Option<u8>| match (tier, best) {
        (Some(t), Some(b)) => tr_format!("{t} / 최고 {b}", "{t} / Best {b}"),
        (Some(t), None) => t.to_string(),
        // A PoB code does not say the tier the item rolled, only the data the best one.
        (None, Some(b)) => tr_format!("? / 최고 {b}", "? / Best {b}"),
        (None, None) => "—".to_string(),
    };
    let unique = item.rarity == Rarity::Unique;
    let mut rows: Vec<ModRow> = item
        .implicits
        .iter()
        .map(|t| ModRow { text: t.clone(), side_ko: tr!("기본", "Implicit").into(), tier_ko: tr!("고정", "Fixed").into(), wanted: false })
        .collect();
    rows.extend(reading.mods.iter().map(|m| ModRow {
        text: m.text.clone(),
        side_ko: if unique { tr!("고유", "Unique").into() } else { m.affix.map_or("—", |a| a.label(Lang::current())).into() },
        tier_ko: if unique { "—".into() } else { tier_ko(m.tier, m.best_tier) },
        wanted: lines_wanted.contains(&m.text),
    }));
    rows.extend(item.added.iter().map(|t| ModRow { text: t.clone(), side_ko: tr!("룬", "Rune").into(), tier_ko: "—".into(), wanted: false }));

    let used = |a: AffixKind| reading.mods.iter().filter(|m| m.affix == Some(a)).count() as u8;
    let room = match (item.rarity, reading.slots.prefix, reading.slots.suffix) {
        (Rarity::Magic | Rarity::Rare, Some(p), Some(s)) => {
            let (pu, su) = (used(AffixKind::Prefix), used(AffixKind::Suffix));
            Some(Room { prefix_used: pu, prefix_max: pu + p, suffix_used: su, suffix_max: su + s })
        }
        _ => None,
    };

    let Some(eval) = judged else {
        return Judged { verdict: Verdict::NoCriteria, eval: None, matched: Vec::new(), missing: Vec::new(), rows, room };
    };
    let matched: Vec<String> = eval.key_numbers.iter().filter(|k| k.line.is_some()).map(|k| k.label_ko.clone()).collect();
    let missing: Vec<String> = eval.key_numbers.iter().filter(|k| k.line.is_none()).map(|k| k.label_ko.clone()).collect();
    let first_found = eval.key_numbers.first().is_some_and(|k| k.line.is_some());
    let verdict = if matches!(eval.strong, Some(Strong::KeyItem { .. })) {
        Verdict::Key
    } else if eval.key_numbers.is_empty() {
        Verdict::NoCriteria
    } else if missing.is_empty() {
        Verdict::Fit
    } else if first_found || matched.len() >= 2 || reading.unknown_count() > 0 {
        Verdict::Maybe
    } else {
        Verdict::Poor
    };
    Judged { verdict, eval: Some(eval), matched, missing, rows, room }
}

/// Elements that are already at their maximum.
fn full_elements(resists: &Resists) -> Vec<Element> {
    ELEMENTAL.into_iter().filter(|&e| resists.get(e).total >= resists.get(e).max).collect()
}

fn reason(j: &Judged, item: &GearItem, resists: &Resists) -> String {
    let first_missing = j.eval.as_ref().and_then(|e| e.key_numbers.first()).filter(|k| k.line.is_none());
    let mut out = match (j.verdict, &j.eval) {
        (Verdict::Key, Some(e)) => e.line_ko.clone(),
        (Verdict::Fit, _) => match Lang::current() {
            Lang::Ko => format!("{}{} 붙어 있어요.", joined(&j.matched), particle(&joined(&j.matched), "이", "가")),
            Lang::En => format!("Has {}.", joined(&j.matched)),
        },
        // Nothing wanted, but lines the app could not read: it says so.
        (Verdict::Maybe, Some(e)) if j.matched.is_empty() => e.line_ko.clone(),
        _ if j.matched.is_empty() => {
            let all = joined(&j.missing);
            match Lang::current() {
                Lang::Ko => format!("빌드가 원하는 {all}{} 없어요.", particle(&all, "이", "가")),
                Lang::En => format!("Missing wanted mods: {}.", all),
            }
        }
        _ if first_missing.is_some() => {
            let first = &first_missing.expect("checked").label_ko;
            match Lang::current() {
                Lang::Ko => format!("빌드 1순위인 {first}{} 없어요.", particle(first, "이", "가")),
                Lang::En => format!("Missing top-priority mod: {}.", first),
            }
        }
        _ => {
            let (have, lack) = (joined(&j.matched), joined(&j.missing));
            match Lang::current() {
                Lang::Ko => format!("{have}{} 있지만 {lack}{} 없어요.", particle(&have, "은", "는"), particle(&lack, "이", "가")),
                Lang::En => format!("Has {}, but missing {}.", have, lack),
            }
        }
    };
    // A changed-for-the-worse item: say which of its resistances do nothing.
    if matches!(j.verdict, Verdict::Maybe | Verdict::Poor) {
        let full = full_elements(resists);
        let wasted: BTreeSet<Element> =
            item_resists(item).into_iter().map(|(e, _)| e).filter(|e| full.contains(e)).collect();
        if !wasted.is_empty() {
            let names: Vec<String> = wasted.iter().map(|e| tr_format!("{} 저항", "{} Resistance", e.label(Lang::current()))).collect();
            let names = joined(&names);
            out.push_str(&match Lang::current() {
                Lang::Ko => format!(" {names}{} 이미 다 찼어요.", particle(&names, "은", "는")),
                Lang::En => format!(" {} already capped.", names),
            });
        }
    }
    out
}

/// The elemental resistance furthest below its maximum, when one is more than `ALMOST_GAP` short.
fn most_urgent(resists: &Resists) -> Option<Element> {
    ELEMENTAL
        .into_iter()
        .map(|e| (e, resists.get(e).max - resists.get(e).total))
        .filter(|&(_, gap)| gap > ALMOST_GAP)
        .max_by_key(|&(e, gap)| (gap, std::cmp::Reverse(e as u8)))
        .map(|(e, _)| e)
}

pub fn resist_table(resists: &Resists) -> ResistTable {
    let urgent = most_urgent(resists);
    let rows = Element::ALL
        .into_iter()
        .map(|e| {
            let r = resists.get(e);
            let gap = r.max - r.total;
            let mark = if gap <= 0 {
                Mark::Enough
            } else if e == Element::Chaos {
                Mark::Later
            } else if urgent == Some(e) {
                Mark::Urgent
            } else if gap > ALMOST_GAP {
                Mark::Short
            } else {
                Mark::Almost
            };
            let gap_ko = match mark {
                Mark::Enough if gap < 0 => tr_format!("다 찼어요 · {}% 넘침", "Capped · +{}% over", -gap),
                Mark::Enough => tr!("다 찼어요", "Capped").to_string(),
                Mark::Later => "—".to_string(),
                _ => tr_format!("{gap}% 모자라요", "{gap}% short"),
            };
            ResistRow {
                element: e,
                label_ko: e.label(Lang::current()).to_string(),
                shown: r.total.min(r.max),
                total: r.total,
                max: r.max,
                gap_ko,
                mark,
                mark_ko: mark.label(Lang::current()).to_string(),
            }
        })
        .collect();
    let source_ko = match resists.source {
        ResistSource::Pob => tr!("PoB 계산값 · 패시브·젬 포함", "PoB Calculated · Includes passives & gems"),
        ResistSource::GearOnly => tr!("장비만 · 패시브 빠짐", "Gear Only · Passives excluded"),
    };
    ResistTable { source: resists.source, source_ko: source_ko.to_string(), rows }
}

/// What "동기화 전에 끼던 것 — " is followed by on the screen, and whether the most urgent resistance went
/// down with the swap.
fn previous_ko(before: Option<&GearItem>, now: Option<&GearItem>, urgent: Option<Element>) -> (String, bool) {
    let Some(old) = before else { return (tr!("비어 있었어요.", "Was empty.").to_string(), false) };
    let kept: BTreeSet<&str> = now.map(|n| n.all_lines().collect()).unwrap_or_default();
    let lost: Vec<&str> = old.all_lines().filter(|l| !kept.contains(l)).collect();
    let name = item_name_ko(old);
    if lost.is_empty() {
        return (tr_format!("{name}. 빠진 옵션은 없어요.", "{name}. No modifiers lost."), false);
    }
    let lost_urgent = urgent.filter(|&u| lost.iter().any(|l| line_resists(l).iter().any(|&(e, _)| e == u)));
    let tail = match (lost_urgent, lost.len()) {
        (Some(e), _) => tr_format!("가장 모자란 {} 저항이 더 떨어졌어요.", "Your most needed {} Resistance dropped further.", e.label(Lang::current())),
        (None, 1) => tr!("이 옵션이 빠졌어요.", "Lost this modifier.").to_string(),
        (None, 2) => tr!("이 둘이 빠졌어요.", "Lost 2 modifiers.").to_string(),
        (None, 3) => tr!("이 셋이 빠졌어요.", "Lost 3 modifiers.").to_string(),
        (None, n) => tr_format!("이 {n}개가 빠졌어요.", "Lost {n} modifiers."),
    };
    (format!("{name} ({}). {tail}", lost.join(", ")), lost_urgent.is_some())
}

/// The slots the latest sync changed, unless a later sync found nothing new.
fn changed_slots(store: &GearStore) -> BTreeSet<GearSlot> {
    match store.last.as_ref().map(|l| &l.outcome) {
        Some(SyncOutcome::First | SyncOutcome::Unchanged) => BTreeSet::new(),
        _ => store.before.keys().copied().collect(),
    }
}

fn key_items_ko(plan: &ResolvedPlan, items: &[&GearItem]) -> Option<String> {
    if plan.key_items.is_empty() {
        return None;
    }
    let worn: Vec<&str> = plan
        .key_items
        .iter()
        .filter(|k| {
            items.iter().any(|i| match k.item.kind {
                KeyKind::Unique => i.rarity == Rarity::Unique && i.name.as_ref().is_some_and(|name| name == &k.name_ko || name == &k.item.item_ref),
                KeyKind::Base => i.rarity != Rarity::Unique && (i.base == k.name_ko || i.base == k.item.item_ref),
            })
        })
        .map(|k| Lang::current().pick(&k.name_ko, &k.item.item_ref).as_str())
        .collect();
    let mut out = tr_format!("★ 빌드 핵심 아이템 {}개 중 {}개 착용", "★ Wearing {1} of {0} build key items", plan.key_items.len(), worn.len());
    if !worn.is_empty() {
        out.push_str(&format!(" · {}", worn.join(", ")));
    }
    Some(out)
}

/// The 내 장비 tab. `None` before the first sync.
pub fn gear_view(store: &GearStore, plan: Option<&ResolvedPlan>) -> Option<GearView> {
    let localized = store.localized(Lang::current());
    let store = &localized;
    let snap = store.current.as_ref()?;
    let resists = snap.resists();
    let urgent = most_urgent(&resists);
    let stage = plan.and_then(|p| Some((p, nearest_stage(p, snap.level.unwrap_or(1))?)));
    let changed = changed_slots(store);
    let weapon = snap.items.get(&GearSlot::Weapon);

    let mut slots = Vec::new();
    for slot in GearSlot::ALL {
        let item = snap.items.get(&slot);
        let part = slot.label(Lang::current());
        let is_changed = changed.contains(&slot);
        let old = store.before.get(&slot).and_then(Option::as_ref).filter(|_| is_changed);
        let (previous, lost_urgent) = if is_changed {
            let (text, lost) = previous_ko(old, item, urgent);
            (Some(text), lost)
        } else {
            (None, false)
        };
        let mut view = SlotView {
            slot,
            part_ko: part.into(),
            item: item.cloned(),
            name_ko: item.map_or_else(|| tr!("비어 있음", "Empty").to_string(), item_name_ko),
            meta_ko: String::new(),
            verdict: Verdict::Empty,
            verdict_ko: String::new(),
            reason_ko: String::new(),
            short_ko: String::new(),
            mods: Vec::new(),
            room: None,
            changed: is_changed,
            better_before: false,
            previous_ko: previous,
            look_for_ko: Vec::new(),
            can_review: false,
        };
        match item {
            None if slot == GearSlot::Offhand && weapon.is_some_and(|w| w.two_handed) => {
                let w = weapon.map(item_name_ko).unwrap_or_default();
                view.verdict = Verdict::TwoHanded;
                view.meta_ko = tr!("양손 무기라 보조 손이 비어요", "Off-hand unused with a two-handed weapon").into();
                view.reason_ko = match Lang::current() {
                    Lang::Ko => format!("{w}{} 양손 무기라 보조 손에는 아무것도 끼지 않아요.", particle(&w, "은", "는")),
                    Lang::En => format!("{} is two-handed, so the off-hand slot stays empty.", w),
                };
            }
            None => {
                view.meta_ko = tr!("끼고 있는 장비가 없어요", "No item equipped").into();
                view.reason_ko = match Lang::current() {
                    Lang::Ko => format!("{part}{} 비어 있어요.", particle(part, "이", "가")),
                    Lang::En => format!("{} slot is empty.", part),
                };
            }
            Some(item) => {
                let j = judge(item, stage, slot);
                view.reason_ko = match (stage, j.verdict) {
                    (None, _) => tr!("빌드를 고르면 이 장비를 판단해요.", "Select a build to evaluate this item.").to_string(),
                    (Some(_), Verdict::NoCriteria) => tr_format!("빌드 파일에 이 단계의 {part} 기준이 없어요.", "The build plan has no criteria for {part} at this stage."),
                    _ => reason(&j, item, &resists),
                };
                let mut meta = Vec::new();
                if item.rarity == Rarity::Unique {
                    meta.push(tr_format!("고유 {}", "Unique {}", item.base));
                }
                if let Some(l) = item.item_level {
                    meta.push(tr_format!("아이템 레벨 {l}", "iLv. {l}"));
                }
                if j.verdict == Verdict::Key {
                    meta.push(tr!("빌드 파일의 핵심 아이템", "Build Key Item").into());
                }
                if is_changed {
                    meta.push(tr!("이번 동기화에서 바뀜", "Changed in last sync").into());
                }
                view.meta_ko = meta.join(" · ");
                view.verdict = j.verdict;
                view.mods = j.rows;
                view.room = j.room;
                view.look_for_ko = j.missing;
                view.can_review = stage.is_some();
            }
        }
        let before_rank = old.map(|o| judge(o, stage, slot).verdict.rank());
        view.better_before = lost_urgent || before_rank.is_some_and(|r| r < view.verdict.rank());
        view.verdict_ko = view.verdict.label(Lang::current()).into();
        view.short_ko = match (view.better_before, view.verdict, view.look_for_ko.first()) {
            (true, _, _) => tr!("✕ 이전 것이 나아요", "✕ Previous was better").to_string(),
            (false, Verdict::Poor, Some(first)) => match Lang::current() {
                Lang::Ko => format!("✕ {first}{} 없어요", particle(first, "이", "가")),
                Lang::En => format!("✕ Missing {}", first),
            },
            _ => view.verdict_ko.clone(),
        };
        slots.push(view);
    }

    let mut candidates: Vec<&SlotView> =
        slots.iter().filter(|v| matches!(v.verdict, Verdict::Poor | Verdict::Maybe | Verdict::Empty)).collect();
    // Poor first, then maybe, then empty; changed slots first within each.
    candidates.sort_by_key(|v| {
        let order = match v.verdict {
            Verdict::Poor => 0,
            Verdict::Maybe => 1,
            _ => 2,
        };
        (order, !v.changed, v.slot)
    });
    let priorities = candidates
        .into_iter()
        .take(PRIORITY_COUNT)
        .map(|v| {
            let part = &v.part_ko;
            let open_suffix = v.room.map_or(0, |r| r.suffix_max - r.suffix_used);
            let text_ko = match (v.verdict, urgent) {
                _ if v.better_before => match Lang::current() {
                    Lang::Ko => format!("{} 동기화 전 {part}{} 더 나았어요.", v.reason_ko, particle(part, "이", "가")),
                    Lang::En => format!("{} Previous {} was better.", v.reason_ko, part),
                },
                (Verdict::Maybe, Some(e)) if open_suffix > 0 => {
                    tr_count!(open_suffix, "접미 {open_suffix}자리가 비어 있어 {} 저항을 노려 볼 만해요.", "{open_suffix} open suffix — good spot to craft {} Resistance.", "{open_suffix} open suffixes — good spot to craft {} Resistance.", e.label(Lang::current()))
                }
                _ => v.reason_ko.clone(),
            };
            Priority { slot: v.slot, part_ko: part.clone(), text_ko }
        })
        .collect();

    let worn: Vec<&GearItem> = snap.items.values().collect();
    Some(GearView {
        source: snap.source,
        synced_at: snap.synced_at,
        level: snap.level,
        stage_ko: stage.map(|(p, s)| p.stages[s].title_ko.clone()),
        slots,
        flasks: snap.flasks.clone(),
        charms: snap.charms.clone(),
        resists: resist_table(&resists),
        priorities,
        key_items_ko: plan.and_then(|p| key_items_ko(p, &worn)),
    })
}

/// ③ Where an evaluated item goes: the slot already holding it, else an empty one, else the one whose
/// item fits the build worst (a ring replaces the worse ring). `None` for an item no slot takes.
pub fn place(store: &GearStore, plan: Option<&ResolvedPlan>, item: &GearItem) -> Option<GearSlot> {
    let places = GearSlot::for_item(item);
    let snap = store.current.as_ref();
    let worn = |s: GearSlot| snap.and_then(|c| c.items.get(&s));
    let key = item.key();
    let same = places.iter().copied().find(|&s| worn(s).is_some_and(|w| w.key() == key));
    let empty = || places.iter().copied().find(|&s| worn(s).is_none());
    let worst = || {
        let stage = snap.and_then(|c| plan.and_then(|p| Some((p, nearest_stage(p, c.level.unwrap_or(1))?))));
        places.iter().copied().max_by_key(|&s| worn(s).map_or(0, |w| judge(w, stage, s).verdict.rank()))
    };
    same.or_else(empty).or_else(worst)
}

/// "지금 저항: 화염 68%, 냉기 41%, 번개 87%(최대 75%), 카오스 0%".
fn resist_line(resists: &Resists) -> String {
    let parts: Vec<String> = Element::ALL
        .into_iter()
        .map(|e| {
            let r = resists.get(e);
            let cap = if r.max != crate::gear::RESIST_CAP || r.total > r.max { tr_format!("(최대 {}%)", "(cap {}%)", r.max) } else { String::new() };
            format!("{} {}%{cap}", e.label(Lang::current()), r.total)
        })
        .collect();
    let source = match resists.source {
        ResistSource::Pob => "",
        ResistSource::GearOnly => tr!(" (장비 옵션만 더한 값, 패시브 빠짐)", " (summed from gear only, excluding passives)"),
    };
    tr_format!("지금 저항: {}{source}", "Current resistances: {}{source}", parts.join(", "))
}

/// The "이 장비 AI 리뷰 받기" question for a slot: the item evaluation's detailed question, with the
/// resistances and, for a swapped slot, the old item's lines. `None` for an empty slot or a level the
/// build has no stage for.
pub fn review_request(store: &GearStore, plan: &ResolvedPlan, slot: GearSlot) -> Option<GearAsk> {
    let snap = store.current.as_ref()?;
    let item = &snap.items.get(&slot)?.localized(Lang::current());
    let stage = nearest_stage(plan, snap.level.unwrap_or(1))?;
    let Evaluated { parsed, reading, orbs, app, .. } = evaluate(item, Some((plan, stage)), slot);
    let mut request = item_eval_request_detailed(plan, stage, &parsed, &reading, &app, &orbs);

    let part = slot.label(Lang::current());
    let mut gear = tr_format!("장비 부위: {part}\n{}\n", "Gear Slot: {part}\n{}\n", resist_line(&snap.resists()));
    if changed_slots(store).contains(&slot) {
        match store.before.get(&slot).and_then(Option::as_ref) {
            Some(old) => gear.push_str(&tr_format!("동기화 전에 끼던 {part} 옵션: {}\n", "Previous {part} mods before sync: {}\n", old.localized(Lang::current()).all_lines().collect::<Vec<_>>().join(", "))),
            None => gear.push_str(&match Lang::current() {
                Lang::Ko => format!("동기화 전에는 {part}{} 비어 있었다.\n", particle(part, "이", "가")),
                Lang::En => format!("The {} slot was empty before sync.\n", part),
            }),
        }
    }
    let plain_user = std::mem::take(&mut request.user);
    request.user = format!("{gear}\n{plain_user}");
    Some(GearAsk {
        request,
        plain_user,
        item_key: item.key(),
        open_slots: reading.slots,
        mods: reading.mods,
        app,
        stage_ko: plan.stages[stage].title_ko.clone(),
        item: parsed,
    })
}
