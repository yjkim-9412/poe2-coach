mod common;

use base64::Engine;
use coach_core::gamedata::GameData;
use coach_core::plan::{validate, ResolvedPlan};
use coach_core::progress::{next_target, Marks};
use coach_core::roadmap::{character_tree, roadmap, StageProgress};
use std::io::Write;

fn encode(xml: &str) -> String {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(xml.as_bytes()).unwrap();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(z.finish().unwrap())
}

fn data() -> &'static GameData {
    GameData::bundled()
}

fn hash(name: &str) -> u32 {
    data().find_passives(name)[0].hash
}

fn id(name: &str) -> String {
    data().find_passives(name)[0].id.clone()
}

/// Two nodes that no stage of the example plan names (`SMALL_B` is the Monk start).
const SMALL_A: u32 = 63064;
const SMALL_B: u32 = 44683;

fn id_of_hash(h: u32) -> String {
    data().passive_by_hash(h).unwrap().id.clone()
}

/// A PoB code of a character: `nodes` go in the second tree, which is the one in use.
fn character_code(class: &str, ascendancy: &str, level: u8, nodes: &[u32]) -> String {
    let list = nodes.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    encode(&format!(
        r#"<PathOfBuilding2><Build level="{level}" className="{class}" ascendClassName="{ascendancy}"/>
<Tree activeSpec="2"><Spec title="old" nodes="{SMALL_B}"/><Spec nodes="{list}"/></Tree></PathOfBuilding2>"#
    ))
}

fn example() -> ResolvedPlan {
    let (plan, rep) = validate(&common::example_with(|_| {}), data());
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    plan.unwrap()
}

/// The example plan with a PoB path for the first stage: its three targets plus `SMALL_A`.
fn example_with_path() -> ResolvedPlan {
    let path = [hash("Mystic Stance"), hash("Lightning Quick"), hash("Order of the Keepers"), SMALL_A];
    let list = path.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    let code = encode(&format!(
        r#"<PathOfBuilding2><Build className="Monk" ascendClassName="Acolyte of Chayula"/>
<Tree activeSpec="1"><Spec title="Act 1" nodes="{list}"/></Tree></PathOfBuilding2>"#
    ));
    let (plan, rep) = validate(
        &common::example_with(|v| {
            v["pob_code"] = code.into();
            v["stages"][0]["pob_tree"] = "Act 1".into();
        }),
        data(),
    );
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    plan.unwrap()
}

fn marks_with(code: &str, plan: &ResolvedPlan) -> Marks {
    Marks { character: Some(character_tree(code, plan, data()).unwrap()), ..Marks::default() }
}

#[test]
fn a_pasted_tree_holds_the_nodes_of_the_tree_in_use_and_the_level() {
    let plan = example();
    let code = character_code("Monk", "Acolyte of Chayula", 20, &[hash("Mystic Stance"), SMALL_A]);
    let tree = character_tree(&code, &plan, data()).unwrap();
    assert_eq!(tree.level, Some(20));
    assert!(tree.nodes.contains(&id("Mystic Stance")));
    assert!(tree.nodes.contains(&id_of_hash(SMALL_A)));
    assert!(!tree.nodes.contains(&id_of_hash(SMALL_B)), "the tree not in use is not read");
}

#[test]
fn targets_in_the_pasted_tree_count_as_taken_for_the_next_target() {
    let plan = example();
    let code = character_code("Monk", "", 5, &[hash("Mystic Stance"), hash("Lightning Quick")]);
    let marks = marks_with(&code, &plan);
    assert!(marks.target_done(&id("Mystic Stance")));
    assert!(!marks.target_done(&id("Order of the Keepers")));
    assert_eq!(next_target(&plan, 1, &marks).map(|t| t.node_id.clone()), Some(id("Order of the Keepers")));
}

#[test]
fn a_code_for_another_class_or_ascendancy_is_refused() {
    let plan = example();
    let other_class = character_code("Witch", "", 10, &[SMALL_A]);
    assert!(character_tree(&other_class, &plan, data()).unwrap_err().contains("직업"));
    let other_ascendancy = character_code("Monk", "Invoker", 10, &[SMALL_A]);
    assert!(character_tree(&other_ascendancy, &plan, data()).unwrap_err().contains("전직"));
    assert!(character_tree("이건 코드가 아니에요", &plan, data()).is_err());
}

#[test]
fn each_stage_counts_its_taken_targets_from_checks_and_the_pasted_tree() {
    let plan = example();
    let mut marks = marks_with(&character_code("Monk", "", 20, &[hash("Mystic Stance")]), &plan);
    marks.targets_done.insert(id("Lightning Rod"));
    let r = roadmap(&plan, &marks, 20);
    let none = |done, total| StageProgress { targets_done: done, targets_total: total, path_taken: 0, path_total: 0 };
    assert_eq!(r.stages, vec![none(1, 3), none(1, 2)]);
    assert_eq!(r.off_plan, None, "a plan without paths has no off-plan count");
}

#[test]
fn a_stage_path_is_counted_and_nodes_outside_every_stage_are_off_plan() {
    let plan = example_with_path();
    // The Monk start is free. The unrelated skill-speed node still counts.
    let outside = 14725;
    let code = character_code("Monk", "Acolyte of Chayula", 20, &[hash("Mystic Stance"), SMALL_A, SMALL_B, outside]);
    let r = roadmap(&plan, &marks_with(&code, &plan), 20);
    assert_eq!(r.stages[0], StageProgress { targets_done: 1, targets_total: 3, path_taken: 2, path_total: 4 });
    assert_eq!(r.off_plan, Some(vec![id_of_hash(outside)]));
    assert_eq!(roadmap(&plan, &Marks::default(), 20).off_plan, None, "nothing pasted, nothing off-plan");
}

