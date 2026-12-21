//! Build plan files written by research agents (spec 6.2): loading, checking, resolving names to game ids.

use crate::Lang;
use crate::gamedata::{Gem, GameData, PassiveNode};
use crate::item::AffixKind;
use crate::mods::ModData;
use crate::pob::PobBuild;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fmt;

pub const FORMAT: &str = "poe2-coach/build-plan@2";
/// The first format: no `key_items` and no `wanted_stats`. Still read.
pub const FORMAT_V1: &str = "poe2-coach/build-plan@1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildPlan {
    pub format: String,
    pub name: String,
    pub researched_by: String,
    pub sources: Vec<String>,
    pub patch: String,
    pub ascendancy: String,
    #[serde(alias = "summary")]
    pub summary_ko: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pob_code: Option<String>,
    pub stages: Vec<StagePlan>,
    /// Items the build is built around: a strong pick as soon as one drops (design 2026-12-19-item-eval-tiers 5.5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_items: Vec<KeyItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyKind {
    Unique,
    Base,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyItem {
    pub slot: SlotKind,
    pub kind: KeyKind,
    /// The English name (Exiled Exchange 2 `refName`); the Korean one is looked up.
    #[serde(rename = "ref")]
    pub item_ref: String,
    #[serde(alias = "why")]
    pub why_ko: String,
    /// The stage number (from 1) to start looking for it in; every stage without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_stage: Option<u8>,
    /// For a base: the lowest item level worth picking up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_item_level: Option<u8>,
}

