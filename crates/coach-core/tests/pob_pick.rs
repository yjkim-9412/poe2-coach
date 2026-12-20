use coach_core::classes::{class_art, class_matches, ClassArt};
use coach_core::gamedata::GameData;
use coach_core::pob_pick::{pick, same_file, scan, PobFile};
use std::path::{Path, PathBuf};

fn file(name: &str, class: &str, level: u8, saved_at: i64) -> PobFile {
    PobFile {
        path: PathBuf::from(name),
        class_name: class.to_string(),
        ascendancy_name: None,
        level: Some(level),
        saved_at,
    }
}

#[test]
fn korean_monk_matches_pob_monk() {
    assert!(class_matches("몽크", "Monk", None, GameData::bundled()));
}

#[test]
fn ascendancy_in_log_matches_its_base_class() {
    let data = GameData::bundled();
    assert!(class_matches("Invoker", "Monk", None, data));
    assert!(class_matches("  invoker ", "monk", Some("Invoker"), data));
}

#[test]
fn warrior_does_not_match_monk() {
    let data = GameData::bundled();
    assert!(!class_matches("Warrior", "Monk", None, data));
    assert!(!class_matches("몽크", "Warrior", None, data));
}

#[test]
fn pick_prefers_closest_level_then_newest() {
    let data = GameData::bundled();
    let files = vec![
        file("old44.xml", "Monk", 44, 100),
        file("new90.xml", "Monk", 90, 500),
        file("new46.xml", "Monk", 46, 400),
        file("war45.xml", "Warrior", 45, 900),
    ];
    let got = pick(&files, "몽크", 45, &[], data);
    assert_eq!(got.best.map(|f| f.path.clone()), Some(PathBuf::from("new46.xml")));
    assert_eq!(got.similar, 2);
}

#[test]
fn pick_skips_files_taken_by_other_characters() {
    let data = GameData::bundled();
    let files = vec![file("a.xml", "Monk", 45, 100), file("b.xml", "Monk", 50, 100)];
    let got = pick(&files, "Monk", 45, &[PathBuf::from("a.xml")], data);
    assert_eq!(got.best.map(|f| f.path.clone()), Some(PathBuf::from("b.xml")));
    assert_eq!(got.similar, 0);
}

#[test]
fn pick_returns_none_without_a_matching_class() {
    let files = vec![file("w.xml", "Warrior", 45, 100)];
    let got = pick(&files, "몽크", 45, &[], GameData::bundled());
    assert_eq!(got.best, None);
    assert_eq!(got.similar, 0);
}

#[test]
fn scan_reads_subfolders_and_skips_broken_files() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pob");
    let mut found = scan(&dir);
    found.retain(|f| f.path.to_string_lossy().contains("pick-"));
    found.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].class_name, "Monk");
    assert_eq!(found[0].level, Some(44));
    assert_eq!(found[0].ascendancy_name.as_deref(), Some("Invoker"));
    assert!(found[0].saved_at > 0);
    assert_eq!(found[1].class_name, "Warrior");
    assert_eq!(found[1].ascendancy_name, None);
    assert!(scan(&dir.join("does-not-exist")).is_empty());
}

#[test]
fn class_art_uses_the_ascendancy_of_the_log_or_the_file() {
    let data = GameData::bundled();
    let name = data.ascendancy("Monk2").unwrap().name.clone();
    assert_eq!(
        class_art("몽크", Some(&name), data),
        Some(ClassArt { class: "Monk".into(), index: 2 })
    );
    // The log's own ascendancy wins over the file's.
    assert_eq!(
        class_art("Acolyte of Chayula", Some(&name), data),
        Some(ClassArt { class: "Monk".into(), index: 3 })
    );
}

/// The class sheet's pictures follow the tree export's ascendancy list: the base class, then each ascendancy in
/// that order, unreleased ones included (public/tree/class-art.json).
#[test]
fn class_art_follows_the_tree_order_of_ascendancies() {
    let data = GameData::bundled();
    // Witch1, Witch2, Witch3, Witch3b: Abyssal Lich is the fifth picture, after Lich.
    assert_eq!(class_art("Lich", None, data), Some(ClassArt { class: "Witch".into(), index: 3 }));
    assert_eq!(class_art("Abyssal Lich", None, data), Some(ClassArt { class: "Witch".into(), index: 4 }));
    assert_eq!(class_art("위치", Some("Abyssal Lich"), data), Some(ClassArt { class: "Witch".into(), index: 4 }));
    // Ranger1, (unreleased Ranger2), Ranger3: Pathfinder keeps the fourth picture.
    assert_eq!(class_art("Pathfinder", None, data), Some(ClassArt { class: "Ranger".into(), index: 3 }));
    assert_eq!(class_art("Deadeye", None, data), Some(ClassArt { class: "Ranger".into(), index: 1 }));
}

#[test]
fn class_art_without_ascendancy_is_the_base_picture() {
    let data = GameData::bundled();
    assert_eq!(class_art("몽크", None, data), Some(ClassArt { class: "Monk".into(), index: 0 }));
    assert_eq!(class_art("Nonsense", None, data), None);
}

#[test]
fn one_file_by_two_names_is_the_same_file() {
    assert!(same_file(Path::new(r"C:\PoB\Builds\Monk.xml"), Path::new("c:/pob/builds/monk.XML")));
    assert!(!same_file(Path::new(r"C:\PoB\Builds\Monk.xml"), Path::new(r"C:\PoB\Builds\Monk2.xml")));
}

#[test]
fn pick_skips_a_taken_file_named_another_way() {
    let data = GameData::bundled();
    let files = vec![file(r"Builds\A.xml", "Monk", 45, 100), file(r"Builds\b.xml", "Monk", 50, 100)];
    let got = pick(&files, "Monk", 45, &[PathBuf::from("builds/a.XML")], data);
    assert_eq!(got.best.map(|f| f.path.clone()), Some(PathBuf::from(r"Builds\b.xml")));
}
