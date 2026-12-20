//! Path of Building 2 export codes: a build plan's optional code (spec 6.2.2) and a code of the player's own
//! character (spec 6.7.1). Only class, ascendancy, level and tree sets are read. The XML a code packs (PoB's and
//! Solved Exile's `.xml` export) is read as well.

use base64::Engine;
use std::fmt;
use std::io::Read;

#[derive(Debug, Clone, PartialEq)]
pub struct PobBuild {
    pub class_name: String,
    pub ascendancy_name: Option<String>,
    /// The character level PoB was set to, when the code says.
    pub level: Option<u8>,
    pub trees: Vec<PobTree>,
    /// The index in `trees` of the tree PoB had open (`activeSpec`, counted from 1); 0 when missing or out of range.
    pub active_tree: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PobTree {
    pub title: String,
    pub node_hashes: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PobError {
    Base64,
    Inflate,
    Xml(String),
    NoBuild,
}

impl fmt::Display for PobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PobError::Base64 => write!(f, "{}", tr_format!("PoB 코드가 base64 형식이 아니에요.", "PoB code is not valid base64.")),
            PobError::Inflate => write!(f, "{}", tr_format!("PoB 코드의 압축을 풀지 못했어요.", "Could not decompress PoB code.")),
            PobError::Xml(e) => write!(f, "{}", tr_format!("PoB XML을 읽지 못했어요: {e}", "Could not parse PoB XML: {e}")),
            PobError::NoBuild => write!(f, "{}", tr_format!("PoB 코드에 Build 정보가 없어요.", "PoB code does not contain a <Build> section.")),
        }
    }
}

impl std::error::Error for PobError {}

/// Node ids at or above this are cluster-jewel virtual nodes; PoB2's `.build` export skips them too.
const CLUSTER_NODE_MIN: u32 = 65536;

/// PoB codes are URL-safe base64; sites differ on padding, so either is accepted.
const BASE64: base64::engine::GeneralPurpose = base64::engine::GeneralPurpose::new(
    &base64::alphabet::URL_SAFE,
    base64::engine::GeneralPurposeConfig::new().with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
);

/// A pasted or saved code as every reader and exporter takes it: without a byte order mark or blanks around
/// it, and for base64 without the line breaks forums wrap it in. XML keeps its inner spaces.
pub fn clean_code(code: &str) -> String {
    let text = code.trim_start_matches('\u{feff}').trim();
    if text.starts_with('<') {
        text.to_string()
    } else {
        text.split_whitespace().collect()
    }
}

pub fn decode(code: &str) -> Result<PobBuild, PobError> {
    read_xml(&xml_of(code)?)
}

/// The XML a code packs, or the pasted XML itself, cleaned like every code.
pub fn xml_of(code: &str) -> Result<String, PobError> {
    let text = clean_code(code);
    if text.starts_with('<') {
        return Ok(text);
    }
    // Some sites use the standard base64 alphabet.
    let cleaned: String = text
        .chars()
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect();
    let bytes = BASE64.decode(cleaned.as_bytes()).map_err(|_| PobError::Base64)?;
    let mut xml = String::new();
    flate2::read::ZlibDecoder::new(bytes.as_slice())
        .read_to_string(&mut xml)
        .map_err(|_| PobError::Inflate)?;
    Ok(xml)
}

fn read_xml(xml: &str) -> Result<PobBuild, PobError> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| PobError::Xml(e.to_string()))?;

    let build = doc
        .descendants()
        .find(|n| n.has_tag_name("Build"))
        .ok_or(PobError::NoBuild)?;
    let class_name = build.attribute("className").unwrap_or_default().to_string();
    let ascendancy_name = build
        .attribute("ascendClassName")
        .filter(|a| !a.is_empty() && *a != "None")
        .map(str::to_string);

    let level = build.attribute("level").and_then(|l| l.parse().ok());

    let trees: Vec<PobTree> = doc
        .descendants()
        .filter(|n| n.has_tag_name("Spec"))
        .map(|spec| PobTree {
            title: spec
                .attribute("title")
                .filter(|t| !t.trim().is_empty())
                .unwrap_or("Default")
                .to_string(),
            node_hashes: spec
                .attribute("nodes")
                .unwrap_or_default()
                .split(',')
                .filter_map(|s| s.trim().parse::<u32>().ok())
                .filter(|&h| h < CLUSTER_NODE_MIN)
                .collect(),
        })
        .collect();

    let active_tree = doc
        .descendants()
        .find(|n| n.has_tag_name("Tree"))
        .and_then(|t| t.attribute("activeSpec")?.parse::<usize>().ok())
        .and_then(|n| n.checked_sub(1))
        .filter(|&i| i < trees.len())
        .unwrap_or(0);

    Ok(PobBuild { class_name, ascendancy_name, level, trees, active_tree })
}
