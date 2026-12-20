//! Where the card column sits over the game window, and the short notice shown over the game when the app follows
//! another character.

use serde::{Deserialize, Serialize};

/// The card column, in logical pixels.
const COLUMN_W: f64 = 360.0;
const COLUMN_H: f64 = 520.0;
/// Gap between the column and the game window's edge, in logical pixels.
const MARGIN: f64 = 16.0;

/// `overlay-notice` (spec 6.3): four seconds over the game, nothing to press. Not a card: it goes into no history
/// and no AI request. The character name is shown on this computer only (spec 6.9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayNotice {
    pub title_ko: String,
    pub body_ko: String,
}

/// The notice for a switch from the log to `name`, whose selected build is titled `build`; `key` is the evaluation
/// key as the settings have it.
pub fn switch_notice(name: &str, build: Option<&str>, key: &str) -> OverlayNotice {
    let body_ko = match build {
        Some(build) => format!("{key} 평가는 이 캐릭터의 빌드({build})로 해요"),
        None => format!("{key} 평가는 이 캐릭터의 빌드로 해요 · 아직 고른 빌드가 없어요"),
    };
    OverlayNotice { title_ko: format!("캐릭터: {name}"), body_ko }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Corner {
    #[default]
    TopRight,
    MiddleRight,
    TopLeft,
}

/// A rectangle in physical (screen) pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// The overlay's rectangle inside `game` (its client area), for a display `scale` (1.5 = 150%).
pub fn overlay_rect(game: Rect, corner: Corner, scale: f64) -> Rect {
    let px = |logical: f64| (logical * scale).round() as i32;
    let (w, h, margin) = (px(COLUMN_W), px(COLUMN_H), px(MARGIN));
    let right = game.x + game.w - margin - w;
    let (x, y) = match corner {
        Corner::TopRight => (right, game.y + margin),
        Corner::MiddleRight => (right, game.y + (game.h - h) / 2),
        Corner::TopLeft => (game.x + margin, game.y + margin),
    };
    Rect { x, y, w, h }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_right_sits_inside_game_with_margin() {
        let r = overlay_rect(Rect { x: 0, y: 0, w: 1920, h: 1080 }, Corner::TopRight, 1.0);
        assert_eq!((r.x, r.y, r.w, r.h), (1920 - 16 - 360, 16, 360, 520));
    }

    #[test]
    fn scale_150_uses_physical_pixels() {
        let r = overlay_rect(Rect { x: 100, y: 50, w: 2560, h: 1440 }, Corner::TopLeft, 1.5);
        assert_eq!((r.x, r.y, r.w, r.h), (100 + 24, 50 + 24, 540, 780));
    }

    #[test]
    fn middle_right_is_vertically_centered() {
        let r = overlay_rect(Rect { x: 0, y: 100, w: 1920, h: 1080 }, Corner::MiddleRight, 1.25);
        assert_eq!((r.x, r.y, r.w, r.h), (1920 - 20 - 450, 100 + (1080 - 650) / 2, 450, 650));
    }

    #[test]
    fn corner_names_in_settings() {
        assert_eq!(serde_json::to_string(&Corner::MiddleRight).unwrap(), "\"middle_right\"");
    }

    #[test]
    fn the_switch_notice_names_the_character_and_its_build() {
        let n = switch_notice("얼음워리어", Some("얼음 창 워리어"), "F2");
        assert_eq!(n.title_ko, "캐릭터: 얼음워리어");
        assert_eq!(n.body_ko, "F2 평가는 이 캐릭터의 빌드(얼음 창 워리어)로 해요");
        let none = switch_notice("TestChar", None, "Ctrl+F2");
        assert_eq!(none.body_ko, "Ctrl+F2 평가는 이 캐릭터의 빌드로 해요 · 아직 고른 빌드가 없어요");
        assert_eq!(serde_json::to_value(&n).unwrap(), serde_json::json!({ "titleKo": "캐릭터: 얼음워리어", "bodyKo": n.body_ko }));
    }
}
