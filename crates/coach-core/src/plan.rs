//! Build plan files written by research agents (spec 6.2): loading, checking, resolving names to game ids.

use crate::gamedata::{Gem, GameData, PassiveNode};
use crate::pob::PobBuild;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;

pub const FORMAT: &str = "poe2-coach/build-plan@1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildPlan {
    pub format: String,
    pub name: String,
    pub researched_by: String,
    pub sources: Vec<String>,
    pub patch: String,
    pub ascendancy: String,
    pub summary_ko: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pob_code: Option<String>,
    pub stages: Vec<StagePlan>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StagePlan {
    pub title_ko: String,
    pub levels: [u8; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pob_tree: Option<String>,
    pub passives: Vec<PassiveTarget>,
    #[serde(default)]
    pub skills: Vec<SkillPlan>,
    pub slots: Vec<SlotPlan>,
    #[serde(default)]
    pub tips_ko: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassiveTarget {
    pub node: String,
    #[serde(default)]
    pub name_ko: Option<String>,
    #[serde(default)]
    pub note_ko: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillPlan {
    pub gem: String,
    #[serde(default)]
    pub supports: Vec<String>,
    #[serde(default)]
    pub from_level: Option<u8>,
    #[serde(default)]
    pub name_ko: Option<String>,
    #[serde(default)]
    pub note_ko: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotPlan {
    pub slot: SlotKind,
    #[serde(default)]
    pub base_types_ko: Vec<String>,
    pub wanted_mods_ko: Vec<String>,
    #[serde(default)]
    pub avoid_ko: Vec<String>,
    #[serde(default)]
    pub note_ko: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SlotKind {
    Weapon,
    Offhand,
    Helmet,
    Body,
    Gloves,
    Boots,
    Belt,
    Amulet,
    Ring1,
    Ring2,
}

impl SlotKind {
    /// GGG `Inventories` table id (same as PoB2 `Data/InventorySlots.lua`).
    pub fn inventory_id(self) -> &'static str {
        match self {
            SlotKind::Weapon => "Weapon1",
            SlotKind::Offhand => "Offhand1",
            SlotKind::Helmet => "Helm1",
            SlotKind::Body => "BodyArmour1",
            SlotKind::Gloves => "Gloves1",
            SlotKind::Boots => "Boots1",
            SlotKind::Belt => "Belt1",
            SlotKind::Amulet => "Amulet1",
            SlotKind::Ring1 => "Ring1",
            SlotKind::Ring2 => "Ring2",
        }
    }

    pub fn label_ko(self) -> &'static str {
        match self {
            SlotKind::Weapon => "무기",
            SlotKind::Offhand => "보조 무기",
            SlotKind::Helmet => "투구",
            SlotKind::Body => "갑옷",
            SlotKind::Gloves => "장갑",
            SlotKind::Boots => "신발",
            SlotKind::Belt => "허리띠",
            SlotKind::Amulet => "목걸이",
            SlotKind::Ring1 => "반지 1",
            SlotKind::Ring2 => "반지 2",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedPlan {
    pub plan: BuildPlan,
    pub ascendancy_id: String,
    pub stages: Vec<ResolvedStage>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedStage {
    pub title_ko: String,
    pub levels: [u8; 2],
    pub targets: Vec<ResolvedTarget>,
    /// Every node of the stage's `pob_tree`, empty without one.
    pub tree_nodes: Vec<String>,
    pub skills: Vec<ResolvedSkill>,
    pub slots: Vec<SlotPlan>,
    pub tips_ko: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedTarget {
    pub node_id: String,
    pub name_en: String,
    pub name_ko: Option<String>,
    pub note_ko: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSkill {
    pub game_id: String,
    pub name_en: String,
    pub name_ko: Option<String>,
    pub from_level: u8,
    pub supports: Vec<ResolvedSupport>,
    pub note_ko: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSupport {
    pub game_id: String,
    pub name_en: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub path: String,
    pub message_ko: String,
    pub candidates: Vec<String>,
}

impl Issue {
    pub fn new(path: impl Into<String>, message_ko: impl Into<String>) -> Self {
        Issue { path: path.into(), message_ko: message_ko.into(), candidates: Vec::new() }
    }

    fn with_candidates(mut self, candidates: Vec<String>) -> Self {
        self.candidates = candidates;
        self
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at = if self.path.is_empty() { "파일" } else { &self.path };
        write!(f, "- {at}: {}", self.message_ko)?;
        if !self.candidates.is_empty() {
            write!(f, "\n  후보: {}", self.candidates.join(", "))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

/// Korean text for people and agents. Starts with "문제 없음" when there are no errors.
impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.errors.is_empty() {
            writeln!(f, "문제 없음")?;
        } else {
            writeln!(f, "오류 {}개 (고쳐야 게임 가이드를 만들 수 있어요)", self.errors.len())?;
            for e in &self.errors {
                writeln!(f, "{e}")?;
            }
        }
        if !self.warnings.is_empty() {
            writeln!(f, "경고 {}개", self.warnings.len())?;
            for w in &self.warnings {
                writeln!(f, "{w}")?;
            }
        }
        Ok(())
    }
}

const FIND_HINT: &str = "`poe2-coach-cli find <이름>`으로 찾을 수 있어요.";
const NO_NAME_KO: &str = "name_ko가 없어서 화면에 영어 이름이 보여요.";

/// Reads a plan file's text. Accepts a UTF-8 BOM. Syntax errors carry line and column.
pub fn load_plan(text: &str) -> Result<BuildPlan, Issue> {
    serde_json::from_str(crate::strip_bom(text)).map_err(|e| {
        Issue::new("", format!("파일을 읽지 못했어요: {}번째 줄 {}번째 칸 — {}", e.line(), e.column(), e))
    })
}

/// Loads and checks a plan file's text. A file that does not parse becomes the report's only error.
pub fn check(text: &str, data: &GameData) -> (Option<ResolvedPlan>, Report) {
    match load_plan(text) {
        Ok(plan) => validate(&plan, data),
        Err(issue) => (None, Report { errors: vec![issue], warnings: Vec::new() }),
    }
}

/// Checks a plan (spec 6.2.3) and resolves it. Returns `Some` only when there are no errors.
pub fn validate(plan: &BuildPlan, data: &GameData) -> (Option<ResolvedPlan>, Report) {
    let asc = data.ascendancy(&plan.ascendancy).map(|a| a.id.as_str());
    let mut c = Checker { data, asc, rep: Report::default(), first_level: HashMap::new() };
    let pob_code = plan.pob_code.as_deref().map(str::trim).filter(|s| !s.is_empty());
    c.check_header(plan, pob_code.is_some());
    let pob = pob_code.and_then(|code| c.decode_pob(code, &plan.ascendancy));
    if plan.stages.is_empty() {
        c.err("stages", "단계가 하나 이상 있어야 해요.");
    }

    let mut prev_end = None;
    let stages: Vec<ResolvedStage> = plan
        .stages
        .iter()
        .enumerate()
        .map(|(si, stage)| {
            let sp = format!("stages[{si}]");
            c.check_levels(&sp, stage.levels, &mut prev_end);
            let tree_nodes = c.resolve_tree(&sp, stage.pob_tree.as_deref(), pob_code.is_some(), pob.as_ref());
            let targets = c.resolve_targets(&sp, &stage.passives);
            let skills = c.resolve_skills(&sp, stage);
            c.check_slots(&sp, &stage.slots);
            ResolvedStage {
                title_ko: stage.title_ko.clone(),
                levels: stage.levels,
                targets,
                tree_nodes,
                skills,
                slots: stage.slots.clone(),
                tips_ko: stage.tips_ko.clone(),
            }
        })
        .collect();

    match c.asc {
        Some(asc) if c.rep.errors.is_empty() => {
            (Some(ResolvedPlan { plan: plan.clone(), ascendancy_id: asc.to_string(), stages }), c.rep)
        }
        _ => (None, c.rep),
    }
}

fn has_hangul(s: &str) -> bool {
    s.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c) || ('\u{3131}'..='\u{318E}').contains(&c))
}

fn not_found(path: &str, what: &str, text: &str) -> Issue {
    let msg = if has_hangul(text) {
        format!("한국어 이름으로는 {what}을(를) 찾을 수 없어요. 영어 이름이나 ID를 쓰세요. {FIND_HINT}")
    } else {
        format!("'{text}' {what}이(가) 없어요. 영어 이름이나 ID를 확인하세요. {FIND_HINT}")
    };
    Issue::new(path, msg)
}

/// Collects every problem in one pass (it never stops at the first error).
struct Checker<'a> {
    data: &'a GameData,
    /// The plan's ascendancy id; `None` when it is unknown (already reported).
    asc: Option<&'a str>,
    rep: Report,
    /// Each skill gem's first level in the plan, so a gem carried into a later stage keeps it.
    first_level: HashMap<String, u8>,
}

impl<'a> Checker<'a> {
    fn err(&mut self, path: impl Into<String>, msg: impl Into<String>) {
        self.rep.errors.push(Issue::new(path, msg));
    }

    fn warn(&mut self, path: impl Into<String>, msg: impl Into<String>) {
        self.rep.warnings.push(Issue::new(path, msg));
    }

    fn warn_if_no_name_ko(&mut self, path: String, name_ko: &Option<String>) {
        if name_ko.is_none() {
            self.warn(path, NO_NAME_KO);
        }
    }

    fn check_header(&mut self, plan: &BuildPlan, has_pob_code: bool) {
        if plan.format != FORMAT {
            self.err("format", format!("format은 \"{FORMAT}\"이어야 해요."));
        }
        if plan.sources.iter().all(|s| s.trim().is_empty()) {
            self.warn("sources", "조사한 출처 URL이 없어요.");
        }
        if !has_pob_code {
            self.warn("pob_code", "pob_code가 없어서 게임 안 패시브 안내에는 목표 노드만 표시되고, Solved Exile·PoB에서 열 수 없어요.");
        }
        if self.asc.is_none() {
            self.err(
                "ascendancy",
                format!("'{}' 전직이 없어요. 전직 ID(예: Monk3)나 영어 이름을 쓰세요.", plan.ascendancy),
            );
        }
    }

    fn decode_pob(&mut self, code: &str, plan_ascendancy: &str) -> Option<PobBuild> {
        let build = match crate::pob::decode(code) {
            Ok(b) => b,
            Err(e) => {
                self.err("pob_code", e.to_string());
                return None;
            }
        };
        if let Some(name) = &build.ascendancy_name {
            let pob_asc = self.data.ascendancy(name).map(|a| a.id.as_str());
            if self.asc.is_some() && pob_asc != self.asc {
                self.err("pob_code", format!("PoB 코드의 전직({name})이 ascendancy({plan_ascendancy})와 달라요."));
            }
        }
        Some(build)
    }

    fn check_levels(&mut self, sp: &str, [start, end]: [u8; 2], prev_end: &mut Option<u8>) {
        let expected = prev_end.map_or(1, |e| e.saturating_add(1));
        if start > end || start < 1 || end > 100 {
            self.err(format!("{sp}.levels"), "레벨 구간은 [시작, 끝]이고 1 ≤ 시작 ≤ 끝 ≤ 100이어야 해요.");
        } else if start != expected {
            self.err(
                format!("{sp}.levels"),
                format!("이 단계는 {expected}레벨에서 시작해야 해요(구간에 빈틈이나 겹침이 없어야 해요)."),
            );
        }
        *prev_end = Some(end);
    }

    /// The node ids of the stage's `pob_tree`.
    fn resolve_tree(&mut self, sp: &str, title: Option<&str>, has_code: bool, pob: Option<&PobBuild>) -> Vec<String> {
        let Some(title) = title else { return Vec::new() };
        let path = format!("{sp}.pob_tree");
        if !has_code {
            self.err(path, "pob_tree를 쓰려면 pob_code가 있어야 해요.");
            return Vec::new();
        }
        // A code that does not decode is already reported at `pob_code`.
        let Some(pob) = pob else { return Vec::new() };
        let Some(tree) = pob.trees.iter().find(|t| t.title.trim() == title.trim()) else {
            let titles = pob.trees.iter().map(|t| t.title.clone()).collect();
            let msg = format!("PoB 코드에 '{title}' 제목의 트리가 없어요. 아래 제목 중 하나를 쓰세요.");
            self.rep.errors.push(Issue::new(path, msg).with_candidates(titles));
            return Vec::new();
        };
        let nodes: Vec<String> =
            tree.node_hashes.iter().filter_map(|h| self.data.passive_by_hash(*h)).map(|n| n.id.clone()).collect();
        let unknown = tree.node_hashes.len() - nodes.len();
        if unknown > 0 {
            self.warn(
                path,
                format!("이 트리의 노드 {unknown}개는 현재 게임 데이터에 없어서 뺐어요(패치로 바뀐 노드일 수 있어요)."),
            );
        }
        nodes
    }

    fn resolve_targets(&mut self, sp: &str, passives: &[PassiveTarget]) -> Vec<ResolvedTarget> {
        if passives.is_empty() {
            self.err(format!("{sp}.passives"), "목표 노드가 하나 이상 있어야 해요.");
        }
        let mut targets = Vec::new();
        for (pi, t) in passives.iter().enumerate() {
            let Some(n) = self.resolve_passive(&format!("{sp}.passives[{pi}].node"), &t.node) else { continue };
            self.warn_if_no_name_ko(format!("{sp}.passives[{pi}].name_ko"), &t.name_ko);
            targets.push(ResolvedTarget {
                node_id: n.id.clone(),
                name_en: n.name.clone(),
                name_ko: t.name_ko.clone(),
                note_ko: t.note_ko.clone(),
            });
        }
        targets
    }

    fn resolve_passive(&mut self, path: &str, text: &str) -> Option<&'a PassiveNode> {
        match self.data.find_passives(text).as_slice() {
            [] => {
                self.rep.errors.push(not_found(path, "노드", text));
                None
            }
            [n] => match &n.ascendancy {
                Some(other) if self.asc.is_some_and(|asc| asc != other) => {
                    self.err(path, format!("'{}'은(는) 다른 전직({other})의 노드예요.", n.name));
                    None
                }
                _ => Some(*n),
            },
            many => {
                let msg = format!("'{text}' 이름의 노드가 {}개예요. 아래 ID 중 하나를 쓰세요.", many.len());
                let ids = many.iter().map(|n| n.id.clone()).collect();
                self.rep.errors.push(Issue::new(path, msg).with_candidates(ids));
                None
            }
        }
    }

    fn resolve_skills(&mut self, sp: &str, stage: &StagePlan) -> Vec<ResolvedSkill> {
        let [start, end] = stage.levels;
        let mut skills = Vec::new();
        for (ki, s) in stage.skills.iter().enumerate() {
            let kp = format!("{sp}.skills[{ki}]");
            if s.from_level.is_some_and(|l| l < start || l > end) {
                self.err(format!("{kp}.from_level"), format!("from_level은 단계 구간 {start}~{end} 안이어야 해요."));
            }
            let gem = self.resolve_gem(&format!("{kp}.gem"), &s.gem, false);
            let mut supports = Vec::new();
            for (ui, name) in s.supports.iter().enumerate() {
                if let Some(g) = self.resolve_gem(&format!("{kp}.supports[{ui}]"), name, true) {
                    supports.push(ResolvedSupport { game_id: g.game_id.clone(), name_en: g.name.clone() });
                }
            }
            let Some(gem) = gem else { continue };
            self.warn_if_no_name_ko(format!("{kp}.name_ko"), &s.name_ko);
            let from_level = *self.first_level.entry(gem.game_id.clone()).or_insert(s.from_level.unwrap_or(start));
            skills.push(ResolvedSkill {
                game_id: gem.game_id.clone(),
                name_en: gem.name.clone(),
                name_ko: s.name_ko.clone(),
                from_level,
                supports,
                note_ko: s.note_ko.clone(),
            });
        }
        skills
    }

    /// Finds one gem, and checks it is a support gem exactly when `support` is asked for.
    fn resolve_gem(&mut self, path: &str, text: &str, support: bool) -> Option<&'a Gem> {
        let gem = match self.data.find_gems(text).as_slice() {
            [] => {
                self.rep.errors.push(not_found(path, "젬", text));
                return None;
            }
            [g] => *g,
            many => {
                let ids = many.iter().map(|g| g.game_id.clone()).collect();
                let msg = format!("'{text}' 이름의 젬이 여러 개예요. 아래 ID 중 하나를 쓰세요.");
                self.rep.errors.push(Issue::new(path, msg).with_candidates(ids));
                return None;
            }
        };
        if gem.support != support {
            let msg = if support {
                format!("'{}'은(는) 보조 젬이 아니에요.", gem.name)
            } else {
                format!("'{}'은(는) 보조 젬이에요. supports에 넣으세요.", gem.name)
            };
            self.err(path, msg);
            return None;
        }
        Some(gem)
    }

    fn check_slots(&mut self, sp: &str, slots: &[SlotPlan]) {
        if slots.is_empty() {
            self.err(format!("{sp}.slots"), "장비 기준(slots)이 하나 이상 있어야 해요.");
        }
        let mut seen = HashSet::new();
        for (li, slot) in slots.iter().enumerate() {
            if !seen.insert(slot.slot) {
                self.err(format!("{sp}.slots[{li}].slot"), format!("'{}' 칸이 이 단계에 두 번 나와요.", slot.slot.label_ko()));
            }
            if slot.wanted_mods_ko.iter().all(|m| m.trim().is_empty()) {
                self.warn(
                    format!("{sp}.slots[{li}].wanted_mods_ko"),
                    "원하는 옵션이 비어 있어서 이 칸의 장비 안내가 비어 보여요.",
                );
            }
        }
    }
}
