//! Scheduled gem goals. These are the build's milestones, not inferred drops or ownership.
use crate::Lang;
use crate::plan::{ResolvedPlan, ResolvedSkill, ResolvedSupport};
use crate::progress::{current_stage, Marks};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const AHEAD: u8 = 3;
static SPIRIT: LazyLock<HashSet<&str>> =
    LazyLock::new(|| include_str!("../data/spirit-gems.txt").lines().collect());

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    #[serde(skip)]
    id: String,
    pub name: String,
    pub name_en: String,
    pub uncut_level: Option<u8>,
}

/// A gem named only to show it: the one a new support takes the place of, or a skill the build drops.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    pub name: String,
    pub name_en: String,
}

/// One support the skill should hold at this stage, in the plan's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Socket {
    pub name: String,
    pub name_en: String,
    pub done: bool,
}

/// One gem to cut and equip: the skill itself (`need_skill`), or the one support in `supports` on that skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    #[serde(skip)]
    id: String,
    pub name: String,
    pub name_en: String,
    pub uncut_level: Option<u8>,
    pub level: u8,
    pub spirit: bool,
    pub need_skill: bool,
    pub supports: Vec<Link>,
    /// The support's place among the skill's supports, from 1: it needs that many sockets. None for a skill.
    pub hole: Option<usize>,
    /// The support to take out for this one. Only one the player is known to have equipped.
    pub replaces: Option<Named>,
    /// Every support of the skill at this stage, so the card can show what is in already.
    pub sockets: Vec<Socket>,
    pub hint: Option<String>,
}

impl Goal {
    /// Only change what was actually listed, including when undoing an action.
    pub fn mark(&self, marks: &mut Marks, done: bool) {
        if self.need_skill {
            if done {
                marks.gems_done.insert(self.id.clone());
            } else {
                marks.gems_done.remove(&self.id);
            }
        }
        for link in &self.supports {
            marks.set_support(&self.id, &link.id, done);
        }
    }

    /// The gem this goal is about: the support, or the skill.
    pub fn gem_name(&self) -> &str {
        self.supports.first().map_or(&self.name, |s| &s.name)
    }

