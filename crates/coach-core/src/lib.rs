pub mod agents;
pub mod buildfile;
pub mod classes;
pub mod comparison;
pub mod gamedata;
pub mod gear;
pub mod gear_sync;
pub mod gear_view;
pub mod gem_goals;
pub mod gem_sync;
pub mod item;
pub mod judge;
pub mod log;
pub mod mods;
pub mod odds;
pub mod orbs;
pub mod plan;
pub mod progress;
pub mod prompts;
pub mod reading;
pub mod roster;
pub mod pob;
pub mod pob_pick;
pub mod roadmap;
pub mod text;

/// Files written by Windows editors may start with a UTF-8 byte order mark.
pub(crate) fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}
