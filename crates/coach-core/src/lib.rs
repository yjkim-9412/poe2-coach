pub mod agents;
pub mod buildfile;
pub mod gamedata;
pub mod item;
pub mod log;
pub mod orbs;
pub mod plan;
pub mod progress;
pub mod prompts;
pub mod pob;
pub mod roadmap;

/// Files written by Windows editors may start with a UTF-8 byte order mark.
pub(crate) fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}