#[test]
fn each_target_says_whether_it_is_taken_and_whether_the_pasted_tree_has_it() {
    let plan = example();
    let mut marks = marks_with(&character_code("Monk", "", 20, &[hash("Mystic Stance")]), &plan);
    marks.targets_done.insert(id("Lightning Rod"));
    let r = roadmap(&plan, &marks, 20);
    let in_order: Vec<String> = plan.stages.iter().flat_map(|s| &s.targets).map(|t| t.node_id.clone()).collect();
    assert_eq!(r.targets.iter().map(|t| t.node_id.clone()).collect::<Vec<_>>(), in_order);
    let t = |name: &str| r.targets.iter().find(|t| t.node_id == id(name)).unwrap();
    assert_eq!((t("Mystic Stance").taken, t("Mystic Stance").in_tree), (true, true));
    assert_eq!((t("Lightning Rod").taken, t("Lightning Rod").in_tree), (true, false));
    assert_eq!((t("Lightning Quick").taken, t("Lightning Quick").in_tree), (false, false));
}

#[test]
fn the_roadmap_names_the_targets_the_level_up_card_names() {
    let plan = example();
    let r = roadmap(&plan, &Marks::default(), 20);
    assert_eq!(r.current_stage, Some(0));
    // floor((20 - 1) * 3 / 30) = 1 and floor((21 - 1) * 3 / 30) = 2 targets of the stage count as passed.
    assert_eq!(r.next_target, Some(id("Lightning Quick")));
    assert_eq!(r.next_at_level_up, Some(id("Order of the Keepers")));
    assert_eq!(roadmap(&plan, &Marks::default(), 30).next_at_level_up, Some(id("Lightning Rod")), "level 31 is stage 2");
}

#[test]
fn without_a_level_there_is_no_stage_and_no_next_target() {
    let r = roadmap(&example(), &Marks::default(), 0);
    assert_eq!((r.current_stage, r.next_target, r.next_at_level_up), (None, None, None));
}

/// "Copy build code" from app.solvedexile.com/poe2 (empty Monk, 2026-12-19): a plain PoB2 code.
#[test]
fn a_solved_exile_build_code_is_read_like_any_pob_code() {
    let plan = example();
    let tree = character_tree(include_str!("fixtures/pob/solvedexile-monk-empty.txt"), &plan, data()).unwrap();
    assert_eq!(tree.level, Some(1));
    assert_eq!(tree.nodes.len(), 1, "only the class start");
    assert_eq!(tree.unknown, 0);
}

/// The gem view's "젬 N/M" (spec 6.7 "스킬 젬"): every gem row of every stage, equipped when checked or from a level
/// already passed.
#[test]
fn the_gem_count_is_every_stages_gems_equipped_by_check_or_level() {
    let plan = example();
    let rows: Vec<(String, u8)> = plan.stages.iter().flat_map(|s| &s.skills).map(|k| (k.game_id.clone(), k.from_level)).collect();
    assert_eq!(rows.len(), 3, "Falling Thunder (1), Tempest Flurry (8) and Tempest Flurry again in stage 2");
    let tempest = rows[1].0.clone();
    assert_eq!(rows[2].0, tempest);
    assert_eq!(roadmap(&plan, &Marks::default(), 0).gems, [0, 3], "level unknown: nothing passed");
    assert_eq!(roadmap(&plan, &Marks::default(), 1).gems, [0, 3], "level 1 is not past level 1");
    assert_eq!(roadmap(&plan, &Marks::default(), 5).gems, [1, 3]);
    let mut marks = Marks::default();
    marks.gems_done.insert(tempest);
    assert_eq!(roadmap(&plan, &marks, 5).gems, [3, 3], "a checked gem counts in every stage that lists it");
    assert_eq!(roadmap(&plan, &Marks::default(), 20).gems, [3, 3]);
}

/// The roadmap tab's "목표 노드 N / M": every target of the plan, taken by a check or in the pasted tree.
#[test]
fn targets_taken_counts_every_target_taken() {
    let plan = example();
    let mut marks = marks_with(&character_code("Monk", "", 20, &[hash("Mystic Stance")]), &plan);
    marks.targets_done.insert(id("Lightning Rod"));
    let r = roadmap(&plan, &marks, 20);
    assert_eq!(r.targets_taken(), [r.targets.iter().filter(|t| t.taken).count(), r.targets.len()]);
    assert_eq!(r.targets_taken(), [2, 5]);
}

/// Marks saved while a tree read from a PoB file was flagged `from_file` still load, the flag dropped.
#[test]
fn marks_saved_with_the_old_file_flag_still_load() {
    let saved = r#"{"targets_done":[],"gems_done":[],"character":{"nodes":["1","2"],"level":45,"unknown":0,"at":5,"from_file":true}}"#;
    let marks: Marks = serde_json::from_str(saved).unwrap();
    let tree = marks.character.expect("the tree");
    assert_eq!((tree.nodes.len(), tree.level, tree.at), (2, Some(45), Some(5)));
    assert!(!serde_json::to_string(&tree).unwrap().contains("from_file"));
}
