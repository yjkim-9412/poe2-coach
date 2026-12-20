//! Finding the PoB file that belongs to a character (spec 6.6): scan the user's PoB folder and pick the file
//! whose class matches, that no other character uses, and whose level is closest.

use crate::classes::class_matches;
use crate::gamedata::GameData;
use std::path::{Path, PathBuf};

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
pub struct Pick<'f> {
    pub best: Option<&'f PobFile>,
    /// Other files with a matching class that were not picked.
    pub similar: usize,
}

/// Two names of one file: Windows paths ignore case, and either slash separates.
pub fn same_file(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    key(a) == key(b)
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
        // The listing knows the kind already; only a link is followed to see whether it leads to a folder.
        let is_dir = entry.file_type().map_or_else(|_| path.is_dir(), |t| t.is_dir() || (t.is_symlink() && path.is_dir()));
        if is_dir {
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
    let build = crate::pob::decode(&text).ok()?;
    // Seconds; a file without a time, or from before 1970, counts as the oldest.
    let saved_at = crate::modified_ms(path).filter(|ms| *ms >= 0).map_or(0, |ms| ms / 1000);
    Some(PobFile {
        path: path.to_path_buf(),
        class_name: build.class_name,
        ascendancy_name: build.ascendancy_name,
        level: build.level,
        saved_at,
    })
}

/// The best file for a character: class matches, not already `taken` (by another name of the same file too), closest
/// level, newest save, and of equals the first path, so the same files always give the same pick.
pub fn pick<'f>(files: &'f [PobFile], class: &str, level: u8, taken: &[PathBuf], data: &GameData) -> Pick<'f> {
    let mut candidates: Vec<&PobFile> = files
        .iter()
        .filter(|f| class_matches(class, &f.class_name, f.ascendancy_name.as_deref(), data))
        .filter(|f| !taken.iter().any(|t| same_file(t, &f.path)))
        .collect();
    // A file without a level is the worst fit.
    let key = |f: &PobFile| {
        let gap = f.level.map_or(u8::MAX as i32 + 1, |l| (l as i32 - level as i32).abs());
        (gap, std::cmp::Reverse(f.saved_at), f.path.clone())
    };
    candidates.sort_by_cached_key(|f| key(f));
    Pick {
        best: candidates.first().copied(),
        similar: candidates.len().saturating_sub(1),
    }
}
