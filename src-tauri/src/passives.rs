//! The log gives changes, not a complete tree. Keep the last change per node
//! separate from the player's PoB snapshot and manual checks.
use crate::store;
use coach_core::classes::class_matches;
use coach_core::gamedata::GameData;
use coach_core::log::LogEvent;
use coach_core::progress::Marks;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

type Stamp = (String, u64); // Client wall time and millisecond tick within that second.

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Baseline {
    owner: Option<String>,
    through: Stamp,
}

#[derive(Clone, Serialize, Deserialize)]
struct Change {
    at: Stamp,
    level: u8,
    class: String,
    allocated: bool,
    name: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Cache {
    by_player: HashMap<String, HashMap<String, Change>>,
}

struct Player {
    key: String,
    class: String,
    level: u8,
}

#[derive(Default)]
pub struct Tracker {
    log: PathBuf,
    cache: Cache,
    client: Option<u32>,
    player: Option<Player>,
    ambiguous: bool,
    dirty: bool,
    blocked: bool,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub imported: bool,
    pub watching: bool,
    pub count: usize,
    pub latest: Option<String>,
    pub time: Option<String>,
    pub warning: Option<&'static str>,
}

#[derive(Default, Serialize)]
pub struct View {
    #[serde(flatten)]
    pub marks: Marks,
    pub passive: Status,
}

fn cache_path(dir: &Path) -> PathBuf {
    dir.join(crate::characters::SHARED).join("passive-nodes.json")
}

// Keep the player name out of the cache. Different log files are independent.
fn key(path: &Path, name: &str) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(64);
    for b in Sha256::digest(format!("{}\0{}", path.display(), name)) {
        write!(result, "{b:02x}").unwrap();
    }
    result
}

impl Tracker {
    pub fn load(dir: &Path, log: &Path) -> Self {
        let cache = match std::fs::read(cache_path(dir)) {
            Ok(bytes) => serde_json::from_slice(&bytes).ok(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Cache::default()),
            Err(_) => None,
        };
        Self { log: log.into(), blocked: cache.is_none(), cache: cache.unwrap_or_default(), ..Self::default() }
    }

    pub fn flush(&mut self, dir: &Path) {
        if self.dirty && !self.blocked {
            self.dirty = store::save_json(&cache_path(dir), &self.cache).is_err();
        }
    }

    pub fn reset_session(&mut self) {
        self.player = None;
        self.ambiguous = false;
    }

    /// Passive lines have no character name. Require an unambiguous level-up from
    /// the same client, and never infer ownership from a manually chosen filter.
    pub fn observe(&mut self, line: &str, event: Option<&LogEvent>) -> bool {
        let Some((prefix, rest)) = line.split_once('[') else { return false };
        let Some((header, message)) = rest.split_once("] ") else { return false };
        let Some(pid) = header.split_once(" Client ").and_then(|(_, v)| v.parse::<u32>().ok()) else { return false };
        let mut stopped = false;
        if self.client != Some(pid)
            || message.starts_with("Abnormal disconnect")
            || message.starts_with("Connecting to login server")
            || message.starts_with("Closing game gracefully")
            || message.starts_with("[ENGINE] Init")
            || message.starts_with("Returning to character selection")
        {
            self.client = Some(pid);
            stopped = self.player.is_some();
            self.reset_session();
        }
        if stopped && !matches!(event, Some(LogEvent::LevelUp { .. })) {
            return true;
        }
        match event {
            Some(LogEvent::LevelUp { character, class, level }) => {
                let owner = key(&self.log, character);
                if self.player.as_ref().is_some_and(|p| p.key != owner) {
                    self.ambiguous = true;
                }
                self.player = Some(Player { key: owner, class: class.clone(), level: *level });
            }
            Some(LogEvent::Passive { node_id, name, allocated }) if !self.ambiguous => {
                let Some(player) = &self.player else { return false };
                if GameData::bundled().passive_by_id(node_id).is_none() {
                    return false;
                }
                let Some(time) = prefix.get(..19) else { return false };
                let Some(tick) = prefix.split_whitespace().nth(2).and_then(|s| s.parse().ok()) else { return false };
                if chrono::NaiveDateTime::parse_from_str(time, "%Y/%m/%d %H:%M:%S").is_err() {
                    return false;
                }
                let at = (time.to_owned(), tick);
                let nodes = self.cache.by_player.entry(player.key.clone()).or_default();
                if nodes.get(node_id).is_some_and(|c| c.at >= at) {
                    return false;
                }
                nodes.insert(
                    node_id.clone(),
                    Change { at, level: player.level, class: player.class.clone(), allocated: *allocated, name: name.clone() },
                );
                self.dirty = true;
                return true;
            }
            _ => {}
        }
        false
    }

