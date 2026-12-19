#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gamewin;
mod overlay;

use overlay::{overlay_rect, Corner, Rect};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};

/// How often the overlay looks for the game window and follows it.
const FOLLOW_EVERY: Duration = Duration::from_millis(500);

/// Overlay settings shared by the follower thread, the tray menu and the shortcut.
#[derive(Default)]
struct OverlayState {
    /// Hidden by the player (F3 or the tray menu).
    user_hidden: AtomicBool,
    corner: Mutex<Corner>,
}

fn toggle_shortcut() -> Shortcut {
    Shortcut::new(None, Code::F3)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_companion(app)))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed && *shortcut == toggle_shortcut() {
                        toggle_overlay(app);
                    }
                })
                .build(),
        )
        .manage(OverlayState::default())
        .setup(|app| {
            let overlay = app.get_webview_window("overlay").expect("overlay window is in tauri.conf.json");
            // Clicks go through to the game; cards are handled with shortcuts only.
            overlay.set_ignore_cursor_events(true)?;
            build_tray(app.handle())?;
            if let Err(e) = app.global_shortcut().register(toggle_shortcut()) {
                eprintln!("F3 단축키를 등록하지 못했어요: {e}");
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || follow_game(handle));
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the companion window keeps the app running in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "companion" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("POE2 AI 코치를 시작하지 못했어요");
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "보조 창 열기", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "오버레이 보이기/숨기기", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("POE2 AI 코치")
        .menu(&Menu::with_items(app, &[&open, &toggle, &quit])?)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_companion(app),
            "toggle" => toggle_overlay(app),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn show_companion(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("companion") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn toggle_overlay(app: &AppHandle) {
    app.state::<OverlayState>().user_hidden.fetch_xor(true, Ordering::Relaxed);
}

/// Keeps the overlay over the game window's chosen corner, shown only while the game is in front
/// and the player has not hidden it.
fn follow_game(app: AppHandle) {
    let Some(overlay) = app.get_webview_window("overlay") else { return };
    let state = app.state::<OverlayState>();
    let mut game_hwnd = None;
    let mut placed: Option<Rect> = None;
    let mut shown = false;
    loop {
        let game = game_hwnd.and_then(gamewin::game_window_at).or_else(gamewin::find_game_window);
        game_hwnd = game.as_ref().map(|g| g.hwnd);
        let target = game
            .filter(|g| gamewin::is_foreground(g.hwnd) && !state.user_hidden.load(Ordering::Relaxed))
            .map(|g| overlay_rect(g.rect, *state.corner.lock().unwrap(), g.scale()));
        match target {
            Some(r) => {
                if placed != Some(r) {
                    let _ = overlay.set_size(PhysicalSize::new(r.w as u32, r.h as u32));
                    let _ = overlay.set_position(PhysicalPosition::new(r.x, r.y));
                    placed = Some(r);
                }
                if !shown && overlay.show().is_ok() {
                    shown = true;
                    let _ = app.emit("overlay-visible", true);
                }
            }
            None if shown => {
                let _ = overlay.hide();
                shown = false;
                let _ = app.emit("overlay-visible", false);
            }
            None => {}
        }
        std::thread::sleep(FOLLOW_EVERY);
    }
}
