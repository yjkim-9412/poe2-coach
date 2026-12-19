//! Build plan files written by research agents (spec 6.2): loading, checking, resolving names to game ids.

use crate::gamedata::GameData;
use serde::{Deserialize, Serialize};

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
pub struct ResolvedPlan {
    pub plan: BuildPlan,
    pub ascendancy_id: String,
    pub stages: Vec<ResolvedStage>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResolvedStage {
    pub levels: (u8, u8),
    pub targets: Vec<ResolvedTarget>,
    pub tree_nodes: Vec<String>,
    pub skills: Vec<ResolvedSkill>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedTarget {
    pub node_id: String,
    pub name_en: String,
    pub name_ko: Option<String>,
    pub note_ko: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedSkill {
    pub game_id: String,
    pub name_en: String,
    pub name_ko: Option<String>,
    pub from_level: u8,
    pub supports: Vec<ResolvedSupport>,
    pub note_ko: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedSupport {
    pub game_id: String,
    pub name_en: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Issue {
    pub path: String,
    pub message_ko: String,
    pub candidates: Vec<String>,
}

impl Issue {
    fn new(path: impl Into<String>, message_ko: impl Into<String>) -> Self {
        Issue { path: path.into(), message_ko: message_ko.into(), candidates: Vec::new() }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

const FIND_HINT: &str = "`poe2-coach-cli find <이름>`으로 찾을 수 있어요.";

/// Reads a plan file's text. Accepts a UTF-8 BOM. Syntax errors carry line and column.
pub fn load_plan(text: &str) -> Result<BuildPlan, Issue> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    serde_json::from_str(text).map_err(|e| {
        Issue::new(
            "",
            format!("파일을 읽지 못했어요: {}번째 줄 {}번째 칸 — {}", e.line(), e.column(), e),
        )
    })
}

fn has_hangul(s: &str) -> bool {
    s.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c) || ('\u{3131}'..='\u{318E}').contains(&c))
}

fn not_found(path: String, what: &str, text: &str) -> Issue {
    let msg = if has_hangul(text) {
        format!("한국어 이름으로는 {what}을(를) 찾을 수 없어요. 영어 이름이나 ID를 쓰세요. {FIND_HINT}")
    } else {
        format!("'{text}' {what}이(가) 없어요. 영어 이름이나 ID를 확인하세요. {FIND_HINT}")
    };
    Issue::new(path, msg)
}

/// Checks a plan (spec 6.2.3) and resolves it. Returns `Some` only when there are no errors.
pub fn validate(plan: &BuildPlan, data: &GameData) -> (Option<ResolvedPlan>, Report) {
    let mut rep = Report::default();

    if plan.format != FORMAT {
        rep.errors.push(Issue::new("format", format!("format은 \"{FORMAT}\"이어야 해요.")));
    }
    if plan.sources.iter().all(|s| s.trim().is_empty()) {
        rep.warnings.push(Issue::new("sources", "조사한 출처 URL이 없어요."));
    }
    if plan.pob_code.as_deref().map_or(true, |c| c.trim().is_empty()) {
        rep.warnings.push(Issue::new(
            "pob_code",
            "pob_code가 없어서 게임 안 패시브 안내에는 목표 노드만 표시돼요.",
        ));
    }

    let ascendancy = data.ascendancy(&plan.ascendancy);
    if ascendancy.is_none() {
        rep.errors.push(Issue::new(
            "ascendancy",
            format!("'{}' 전직이 없어요. 전직 ID(예: Monk3)나 영어 이름을 쓰세요.", plan.ascendancy),
        ));
    }
    let ascendancy_id = ascendancy.map(|a| a.id.clone()).unwrap_or_default();

    let pob = match plan.pob_code.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        None => None,
        Some(code) => match crate::pob::decode(code) {
            Ok(b) => {
                if let Some(name) = &b.ascendancy_name {
                    let pob_asc = data.ascendancy(name).map(|a| a.id.as_str());
                    if !ascendancy_id.is_empty() && pob_asc != Some(ascendancy_id.as_str()) {
                        rep.errors.push(Issue::new(
                            "pob_code",
                            format!("PoB 코드의 전직({name})이 ascendancy({})와 달라요.", plan.ascendancy),
                        ));
                    }
                }
                Some(b)
            }
            Err(e) => {
                rep.errors.push(Issue::new("pob_code", e.to_string()));
                None
            }
        },
    };

    if plan.stages.is_empty() {
        rep.errors.push(Issue::new("stages", "단계가 하나 이상 있어야 해요."));
    }

    let mut stages = Vec::new();
    let mut prev_end: Option<u8> = None;
    for (si, stage) in plan.stages.iter().enumerate() {
        let sp = format!("stages[{si}]");
        let [start, end] = stage.levels;
        let expected_start = prev_end.map_or(1, |e| e.saturating_add(1));
        if start > end || start < 1 || end > 100 {
            rep.errors.push(Issue::new(
                format!("{sp}.levels"),
                "레벨 구간은 [시작, 끝]이고 1 ≤ 시작 ≤ 끝 ≤ 100이어야 해요.",
            ));
        } else if start != expected_start {
            rep.errors.push(Issue::new(
                format!("{sp}.levels"),
                format!("이 단계는 {expected_start}레벨에서 시작해야 해요(구간에 빈틈이나 겹침이 없어야 해요)."),
            ));
        }
        prev_end = Some(end);

        let mut tree_nodes = Vec::new();
        if let Some(title) = &stage.pob_tree {
            let path = format!("{sp}.pob_tree");
            if plan.pob_code.as_deref().map_or(true, |c| c.trim().is_empty()) {
                rep.errors.push(Issue::new(path, "pob_tree를 쓰려면 pob_code가 있어야 해요."));
            } else if let Some(b) = &pob {
                match b.trees.iter().find(|t| t.title.trim() == title.trim()) {
                    Some(tree) => {
                        let mut unknown = 0;
                        for h in &tree.node_hashes {
                            match data.passive_by_hash(*h) {
                                Some(n) => tree_nodes.push(n.id.clone()),
                                None => unknown += 1,
                            }
                        }
                        if unknown > 0 {
                            rep.warnings.push(Issue::new(
                                path,
                                format!("이 트리의 노드 {unknown}개는 현재 게임 데이터에 없어서 뺐어요(패치로 바뀐 노드일 수 있어요)."),
                            ));
                        }
                    }
                    None => {
                        let mut e = Issue::new(path, format!("PoB 코드에 '{title}' 제목의 트리가 없어요. 아래 제목 중 하나를 쓰세요."));
                        e.candidates = b.trees.iter().map(|t| t.title.clone()).collect();
                        rep.errors.push(e);
                    }
                }
            }
        }

        // Passive targets.
        if stage.passives.is_empty() {
            rep.errors.push(Issue::new(format!("{sp}.passives"), "목표 노드가 하나 이상 있어야 해요."));
        }
        let mut targets = Vec::new();
        for (pi, t) in stage.passives.iter().enumerate() {
            let path = format!("{sp}.passives[{pi}].node");
            let found: Vec<_> = match data.passive_by_id(t.node.trim()) {
                Some(n) => vec![n],
                None => data.find_passives(&t.node),
            };
            match found.as_slice() {
                [] => rep.errors.push(not_found(path, "노드", &t.node)),
                [n] => {
                    if let Some(asc) = &n.ascendancy {
                        if !ascendancy_id.is_empty() && *asc != ascendancy_id {
                            rep.errors.push(Issue::new(
                                path,
                                format!("'{}'은(는) 다른 전직({asc})의 노드예요.", n.name),
                            ));
                            continue;
                        }
                    }
                    if t.name_ko.is_none() {
                        rep.warnings.push(Issue::new(
                            format!("{sp}.passives[{pi}].name_ko"),
                            "name_ko가 없어서 화면에 영어 이름이 보여요.",
                        ));
                    }
                    targets.push(ResolvedTarget {
                        node_id: n.id.clone(),
                        name_en: n.name.clone(),
                        name_ko: t.name_ko.clone(),
                        note_ko: t.note_ko.clone(),
                    });
                }
                many => {
                    let mut e = Issue::new(
                        path,
                        format!("'{}' 이름의 노드가 {}개예요. 아래 ID 중 하나를 쓰세요.", t.node, many.len()),
                    );
                    e.candidates = many.iter().map(|n| n.id.clone()).collect();
                    rep.errors.push(e);
                }
            }
        }

        // Skills.
        let mut skills = Vec::new();
        for (ki, s) in stage.skills.iter().enumerate() {
            let kp = format!("{sp}.skills[{ki}]");
            let from_level = s.from_level.unwrap_or(start);
            if s.from_level.is_some() && (from_level < start || from_level > end) {
                rep.errors.push(Issue::new(
                    format!("{kp}.from_level"),
                    format!("from_level은 단계 구간 {start}~{end} 안이어야 해요."),
                ));
            }
            let gem = resolve_gem(data, &s.gem, format!("{kp}.gem"), &mut rep);
            if let Some(g) = &gem {
                if g.support {
                    rep.errors.push(Issue::new(
                        format!("{kp}.gem"),
                        format!("'{}'은(는) 보조 젬이에요. supports에 넣으세요.", g.name),
                    ));
                }
            }
            let mut supports = Vec::new();
            for (ui, name) in s.supports.iter().enumerate() {
                let up = format!("{kp}.supports[{ui}]");
                if let Some(g) = resolve_gem(data, name, up.clone(), &mut rep) {
                    if !g.support {
                        rep.errors.push(Issue::new(
                            up,
                            format!("'{}'은(는) 보조 젬이 아니에요.", g.name),
                        ));
                    } else {
                        supports.push(ResolvedSupport { game_id: g.game_id.clone(), name_en: g.name.clone() });
                    }
                }
            }
            if let Some(g) = gem.filter(|g| !g.support) {
                if s.name_ko.is_none() {
                    rep.warnings.push(Issue::new(
                        format!("{kp}.name_ko"),
                        "name_ko가 없어서 화면에 영어 이름이 보여요.",
                    ));
                }
                skills.push(ResolvedSkill {
                    game_id: g.game_id.clone(),
                    name_en: g.name.clone(),
                    name_ko: s.name_ko.clone(),
                    from_level,
                    supports,
                    note_ko: s.note_ko.clone(),
                });
            }
        }

        // Slots.
        if stage.slots.is_empty() {
            rep.errors.push(Issue::new(format!("{sp}.slots"), "장비 기준(slots)이 하나 이상 있어야 해요."));
        }
        let mut seen = Vec::new();
        for (li, slot) in stage.slots.iter().enumerate() {
            if seen.contains(&slot.slot) {
                rep.errors.push(Issue::new(
                    format!("{sp}.slots[{li}].slot"),
                    format!("'{}' 칸이 이 단계에 두 번 나와요.", slot.slot.label_ko()),
                ));
            }
            seen.push(slot.slot);
            if slot.wanted_mods_ko.iter().all(|m| m.trim().is_empty()) {
                rep.warnings.push(Issue::new(
                    format!("{sp}.slots[{li}].wanted_mods_ko"),
                    "원하는 옵션이 비어 있어서 이 칸의 장비 안내가 비어 보여요.",
                ));
            }
        }

        stages.push(ResolvedStage { levels: (start, end), targets, tree_nodes, skills });
    }

    if rep.errors.is_empty() {
        (Some(ResolvedPlan { plan: plan.clone(), ascendancy_id, stages }), rep)
    } else {
        (None, rep)
    }
}

fn resolve_gem<'a>(data: &'a GameData, text: &str, path: String, rep: &mut Report) -> Option<&'a crate::gamedata::Gem> {
    let found = data.find_gems(text);
    let first = found.first().copied()?;
    if found.iter().all(|g| g.game_id == first.game_id) {
        return Some(first);
    }
    let mut ids: Vec<String> = found.iter().map(|g| g.game_id.clone()).collect();
    ids.dedup();
    let mut e = Issue::new(path, format!("'{text}' 이름의 젬이 여러 개예요. 아래 ID 중 하나를 쓰세요."));
    e.candidates = ids;
    rep.errors.push(e);
    None
}