    /// An explicit import or clear supersedes everything already observed.
    pub fn baseline(&self, name: Option<&str>) -> Baseline {
        let owner = name.map(|name| key(&self.log, name));
        let through = owner
            .as_ref()
            .and_then(|k| self.cache.by_player.get(k))
            .and_then(|nodes| nodes.values().map(|c| &c.at).max())
            .cloned()
            .unwrap_or_else(|| (chrono::Local::now().format("%Y/%m/%d %H:%M:%S").to_string(), 0));
        Baseline { owner, through }
    }

    pub fn view(&self, mut marks: Marks, base: Option<&Baseline>, name: Option<&str>, class: &str) -> View {
        let mut passive = Status { imported: marks.character.is_some(), ..Status::default() };
        let Some(name) = name else { return View { marks, passive } };
        let owner = key(&self.log, name);
        let bound_elsewhere = base.and_then(|b| b.owner.as_ref()).is_some_and(|k| k != &owner);
        if bound_elsewhere {
            marks.character = None;
            passive.imported = false;
        }
        // After Ascension the client logs the ascendancy instead of the base class.
        // A single character's history can contain both, even across restarts.
        let data = GameData::bundled();
        let matches_class = |name: &str| class_matches(name, class, None, data);
        let matches = self.player.as_ref().is_some_and(|p| p.key == owner && matches_class(&p.class));
        passive.watching = matches && !self.ambiguous;
        passive.warning = if self.blocked || self.dirty {
            Some(tr!("패시브 기록 파일을 저장할 수 없어요. 기존 파일을 보존했어요.", "Could not save the passive history file. The existing file was preserved."))
        } else if self.ambiguous {
            Some(tr!("여러 캐릭터가 감지돼 자동 반영을 멈췄어요. 최신 PoB 코드로 확인해 주세요.", "Multiple characters were detected, so automatic passive syncing paused. Import your latest PoB code to verify."))
        } else if !matches && self.player.is_some() {
            Some(tr!("로그의 캐릭터와 추적 대상 또는 빌드 직업이 달라요.", "The character in the game log does not match the tracked character or build class."))
        } else {
            None
        };
        let Some(nodes) = self.cache.by_player.get(&owner) else { return View { marks, passive } };
        let base_level = marks.character.as_ref().and_then(|c| c.level);
        let mut last: Option<&Change> = None;
        for (id, c) in nodes {
            if !matches_class(&c.class) || data.passive_by_id(id).is_none() {
                continue;
            }
            // Older builds had no checkpoint. Only newer levels are safe to add.
            if let Some(b) = base.filter(|_| !bound_elsewhere) {
                if c.at <= b.through {
                    continue;
                }
            } else if base_level.is_some_and(|level| c.level <= level) {
                continue;
            }
            let tree = marks.character.get_or_insert_with(Default::default);
            if c.allocated {
                tree.nodes.insert(id.clone());
            } else {
                tree.nodes.remove(id);
            }
            passive.count += 1;
            if last.is_none_or(|l| l.at < c.at) {
                last = Some(c);
            }
        }
        if let Some(c) = last {
            marks.partial_tree = !passive.imported;
            passive.latest = Some(format!("{} {}", c.name, if c.allocated { tr!("할당", "allocated") } else { tr!("반환", "refunded") }));
            passive.time = c.at.0.get(11..).map(str::to_owned);
        }
        View { marks, passive }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coach_core::log::parse_line;
    use coach_core::roadmap::CharacterTree;

    const LEVEL: &str = "2026/12/20 14:18:51 410570437 3ef23181 [INFO Client 1] : Demo(몽크) 님이 6레벨이 되었습니다.";
    const NODE: &str = "2026/12/20 14:21:26 410725906 f4ab5b1d [INFO Client 1] Successfully allocated passive skill id: shadow_monk_notable1, name: 물 같은 흐름";
    const ID: &str = "shadow_monk_notable1";

    fn add(t: &mut Tracker, line: &str) -> bool {
        t.observe(line, parse_line(line).as_ref())
    }

    fn imported() -> Marks {
        Marks {
            partial_tree: false,
            targets_done: ["manual".into()].into(),
            gems_done: ["gem".into()].into(),
            supports_done: Default::default(),
            character: Some(CharacterTree { level: Some(5), nodes: ["attack_damage1".into()].into(), unknown: 0, at: None }),
        }
    }

    #[test]
    fn merges_kakao_nodes_once_and_keeps_the_import_and_checks() {
        let temp = tempfile::tempdir().unwrap();
        let path = Path::new("test-log");
        let mut t = Tracker::load(temp.path(), path);
        add(&mut t, LEVEL);
        assert!(add(&mut t, NODE));
        assert!(!add(&mut t, NODE));
        t.flush(temp.path());
        let marks = imported();
        let result = t.view(marks.clone(), None, Some("Demo"), "Monk");
        assert!(result.passive.watching);
        assert_eq!(result.passive.count, 1);
        assert_eq!(result.passive.latest.as_deref(), Some("물 같은 흐름 할당"));
        assert_eq!(result.passive.time.as_deref(), Some("14:21:26"));
        assert!(result.marks.target_done(ID) && result.marks.target_done("attack_damage1"));
        assert!(result.marks.target_done("manual") && result.marks.gems_done.contains("gem"));
        assert!(!marks.target_done(ID));
        let t = Tracker::load(temp.path(), path);
        assert!(t.view(marks.clone(), None, Some("Demo"), "Monk").marks.target_done(ID));
        assert!(!t.view(marks.clone(), None, Some("Alt"), "Monk").marks.target_done(ID));
        assert!(!t.view(marks.clone(), None, Some("Demo"), "Ranger").marks.target_done(ID));
        let other = Tracker::load(temp.path(), Path::new("other"));
        assert!(!other.view(marks, None, Some("Demo"), "Monk").marks.target_done(ID));
        assert!(!std::fs::read_to_string(cache_path(temp.path())).unwrap().contains("Demo"));
    }

    #[test]
    fn ascended_players_keep_live_and_cached_passives_in_their_base_class() {
        for level in [
            LEVEL.replace("몽크", "애컬라이트 오브 차율라"),
            "2026/12/20 14:18:51 410570437 3ef23181 [INFO Client 1] : Demo (Acolyte of Chayula) is now level 6".into(),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let log = Path::new("test-log");
            let mut t = Tracker::load(temp.path(), log);
            add(&mut t, &level);
            assert!(add(&mut t, NODE));
            t.flush(temp.path());
            let view = t.view(imported(), None, Some("Demo"), "Monk");
            assert!(view.passive.watching && view.passive.warning.is_none());
            assert!(view.marks.target_done(ID));
            assert_eq!(view.passive.count, 1);
            assert!(!t.view(imported(), None, Some("Demo"), "Ranger").marks.target_done(ID));
            let mut t = Tracker::load(temp.path(), log);
            assert!(t.view(imported(), None, Some("Demo"), "Monk").marks.target_done(ID));
            add(&mut t, &level);
            assert!(add(&mut t, &NODE.replace("14:21:26", "14:21:27")
                .replace(ID, "attack_damage1").replace("allocated", "deallocated")));
            let view = t.view(imported(), None, Some("Demo"), "Monk");
            assert!(!view.marks.target_done("attack_damage1"));
            assert_eq!(view.passive.count, 2);
        }
    }

    #[test]
    fn party_client_switch_disconnect_and_unknown_ids_are_not_guessed() {
        let mut t = Tracker::default();
        assert!(!add(&mut t, NODE));
        add(&mut t, LEVEL);
        assert!(!add(&mut t, &NODE.replace(ID, "unknown_thing")));
        add(&mut t, &NODE.replace("Client 1", "Client 2"));
        assert!(!t.view(imported(), None, Some("Demo"), "Monk").marks.target_done(ID));
        add(&mut t, LEVEL);
        add(&mut t, &LEVEL.replace("Demo", "Other"));
        assert!(!add(&mut t, NODE));
        assert!(t.view(imported(), None, Some("Demo"), "Monk").passive.warning.is_some());
        add(&mut t, "[INFO Client 1] Abnormal disconnect: lost");
        assert!(!add(&mut t, NODE));
        add(&mut t, LEVEL);
        assert!(add(&mut t, NODE));
    }

    #[test]
    fn reimport_and_clear_are_authoritative_and_new_changes_can_follow() {
        let mut t = Tracker::default();
        add(&mut t, LEVEL);
        add(&mut t, NODE);
        let baseline = t.baseline(Some("Demo"));
        let result = t.view(imported(), Some(&baseline), Some("Demo"), "Monk");
        assert!(!result.marks.target_done(ID));
        assert!(result.marks.target_done("attack_damage1"));
        assert!(t.view(Marks::default(), Some(&baseline), Some("Demo"), "Monk").marks.character.is_none());
        assert!(t.view(imported(), Some(&baseline), Some("Alt"), "Monk").marks.character.is_none());
        assert!(add(&mut t, &NODE.replace("14:21:26", "14:21:27")));
        assert!(t.view(imported(), Some(&baseline), Some("Demo"), "Monk").marks.target_done(ID));
        assert!(add(&mut t, &NODE.replace("14:21:26", "14:21:28").replace("allocated", "deallocated")));
        assert!(!add(&mut t, NODE));
        let view = t.view(imported(), Some(&baseline), Some("Demo"), "Monk");
        assert!(!view.marks.target_done(ID));
        assert_eq!(view.passive.latest.as_deref(), Some("물 같은 흐름 반환"));
    }

    #[test]
    fn malformed_cache_is_not_overwritten() {
        let temp = tempfile::tempdir().unwrap();
        let p = cache_path(temp.path());
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"invalid").unwrap();
        let mut t = Tracker::load(temp.path(), Path::new("log"));
        add(&mut t, LEVEL);
        add(&mut t, NODE);
        t.flush(temp.path());
        assert!(t.view(imported(), None, Some("Demo"), "Monk").passive.warning.is_some());
        assert_eq!(std::fs::read(&p).unwrap(), b"invalid");
    }
}