    pub fn complete(&self, marks: &Marks) -> bool {
        (!self.need_skill || marks.gems_done.contains(&self.id))
            && self
                .supports
                .iter()
                .all(|s| marks.support_done(&self.id, &s.id))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Board {
    pub level: u8,
    pub now: Vec<Goal>,
    pub soon: Vec<Goal>,
    pub later: Option<Goal>,
}

impl Board {
    pub fn approaching(&self) -> bool {
        !self.soon.is_empty() || self.now.iter().any(|g| g.level == self.level)
    }
}

// Some plans provide Korean support names in a final, ordered "A → B" line.
// Accept only an exact match to the link count. Never split arbitrary advice into names.
fn aliases(skill: &ResolvedSkill) -> Vec<&str> {
    let Some((_, last)) = skill
        .note_ko
        .as_deref()
        .and_then(|n| n.trim().rsplit_once('\n'))
    else {
        return Vec::new();
    };
    let names: Vec<_> = last.split('→').map(str::trim).collect();
    if names.len() == skill.supports.len()
        && names.iter().all(|s| {
            !s.is_empty()
                && s.chars().count() <= 24
                && s.chars().any(|c| ('가'..='힣').contains(&c))
                && !s.ends_with(['요', '다'])
                && s.chars().all(|c| c.is_alphanumeric() || " '-".contains(c))
        })
    {
        names
    } else {
        Vec::new()
    }
}

/// "Rapid Attacks" of "Rapid Attacks II": tiers of one support never sit in a skill together.
fn family(name: &str) -> &str {
    match name.rsplit_once(' ') {
        Some((base, tier)) if !tier.is_empty() && tier.chars().all(|c| matches!(c, 'I' | 'V')) => base,
        _ => name,
    }
}

/// What each support that is new to the skill at `stage` takes the place of, by position: another tier of the same
/// support first, then whatever else the skill drops, in order. Compared with the last earlier stage using the skill.
fn replaced<'a>(plan: &'a ResolvedPlan, stage: usize, skill: &ResolvedSkill) -> (Option<&'a ResolvedSkill>, HashMap<usize, &'a ResolvedSupport>) {
    let before = plan.stages[..stage].iter().rev().find_map(|s| s.skills.iter().find(|k| k.game_id == skill.game_id));
    let Some(before) = before else { return (None, HashMap::new()) };
    let has = |list: &[ResolvedSupport], id: &str| list.iter().any(|s| s.game_id == id);
    let mut dropped: Vec<_> = before.supports.iter().filter(|s| !has(&skill.supports, &s.game_id)).collect();
    let fresh: Vec<_> = skill.supports.iter().enumerate().filter(|(_, s)| !has(&before.supports, &s.game_id)).collect();
    let mut out = HashMap::new();
    for (i, s) in &fresh {
        if let Some(at) = dropped.iter().position(|d| family(&d.name_en) == family(&s.name_en)) {
            out.insert(*i, dropped.remove(at));
        }
    }
    for (i, _) in &fresh {
        if !dropped.is_empty() && !out.contains_key(i) {
            out.insert(*i, dropped.remove(0));
        }
    }
    (Some(before), out)
}

/// The skill's supports by the names its plan note gives, else in English.
fn support_names(skill: &ResolvedSkill) -> Vec<String> {
    let names = if Lang::current() == Lang::Ko { aliases(skill) } else { Vec::new() };
    skill.supports.iter().enumerate().map(|(i, s)| names.get(i).copied().unwrap_or(&s.name_en).to_owned()).collect()
}

fn support_named(skill: &ResolvedSkill, support: &ResolvedSupport) -> Named {
    let at = skill.supports.iter().position(|s| s.game_id == support.game_id);
    let name = at.and_then(|i| support_names(skill).into_iter().nth(i)).unwrap_or_else(|| support.name_en.clone());
    Named { name, name_en: support.name_en.clone() }
}

fn skill_name(skill: &ResolvedSkill) -> String {
    Lang::current().display(skill.name_ko.as_deref(), &skill.name_en).into()
}

/// ResolvedSkill.from_level is the *first* use of the base gem. A new support on
/// a repeated skill starts at its own stage boundary. Only show current links,
/// and never repeat a carried link in the upcoming list.
pub fn board(plan: &ResolvedPlan, marks: &Marks, level: u8) -> Option<Board> {
    let current = current_stage(plan, level)?;
    let mut seen = HashSet::new();
    let mut links = HashMap::new();
    let mut now = Vec::new();
    let mut future = Vec::new();
    for (index, stage) in plan.stages.iter().enumerate() {
        for skill in &stage.skills {
            let id = skill.game_id.as_str();
            let at = skill.from_level.max(stage.levels[0]);
            let active = index == current && at <= level;
            let first = seen.insert(id);
            let need_skill = (active || first) && !marks.gems_done.contains(id);
            let mut due = if need_skill { skill.from_level } else { 0 };
            let mut pending = Vec::new();
            for (i, support) in skill.supports.iter().enumerate() {
                let key = (id, support.game_id.as_str());
                let fresh = !links.contains_key(&key);
                let start = *links.entry(key).or_insert(at);
                if (active || fresh) && !marks.support_done(id, key.1) {
                    due = due.max(start);
                    pending.push((i, support));
                }
            }
            if index < current || (!need_skill && pending.is_empty()) {
                continue;
            }
            let names = support_names(skill);
            let spirit = SPIRIT.contains(id);
            let (before, swaps) = replaced(plan, index, skill);
            let goal = Goal {
                id: id.into(),
                name: skill_name(skill),
                name_en: skill.name_en.clone(),
                level: due,
                uncut_level: skill.uncut_level,
                spirit,
                need_skill: true,
                supports: Vec::new(),
                hole: None,
                replaces: None,
                sockets: skill
                    .supports
                    .iter()
                    .zip(&names)
                    .map(|(s, name)| Socket {
                        name: name.clone(),
                        name_en: s.name_en.clone(),
                        done: marks.support_done(id, &s.game_id),
                    })
                    .collect(),
                hint: skill
                    .note_ko
                    .as_deref()
                    .and_then(|n| n.lines().next())
                    .filter(|s| spirit && need_skill && (s.contains("정신력") || s.to_ascii_lowercase().contains("spirit")))
                    .map(|s| s.split('.').next().unwrap_or_default().trim().to_owned()),
            };
            // One gem at a time, the skill before its supports; all carry the group's level, so sorting keeps them together.
            let links = pending.into_iter().map(|(i, s)| Goal {
                need_skill: false,
                supports: vec![Link {
                    id: s.game_id.clone(),
                    name: names[i].clone(),
                    name_en: s.name_en.clone(),
                    uncut_level: s.uncut_level,
                }],
                hole: Some(i + 1),
                replaces: before
                    .zip(swaps.get(&i))
                    .filter(|(_, old)| marks.support_done(id, &old.game_id))
                    .map(|(skill, old)| support_named(skill, old)),
                hint: None,
                ..goal.clone()
            });
            let steps = need_skill.then(|| goal.clone()).into_iter().chain(links);
            if active {
                now.extend(steps);
            } else if due > level {
                future.extend(steps);
            }
        }
    }
    now.sort_by_key(|g| std::cmp::Reverse(g.level));
    future.sort_by_key(|g| g.level);
    let split = future.partition_point(|g| g.level <= level.saturating_add(AHEAD));
    let later = if split == 0 {
        future.first().cloned()
    } else {
        None
    };
    future.truncate(split);
    Some(Board {
        level,
        now,
        soon: future,
        later,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GemState {
    /// Marked by hand or read from the character's PoB code.
    Done,
    /// To equip at this level.
    Now,
    /// Of the current stage, but from a later level.
    Later,
    /// New at a later stage.
    Add,
    /// At a later stage, unchanged from the one before.
    Keep,
    /// Of a stage the character has passed, and not known to be equipped.
    Past,
}

/// One gem of the build guide's socket board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardGem {
    pub game_id: String,
    pub name: String,
    pub name_en: String,
    pub uncut_level: Option<u8>,
    pub state: GemState,
    /// Its turn from 1: among what to do now (the overlay's order), or among a later stage's changes.
    pub order: Option<usize>,
    pub replaces: Option<Named>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSkill {
    #[serde(flatten)]
    pub gem: BoardGem,
    pub spirit: bool,
    pub level: u8,
    pub supports: Vec<BoardGem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageGems {
    pub skills: Vec<BoardSkill>,
    /// Skills of the stage before that this one no longer uses.
    pub gone: Vec<Named>,
}

/// Every stage's skills with the supports in their sockets, and what changes from stage to stage.
pub fn stage_gems(plan: &ResolvedPlan, marks: &Marks, level: u8) -> Vec<StageGems> {
    let now = board(plan, marks, level).map(|b| b.now).unwrap_or_default();
    let turn = |skill: &str, support: Option<&str>| {
        now.iter().position(|g| g.id == skill && g.supports.first().map(|s| s.id.as_str()) == support).map(|i| i + 1)
    };
    let current = current_stage(plan, level);
    let mut stages = Vec::new();
    for (index, stage) in plan.stages.iter().enumerate() {
        let mut added = 0;
        let mut place = |skill: &str, support: Option<&str>, done: bool, fresh: bool| {
            if current == Some(index) {
                let order = turn(skill, support);
                return (if done { GemState::Done } else if order.is_some() { GemState::Now } else { GemState::Later }, order);
            }
            if stage.levels[1] < level {
                return (if done { GemState::Done } else { GemState::Past }, None);
            }
            if !fresh { return (GemState::Keep, None); }
            if done { return (GemState::Done, None); }
            added += 1;
            (GemState::Add, Some(added))
        };
        let skills = stage.skills.iter().map(|skill| {
            let id = skill.game_id.as_str();
            let (before, swaps) = replaced(plan, index, skill);
            // "Unchanged" means from the stage just before: a skill that comes back is equipped again.
            let carried = index > 0 && plan.stages[index - 1].skills.iter().any(|k| k.game_id == id);
            let (state, order) = place(id, None, marks.gems_done.contains(id), !carried);
            let gem = BoardGem {
                game_id: id.into(), name: skill_name(skill), name_en: skill.name_en.clone(),
                uncut_level: skill.uncut_level, state, order, replaces: None,
            };
            let supports = skill.supports.iter().zip(support_names(skill)).enumerate().map(|(i, (s, name))| {
                let done = marks.support_done(id, &s.game_id);
                let fresh = !carried || before.is_none_or(|b| b.supports.iter().all(|old| old.game_id != s.game_id));
                let (state, order) = place(id, Some(&s.game_id), done, fresh);
                // Later stages follow the plan. For now, only name a gem the player really has in.
                let replaces = before.filter(|_| carried).zip(swaps.get(&i)).filter(|(_, old)| match state {
                    GemState::Add => true,
                    GemState::Now | GemState::Later => marks.support_done(id, &old.game_id),
                    _ => false,
                });
                BoardGem {
                    game_id: s.game_id.clone(), name, name_en: s.name_en.clone(), uncut_level: s.uncut_level,
                    state, order, replaces: replaces.map(|(skill, old)| support_named(skill, old)),
                }
            }).collect();
            BoardSkill { gem, spirit: SPIRIT.contains(id), level: skill.from_level.max(stage.levels[0]), supports }
        }).collect();
        let gone = index.checked_sub(1).map(|i| &plan.stages[i].skills).into_iter().flatten()
            .filter(|old| stage.skills.iter().all(|k| k.game_id != old.game_id))
            .map(|old| Named { name: skill_name(old), name_en: old.name_en.clone() })
            .collect();
        stages.push(StageGems { skills, gone });
    }
    stages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        agents::EXAMPLE_PLAN,
        gamedata::GameData,
        plan::{check, ResolvedSupport},
    };

    fn example() -> ResolvedPlan {
        let mut p = check(EXAMPLE_PLAN, GameData::bundled()).0.unwrap();
        let sk = |name: &str, level, links: &[&str]| ResolvedSkill {
            game_id: format!("Metadata/Items/Gems/SkillGem{name}"),
            name_en: name.into(),
            name_ko: None,
            from_level: level,
            uncut_level: None,
            note_ko: None,
            supports: links
                .iter()
                .map(|s| ResolvedSupport {
                    game_id: s.to_string(),
                    uncut_level: None,
                    name_en: s.to_string(),
                })
                .collect(),
        };
        let a = sk("HeraldOfThunder", 10, &[]);
        let b = sk("Barrage", 14, &["Speed"]);
        p.stages[0].levels = [1, 14];
        p.stages[0].skills = vec![a, b.clone()];
        p.stages[1].levels = [15, 60];
        let mut c = sk("HeraldOfThunder", 10, &["Speed"]);
        c.note_ko = Some("정신력 30 확인.\n속도".into());
        p.stages[1].skills = vec![c, b, sk("FreezingMark", 22, &[])];
        p
    }

    #[test]
    fn cutting_levels_are_independent_of_build_timing_and_link_names() {
        let mut raw: serde_json::Value = serde_json::from_str(EXAMPLE_PLAN).unwrap();
        raw["stages"][0]["skills"] = serde_json::json!([
            {"gem":"Herald of Thunder","supports":[],"from_level":10,"name_ko":"천둥의 전령"},
            {"gem":"Barrage","supports":["Second Wind I"],"from_level":14,"name_ko":"연발 사격"}
        ]);
        raw["stages"][1]["skills"] = serde_json::json!([
            {"gem":"Herald of Thunder","supports":["Elemental Armament II"],"name_ko":"천둥의 전령"}
        ]);
        let plan = check(&raw.to_string(), GameData::bundled()).0.unwrap();
        let marks = Marks::default();
        let view = board(&plan, &marks, 12).unwrap();
        assert!(view.now[0].spirit);
        assert_eq!(view.now[0].uncut_level, Some(4));
        let skill = &view.soon[0];
        assert_eq!((skill.level, skill.uncut_level), (14, Some(5)));
        assert_eq!((view.soon[1].level, view.soon[1].supports[0].uncut_level), (14, Some(2)));
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["soon"][0]["uncutLevel"], 5);
        assert_eq!(json["soon"][1]["supports"][0]["uncutLevel"], 2);
        let step = board(&plan, &marks, 29).unwrap();
        assert!(!step.soon[0].need_skill);
        assert_eq!(step.soon[0].supports[0].uncut_level, Some(2));
        assert_eq!(board(&plan, &marks, 15).unwrap().now[0].uncut_level, Some(5));
    }

    #[test]
    fn no_level_is_fabricated_for_granted_skills_or_unknown_data() {
        let data = GameData::bundled();
        assert_eq!(data.find_gems("Into the Breach")[0].uncut_level, None);
        let goals = board(&example(), &Marks::default(), 12).unwrap();
        assert_eq!(goals.soon[0].uncut_level, None);
        assert_eq!(goals.soon[1].supports[0].uncut_level, None);
    }

    #[test]
    fn next_three_levels_cross_stages_but_do_not_repeat_unchanged_links() {
        let plan = example();
        let marks = Marks::default();
        let view = board(&plan, &marks, 12).unwrap();
        assert_eq!(view.now.len(), 1);
        assert!(view.now[0].spirit);
        assert_eq!(view.soon.len(), 3);
        assert_eq!((view.soon[0].level, view.soon[1].level), (14, 14));
        assert!(!view.soon[0].spirit && view.soon[0].need_skill && !view.soon[1].need_skill);
        assert_eq!(view.soon[2].level, 15);
        assert!(!view.soon[2].need_skill);
        assert_eq!(view.soon[2].supports[0].name, "속도");
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["soon"][2]["nameEn"], "HeraldOfThunder");
        assert_eq!(json["soon"][2]["supports"][0]["nameEn"], "Speed");
        assert!(view.approaching());
        assert_eq!(board(&plan, &marks, 14).unwrap().now[0].name, "Barrage");
        assert!(board(&plan, &marks, 0).is_none());
        assert!(board(&plan, &marks, 61).is_none());
    }

    #[test]
    fn completion_is_per_link_and_undo_restores_only_the_visible_work() {
        let plan = example();
        let mut marks = Marks::default();
        board(&plan, &marks, 10).unwrap().now[0].mark(&mut marks, true);
        let view = board(&plan, &marks, 14).unwrap();
        assert_eq!(view.now.iter().map(Goal::gem_name).collect::<Vec<_>>(), ["Barrage", "Speed"]);
        assert_eq!((view.now[1].hole, view.now[1].sockets[0].done), (Some(1), false));
        view.now[0].mark(&mut marks, true);
        let view = board(&plan, &marks, 14).unwrap();
        assert_eq!(view.now.len(), 1);
        assert!(!view.now[0].need_skill);
        view.now[0].mark(&mut marks, true);
        let view = board(&plan, &marks, 15).unwrap();
        assert_eq!(view.now.len(), 1);
        let action = &view.now[0];
        assert_eq!(action.name, "HeraldOfThunder");
        assert!(!action.need_skill && action.spirit);
        assert_eq!(action.level, 15);
        assert!(view.approaching());
        action.mark(&mut marks, true);
        let saved = serde_json::to_string(&marks).unwrap();
        let mut marks: Marks = serde_json::from_str(&saved).unwrap();
        assert!(action.complete(&marks));
        let all = board(&plan, &marks, 15).unwrap();
        assert!(all.now.is_empty() && all.soon.is_empty() && !all.approaching());
        assert_eq!(all.later.unwrap().level, 22);
        action.mark(&mut marks, false);
        assert_eq!(marks.gems_done.len(), 2);
        assert_eq!(board(&plan, &marks, 15).unwrap(), view);
    }

    fn tiers() -> ResolvedPlan {
        let mut p = example();
        let sup = |name: &str| ResolvedSupport { game_id: name.into(), uncut_level: Some(1), name_en: name.into() };
        let mut shot = p.stages[1].skills[2].clone();
        shot.game_id = "shot".into();
        shot.name_en = "Shot".into();
        shot.from_level = 1;
        shot.supports = vec![sup("Rapid I"), sup("Focus"), sup("Armament I")];
        p.stages[0].skills = vec![shot.clone(), p.stages[0].skills[0].clone()];
        shot.supports = vec![sup("Armament II"), sup("Rapid II"), sup("Focus"), sup("Embitter")];
        shot.note_ko = Some("주력\n원소 병기 II → 빠른 공격 II → 집중 → 혹독".into());
        p.stages[1].skills = vec![shot];
        p
    }

    #[test]
    fn a_new_support_names_the_one_it_replaces_only_when_that_one_is_in() {
        let plan = tiers();
        let mut marks = Marks::default();
        marks.gems_done.insert("shot".into());
        let view = board(&plan, &marks, 15).unwrap();
        assert!(view.now.iter().all(|g| g.replaces.is_none()));
        for s in ["Rapid I", "Focus", "Armament I"] { marks.set_support("shot", s, true); }
        let view = board(&plan, &marks, 15).unwrap();
        let steps: Vec<_> = view.now.iter().map(|g| (g.gem_name(), g.hole, g.replaces.as_ref().map(|r| r.name_en.as_str()))).collect();
        assert_eq!(steps, [
            ("원소 병기 II", Some(1), Some("Armament I")), ("빠른 공격 II", Some(2), Some("Rapid I")), ("혹독", Some(4), None),
        ]);
        assert_eq!(view.now[0].sockets.iter().map(|s| s.done).collect::<Vec<_>>(), [false, false, true, false]);
    }

    #[test]
    fn the_socket_board_follows_the_overlays_order_and_the_plans_changes() {
        let plan = tiers();
        let mut marks = Marks::default();
        marks.gems_done.insert("shot".into());
        marks.set_support("shot", "Rapid I", true);
        // A later stage: what is added, replaced, kept and dropped, whatever the player has now.
        let ahead = stage_gems(&plan, &marks, 5);
        let next = &ahead[1].skills[0];
        assert_eq!(next.gem.state, GemState::Keep);
        let row = |s: &BoardSkill| s.supports.iter().map(|g| (g.state, g.order, g.replaces.as_ref().map(|r| r.name_en.clone()))).collect::<Vec<_>>();
        assert_eq!(row(next), [
            (GemState::Add, Some(1), Some("Armament I".into())), (GemState::Add, Some(2), Some("Rapid I".into())),
            (GemState::Keep, None, None), (GemState::Add, Some(3), None),
        ]);
        assert_eq!(ahead[1].gone[0].name_en, "HeraldOfThunder");
        // The current stage: done, now in the overlay's order, and from a later level.
        let here = &ahead[0];
        assert_eq!(here.skills[0].gem.state, GemState::Done);
        assert_eq!(row(&here.skills[0])[..2], [(GemState::Done, None, None), (GemState::Now, Some(1), None)]);
        assert_eq!((here.skills[1].gem.state, here.skills[1].level), (GemState::Later, 10));
        // A passed stage claims nothing about gems that were never marked.
        let passed = stage_gems(&plan, &marks, 15);
        assert_eq!(row(&passed[0].skills[0])[1].0, GemState::Past);
        for (i, goal) in board(&plan, &marks, 15).unwrap().now.iter().enumerate() {
            let gem = passed[1].skills[0].supports.iter().find(|g| g.name == goal.gem_name()).unwrap();
            assert_eq!((gem.order, &gem.replaces), (Some(i + 1), &goal.replaces));
        }
        let json = serde_json::to_value(&passed[1]).unwrap();
        assert_eq!(json["skills"][0]["supports"][0]["state"], "now");
        assert_eq!(json["skills"][0]["gameId"], "shot");
        // No level yet: nothing is due, and no stage is behind the character.
        assert!(stage_gems(&plan, &Marks::default(), 0).iter().flat_map(|s| &s.skills).all(|s| s.gem.state != GemState::Past && s.gem.state != GemState::Now));
    }

    #[test]
    fn uncertain_translations_and_granted_skills_do_not_guess() {
        let mut p = example();
        let skill = &mut p.stages[1].skills[0];
        skill.note_ko = Some("보스전\n활 공격 전에 사용하세요.".into());
        let view = board(&p, &Marks::default(), 15).unwrap();
        assert_eq!(view.now[1].supports[0].name, "Speed");
        let data = GameData::bundled();
        let banner = data.find_gems("War Banner");
        assert!(SPIRIT.contains(banner[0].game_id.as_str()));
        assert!(!SPIRIT.contains("Metadata/Items/Gems/SkillGemAscendancyIntoTheBreach"));
    }
}
