//! GGG Build Planner `.build` files (spec 6.3), written into the game's BuildPlanner folder.

use crate::Lang;
use crate::plan::{ResolvedPlan, SlotPlan};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const AUTHOR: &str = "AI 코치";
pub const FILE_PREFIX: &str = "AI코치 - ";

pub fn author() -> &'static str { tr!(AUTHOR, "AI Coach") }
pub fn file_prefix() -> &'static str { tr!(FILE_PREFIX, "AI Coach - ") }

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

/// Text for the game's markup: braces are its delimiters, so they are removed.
fn plain(s: &str) -> String {
    s.chars().filter(|c| *c != '{' && *c != '}').collect::<String>().trim().to_string()
}

/// Like `plain`, but `None` when nothing is left.
fn plain_opt(s: &str) -> Option<String> {
    Some(plain(s)).filter(|t| !t.is_empty())
}

fn plain_all(list: &[String]) -> Vec<String> {
    list.iter().filter_map(|s| plain_opt(s)).collect()
}

fn gold(s: &str) -> String {
    format!("<gold>{{{}}}", plain(s))
}

fn grey(s: &str) -> String {
    format!("<grey>{{{}}}", plain(s))
}

fn red(s: &str) -> String {
    format!("<red>{{{}}}", plain(s))
}

/// A gold line in the larger font.
fn heading(s: &str) -> String {
    format!("<m>{{{}}}", gold(s))
}

fn with_note(head: String, note: Option<&str>) -> String {
    match note.and_then(plain_opt) {
        Some(n) => format!("{head}\n{n}"),
        None => head,
    }
}

fn merge(slot: &mut [u8; 2], other: [u8; 2]) {
    slot[0] = slot[0].min(other[0]);
    slot[1] = slot[1].max(other[1]);
}

/// The entry for `id`, appended with `make` the first time it is seen (first-seen order is kept).
fn upsert<'l, 'p, T>(
    list: &'l mut Vec<T>,
    index: &mut HashMap<&'p str, usize>,
    id: &'p str,
    make: impl FnOnce() -> T,
) -> &'l mut T {
    let i = *index.entry(id).or_insert_with(|| {
        list.push(make());
        list.len() - 1
    });
    &mut list[i]
}

fn slot_text(stage_title: &str, s: &SlotPlan) -> String {
    let s = crate::plan::display_slot(s);
    let mut lines = vec![heading(&format!("{stage_title} · {}", s.slot.label(Lang::current())))];
    let bases = plain_all(&s.base_types_ko);
    if !bases.is_empty() {
        lines.push(grey(&tr_format!("베이스: {}", "Bases: {}", bases.join(", "))));
    }
    lines.extend(plain_all(&s.wanted_mods_ko).iter().enumerate().map(|(i, m)| format!("{}. {m}", i + 1)));
    let avoid = plain_all(&s.avoid_ko);
    if !avoid.is_empty() {
        lines.push(red(&tr_format!("피할 것: {}", "Avoid: {}", avoid.join(", "))));
    }
    lines.extend(s.note_ko.as_deref().and_then(plain_opt));
    lines.join("\n")
}

