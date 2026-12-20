//! Finding the game log and the Path of Building folder on this PC (design 2026-12-20 6.6). Read only: install
//! folders are checked for a log's existence and modified time, never opened.

use coach_core::Lang;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const KAKAO_DEFAULT: &str = r"C:\Kakaogames\Path of Exile2";
const STANDALONE_DEFAULT: &str = r"C:\Program Files (x86)\Grinding Gear Games\Path of Exile 2";
const GAME_FOLDER: &str = "Path of Exile 2";

pub(crate) fn log_names(language: Lang) -> [&'static str; 2] {
    language.pick(["KakaoClient.txt", "Client.txt"], ["Client.txt", "KakaoClient.txt"])
}

/// Initial location only. A path the player already saved wins in either language.
pub(crate) fn default_log(language: Lang) -> PathBuf {
    let root = language.pick(KAKAO_DEFAULT, STANDALONE_DEFAULT);
    Path::new(root).join("logs").join(log_names(language)[0])
}

/// Where the game may be installed, as far as this PC says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Roots {
    /// Steam library folders; the game sits in `steamapps\common\Path of Exile 2`.
    pub steam_libraries: Vec<PathBuf>,
    /// `InstallLocation` of the uninstall-list entries named "Path of Exile 2".
    pub uninstall_locations: Vec<PathBuf>,
    /// The default install folders of the Kakao and standalone clients.
    pub fixed: Vec<PathBuf>,
}

pub fn roots() -> Roots {
    Roots {
        steam_libraries: registry::steam_libraries(),
        uninstall_locations: registry::uninstall_locations(),
        fixed: vec![PathBuf::from(KAKAO_DEFAULT), PathBuf::from(STANDALONE_DEFAULT)],
    }
}

