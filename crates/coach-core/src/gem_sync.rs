//! Socketed gems in a character export. A levelling plan is never a record of ownership.
use crate::gamedata::{GameData, Gem};
use crate::progress::Marks;
use roxmltree::{Document, Node};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquippedGems {
    pub skills: BTreeSet<String>,
    pub supports: BTreeMap<String, BTreeSet<String>>,
}

impl EquippedGems {
    /// The stored manual checks stay separate. Only the view receives this union.
    pub fn merge_into(&self, marks: &mut Marks) {
        marks.gems_done.extend(self.skills.iter().cloned());
        for (skill, links) in &self.supports {
            marks.supports_done.entry(skill.clone()).or_default().extend(links.iter().cloned());
        }
    }

    pub fn links(&self) -> usize {
        self.supports.values().map(BTreeSet::len).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterGems {
    pub class: String,
    pub level: Option<u8>,
    pub equipped: EquippedGems,
}

fn enabled(node: Node<'_, '_>) -> bool {
    !node.attribute("enabled").is_some_and(|v| v.eq_ignore_ascii_case("false") || v == "0")
        && node.attribute("count") != Some("0")
}

fn resolve<'a>(node: Node<'_, '_>, data: &'a GameData) -> Option<&'a Gem> {
    let id = node.attribute("gemId").unwrap_or_default().trim();
    if !id.is_empty() {
        let found = data.find_gems(id);
        if let Some(exact) = found.iter().find(|g| g.game_id == id) {
            return Some(exact);
        }
        if let [only] = found.as_slice() {
            return Some(*only);
        }
    }
    // Some exporters use old PoB IDs or just the English name. Never use
    // substring matching or strip a support's Roman numeral.
    let name = node.attribute("nameSpec")?.trim();
    match data.find_gems(name).as_slice() {
        [gem] if gem.name.eq_ignore_ascii_case(name) => Some(*gem),
        _ => None,
    }
}

pub fn read(doc: &Document<'_>, data: &GameData) -> Option<CharacterGems> {
    let root = doc.root_element();
    let build = root.children().find(|n| n.has_tag_name("Build"))?;
    let skills = root.children().find(|n| n.has_tag_name("Skills"))?;
    let sets: Vec<_> = skills.children().filter(|n| n.has_tag_name("SkillSet")).collect();
    let active = match (sets.as_slice(), skills.attribute("activeSkillSet")) {
        ([], _) => skills,
        ([only], None) => *only,
        (_, Some(id)) => {
            let mut selected = sets.iter().filter(|n| n.attribute("id") == Some(id));
            let set = *selected.next()?;
            if selected.next().is_some() { return None; }
            set
        }
        _ => return None,
    };
    let mut equipped = EquippedGems::default();
    for group in active.children().filter(|n| n.has_tag_name("Skill") && enabled(*n)) {
        // Weapon defaults and abilities granted by items are not socketed skill gems.
        if group.attribute("source").is_some_and(|v| !v.trim().is_empty()) { continue; }
        let mut rows = group.children().filter(|n| n.has_tag_name("Gem"));
        let Some(first) = rows.next().filter(|n| enabled(*n)) else { continue };
        let Some(skill) = resolve(first, data).filter(|g| !g.support) else { continue };
        if skill.game_id.contains("SkillGemPlayerDefault") { continue; }
        let links: Vec<_> = rows.filter(|n| enabled(*n)).filter_map(|n| resolve(n, data)).collect();
        if links.iter().any(|g| !g.support) { continue; }
        equipped.skills.insert(skill.game_id.clone());
        for link in links {
            equipped.supports.entry(skill.game_id.clone()).or_default().insert(link.game_id.clone());
        }
    }
    if equipped.skills.is_empty() { return None; }
    Some(CharacterGems {
        class: build.attribute("className").unwrap_or_default().to_owned(),
        level: build.attribute("level").and_then(|s| s.parse().ok()),
        equipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gem_goals::board;
    use crate::{agents::EXAMPLE_PLAN, plan::check};

    fn parse(input: &str) -> Option<CharacterGems> {
        let xml = format!(r#"<PathOfBuilding2><Build className="Monk" level="17"/>{input}</PathOfBuilding2>"#);
        read(&Document::parse(&xml).unwrap(), GameData::bundled())
    }

    #[test]
    fn only_equipped_active_gems_and_exact_links_are_completed() {
        let imported = parse(r#"<Skills activeSkillSet="2">
          <SkillSet id="1"><Skill><Gem nameSpec="Barrage"/></Skill></SkillSet>
          <SkillSet id="2">
            <Skill><Gem gemId="Metadata/Items/Gem/SkillGemLightningRod"/><Gem nameSpec="Concentrated Area"/></Skill>
            <Skill><Gem nameSpec="Herald of Thunder"/><Gem nameSpec="Elemental Armament II"/></Skill>
            <Skill><Gem nameSpec="Freezing Salvo"/><Gem nameSpec="Concentrated Area" enabled="false"/></Skill>
            <Skill source="Default Attack"><Gem nameSpec="Bow Shot"/></Skill>
            <Skill enabled="false"><Gem nameSpec="Shroud"/></Skill>
            <Skill><Gem nameSpec="Unknown"/><Gem nameSpec="Rapid Attacks I"/></Skill>
            <Skill><Gem nameSpec="Ice Shot" count="0"/></Skill>
          </SkillSet></Skills>"#).unwrap();
        assert_eq!(imported.level, Some(17));
        assert_eq!((imported.equipped.skills.len(), imported.equipped.links()), (3, 2));
        let mut raw: serde_json::Value = serde_json::from_str(EXAMPLE_PLAN).unwrap();
        raw["stages"][0]["skills"] = serde_json::json!([
            {"gem":"Lightning Rod","supports":["Concentrated Area"],"from_level":1},
            {"gem":"Freezing Salvo","supports":["Concentrated Area"],"from_level":6},
            {"gem":"Herald of Thunder","supports":["Elemental Armament II"],"from_level":10},
            {"gem":"Barrage","supports":[],"from_level":14}
        ]);
        let plan = check(&raw.to_string(), GameData::bundled()).0.unwrap();
        let mut marks = Marks::default();
        imported.equipped.merge_into(&mut marks);
        let goals = board(&plan, &marks, 12).unwrap();
        assert_eq!(goals.now.len(), 1);
        assert_eq!(goals.now[0].name_en, "Freezing Salvo");
        assert!(!goals.now[0].need_skill);
        assert_eq!(goals.now[0].supports[0].name_en, "Concentrated Area");
        assert_eq!(goals.soon[0].name_en, "Barrage");
    }

    #[test]
    fn no_guess_on_empty_invalid_sets_or_orphan_supports() {
        for input in [
            "<Skills/>",
            r#"<Skills><Skill><Gem nameSpec="Innervate"/></Skill></Skills>"#,
            r#"<Skills activeSkillSet="9"><SkillSet id="1"><Skill><Gem nameSpec="Barrage"/></Skill></SkillSet></Skills>"#,
            r#"<Skills><SkillSet id="1"><Skill><Gem nameSpec="Barrage"/></Skill></SkillSet><SkillSet id="2"/></Skills>"#,
        ] {
            assert!(parse(input).is_none());
        }
        let direct = parse(r#"<Skills><Skill><Gem nameSpec="Lightning Arrow"/></Skill></Skills>"#).unwrap();
        assert_eq!(direct.equipped.skills.len(), 1);
    }
}