pub fn to_build_file(plan: &ResolvedPlan) -> BuildFile {
    // Passives: one entry per node, intervals merged across stages, text from the first stage it is a target in.
    let mut passives = Vec::new();
    let mut passive_at = HashMap::new();
    for stage in &plan.stages {
        let n = stage.targets.len();
        for (k, t) in stage.targets.iter().enumerate() {
            let text = with_note(heading(&tr_format!("{} 목표 {}/{}", "{} Target {}/{}", stage.title_ko, k + 1, n)), t.note_ko.as_deref());
            let p = upsert(&mut passives, &mut passive_at, &t.node_id, || BuildPassive {
                id: t.node_id.clone(),
                level_interval: stage.levels,
                additional_text: None,
            });
            merge(&mut p.level_interval, stage.levels);
            p.additional_text.get_or_insert(text);
        }
        for id in &stage.tree_nodes {
            let p = upsert(&mut passives, &mut passive_at, id, || BuildPassive {
                id: id.clone(),
                level_interval: stage.levels,
                additional_text: None,
            });
            merge(&mut p.level_interval, stage.levels);
        }
    }

    // Skills: one entry per gem; the interval starts at from_level; supports merged the same way.
    let mut skills = Vec::new();
    let mut skill_at = HashMap::new();
    for stage in &plan.stages {
        let [start, end] = stage.levels;
        for s in &stage.skills {
            let interval = [s.from_level.max(start), end];
            let k = upsert(&mut skills, &mut skill_at, &s.game_id, || BuildSkill {
                id: s.game_id.clone(),
                level_interval: interval,
                additional_text: None,
                support_skills: Vec::new(),
            });
            merge(&mut k.level_interval, interval);
            // Holds the first note until every stage is merged; the heading is added below.
            if k.additional_text.is_none() {
                k.additional_text = s.note_ko.as_deref().and_then(plain_opt);
            }
            for sup in &s.supports {
                match k.support_skills.iter_mut().find(|x| x.id == sup.game_id) {
                    Some(x) => merge(&mut x.level_interval, interval),
                    None => k.support_skills.push(BuildSupport { id: sup.game_id.clone(), level_interval: interval }),
                }
            }
        }
    }
    for k in &mut skills {
        let note = k.additional_text.take();
        k.additional_text = Some(with_note(gold(&tr_format!("{}레벨부터", "From Lv. {}", k.level_interval[0])), note.as_deref()));
    }

    let inventory_slots = plan
        .stages
        .iter()
        .flat_map(|stage| {
            stage.slots.iter().map(move |s| BuildInventorySlot {
                inventory_id: s.slot.inventory_id().to_string(),
                level_interval: stage.levels,
                additional_text: slot_text(&stage.title_ko, s),
            })
        })
        .collect();

    let src = &plan.plan;
    BuildFile {
        name: plain(&src.name),
        author: author().to_string(),
        link: src.sources.iter().map(|s| s.trim()).find(|s| !s.is_empty()).map(str::to_string),
        description: tr_format!(
            "{}\n조사: {} · 기준 패치 {}", "{}\nResearched by: {} · Patch {}",
            plain(&src.summary_ko),
            plain(&src.researched_by),
            plain(&src.patch)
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
    let safe = if safe.is_empty() { tr!("빌드", "Build") } else { safe };
    format!("{}{safe}.build", file_prefix())
}

/// `<Documents>\My Games\Path of Exile 2\BuildPlanner`, when the game has created its `Path of Exile 2` folder.
pub fn build_planner_dir() -> Option<PathBuf> {
    let game = dirs::document_dir()?.join("My Games").join("Path of Exile 2");
    game.is_dir().then(|| game.join("BuildPlanner"))
}

#[derive(Debug)]
pub enum WriteError {
    /// A different file already occupies this name.
    NotOurs(PathBuf),
    Io(io::Error),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::NotOurs(p) => write!(f, "{}", tr_format!("'{}' 파일이 이미 있어 덮어쓰지 않았어요.", "'{}' already exists and was not overwritten.", p.display())),
            WriteError::Io(e) => write!(f, "{}", tr_format!("가이드 파일을 저장하지 못했어요: {e}", "Could not save guide file: {e}")),
        }
    }
}

impl std::error::Error for WriteError {}

impl From<io::Error> for WriteError {
    fn from(e: io::Error) -> Self {
        WriteError::Io(e)
    }
}

/// Publish a complete guide without ever replacing a file. A matching author alone cannot
/// distinguish our output from a user's edits. Sending identical content again is a no-op.
pub fn write_build(dir: &Path, f: &BuildFile) -> Result<PathBuf, WriteError> {
    std::fs::create_dir_all(dir)?;
    let target = dir.join(file_name(&f.name));
    let json = to_json(f);
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(json.as_bytes())?;
    match tmp.persist_noclobber(&target) {
        Ok(_) => Ok(target),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
            let same_size = target.symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() == json.len() as u64);
            if same_size && std::fs::read(&target).is_ok_and(|bytes| bytes == json.as_bytes()) {
                Ok(target)
            } else {
                Err(WriteError::NotOurs(target))
            }
        }
        Err(e) => Err(e.error.into()),
    }
}

#[derive(Debug, Serialize)]
pub struct GuideExport {
    pub path: PathBuf,
    pub copy: bool,
}

/// Keep the game menu name distinct too. Reuse the first identical copy on repeat sends.
pub fn export_guide(dir: &Path, mut guide: BuildFile) -> Result<GuideExport, WriteError> {
    let original = guide.name.clone();
    let mut copy = 0;
    loop {
        match write_build(dir, &guide) {
            Err(WriteError::NotOurs(_)) if copy < 100 => {
                copy += 1;
                guide.name = tr_format!("{original} (코치 사본 {copy})", "{original} (Coach Copy {copy})");
            }
            other => return other.map(|path| GuideExport { path, copy: copy != 0 }),
        }
    }
}
