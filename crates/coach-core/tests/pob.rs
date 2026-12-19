use base64::Engine;
use coach_core::gamedata::GameData;
use coach_core::plan::{load_plan, validate};
use coach_core::pob::decode;
use std::io::Write;

const XML: &str = r#"<PathOfBuilding2><Build className="Monk" ascendClassName="Acolyte of Chayula"/>
<Tree activeSpec="1"><Spec title="Act 1" nodes="63064,44683,70000"/><Spec title="Endgame" nodes="63064"/></Tree></PathOfBuilding2>"#;

const EXAMPLE: &str = include_str!("../data/example-plan.json");

fn encode_for_test(xml: &str) -> String {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(xml.as_bytes()).unwrap();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(z.finish().unwrap())
}

fn plan_with_pob(xml: &str, tree: &str) -> coach_core::plan::BuildPlan {
    let mut v: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
    v["pob_code"] = encode_for_test(xml).into();
    v["stages"][0]["pob_tree"] = tree.into();
    load_plan(&v.to_string()).unwrap()
}

#[test]
fn decodes_class_and_trees() {
    let b = decode(&format!("  {}\n", encode_for_test(XML))).unwrap();
    assert_eq!(b.class_name, "Monk");
    assert_eq!(b.ascendancy_name.as_deref(), Some("Acolyte of Chayula"));
    assert_eq!(b.trees[0].title, "Act 1");
    assert_eq!(b.trees[0].node_hashes, vec![63064, 44683]); // 65536 이상은 뺌
}

#[test]
fn real_monk_code_resolves_every_node() {
    let b = decode(include_str!("fixtures/pob/monk.txt")).unwrap();
    assert!(b.trees.len() >= 2);
    for t in &b.trees {
        for h in &t.node_hashes {
            assert!(GameData::bundled().passive_by_hash(*h).is_some(), "{h}");
        }
    }
}

#[test]
fn stage_pob_tree_fills_tree_nodes() {
    let (r, rep) = validate(&plan_with_pob(XML, "Act 1"), GameData::bundled());
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert!(r.unwrap().stages[0].tree_nodes.contains(&"energy_shield_recovery12".to_string()));
}

#[test]
fn unknown_pob_tree_title_is_an_error() {
    let (_, rep) = validate(&plan_with_pob(XML, "없는 제목"), GameData::bundled());
    assert!(rep.errors.iter().any(|e| e.path == "stages[0].pob_tree"), "{:?}", rep.errors);
}

#[test]
fn pob_ascendancy_mismatch_is_an_error() {
    let xml = XML.replace("Acolyte of Chayula", "Invoker");
    let (_, rep) = validate(&plan_with_pob(&xml, "Act 1"), GameData::bundled());
    assert!(rep.errors.iter().any(|e| e.path == "pob_code"), "{:?}", rep.errors);
}