/// One rank of `wanted_mods_ko` as trade stat numbers: any of them counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WantedStat {
    pub stats: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub affix: Option<AffixKind>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StagePlan {
    #[serde(alias = "title")]
    pub title_ko: String,
    pub levels: [u8; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pob_tree: Option<String>,
    pub passives: Vec<PassiveTarget>,
    #[serde(default)]
    pub skills: Vec<SkillPlan>,
    pub slots: Vec<SlotPlan>,
    #[serde(default)]
    #[serde(alias = "tips")]
    pub tips_ko: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassiveTarget {
    pub node: String,
    #[serde(default)]
    #[serde(alias = "name")]
    pub name_ko: Option<String>,
    #[serde(default)]
    #[serde(alias = "note")]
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
    #[serde(alias = "name")]
    pub name_ko: Option<String>,
    #[serde(default)]
    #[serde(alias = "note")]
    pub note_ko: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotPlan {
    pub slot: SlotKind,
    #[serde(default)]
    #[serde(alias = "base_types")]
    pub base_types_ko: Vec<String>,
    #[serde(alias = "wanted_mods")]
    pub wanted_mods_ko: Vec<String>,
    #[serde(default)]
    #[serde(alias = "avoid")]
    pub avoid_ko: Vec<String>,
    #[serde(default)]
    #[serde(alias = "note")]
    pub note_ko: Option<String>,
    /// `wanted_mods_ko` as stat numbers, rank for rank.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wanted_stats: Vec<WantedStat>,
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
        self.label(Lang::Ko)
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            SlotKind::Weapon => lang.pick("무기", "Weapon"),
            SlotKind::Offhand => lang.pick("보조 무기", "Off-hand"),
            SlotKind::Helmet => lang.pick("투구", "Helmet"),
            SlotKind::Body => lang.pick("갑옷", "Body Armour"),
            SlotKind::Gloves => lang.pick("장갑", "Gloves"),
            SlotKind::Boots => lang.pick("장화", "Boots"),
            SlotKind::Belt => lang.pick("허리띠", "Belt"),
            SlotKind::Amulet => lang.pick("목걸이", "Amulet"),
            SlotKind::Ring1 => lang.pick("반지 1", "Ring 1"),
            SlotKind::Ring2 => lang.pick("반지 2", "Ring 2"),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedPlan {
    pub plan: BuildPlan,
    pub ascendancy_id: String,
    pub stages: Vec<ResolvedStage>,
    pub key_items: Vec<ResolvedKeyItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedKeyItem {
    pub item: KeyItem,
    pub name_ko: String,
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
    #[serde(serialize_with = "serialize_slots")]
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
    pub uncut_level: Option<u8>,
    pub supports: Vec<ResolvedSupport>,
    pub note_ko: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSupport {
    pub game_id: String,
    pub uncut_level: Option<u8>,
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
        let at = if self.path.is_empty() { tr!("파일", "File") } else { &self.path };
        write!(f, "- {at}: {}", self.message_ko)?;
        if !self.candidates.is_empty() {
            write!(f, "{}", tr_format!("\n  후보: {}", "\n  Candidates: {}", self.candidates.join(", ")))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

/// Localized validation report for people and agents.
impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.errors.is_empty() {
            writeln!(f, "{}", tr_format!("문제 없음", "No issues"))?;
        } else {
            writeln!(f, "{}", tr_count!(self.errors.len(), "오류 {}개 (고쳐야 게임 가이드를 만들 수 있어요)", "{} error (must be fixed before generating an in-game guide)", "{} errors (must be fixed before generating an in-game guide)", self.errors.len()))?;
            for e in &self.errors {
                writeln!(f, "{e}")?;
            }
        }
        if !self.warnings.is_empty() {
            writeln!(f, "{}", tr_count!(self.warnings.len(), "경고 {}개", "{} warning", "{} warnings", self.warnings.len()))?;
            for w in &self.warnings {
                writeln!(f, "{w}")?;
            }
        }
        Ok(())
    }
}

const FIND_HINT: &str = "`poe2-coach-cli find <이름>`으로 찾을 수 있어요.";
const FIND_STAT_HINT: &str = "`poe2-coach-cli find stat <옵션 문장>`으로 찾을 수 있어요.";
const FIND_ITEM_HINT: &str = "`poe2-coach-cli find item <이름>`으로 찾을 수 있어요.";
const NO_NAME_KO: &str = "name_ko가 없어서 화면에 영어 이름이 보여요.";

/// Reads a plan file's text. Accepts a UTF-8 BOM. Syntax errors carry line and column.
pub fn load_plan(text: &str) -> Result<BuildPlan, Issue> {
    serde_json::from_str(crate::strip_bom(text)).map_err(|e| {
        Issue::new("", tr_format!("파일을 읽지 못했어요: {}번째 줄 {}번째 칸 — {}", "Could not parse file: line {}, column {} — {}", e.line(), e.column(), e))
    })
}

/// Loads and checks a plan file's text. A file that does not parse becomes the report's only error.
pub fn check(text: &str, data: &GameData) -> (Option<ResolvedPlan>, Report) {
    match load_plan(text) {
        Ok(plan) => validate(&plan, data),
        Err(issue) => (None, Report { errors: vec![issue], warnings: Vec::new() }),
    }
}

/// Translate conventional campaign headings only. Preserve custom build and PoB titles.
pub(crate) fn english_stage(title: &str) -> String {
    let act = |s: &str| s.trim().trim_end_matches('막').parse::<u8>().ok().filter(|n| *n > 0);
    if title == "엔드게임" {
        return "Endgame".into();
    }
    if let Some((start, end)) = title.split_once('~') {
        if let Some(start) = act(start) {
            if end == "끝" {
                return format!("Act {start}–End");
            }
            if let Some(last) = end.strip_suffix('막').and_then(act) {
                return format!("Acts {start}–{last}");
            }
        }
    } else if let Some(n) = title.strip_suffix('막').and_then(act) {
        return format!("Act {n}");
    }
    title.to_owned()
}

// Plans without stat IDs rely on the original text for matching. Only localize
// for the companion, Build Planner export and prompts.
pub(crate) fn display_slot(slot: &SlotPlan) -> Cow<'_, SlotPlan> {
    if Lang::current() != Lang::En {
        return Cow::Borrowed(slot);
    }
    let mut view = slot.clone();
    for base in &mut view.base_types_ko {
        *base = match base.as_str() {
            "육척봉" => "Quarterstaff".into(),
            "회피/에너지 보호막 갑옷" => "Evasion / Energy Shield Body Armour".into(),
            _ => crate::orbs::english_item_class(base).to_owned(),
        };
    }
    for label in view.avoid_ko.iter_mut().chain(&mut view.wanted_mods_ko) {
        *label = crate::item_display::english_label(label).to_owned();
    }
    Cow::Owned(view)
}

fn serialize_slots<S: serde::Serializer>(slots: &[SlotPlan], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(slots.iter().map(display_slot))
}

/// Checks a plan (spec 6.2.3) and resolves it. Returns `Some` only when there are no errors.
pub fn validate(plan: &BuildPlan, data: &GameData) -> (Option<ResolvedPlan>, Report) {
    let asc = data.ascendancy(&plan.ascendancy).map(|a| a.id.as_str());
    let mut c = Checker { data, asc, rep: Report::default(), first_level: HashMap::new() };
    let pob_code = plan.pob_code.as_deref().map(str::trim).filter(|s| !s.is_empty());
    c.check_header(plan, pob_code.is_some());
    let pob = pob_code.and_then(|code| c.decode_pob(code, &plan.ascendancy));
    if plan.stages.is_empty() {
        c.err("stages", tr!("단계가 하나 이상 있어야 해요.", "At least one stage is required."));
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
                title_ko: if Lang::current() == Lang::En { english_stage(&stage.title_ko) } else { stage.title_ko.clone() },
                levels: stage.levels,
                targets,
                tree_nodes,
                skills,
                slots: stage.slots.clone(),
                tips_ko: stage.tips_ko.clone(),
            }
        })
        .collect();

    let key_items = c.resolve_key_items(&plan.key_items, plan.stages.len());

    match c.asc {
        Some(asc) if c.rep.errors.is_empty() => {
            (Some(ResolvedPlan { plan: plan.clone(), ascendancy_id: asc.to_string(), stages, key_items }), c.rep)
        }
        _ => (None, c.rep),
    }
}

fn has_hangul(s: &str) -> bool {
    s.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c) || ('\u{3131}'..='\u{318E}').contains(&c))
}

fn not_found(path: &str, what: &str, text: &str) -> Issue {
    let msg = if has_hangul(text) {
        tr_format!("{what} 검색에는 한국어 이름을 사용할 수 없어요. 영어 이름이나 ID를 입력해 주세요. {FIND_HINT}", "Use English names or IDs to look up {what}. Use `poe2-coach-cli --lang en find <name>` to look it up.")
    } else {
        tr_format!("{what} 검색 결과가 없어요('{text}'). 영어 이름이나 ID를 확인해 주세요. {FIND_HINT}", "No {what} found matching '{text}'. Check the English name or ID. Use `poe2-coach-cli --lang en find <name>` to look it up.")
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
        if name_ko.is_none() && Lang::current() == Lang::Ko {
            self.warn(path, NO_NAME_KO);
        }
    }

    fn check_header(&mut self, plan: &BuildPlan, has_pob_code: bool) {
        if plan.format != FORMAT && plan.format != FORMAT_V1 {
            self.err("format", tr_format!("format은 \"{FORMAT}\"이어야 해요.", "format must be \"{FORMAT}\"."));
        }
        if plan.sources.iter().all(|s| s.trim().is_empty()) {
            self.warn("sources", tr!("조사한 출처 URL이 없어요.", "No reference source URLs listed."));
        }
        if !has_pob_code {
            self.warn("pob_code", tr!("pob_code가 없어서 게임 내 패시브 안내에는 목표 노드만 표시되고, Solved Exile·PoB에서 열 수 없어요.", "Missing pob_code: the in-game guide will highlight target nodes only and cannot open in Solved Exile or PoB."));
        }
        if self.asc.is_none() {
            self.err(
                "ascendancy",
                tr_format!("'{}' 전직이 없어요. 전직 ID(예: Monk3)나 영어 이름을 입력해 주세요.", "Unknown Ascendancy '{}'. Enter an Ascendancy ID (e.g., Monk3) or English name.", plan.ascendancy),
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
                self.err("pob_code", tr_format!("PoB 코드의 전직({name})이 ascendancy({plan_ascendancy})와 달라요.", "PoB code Ascendancy ({name}) does not match ascendancy ({plan_ascendancy})."));
            }
        }
        Some(build)
    }

    fn check_levels(&mut self, sp: &str, [start, end]: [u8; 2], prev_end: &mut Option<u8>) {
        let expected = prev_end.map_or(1, |e| e.saturating_add(1));
        if start > end || start < 1 || end > 100 {
            self.err(format!("{sp}.levels"), tr!("레벨 구간은 [시작, 끝]이고 1 ≤ 시작 ≤ 끝 ≤ 100이어야 해요.", "levels must be [start, end] with 1 ≤ start ≤ end ≤ 100."));
        } else if start != expected {
            self.err(
                format!("{sp}.levels"),
                tr_format!("이 단계는 {expected}레벨에서 시작해야 해요(구간에 빈틈이나 겹침이 없어야 해요).", "This stage must start at level {expected} (no gaps or overlaps)."),
            );
        }
        *prev_end = Some(end);
    }

    /// The node ids of the stage's `pob_tree`.
    fn resolve_tree(&mut self, sp: &str, title: Option<&str>, has_code: bool, pob: Option<&PobBuild>) -> Vec<String> {
        let Some(title) = title else { return Vec::new() };
        let path = format!("{sp}.pob_tree");
        if !has_code {
            self.err(path, tr!("pob_tree를 쓰려면 pob_code가 있어야 해요.", "pob_tree requires pob_code to be set."));
            return Vec::new();
        }
        // A code that does not decode is already reported at `pob_code`.
        let Some(pob) = pob else { return Vec::new() };
        let Some(tree) = pob.trees.iter().find(|t| t.title.trim() == title.trim()) else {
            let titles = pob.trees.iter().map(|t| t.title.clone()).collect();
            let msg = tr_format!("PoB 코드에 '{title}' 제목의 트리가 없어요. 아래 제목 중 하나를 입력해 주세요.", "No tree titled '{title}' found in the PoB code. Choose one of the titles below.");
            self.rep.errors.push(Issue::new(path, msg).with_candidates(titles));
            return Vec::new();
        };
        let nodes: Vec<String> =
            tree.node_hashes.iter().filter_map(|h| self.data.passive_by_hash(*h)).map(|n| n.id.clone()).collect();
        let unknown = tree.node_hashes.len() - nodes.len();
        if unknown > 0 {
            self.warn(
                path,
                tr_count!(unknown, "이 트리의 노드 {unknown}개는 현재 게임 데이터에 없어서 뺐어요(패치로 바뀐 노드일 수 있어요).", "Excluded {unknown} node missing from current game data (may have changed in a patch).", "Excluded {unknown} nodes missing from current game data (may have changed in a patch)."),
            );
        }
        nodes
    }

    fn resolve_targets(&mut self, sp: &str, passives: &[PassiveTarget]) -> Vec<ResolvedTarget> {
        if passives.is_empty() {
            self.err(format!("{sp}.passives"), tr!("목표 노드가 하나 이상 있어야 해요.", "At least one target passive node is required."));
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
                self.rep.errors.push(not_found(path, tr!("노드", "passive node"), text));
                None
            }
            [n] => match &n.ascendancy {
                Some(other) if self.asc.is_some_and(|asc| asc != other) => {
                    self.err(path, tr_format!("'{}' 노드는 다른 전직({other})에 속해요.", "Node '{}' belongs to a different Ascendancy ({other}).", n.name));
                    None
                }
                _ => Some(*n),
            },
            many => {
                let msg = tr_format!("'{text}' 이름의 노드가 {}개예요. 아래 ID 중 하나를 입력해 주세요.", "Found {} nodes named '{text}'. Specify one of the IDs below.", many.len());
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
                self.err(format!("{kp}.from_level"), tr_format!("from_level은 단계 구간 {start}~{end} 안이어야 해요.", "from_level must be within the stage range {start}–{end}."));
            }
            let gem = self.resolve_gem(&format!("{kp}.gem"), &s.gem, false);
            let mut supports = Vec::new();
            for (ui, name) in s.supports.iter().enumerate() {
                if let Some(g) = self.resolve_gem(&format!("{kp}.supports[{ui}]"), name, true) {
                    supports.push(ResolvedSupport { game_id: g.game_id.clone(), name_en: g.name.clone(), uncut_level: g.uncut_level });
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
                uncut_level: gem.uncut_level,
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
                self.rep.errors.push(not_found(path, tr!("젬", "gem"), text));
                return None;
            }
            [g] => *g,
            many => {
                let ids = many.iter().map(|g| g.game_id.clone()).collect();
                let msg = tr_format!("'{text}' 이름의 젬이 여러 개예요. 아래 ID 중 하나를 입력해 주세요.", "Multiple gems match '{text}'. Specify one of the IDs below.");
                self.rep.errors.push(Issue::new(path, msg).with_candidates(ids));
                return None;
            }
        };
        if gem.support != support {
            let msg = if support {
                tr_format!("'{}' 젬은 보조 젬이 아니에요.", "'{}' is not a Support Gem.", gem.name)
            } else {
                tr_format!("'{}' 젬은 보조 젬이에요. supports에 넣어 주세요.", "'{}' is a Support Gem. Put it in supports instead.", gem.name)
            };
            self.err(path, msg);
            return None;
        }
        Some(gem)
    }

    /// `wanted_stats` must follow `wanted_mods_ko` rank for rank, name known stats, and say the side
    /// where the data cannot.
    fn check_wanted_stats(&mut self, path: &str, slot: &SlotPlan) {
        if slot.wanted_stats.is_empty() {
            return;
        }
        if slot.wanted_stats.len() != slot.wanted_mods_ko.len() {
            self.err(
                format!("{path}.wanted_stats"),
                tr_format!(
                    "wanted_stats 항목을 wanted_mods_ko와 같은 순서로 {}개 입력해 주세요. 현재 {}개예요.", "Provide {} wanted_stats entries matching wanted_mods order (found {}).",
                    slot.wanted_mods_ko.len(),
                    slot.wanted_stats.len()
                ),
            );
        }
        let data = ModData::bundled();
        for (wi, w) in slot.wanted_stats.iter().enumerate() {
            let wp = format!("{path}.wanted_stats[{wi}]");
            if w.stats.is_empty() {
                self.err(format!("{wp}.stats"), tr!("옵션 번호가 하나 이상 있어야 해요.", "At least one stat hash is required."));
            }
            for (i, hash) in w.stats.iter().enumerate() {
                if data.stat(*hash).is_none() {
                    self.err(format!("{wp}.stats[{i}]"), tr_format!("등록되지 않은 옵션 번호예요({hash}). {FIND_STAT_HINT}", "Unrecognized stat hash ({hash}). Use `poe2-coach-cli --lang en find stat <mod text>` to look it up."));
                }
            }
            let sides = data.sides_of(&w.stats);
            match w.affix {
                None if sides.len() > 1 => self.err(
                    format!("{wp}.affix"),
                    tr!("이 옵션은 접두·접미 양쪽에 붙어요. affix에 \"prefix\"나 \"suffix\"를 적어 주세요.", "This stat can roll as both prefix and suffix. Set affix to \"prefix\" or \"suffix\"."),
                ),
                Some(a) if !sides.is_empty() && !sides.contains(&a) => {
                    self.err(format!("{wp}.affix"), match Lang::current() {
                        Lang::Ko => format!("이 옵션은 {}({}) 자리에 붙지 않아요.", a.label(Lang::current()), a.as_str()),
                        Lang::En => format!("This stat cannot roll as a {}.", a.as_str()),
                    });
                }
                _ => {}
            }
        }
    }

    /// Key items: a known English name of the right kind, and a stage that exists.
    fn resolve_key_items(&mut self, items: &[KeyItem], stage_count: usize) -> Vec<ResolvedKeyItem> {
        if items.is_empty() {
            return Vec::new();
        }
        let data = ModData::bundled();
        let mut out = Vec::new();
        for (ki, item) in items.iter().enumerate() {
            let path = format!("key_items[{ki}]");
            if item.from_stage.is_some_and(|n| n == 0 || usize::from(n) > stage_count) {
                self.err(format!("{path}.from_stage"), tr_format!("from_stage에 1부터 {stage_count}까지의 단계 번호를 입력해 주세요.", "from_stage must be a stage number between 1 and {stage_count}."));
            }
            let unique = data.unique_by_en(&item.item_ref).map(|u| u.ko.clone());
            let base = data.base_by_en(&item.item_ref).map(|b| b.ko.clone());
            // `other`: it is the other kind, which `is` names for the error.
            let (found, other, is, kind) = match item.kind {
                KeyKind::Unique => (unique, base.is_some(), tr!("베이스예요", "base item"), "base"),
                KeyKind::Base => (base, unique.is_some(), tr!("고유 아이템이에요", "unique item"), "unique"),
            };
            match found {
                Some(name_ko) => out.push(ResolvedKeyItem { item: item.clone(), name_ko }),
                None if other => {
                    self.err(format!("{path}.kind"), tr_format!("'{}' 항목은 {is}. kind에 \"{kind}\" 값을 입력해 주세요.", "'{}' is a {is}. Set kind to \"{kind}\".", item.item_ref));
                }
                None => {
                    let candidates = data.find_items(&item.item_ref, 5).into_iter().map(|h| h.en).collect();
                    let msg = tr_format!("'{}' 아이템을 찾을 수 없어요. 영어 이름을 확인해 주세요. {FIND_ITEM_HINT}", "Item '{}' not found. Check the English name. Use `poe2-coach-cli --lang en find item <name>` to look it up.", item.item_ref);
                    self.rep.errors.push(Issue::new(format!("{path}.ref"), msg).with_candidates(candidates));
                }
            }
        }
        out
    }

    fn check_slots(&mut self, sp: &str, slots: &[SlotPlan]) {
        if slots.is_empty() {
            self.err(format!("{sp}.slots"), tr!("장비 기준(slots)이 하나 이상 있어야 해요.", "At least one gear slot criterion is required."));
        }
        let mut seen = HashSet::new();
        for (li, slot) in slots.iter().enumerate() {
            if !seen.insert(slot.slot) {
                self.err(format!("{sp}.slots[{li}].slot"), tr_format!("'{}' 부위가 이 단계에 두 번 나와요.", "Slot '{}' appears more than once in this stage.", slot.slot.label(Lang::current())));
            }
            self.check_wanted_stats(&format!("{sp}.slots[{li}]"), slot);
            if slot.wanted_mods_ko.iter().all(|m| m.trim().is_empty()) {
                self.warn(
                    tr_format!("{sp}.slots[{li}].wanted_mods_ko", "{sp}.slots[{li}].wanted_mods"),
                    tr!("원하는 옵션이 없어서 이 장비 부위의 추천 옵션이 표시되지 않아요.", "No wanted modifiers listed; recommended mods will not be shown for this slot."),
                );
            }
        }
    }
}