/// The `"path"` values of a `libraryfolders.vdf`, with its doubled backslashes undone.
pub fn parse_library_folders(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let mut quoted = line.split('"').skip(1).step_by(2);
            let (key, value) = (quoted.next()?, quoted.next()?);
            (key == "path" && !value.is_empty()).then(|| PathBuf::from(value.replace(r"\\", r"\")))
        })
        .collect()
}

/// The game's logs that exist under the install folders in `r`.
pub fn log_candidates(r: &Roots) -> Vec<PathBuf> {
    let steam = r.steam_libraries.iter().map(|l| l.join("steamapps").join("common").join(GAME_FOLDER));
    let installs = r.fixed.iter().cloned().chain(r.uninstall_locations.iter().cloned()).chain(steam);
    let mut found: Vec<PathBuf> = Vec::new();
    for name in log_names(Lang::current()) {
        for install in installs.clone() {
            let log = install.join("logs").join(name);
            if log.is_file() && !found.contains(&log) {
                found.push(log);
            }
        }
    }
    found
}

/// Prefer the UI language's client, then the most recently updated log for that client.
pub fn newest(paths: &[PathBuf]) -> Option<PathBuf> {
    let preferred = log_names(Lang::current())[0];
    paths.iter().max_by_key(|p| {
        let matches = p.file_name().is_some_and(|file| file.eq_ignore_ascii_case(std::ffi::OsStr::new(preferred)));
        (matches, coach_core::modified_ms(p).unwrap_or(0))
    }).cloned()
}

/// The log to follow. A stored path that exists is kept as it is (the player may have chosen it); only without
/// one are the game window and then the install folders asked, and the result is not written to the settings here.
pub fn pick_log(
    stored: &Path,
    from_window: impl FnOnce() -> Option<PathBuf>,
    from_installs: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    if stored.is_file() {
        return Some(stored.to_path_buf());
    }
    from_window().or_else(from_installs)
}

/// The log beside the running game, when the game is up.
pub fn log_by_game_window() -> Option<PathBuf> {
    let game = crate::gamewin::find_game_window()?;
    let logs = game.exe_path.parent()?.join("logs");
    log_names(Lang::current()).iter().map(|n| logs.join(n)).find(|p| p.is_file())
}

/// How long the install folders read from the registry are used: while no log is found it is looked for every 2 s.
const ROOTS_FOR: Duration = Duration::from_secs(60);

/// The install folders last read, with when.
static ROOTS: Mutex<Option<(Instant, Roots)>> = Mutex::new(None);

/// The preferred client's newest available log, using installs read within the last minute.
pub fn log_in_installs() -> Option<PathBuf> {
    newest(&log_candidates(&kept(&ROOTS, Instant::now(), ROOTS_FOR, roots)))
}

/// [`log_in_installs`] with the install folders read now ([다시 찾기]).
pub fn log_in_installs_now() -> Option<PathBuf> {
    newest(&log_candidates(&kept(&ROOTS, Instant::now(), Duration::ZERO, roots)))
}

/// The value in `cache` while it is younger than `ttl` at `now`; else one from `read`, kept with `now`. `read` runs
/// with the cache unlocked: a slow or failing read holds up no other caller.
fn kept<T: Clone>(cache: &Mutex<Option<(Instant, T)>>, now: Instant, ttl: Duration, read: impl FnOnce() -> T) -> T {
    let held = cache.lock().unwrap().as_ref().filter(|(at, _)| now.saturating_duration_since(*at) < ttl).map(|(_, v)| v.clone());
    if let Some(value) = held {
        return value;
    }
    let value = read();
    *cache.lock().unwrap() = Some((now, value.clone()));
    value
}

/// Whether an uninstall-list name is Path of Exile 2's, in English or in the Kakao client's Korean (spacing and case ignored).
pub fn is_poe2_name(name: &str) -> bool {
    let squeezed = coach_core::text::squash(name);
    squeezed.contains("pathofexile2") || squeezed.contains("패스오브엑자일2")
}

/// `dir` without a trailing separator, except that a drive root keeps it (`C:\` stays `C:\`, not `C:`).
pub fn trim_separator(dir: &str) -> PathBuf {
    let dir = dir.trim();
    let trimmed = dir.trim_end_matches(['/', '\\']);
    if trimmed.ends_with(':') && trimmed.len() < dir.len() {
        return PathBuf::from(&dir[..trimmed.len() + 1]);
    }
    PathBuf::from(trimmed)
}

/// `buildPath` of PoB's `Settings.xml` (`<Misc buildPath="..."/>`, which PoB writes only when it is not the default).
pub fn build_path_setting(settings_xml: &str) -> Option<PathBuf> {
    let doc = roxmltree::Document::parse(settings_xml).ok()?;
    let value = doc
        .descendants()
        .find(|n| n.has_tag_name("Misc"))?
        .attribute("buildPath")?
        .trim();
    (!value.trim_end_matches(['/', '\\']).is_empty()).then(|| trim_separator(value))
}

/// PoB's build folder under `documents`.
pub fn pob_builds_in(documents: &Path) -> Option<PathBuf> {
    let pob = documents.join("Path of Building (PoE2)");
    let custom = std::fs::read_to_string(pob.join("Settings.xml"))
        .ok()
        .and_then(|xml| build_path_setting(&xml))
        .filter(|p| p.is_dir());
    custom.or_else(|| Some(pob.join("Builds")).filter(|p| p.is_dir()))
}

pub fn pob_builds_dir() -> Option<PathBuf> {
    pob_builds_in(&dirs::document_dir()?)
}

/// What was found on this PC; `None` is not found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundPaths {
    pub log: Option<String>,
    pub pob_builds: Option<String>,
    pub build_planner: Option<String>,
    /// The app's own agent build folder.
    pub builds: Option<String>,
}

fn text(p: Option<PathBuf>) -> Option<String> {
    p.map(|p| p.display().to_string())
}

/// The folders on this PC other than the log.
pub fn found_folders(log: Option<PathBuf>, builds_dir: Option<&Path>) -> FoundPaths {
    let planner = coach_core::buildfile::build_planner_dir().filter(|p| p.is_dir());
    FoundPaths {
        log: text(log),
        pob_builds: text(pob_builds_dir()),
        build_planner: text(planner),
        builds: text(builds_dir.map(Path::to_path_buf)),
    }
}

#[cfg(windows)]
mod registry {
    use super::{is_poe2_name, parse_library_folders, trim_separator};
    use std::path::PathBuf;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ,
        RRF_RT_REG_SZ,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn open(root: HKEY, path: &str) -> Option<HKEY> {
        let path = wide(path);
        let mut key = HKEY::default();
        let status = unsafe { RegOpenKeyExW(root, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key) };
        (status == ERROR_SUCCESS).then_some(key)
    }

    fn string_value(key: HKEY, name: &str) -> Option<String> {
        let name = wide(name);
        let mut bytes = 0u32;
        let name = PCWSTR(name.as_ptr());
        let sized = unsafe { RegGetValueW(key, PCWSTR::null(), name, RRF_RT_REG_SZ, None, None, Some(&mut bytes)) };
        if sized != ERROR_SUCCESS || bytes == 0 {
            return None;
        }
        let mut buf = vec![0u16; bytes as usize / 2 + 1];
        let status = unsafe {
            RegGetValueW(key, PCWSTR::null(), name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut bytes))
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }

    fn subkeys(key: HKEY) -> Vec<String> {
        let mut names = Vec::new();
        for index in 0.. {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(key, index, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None)
            };
            if status != ERROR_SUCCESS {
                break;
            }
            names.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        names
    }

    pub fn steam_libraries() -> Vec<PathBuf> {
        let Some(key) = open(HKEY_CURRENT_USER, r"Software\Valve\Steam") else { return Vec::new() };
        let steam = string_value(key, "SteamPath");
        let _ = unsafe { RegCloseKey(key) };
        let Some(steam) = steam.map(PathBuf::from) else { return Vec::new() };
        let mut libraries = vec![steam.clone()];
        if let Ok(vdf) = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")) {
            for library in parse_library_folders(&vdf) {
                if !libraries.contains(&library) {
                    libraries.push(library);
                }
            }
        }
        libraries
    }

    pub fn uninstall_locations() -> Vec<PathBuf> {
        let lists = [
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
            (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
            (HKEY_CURRENT_USER, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        ];
        let mut found = Vec::new();
        for (root, path) in lists {
            let Some(list) = open(root, path) else { continue };
            for name in subkeys(list) {
                let Some(entry) = open(list, &name) else { continue };
                let named = string_value(entry, "DisplayName").is_some_and(|n| is_poe2_name(&n));
                let location = named.then(|| string_value(entry, "InstallLocation")).flatten();
                let _ = unsafe { RegCloseKey(entry) };
                if let Some(location) = location.filter(|l| !l.trim().is_empty()) {
                    let location = trim_separator(&location);
                    if !found.contains(&location) {
                        found.push(location);
                    }
                }
            }
            let _ = unsafe { RegCloseKey(list) };
        }
        found
    }

}

#[cfg(not(windows))]
mod registry {
    use std::path::PathBuf;
    pub fn steam_libraries() -> Vec<PathBuf> {
        Vec::new()
    }
    pub fn uninstall_locations() -> Vec<PathBuf> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::time::SystemTime;

    #[test]
    fn the_install_folders_are_read_again_after_a_minute() {
        let cache = Mutex::new(None);
        let reads = std::cell::Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            reads.get()
        };
        let t0 = Instant::now();
        assert_eq!(kept(&cache, t0, ROOTS_FOR, read), 1);
        assert_eq!(kept(&cache, t0 + Duration::from_secs(59), ROOTS_FOR, read), 1, "kept");
        assert_eq!(kept(&cache, t0 + ROOTS_FOR, ROOTS_FOR, read), 2, "a minute on: read again");
        assert_eq!(kept(&cache, t0 + ROOTS_FOR, Duration::ZERO, read), 3, "read now when asked");
        let other = Mutex::new(None);
        assert!(kept(&other, t0, ROOTS_FOR, || other.try_lock().is_ok()), "read with the cache unlocked");
    }

    fn log_at(dir: &Path, rel: &str) -> PathBuf {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        File::create(&p).unwrap();
        p
    }

    fn touch(p: &Path, secs: u64) {
        let f = fs::OpenOptions::new().write(true).open(p).unwrap();
        f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
    }

    #[test]
    fn candidates_cover_kakao_steam_and_standalone() {
        let t = tempfile::tempdir().unwrap();
        let kakao = log_at(t.path(), r"kakao\logs\KakaoClient.txt");
        let standalone = log_at(t.path(), r"ggg\Path of Exile 2\logs\Client.txt");
        let steam = log_at(t.path(), r"lib\steamapps\common\Path of Exile 2\logs\Client.txt");
        let uninstall = log_at(t.path(), r"other\logs\Client.txt");
        fs::create_dir_all(t.path().join("empty")).unwrap();
        let r = Roots {
            steam_libraries: vec![t.path().join("lib"), t.path().join("nolib")],
            uninstall_locations: vec![t.path().join("other"), t.path().join("empty")],
            fixed: vec![t.path().join("kakao"), t.path().join(r"ggg\Path of Exile 2")],
        };
        let found = log_candidates(&r);
        assert_eq!(found.len(), 4);
        for p in [kakao, standalone, steam, uninstall] {
            assert!(found.contains(&p), "missing {}", p.display());
        }
        assert!(log_candidates(&Roots::default()).is_empty());
    }

    #[test]
    fn auto_detection_prefers_the_locale_and_keeps_the_other_client_as_a_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let kakao = log_at(dir.path(), "game/logs/KakaoClient.txt");
        let ggg = log_at(dir.path(), "game/logs/Client.txt");
        let roots = Roots { fixed: vec![dir.path().join("game")], ..Roots::default() };
        for (lang, first, second) in [(Lang::En, &ggg, &kakao), (Lang::Ko, &kakao, &ggg)] {
            lang.with(|| {
                touch(first, 1000);
                touch(second, 2000);
                let candidates = log_candidates(&roots);
                assert_eq!(candidates, [first.clone(), second.clone()]);
                assert_eq!(newest(&candidates), Some(first.clone()));
                assert_eq!(newest(&candidates[1..]), Some(second.clone()));
                assert_eq!(pick_log(second, || None, || newest(&candidates)), Some(second.clone()));
            });
        }
    }

    #[test]
    fn newest_log_wins_among_candidates() {
        let t = tempfile::tempdir().unwrap();
        let old = log_at(t.path(), "a/Client.txt");
        let recent = log_at(t.path(), "b/Client.txt");
        let older = log_at(t.path(), "c/Client.txt");
        touch(&old, 2000);
        touch(&recent, 3000);
        touch(&older, 1000);
        assert_eq!(newest(&[old, recent.clone(), older]), Some(recent));
        assert_eq!(newest(&[]), None);
    }

    #[test]
    fn stored_log_path_is_kept_when_it_exists() {
        let t = tempfile::tempdir().unwrap();
        let stored = log_at(t.path(), "mine/Client.txt");
        let other = t.path().join("other.txt");
        let kept = pick_log(&stored, || panic!("window asked"), || panic!("installs asked"));
        assert_eq!(kept, Some(stored));
        // A stored path that is gone is searched anew: the window first, then the installs.
        let gone = t.path().join("gone.txt");
        assert_eq!(pick_log(&gone, || Some(other.clone()), || panic!("installs asked")), Some(other.clone()));
        assert_eq!(pick_log(&gone, || None, || Some(other.clone())), Some(other));
        assert_eq!(pick_log(&gone, || None, || None), None);
    }

    #[test]
    fn poe2_names_match_in_english_and_kakao_korean() {
        for yes in ["Path of Exile 2", "패스 오브 엑자일2", "패스 오브 엑자일 2", "PATH OF EXILE 2 (Steam)"] {
            assert!(is_poe2_name(yes), "{yes}");
        }
        for no in ["Path of Exile", "패스 오브 엑자일", "카카오게임즈 스타터"] {
            assert!(!is_poe2_name(no), "{no}");
        }
    }

    #[test]
    fn a_trailing_separator_is_trimmed_but_a_drive_root_keeps_it() {
        assert_eq!(trim_separator(r"D:\Builds\\"), PathBuf::from(r"D:\Builds"));
        assert_eq!(trim_separator("D:/Builds/"), PathBuf::from("D:/Builds"));
        assert_eq!(trim_separator(r"C:\"), PathBuf::from(r"C:\"));
        assert_eq!(trim_separator("C:/"), PathBuf::from("C:/"));
        let xml = r#"<PathOfBuilding2><Misc buildPath="D:\"/></PathOfBuilding2>"#;
        assert_eq!(build_path_setting(xml), Some(PathBuf::from(r"D:\")));
    }

    #[test]
    fn libraryfolders_vdf_paths_are_read() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}\n";
        assert_eq!(
            parse_library_folders(vdf),
            vec![PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from(r"D:\SteamLibrary")]
        );
    }

    #[test]
    fn pob_build_folder_follows_settings_xml_only_when_it_exists() {
        let t = tempfile::tempdir().unwrap();
        let docs = t.path();
        let pob = docs.join("Path of Building (PoE2)");
        fs::create_dir_all(pob.join("Builds")).unwrap();
        assert_eq!(pob_builds_in(docs), Some(pob.join("Builds")));
        let custom = t.path().join("my builds");
        fs::create_dir_all(&custom).unwrap();
        let xml = format!("<PathOfBuilding2><Misc buildPath=\"{}\\\"/></PathOfBuilding2>", custom.display());
        fs::write(pob.join("Settings.xml"), xml).unwrap();
        assert_eq!(pob_builds_in(docs), Some(custom));
        fs::write(pob.join("Settings.xml"), "<PathOfBuilding2><Misc buildPath=\"Z:\\nowhere\"/></PathOfBuilding2>").unwrap();
        assert_eq!(pob_builds_in(docs), Some(pob.join("Builds")));
        fs::write(pob.join("Settings.xml"), "<PathOfBuilding2><Misc/></PathOfBuilding2>").unwrap();
        assert_eq!(pob_builds_in(docs), Some(pob.join("Builds")));
    }
}
