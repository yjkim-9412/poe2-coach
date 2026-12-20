//! Finding the PoB file that belongs to a character (spec 6.6): scan the user's PoB folder and pick the file
//! whose class matches, that no other character uses, and whose level is closest.

use crate::classes::class_matches;
use crate::gamedata::GameData;
use crate::pob::read_xml;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PobFile {
    pub path: PathBuf,
    pub class_name: String,
    pub ascendancy_name: Option<String>,
    pub level: Option<u8>,
    /// The file's modified time, Unix seconds.
    pub saved_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub best: Option<PathBuf>,
    /// Other files with a matching class that were not picked.
    pub similar: usize,
}

/// Every `.xml` below `dir` that is a PoB build. Unreadable or non-PoB files are skipped.
pub fn scan(dir: &Path) -> Vec<PobFile> {
    let mut out = Vec::new();
    walk(dir, &mut out);
    out
}

fn walk(dir: &Path, out: &mut Vec<PobFile>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")) {
            if let Some(file) = read_file(&path) {
                out.push(file);
            }
        }
    }
}

fn read_file(path: &Path) -> Option<PobFile> {
    let text = std::fs::read_to_string(path).ok()?;
    let build = read_xml(crate::strip_bom(&text)).ok()?;
    let saved_at = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);
    Some(PobFile {
        path: path.to_path_buf(),
        class_name: build.class_name,
        ascendancy_name: build.ascendancy_name,
        level: build.level,
        saved_at,
    })
}

/// The best file for a character: class matches, not already `taken`, closest level, newest save, and of equals the
/// first path, so the same files always give the same pick.
pub fn pick(files: &[PobFile], class: &str, level: u8, taken: &[PathBuf], data: &GameData) -> Pick {
    let mut candidates: Vec<&PobFile> = files
        .iter()
        .filter(|f| class_matches(class, &f.class_name, f.ascendancy_name.as_deref(), data))
        .filter(|f| !taken.contains(&f.path))
        .collect();
    // A file without a level is the worst fit.
    let key = |f: &PobFile| {
        let gap = f.level.map_or(u8::MAX as i32 + 1, |l| (l as i32 - level as i32).abs());
        (gap, std::cmp::Reverse(f.saved_at), f.path.clone())
    };
    candidates.sort_by_cached_key(|f| key(f));
    Pick {
        best: candidates.first().map(|f| f.path.clone()),
        similar: candidates.len().saturating_sub(1),
    }
}
