//! Scheduled gem goals. These are the build's milestones, not inferred drops or ownership.
use crate::Lang;
use crate::plan::{ResolvedPlan, ResolvedSkill};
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

/// One row is one skill and the links still needed on that skill at this milestone.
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

    pub fn len_visible(&self) -> usize {
        self.now.len() + self.soon.len()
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
            let names = if Lang::current() == Lang::Ko { aliases(skill) } else { Vec::new() };
            let spirit = SPIRIT.contains(id);
            let goal = Goal {
                id: id.into(),
                name: Lang::current().display(skill.name_ko.as_deref(), &skill.name_en).into(),
                name_en: skill.name_en.clone(),
                level: due,
                uncut_level: skill.uncut_level,
                spirit,
                need_skill,
                supports: pending
                    .into_iter()
                    .map(|(i, s)| Link {
                        id: s.game_id.clone(),
                        name: names.get(i).copied().unwrap_or(&s.name_en).into(),
                        name_en: s.name_en.clone(),
                        uncut_level: s.uncut_level,
                    })
                    .collect(),
                hint: skill
                    .note_ko
                    .as_deref()
                    .and_then(|n| n.lines().next())
                    .filter(|s| spirit && need_skill && (s.contains("정신력") || s.to_ascii_lowercase().contains("spirit")))
                    .map(|s| s.split('.').next().unwrap_or_default().trim().to_owned()),
            };
            if active {
                now.push(goal);
            } else if due > level {
                future.push(goal);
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
        assert_eq!(skill.supports[0].uncut_level, Some(2));
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["soon"][0]["uncutLevel"], 5);
        assert_eq!(json["soon"][0]["supports"][0]["uncutLevel"], 2);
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
        assert_eq!(goals.soon[0].supports[0].uncut_level, None);
    }

    #[test]
    fn next_three_levels_cross_stages_but_do_not_repeat_unchanged_links() {
        let plan = example();
        let marks = Marks::default();
        let view = board(&plan, &marks, 12).unwrap();
        assert_eq!(view.now.len(), 1);
        assert!(view.now[0].spirit);
        assert_eq!(view.soon.len(), 2);
        assert_eq!(view.soon[0].level, 14);
        assert!(!view.soon[0].spirit);
        assert_eq!(view.soon[1].level, 15);
        assert!(!view.soon[1].need_skill);
        assert_eq!(view.soon[1].supports[0].name, "속도");
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["soon"][1]["nameEn"], "HeraldOfThunder");
        assert_eq!(json["soon"][1]["supports"][0]["nameEn"], "Speed");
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
        assert_eq!(view.now.len(), 1);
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

    #[test]
    fn uncertain_translations_and_granted_skills_do_not_guess() {
        let mut p = example();
        let skill = &mut p.stages[1].skills[0];
        skill.note_ko = Some("보스전\n활 공격 전에 사용하세요.".into());
        let view = board(&p, &Marks::default(), 15).unwrap();
        assert_eq!(view.now[0].supports[0].name, "Speed");
        let data = GameData::bundled();
        let banner = data.find_gems("War Banner");
        assert!(SPIRIT.contains(banner[0].game_id.as_str()));
        assert!(!SPIRIT.contains("Metadata/Items/Gems/SkillGemAscendancyIntoTheBreach"));
    }
}
