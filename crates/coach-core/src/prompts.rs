//! What the app asks Claude (spec 6.8). Only plan, stage and item go out: never a character name.

use crate::item::{AffixKind, OpenSlots, ParsedItem, Rarity};
use crate::orbs::{slots_for_item_class, OrbRule};
use crate::plan::{ResolvedPlan, ResolvedStage, SlotPlan};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    Low,
    Medium,
}

/// The fixed rules of spec 6.8, for item evaluation and death advice (the chat has its own).
pub const SYSTEM_RULES_KO: &str = "- 받은 정보만 근거로 한다.
- 옵션이나 오브 효과를 지어내지 않는다.
- 오브는 받은 목록에서만 고른다.
- 한국어로, 짧게 답한다.";

/// What `orb` holds when no listed orb is worth using.
pub const NO_ORB: &str = "없음";

const COACH_ROLE: &str = "너는 Path of Exile 2 한국 서버(카카오) 플레이어가 고른 공략 빌드를 따라가도록 돕는 코치야.";

fn system_prompt(task: &str) -> String {
    format!("{COACH_ROLE}\n\n규칙:\n{SYSTEM_RULES_KO}\n\n{task}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemEvalRequest {
    pub system: String,
    pub build_context: String,
    pub user: String,
    pub allowed_orbs: Vec<String>,
    pub effort: Effort,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRequest {
    pub system: String,
    pub build_context: String,
    pub user: String,
    pub effort: Effort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    Fit,
    Maybe,
    Poor,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ModReason {
    pub mod_text: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ItemVerdict {
    pub verdict: Fit,
    pub good_mods: Vec<ModReason>,
    pub weak_mods: Vec<String>,
    pub orb: String,
    pub orb_reason: String,
    pub summary: String,
}

/// The stage's rules for the slots this item can go in. Empty when the plan says nothing about them.
pub fn slot_criteria<'a>(stage: &'a ResolvedStage, item: &ParsedItem) -> Vec<&'a SlotPlan> {
    let kinds = slots_for_item_class(&item.item_class);
    stage.slots.iter().filter(|s| kinds.contains(&s.slot)).collect()
}

fn joined(items: &[String]) -> String {
    items.join(", ")
}

fn slot_lines(slots: &[&SlotPlan]) -> String {
    let mut out = String::new();
    for s in slots {
        let mut parts = vec![format!("- {}", s.slot.label_ko())];
        if !s.base_types_ko.is_empty() {
            parts.push(format!("베이스: {}", joined(&s.base_types_ko)));
        }
        if !s.wanted_mods_ko.is_empty() {
            parts.push(format!("원하는 옵션(앞일수록 중요): {}", joined(&s.wanted_mods_ko)));
        }
        if !s.avoid_ko.is_empty() {
            parts.push(format!("피할 것: {}", joined(&s.avoid_ko)));
        }
        if let Some(note) = &s.note_ko {
            parts.push(format!("메모: {note}"));
        }
        out.push_str(&parts.join(" / "));
        out.push('\n');
    }
    out
}

/// The build summary and the current stage. It goes right after the system prompt, so a later
/// request for the same stage can read it from the prompt cache.
fn build_context(plan: &ResolvedPlan, stage: usize) -> String {
    let p = &plan.plan;
    let s = &plan.stages[stage];
    let mut out = format!(
        "목표 빌드: {}\n전직: {}\n요약: {}\n지금 단계: {} (레벨 {}–{})\n",
        p.name, p.ascendancy, p.summary_ko, s.title_ko, s.levels[0], s.levels[1]
    );
    if !s.skills.is_empty() {
        out.push_str("젬:\n");
        for k in &s.skills {
            let name = k.name_ko.as_deref().unwrap_or(&k.name_en);
            let supports: Vec<_> = k.supports.iter().map(|x| x.name_en.as_str()).collect();
            out.push_str(&format!("- {}레벨부터 {name}", k.from_level));
            if !supports.is_empty() {
                out.push_str(&format!(" (보조: {})", supports.join(", ")));
            }
            out.push('\n');
        }
    }
    if !s.slots.is_empty() {
        out.push_str("장비 기준:\n");
        out.push_str(&slot_lines(&s.slots.iter().collect::<Vec<_>>()));
    }
    if !s.tips_ko.is_empty() {
        out.push_str(&format!("팁: {}\n", s.tips_ko.join(" ")));
    }
    out
}

fn rarity_ko(r: Rarity) -> &'static str {
    match r {
        Rarity::Normal => "일반",
        Rarity::Magic => "마법",
        Rarity::Rare => "희귀",
        Rarity::Unique => "고유",
        Rarity::Other => "기타",
    }
}

fn item_text(item: &ParsedItem, slots: &OpenSlots) -> String {
    let mut out = format!("아이템 종류: {} ({})\n", item.item_class, rarity_ko(item.rarity));
    if let Some(name) = &item.name {
        out.push_str(&format!("이름: {name}\n"));
    }
    out.push_str(&format!("베이스: {}\n", item.base));
    if let Some(l) = item.item_level {
        out.push_str(&format!("아이템 레벨: {l}\n"));
    }
    if let Some(q) = item.quality {
        out.push_str(&format!("퀄리티: {q}%\n"));
    }
    for i in &item.implicits {
        out.push_str(&format!("고정 속성: {}\n", i.replace('\n', " / ")));
    }
    out.push_str("속성:\n");
    for m in &item.explicits {
        let mut tag = Vec::new();
        match m.affix {
            Some(AffixKind::Prefix) => tag.push("접두".to_string()),
            Some(AffixKind::Suffix) => tag.push("접미".to_string()),
            None => {}
        }
        if let Some(t) = m.tier {
            tag.push(format!("등급 {t}"));
        }
        let tag = if tag.is_empty() { String::new() } else { format!("[{}] ", tag.join(", ")) };
        out.push_str(&format!("- {tag}{}\n", m.text.replace('\n', " / ")));
    }
    match (slots.prefix, slots.suffix) {
        (Some(p), Some(s)) => out.push_str(&format!("남은 자리: 접두 {p}자리, 접미 {s}자리\n")),
        _ if item.advanced => {}
        _ => out.push_str("남은 자리: 확인 불가(고급 복사 Ctrl+Alt+C가 아니에요)\n"),
    }
    out
}

const ITEM_TASK: &str = "할 일: 받은 아이템이 지금 단계 빌드의 이 칸 기준에 맞는지 평가해.
- verdict: fit(맞음), maybe(애매), poor(안 맞음)
- good_mods: 기준에 맞는 속성과 그 이유
- weak_mods: 기준에 없거나 약한 속성
- orb: 받은 오브 목록의 이름을 그대로 쓰거나, 쓸 만한 오브가 없으면 \"없음\"
- orb_reason: 그 오브를 고른 이유
- summary: 한 줄 요약";

/// Item evaluation (spec 6.6 #5). `stage` must be an index into `plan.stages`.
pub fn item_eval_request(
    plan: &ResolvedPlan,
    stage: usize,
    item: &ParsedItem,
    slots: &OpenSlots,
    orbs: &[&OrbRule],
) -> ItemEvalRequest {
    let criteria = slot_criteria(&plan.stages[stage], item);
    let mut user = format!("{}\n이 칸의 지금 단계 기준:\n{}", item_text(item, slots), slot_lines(&criteria));
    user.push_str(&format!("\n쓸 수 있는 오브(이 중에서만 고르거나 \"{NO_ORB}\"):\n"));
    if orbs.is_empty() {
        user.push_str("- 없음\n");
    }
    for o in orbs {
        user.push_str(&format!("- {}: {} 위험: {}\n", o.name_ko, o.effect_ko, o.risk_ko));
    }
    ItemEvalRequest {
        system: system_prompt(ITEM_TASK),
        build_context: build_context(plan, stage),
        user,
        allowed_orbs: orbs.iter().map(|o| o.name_ko.clone()).collect(),
        effort: Effort::Medium,
    }
}

/// An orb that was not on the list becomes "없음" (spec 6.6 #6).
pub fn sanitize_verdict(mut v: ItemVerdict, allowed: &[String]) -> ItemVerdict {
    if v.orb != NO_ORB && !allowed.contains(&v.orb) {
        v.orb = NO_ORB.to_string();
        v.orb_reason.clear();
    }
    v
}

const DEATH_TASK: &str = "할 일: 같은 지역에서 계속 쓰러지는 플레이어에게 지금 단계 빌드 기준으로 점검할 것을 1~2문장으로 알려 줘.";

/// Advice for the repeated-death card (spec 6.5). `stage` must be an index into `plan.stages`.
pub fn death_advice_request(plan: &ResolvedPlan, stage: usize, area_id: &str, count: u32) -> TextRequest {
    TextRequest {
        system: system_prompt(DEATH_TASK),
        build_context: build_context(plan, stage),
        user: format!("지역 {area_id}에서 {count}번째로 쓰러졌어요. 무엇을 점검하면 좋을까요?"),
        effort: Effort::Low,
    }
}
