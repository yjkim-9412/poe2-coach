//! Path of Building 2 export codes (optional in a build plan, spec 6.2.2): only class, ascendancy and tree sets are read.

use base64::Engine;
use std::fmt;
use std::io::Read;

#[derive(Debug, Clone, PartialEq)]
pub struct PobBuild {
    pub class_name: String,
    pub ascendancy_name: Option<String>,
    pub trees: Vec<PobTree>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PobTree {
    pub title: String,
    pub node_hashes: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PobError {
    Base64,
    Inflate,
    Xml(String),
    NoBuild,
}

impl fmt::Display for PobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PobError::Base64 => write!(f, "PoB 코드가 base64 형식이 아니에요."),
            PobError::Inflate => write!(f, "PoB 코드의 압축을 풀지 못했어요."),
            PobError::Xml(e) => write!(f, "PoB 코드 안의 XML을 읽지 못했어요: {e}"),
            PobError::NoBuild => write!(f, "PoB 코드에 Build 정보가 없어요."),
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

pub fn decode(code: &str) -> Result<PobBuild, PobError> {
    // Codes pasted from forums may wrap lines or use the standard alphabet.
    let cleaned: String = code
        .chars()
        .filter(|c| !c.is_whitespace())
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
    let doc = roxmltree::Document::parse(&xml).map_err(|e| PobError::Xml(e.to_string()))?;

    let build = doc
        .descendants()
        .find(|n| n.has_tag_name("Build"))
        .ok_or(PobError::NoBuild)?;
    let class_name = build.attribute("className").unwrap_or_default().to_string();
    let ascendancy_name = build
        .attribute("ascendClassName")
        .filter(|a| !a.is_empty() && *a != "None")
        .map(str::to_string);

    let trees = doc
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

    Ok(PobBuild { class_name, ascendancy_name, trees })
}
