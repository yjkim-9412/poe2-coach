#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account_check;
mod accounts;
mod ai;
mod characters;
mod chat;
mod commands;
mod gamewin;
mod gear;
mod hotkeys;
mod overlay;
mod paths;
mod store;
mod switch;
mod watch;

use commands::AppState;
use overlay::{overlay_rect, Corner, Rect};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, RunEvent, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// How often the overlay looks for the game window and follows it.
const FOLLOW_EVERY: Duration = Duration::from_millis(500);

/// Overlay settings shared by the follower thread, the tray menu and the shortcut.
struct OverlayState {
    /// Hidden by the player (F3 by default, or the tray menu).
    user_hidden: AtomicBool,
    corner: Mutex<Corner>,
    toggle: Mutex<Option<Shortcut>>,
}

/// Registers `key` (such as "F3") as the overlay toggle in place of the current one.
pub fn set_toggle_hotkey(app: &AppHandle, key: &str) -> Result<(), String> {
    hotkeys::replace_shortcut(app, &app.state::<OverlayState>().toggle, key)
}

/// Registers the hotkeys when the game comes to the front and lets go of them when it leaves, so F2
/// and F3 keep working in other programs.
fn gate_hotkeys(app: &AppHandle, game_in_front: bool) {
    let keys = app.state::<hotkeys::Keys>();
    let mut gate = keys.0.lock().unwrap();
    let Some(live) = gate.update(game_in_front) else { return };
    let shortcuts = app.global_shortcut();
    let toggle = *app.state::<OverlayState>().toggle.lock().unwrap();
    for key in std::iter::once(toggle).chain(hotkeys::eval_keys(app)).flatten() {
        if live {
            if let Err(e) = shortcuts.register(key) {
                eprintln!("단축키를 등록하지 못했어요: {e}");
            }
        } else {
            let _ = shortcuts.unregister(key);
        }
    }
}

pub fn set_corner(app: &AppHandle, corner: Corner) {
    *app.state::<OverlayState>().corner.lock().unwrap() = corner;
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_companion(app)))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let toggle = *app.state::<OverlayState>().toggle.lock().unwrap();
                    if toggle == Some(*shortcut) {
                        toggle_overlay(app);
                    } else if let Some(detailed) = hotkeys::eval_key_detailed(app, shortcut) {
                        // The player asked for a card: bring back an overlay they hid with the toggle key.
                        let was_hidden = app.state::<OverlayState>().user_hidden.swap(false, Ordering::Relaxed);
                        hotkeys::on_eval_pressed(app, was_hidden, detailed);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::list_builds,
            commands::select_build,
            commands::get_plan,
            commands::send_to_game,
            commands::get_progress,
            commands::found_paths,
            commands::refind_log,
            commands::choose_log_file,
            commands::current_character,
            commands::set_level,
            commands::get_marks,
            commands::mark_target,
            commands::mark_gem,
            commands::import_character_tree,
            commands::clear_character_tree,
            commands::get_roadmap,
            commands::open_in_solved_exile,
            commands::get_settings,
            commands::get_selected_build,
            commands::save_settings,
            commands::set_chat_ai,
            commands::list_events,
            commands::list_item_evals,
            account_check::ai_accounts,
            account_check::ai_login,
            commands::eval_mode_now,
            chat::chat_send,
            chat::chat_clear,
            chat::open_link,
            gear::get_gear,
            gear::gear_sync_now,
            gear::gear_review,
            gear::gear_save_settings,
            gear::gear_pick_file,
            gear::gear_save_evaluated,
            characters::pob_proposal,
            characters::confirm_pob_file,
            characters::choose_pob_file,
            characters::list_characters,
            characters::switch_character,
            characters::register_character,
            characters::register_manual,
            characters::hide_name,
            characters::show_hidden_names,
            characters::archive_character,
            characters::unarchive_character,
            characters::delete_character,
            characters::set_auto_switch,
            characters::set_toast_on_switch,
            characters::take_startup_notice,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let agent_dir = coach_core::agents::agent_dir();
            if let Some(dir) = &agent_dir {
                // The checker ships next to the app (bundle.externalBin).
                let cli = std::env::current_exe()?.with_file_name("poe2-coach-cli.exe");
                if let Err(e) = coach_core::agents::write_agent_files(dir, &cli) {
                    eprintln!("에이전트 안내 파일을 생성하지 못했어요({}): {e}", dir.display());
                }
            }
            let data_dir = app.path().app_data_dir()?;
            // The old single-character records move into the first character before anything reads them (spec 6.8).
            let records = characters::prepare(&data_dir);
            let state = AppState::new(data_dir, agent_dir.map(|d| d.join("builds")), records);
            let settings = state.settings.lock().unwrap().clone();
            app.manage(gear::Gear::default());
            app.manage(state);
            app.manage(OverlayState {
                user_hidden: AtomicBool::new(false),
                corner: Mutex::new(settings.corner),
                toggle: Mutex::new(None),
            });
            app.manage(hotkeys::EvalState::default());
            app.manage(hotkeys::Keys::default());
            app.manage(chat::ChatState::default());
            app.manage(account_check::Accounts::default());
            account_check::refresh(&handle, &ai::CHAIN);
            if let Err(e) = set_toggle_hotkey(&handle, &settings.hotkey_toggle) {
                eprintln!("{e}");
            }
            if let Err(e) = hotkeys::set_eval_hotkeys(&handle, &settings.hotkey_eval, &settings.hotkey_eval_detailed) {
                eprintln!("{e}");
            }

            let overlay = app.get_webview_window("overlay").expect("overlay window is in tauri.conf.json");
            // Clicks go through to the game; cards are handled with shortcuts only.
            overlay.set_ignore_cursor_events(true)?;
            build_tray(&handle)?;
            for run in [follow_game, watch::run_builds, watch::run_log, gear::run_watch, characters::at_start] {
                let handle = handle.clone();
                std::thread::spawn(move || run(handle));
            }
            // The modifier data (about 1 MB of JSON) is read before the first evaluation key press needs it.
            std::thread::spawn(|| {
                coach_core::mods::ModData::bundled();
            });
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
        .build(tauri::generate_context!())
        .expect("POE2 AI 코치를 시작하지 못했어요")
        .run(|app, event| {
            // The current character's level and last play, held back for up to a minute, are written now (spec 6.3).
            if let RunEvent::Exit = event {
                switch::on_exit(app);
            }
        });
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "코치 창 열기", true, None::<&str>)?;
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
        // The overlay shows only over the game in front, so only the front window needs a look.
        let game = game_hwnd.and_then(gamewin::game_window_at).or_else(gamewin::foreground_game_window);
        game_hwnd = game.as_ref().map(|g| g.hwnd);
        let in_front = game.filter(|g| gamewin::is_foreground(g.hwnd));
        gate_hotkeys(&app, in_front.is_some());
        let target = in_front
            .filter(|_| !state.user_hidden.load(Ordering::Relaxed))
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
                }
            }
            None if shown => {
                let _ = overlay.hide();
                shown = false;
            }
            None => {}
        }
        std::thread::sleep(FOLLOW_EVERY);
    }
}
