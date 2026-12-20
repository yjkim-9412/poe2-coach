//! The last confirmed gem set follows the same log, character and build as gear comparison.
use crate::{commands::AppState, gear, store};
use coach_core::{
    gamedata::GameData,
    gem_sync::{CharacterGems, EquippedGems},
    progress::Marks,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

const FILE: &str = "shared/character-gems.json";

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    at: i64,
    level: Option<u8>,
    gems: EquippedGems,
}

#[derive(Default)]
pub struct Cache {
    entries: BTreeMap<String, Entry>,
    warnings: BTreeMap<String, (&'static str, &'static str)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub at: Option<i64>,
    pub level: Option<u8>,
    pub skills: usize,
    pub links: usize,
    pub warning: Option<&'static str>,
}

impl Cache {
    pub fn load(dir: &Path) -> Self {
        let entries = std::fs::read(dir.join(FILE)).ok()
            .and_then(|s| serde_json::from_slice(&s).ok()).unwrap_or_default();
        Self { entries, ..Default::default() }
    }

    fn set(&mut self, dir: &Path, key: &str, value: Entry) -> Result<(), String> {
        let mut next = self.entries.clone();
        next.insert(key.into(), value);
        store::save_json(&dir.join(FILE), &next).map_err(|e| tr_format!("젬을 저장하지 못했어요. {e}", "Could not save equipped gems: {e}"))?;
        self.entries = next;
        self.warnings.remove(key);
        Ok(())
    }

    pub fn apply(&self, key: &str, marks: &mut Marks) -> Status {
        let mut status = Status { warning: self.warnings.get(key).map(|&(ko, en)| tr!(ko, en)), ..Status::default() };
        if let Some(entry) = self.entries.get(key) {
            entry.gems.merge_into(marks);
            status.at = Some(entry.at);
            status.level = entry.level;
            status.skills = entry.gems.skills.len();
            status.links = entry.gems.links();
        }
        status
    }

    // A manual uncheck can put a single goal back until the next real import.
    pub fn uncheck(&mut self, dir: &Path, key: &str, skill: &str, link: Option<&str>) -> Result<(), String> {
        let Some(mut entry) = self.entries.get(key).cloned() else { return Ok(()) };
        let changed = match link {
            Some(id) => entry.gems.supports.get_mut(skill).is_some_and(|s| s.remove(id)),
            None => entry.gems.skills.remove(skill),
        };
        if changed { self.set(dir, key, entry)?; }
        Ok(())
    }

    fn update(&mut self, dir: &Path, key: &str, class: &str, data: Option<CharacterGems>) {
        let Some(data) = data else {
            self.warnings.insert(key.into(), ("장착 젬을 확인하지 못해 이전 기록을 유지했어요.", "Could not read equipped gems; kept the previous record."));
            return;
        };
        if class.is_empty() || !class.eq_ignore_ascii_case(&data.class) {
            self.warnings.insert(key.into(), ("캐릭터 직업과 빌드가 달라 젬은 반영하지 않았어요.", "Character class does not match the selected build; gems were not updated."));
            return;
        }
        let entry = Entry { at: chrono::Utc::now().timestamp(), level: data.level, gems: data.equipped };
        if self.set(dir, key, entry).is_err() {
            self.warnings.insert(key.into(), ("젬을 저장하지 못해 이전 기록을 유지했어요.", "Could not save gems; kept the previous record."));
        }
    }
}

pub fn sync(state: &AppState, key: Option<&str>, gems: Option<CharacterGems>) {
    let Some(key) = key else { return };
    let Some((_, plan)) = state.selected_plan() else { return };
    if gear::owner(state).as_deref() != Some(key) { return; }
    let class = GameData::bundled().ascendancy(&plan.ascendancy_id).map_or("", |a| &a.class);
    state.gem_cache.lock().unwrap().update(&state.data_dir, key, class, gems);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_manual_corrections_replacement_and_character_isolation() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let mut cache = Cache::default();
        let key = gear::owner_key(Path::new("Client.txt"), "private_name", "test.json");
        let mut manual = Marks::default();
        manual.gems_done.insert("manual".into());
        manual.set_support("manual", "speed", true);
        let data = CharacterGems {
            level: Some(17), class: "Monk".into(),
            equipped: EquippedGems {
                skills: ["bow".into()].into(),
                supports: [("bow".into(), ["speed".into()].into())].into(),
            },
        };
        cache.update(dir, &key, "Monk", Some(data.clone()));
        let mut cache = Cache::load(dir);
        let view = |c: &Cache, k: &str| {
            let mut marks = manual.clone();
            c.apply(k, &mut marks);
            marks
        };
        assert!(view(&cache, &key).support_done("bow", "speed"));
        assert!(view(&cache, &key).support_done("manual", "speed"));
        assert!(!view(&cache, "other").gems_done.contains("bow"));
        cache.update(dir, &key, "Monk", None);
        cache.update(dir, &key, "Witch", Some(data.clone()));
        assert!(view(&cache, &key).gems_done.contains("bow"));
        cache.uncheck(dir, &key, "bow", Some("speed")).unwrap();
        assert!(!view(&Cache::load(dir), &key).support_done("bow", "speed"));
        cache.update(dir, &key, "Monk", Some(data.clone()));
        assert!(view(&cache, &key).support_done("bow", "speed"));
        let next = EquippedGems { skills: ["new".into()].into(), ..Default::default() };
        cache.update(dir, &key, "Monk", Some(CharacterGems { equipped: next, ..data }));
        assert!(!view(&cache, &key).gems_done.contains("bow"));
        assert!(view(&cache, &key).gems_done.contains("manual"));
        assert!(!std::fs::read_to_string(dir.join(FILE)).unwrap().contains("private_name"));
    }
}
