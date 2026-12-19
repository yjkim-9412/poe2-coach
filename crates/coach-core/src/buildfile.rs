//! GGG Build Planner `.build` files (spec 6.3), written into the game's BuildPlanner folder.

use crate::plan::{ResolvedPlan, SlotPlan};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const AUTHOR: &str = "AI 코치";
pub const FILE_PREFIX: &str = "AI코치 - ";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildFile {
    pub name: String,
    pub author: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    pub description: String,
    pub ascendancy: String,
    pub passives: Vec<BuildPassive>,
    pub skills: Vec<BuildSkill>,
    pub inventory_slots: Vec<BuildInventorySlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildPassive {
    pub id: String,
    pub level_interval: [u8; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildSkill {
    pub id: String,
    pub level_interval: [u8; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_text: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub support_skills: Vec<BuildSupport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildSupport {
    pub id: String,
    pub level_interval: [u8; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildInventorySlot {
    pub inventory_id: String,
    pub level_interval: [u8; 2],
    pub additional_text: String,
}

/// Braces are markup delimiters in the game's text format; plain text must not contain them.
fn clean(s: &str) -> String {
    s.chars().filter(|c| *c != '{' && *c != '}').collect::<String>().trim().to_string()
}

fn with_note(head: String, note: Option<&str>) -> String {
    match note.map(clean).filter(|n| !n.is_empty()) {
        Some(n) => format!("{head}\n{n}"),
        None => head,
    }
}

fn merge(slot: &mut [u8; 2], other: [u8; 2]) {
    slot[0] = slot[0].min(other[0]);
    slot[1] = slot[1].max(other[1]);
}

fn slot_text(stage_title: &str, s: &SlotPlan) -> String {
    let mut lines = vec![format!("<m>{{<gold>{{{} · {}}}}}", clean(stage_title), s.slot.label_ko())];
    let bases: Vec<String> = s.base_types_ko.iter().map(|b| clean(b)).filter(|b| !b.is_empty()).collect();
    if !bases.is_empty() {
        lines.push(format!("<grey>{{베이스: {}}}", bases.join(", ")));
    }
    let mods = s.wanted_mods_ko.iter().map(|m| clean(m)).filter(|m| !m.is_empty());
    for (i, m) in mods.enumerate() {
        lines.push(format!("{}. {m}", i + 1));
    }
    let avoid: Vec<String> = s.avoid_ko.iter().map(|a| clean(a)).filter(|a| !a.is_empty()).collect();
    if !avoid.is_empty() {
        lines.push(format!("<red>{{피할 것: {}}}", avoid.join(", ")));
    }
    if let Some(n) = s.note_ko.as_deref().map(clean).filter(|n| !n.is_empty()) {
        lines.push(n);
    }
    lines.join("\n")
}

pub fn to_build_file(plan: &ResolvedPlan) -> BuildFile {
    let src = &plan.plan;

    // Passives: one entry per node, intervals merged across stages, text from the first stage it is a target in.
    let mut passives: Vec<BuildPassive> = Vec::new();
    let mut passive_at: HashMap<String, usize> = HashMap::new();
    for (si, stage) in plan.stages.iter().enumerate() {
        let interval = [stage.levels.0, stage.levels.1];
        let title = &src.stages[si].title_ko;
        let n = stage.targets.len();
        let mut add = |id: &str, text: Option<String>| match passive_at.get(id) {
            Some(&i) => {
                merge(&mut passives[i].level_interval, interval);
                if passives[i].additional_text.is_none() {
                    passives[i].additional_text = text;
                }
            }
            None => {
                passive_at.insert(id.to_string(), passives.len());
                passives.push(BuildPassive { id: id.to_string(), level_interval: interval, additional_text: text });
            }
        };
        for (k, t) in stage.targets.iter().enumerate() {
            let head = format!("<m>{{<gold>{{{} 목표 {}/{}}}}}", clean(title), k + 1, n);
            add(&t.node_id, Some(with_note(head, t.note_ko.as_deref())));
        }
        for id in &stage.tree_nodes {
            add(id, None);
        }
    }

    // Skills: one entry per gem; the interval starts at from_level; supports merged the same way.
    let mut skills: Vec<BuildSkill> = Vec::new();
    let mut notes: Vec<Option<String>> = Vec::new();
    let mut skill_at: HashMap<String, usize> = HashMap::new();
    for stage in &plan.stages {
        for s in &stage.skills {
            let interval = [s.from_level.max(stage.levels.0), stage.levels.1];
            let i = *skill_at.entry(s.game_id.clone()).or_insert_with(|| {
                skills.push(BuildSkill {
                    id: s.game_id.clone(),
                    level_interval: interval,
                    additional_text: None,
                    support_skills: Vec::new(),
                });
                notes.push(None);
                skills.len() - 1
            });
            merge(&mut skills[i].level_interval, interval);
            if notes[i].is_none() {
                notes[i] = s.note_ko.as_deref().map(clean).filter(|n| !n.is_empty());
            }
            for sup in &s.supports {
                match skills[i].support_skills.iter_mut().find(|x| x.id == sup.game_id) {
                    Some(x) => merge(&mut x.level_interval, interval),
                    None => skills[i]
                        .support_skills
                        .push(BuildSupport { id: sup.game_id.clone(), level_interval: interval }),
                }
            }
        }
    }
    for (skill, note) in skills.iter_mut().zip(notes) {
        let head = format!("<gold>{{{}레벨부터}}", skill.level_interval[0]);
        skill.additional_text = Some(with_note(head, note.as_deref()));
    }

    let inventory_slots = plan
        .stages
        .iter()
        .zip(&src.stages)
        .flat_map(|(stage, sp)| {
            sp.slots.iter().map(move |s| BuildInventorySlot {
                inventory_id: s.slot.inventory_id().to_string(),
                level_interval: [stage.levels.0, stage.levels.1],
                additional_text: slot_text(&sp.title_ko, s),
            })
        })
        .collect();

    BuildFile {
        name: clean(&src.name),
        author: AUTHOR.to_string(),
        link: src.sources.iter().map(|s| s.trim()).find(|s| !s.is_empty()).map(str::to_string),
        description: format!(
            "{}\n조사: {} · 기준 패치 {}",
            clean(&src.summary_ko),
            clean(&src.researched_by),
            clean(&src.patch)
        ),
        ascendancy: plan.ascendancy_id.clone(),
        passives,
        skills,
        inventory_slots,
    }
}

pub fn to_json(f: &BuildFile) -> String {
    serde_json::to_string_pretty(f).expect("BuildFile always serializes")
}

/// `AI코치 - <name>.build`, with characters Windows does not allow in file names replaced.
pub fn file_name(plan_name: &str) -> String {
    let safe: String = plan_name
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect();
    let safe = safe.trim().trim_end_matches(['.', ' ']);
    let safe = if safe.is_empty() { "빌드" } else { safe };
    format!("{FILE_PREFIX}{safe}.build")
}

/// `<Documents>\My Games\Path of Exile 2\BuildPlanner`, when the game has created its `Path of Exile 2` folder.
pub fn build_planner_dir() -> Option<PathBuf> {
    let game = dirs::document_dir()?.join("My Games").join("Path of Exile 2");
    game.is_dir().then(|| game.join("BuildPlanner"))
}

#[derive(Debug)]
pub enum WriteError {
    /// A file with the same name exists and was not written by this app.
    NotOurs(PathBuf),
    Io(std::io::Error),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::NotOurs(p) => write!(f, "'{}' 파일은 앱이 만든 파일이 아니라서 덮어쓰지 않았어요.", p.display()),
            WriteError::Io(e) => write!(f, "가이드 파일을 쓰지 못했어요: {e}"),
        }
    }
}

impl std::error::Error for WriteError {}

impl From<std::io::Error> for WriteError {
    fn from(e: std::io::Error) -> Self {
        WriteError::Io(e)
    }
}

fn is_ours(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else { return false };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v.get("author").and_then(|a| a.as_str()).map(|a| a == AUTHOR))
        .unwrap_or(false)
}

/// Writes the guide, replacing only a file this app wrote. Writes a temporary file first and renames it,
/// so the game's folder watcher never reads a half-written guide.
pub fn write_build(dir: &Path, f: &BuildFile) -> Result<PathBuf, WriteError> {
    std::fs::create_dir_all(dir)?;
    let target = dir.join(file_name(&f.name));
    if target.exists() && !is_ours(&target) {
        return Err(WriteError::NotOurs(target));
    }
    let tmp = dir.join(format!(".{}.tmp", file_name(&f.name)));
    std::fs::write(&tmp, to_json(f))?;
    if let Err(e) = std::fs::rename(&tmp, &target) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(target)
}
