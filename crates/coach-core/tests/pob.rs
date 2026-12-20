mod common;

use base64::Engine;
use coach_core::gamedata::GameData;
use coach_core::plan::validate;
use coach_core::pob::decode;
use std::io::Write;

const XML: &str = r#"<PathOfBuilding2><Build className="Monk" ascendClassName="Acolyte of Chayula"/>
<Tree activeSpec="1"><Spec title="Act 1" nodes="63064,44683,70000"/><Spec title="Endgame" nodes="63064"/></Tree></PathOfBuilding2>"#;

fn encode_for_test(xml: &str) -> String {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(xml.as_bytes()).unwrap();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(z.finish().unwrap())
}

fn plan_with_pob(xml: &str, tree: &str) -> coach_core::plan::BuildPlan {
    common::example_with(|v| {
        v["pob_code"] = encode_for_test(xml).into();
        v["stages"][0]["pob_tree"] = tree.into();
    })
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

#[test]
fn decodes_the_character_level_and_the_tree_in_use() {
    let b = decode(&encode_for_test(XML)).unwrap();
    assert_eq!((b.level, b.active_tree), (None, 0));
    let xml = XML.replace("<Build className", r#"<Build level="76" className"#).replace(r#"activeSpec="1""#, r#"activeSpec="2""#);
    let b = decode(&encode_for_test(&xml)).unwrap();
    assert_eq!((b.level, b.active_tree), (Some(76), 1));
}

#[test]
fn a_tree_number_outside_the_trees_means_the_first() {
    for spec in [r#"activeSpec="9""#, r#"activeSpec="0""#, r#"activeSpec="x""#, ""] {
        let xml = XML.replace(r#"activeSpec="1""#, spec);
        assert_eq!(decode(&encode_for_test(&xml)).unwrap().active_tree, 0, "{spec}");
    }
}

#[test]
fn the_real_code_uses_its_third_tree_at_level_76() {
    let b = decode(include_str!("fixtures/pob/monk.txt")).unwrap();
    assert_eq!((b.level, b.active_tree), (Some(76), 2));
}

/// Solved Exile "Download .xml" and PoB's XML export are the same XML the code packs; pasting it works too.
#[test]
fn the_xml_a_code_packs_reads_like_the_code() {
    let code = include_str!("fixtures/pob/monk.txt");
    let bytes = base64::engine::general_purpose::URL_SAFE
        .decode(code.trim().replace(['\r', '\n'], ""))
        .unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut flate2::read::ZlibDecoder::new(bytes.as_slice()), &mut xml).unwrap();
    assert!(xml.trim_start().starts_with('<'));
    assert_eq!(decode(&xml).unwrap(), decode(code).unwrap());
    // With a byte order mark and blank lines around it, as a saved file may have.
    assert_eq!(decode(&format!("\u{feff}\n  {xml}\n")).unwrap(), decode(code).unwrap());
}

/// A code saved to a file may start with a byte order mark too.
#[test]
fn a_code_with_a_byte_order_mark_reads_like_the_code() {
    let code = include_str!("fixtures/pob/monk.txt");
    assert_eq!(decode(&format!("\u{feff}{code}")).unwrap(), decode(code).unwrap());
}

/// One rule for every place that takes a code: base64 loses its line breaks, XML keeps the spaces it needs.
#[test]
fn a_code_is_cleaned_the_same_way_everywhere() {
    use coach_core::pob::clean_code;
    assert_eq!(clean_code("\u{feff}  abc\r\ndef \n"), "abcdef");
    assert_eq!(clean_code("\u{feff}\n <A b=\"1\">\n <C/></A>\n"), "<A b=\"1\">\n <C/></A>");
    assert_eq!(clean_code(" \n "), "");
}

/// The XML a code packs, for readers that need more than the build header (the gear sync reads `<Items>`).
#[test]
fn a_code_and_its_xml_give_the_same_xml() {
    use coach_core::pob::{xml_of, PobError};
    let xml = xml_of(&encode_for_test(XML)).unwrap();
    assert_eq!(xml, XML);
    assert_eq!(xml_of(&format!("\u{feff}\n {XML}\n")).unwrap(), XML);
    assert_eq!(xml_of("!!!"), Err(PobError::Base64));
}
