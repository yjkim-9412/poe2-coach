#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
extern crate coach_core;

mod account_check;
mod accounts;
mod ai;
mod characters;
mod chat;
mod commands;
mod gamewin;
mod gear;
mod gem_sync;
mod guide;
mod hotkeys;
mod overlay;
mod passives;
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
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, RunEvent, WindowEvent};
use tauri_plugin_global_shortcut::{Shortcut, ShortcutState};

/// How often the overlay looks for the game window and follows it.
const FOLLOW_EVERY: Duration = Duration::from_millis(500);

/// Overlay settings shared by the follower thread, the tray menu and the shortcut.
struct OverlayState {
    /// Hidden by the player (F4 by default, or the tray menu). The window stays over the game and
    /// shows only a small "hidden" chip, so a forgotten hide never looks like a broken coach.
    user_hidden: AtomicBool,
    corner: Mutex<Corner>,
}

fn handle_shortcut(app: &AppHandle, shortcut: &Shortcut) -> bool {
    let keys = *app.state::<hotkeys::Keys>().bindings.lock().unwrap();
    if !keys.all().contains(shortcut) {
        return false;
    }
    hotkeys::pressed(app, shortcut);
    if *shortcut == keys.toggle {
        toggle_overlay(app);
    } else if Some(*shortcut) == keys.guide {
        guide::toggle(app);
    } else if Some(*shortcut) == keys.gem_next || Some(*shortcut) == keys.gem_done {
        guide::interact(app, Some(*shortcut) == keys.gem_done);
    } else {
        let was_hidden = app.state::<OverlayState>().user_hidden.swap(false, Ordering::Relaxed);
        if was_hidden {
            let _ = app.emit_to("overlay", "overlay-feedback", ());
        }
        if Some(*shortcut) == keys.reference {
            hotkeys::on_reference_pressed(app, was_hidden);
        } else {
            hotkeys::on_eval_pressed(app, was_hidden, *shortcut == keys.detailed);
        }
    }
    true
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
                    // A queued Windows event can arrive after Alt+Tab, before the next poll.
                    if event.state() != ShortcutState::Pressed || gamewin::foreground_game_window().is_none() {
                        return;
                    }
                    handle_shortcut(app, shortcut);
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
            commands::sync_character_gems,
            commands::mark_support,
            commands::import_character_tree,
            commands::clear_character_tree,
            commands::get_roadmap,
            commands::open_in_solved_exile,
            commands::get_settings,
            commands::get_selected_build,
            commands::save_settings,
            commands::set_language,
            commands::set_chat_ai,
            commands::list_events,
            commands::list_item_evals,
            hotkeys::hotkey_status,
            hotkeys::quick_clipboard_eval,
            account_check::ai_accounts,
            account_check::ai_login,
            commands::eval_mode_now,
            chat::chat_send,
            chat::chat_history,
            chat::chat_select,
            chat::chat_delete,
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
            let data_dir = app.path().app_data_dir()?;
            // Load once so the one-shot moved_keys flag survives the record migration.
            let mut settings = store::load_settings(&data_dir);
            settings.language.activate();
            // The old single-character records move into the first character before anything reads them (spec 6.8).
            let records = characters::prepare_records(&data_dir, &mut settings);
            let state = AppState::from_settings(data_dir, agent_dir.map(|d| d.join("builds")), records, settings.clone());
            if let Err(message) = state.write_agent_files() {
                eprintln!("{message}");
            }
            app.manage(gear::Gear::load(&state.data_dir, &state.slot.lock().unwrap().gear.clone()));
            app.manage(chat::ChatState::default());
            app.manage(state);
            app.manage(OverlayState {
                user_hidden: AtomicBool::new(false),
                corner: Mutex::new(settings.corner),
            });
            app.manage(hotkeys::EvalState::default());
            app.manage(guide::GuideState::default());
            app.manage(hotkeys::Keys::new(&settings));
            app.manage(account_check::Accounts::default());

            // WebView2 can dispatch companion IPC while building the other window,
            // before Tauri calls setup. Allow the page to load only after all state exists.
            let companion = app.config().app.windows.iter().find(|w| w.label == "companion")
                .expect("companion window is in tauri.conf.json");
            // Both WebViews need the saved language before React's first render.
            let initial_language = tr!("window.__POE2_COACH_LANG__ = 'ko'", "window.__POE2_COACH_LANG__ = 'en'");
            tauri::WebviewWindowBuilder::from_config(&handle, companion)?
                .title(companion_title())
                .initialization_script(initial_language)
                .build()?;
            account_check::refresh(&handle, &ai::CHAIN);

            let overlay_config = app.config().app.windows.iter().find(|w| w.label == "overlay")
                .expect("overlay window is in tauri.conf.json");
            let overlay = tauri::WebviewWindowBuilder::from_config(&handle, overlay_config)?
                .title(overlay_title())
                .initialization_script(initial_language)
                .build()?;
            // Clicks go through to the game; cards are handled with shortcuts only.
            overlay.set_ignore_cursor_events(true)?;
            build_tray(&handle)?;
            localize_shell(&handle)?;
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
        .unwrap_or_else(|e| panic!("{}: {e}", tr!("POE2 AI 코치를 시작하지 못했어요", "Failed to start POE2 AI Coach")))
        .run(|app, event| {
            // The current character's level and last play, held back for up to a minute, are written now (spec 6.3).
            if let RunEvent::Exit = event {
                switch::on_exit(app);
            }
        });
}

struct TrayItems {
    open: MenuItem<tauri::Wry>,
    toggle: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

fn tray_labels() -> [&'static str; 3] {
    [
        tr!("코치 창 열기", "Open Coach Window"),
        tr!("오버레이 보이기/숨기기", "Show / Hide Overlay"),
        tr!("종료", "Quit"),
    ]
}

fn companion_title() -> &'static str { tr!("POE2 AI 코치", "POE2 AI Coach") }
fn overlay_title() -> &'static str { tr!("POE2 AI 코치 알림", "POE2 AI Coach Alerts") }

fn localize_shell(app: &AppHandle) -> tauri::Result<()> {
    let title = companion_title();
    if let Some(window) = app.get_webview_window("companion") {
        window.set_title(title)?;
    }
    if let Some(window) = app.get_webview_window("overlay") {
        window.set_title(overlay_title())?;
    }
    if let Some(tray) = app.tray_by_id("main") {
        tray.set_tooltip(Some(title))?;
    }
    let items = app.state::<TrayItems>();
    let [open, toggle, quit] = tray_labels();
    items.open.set_text(open)?;
    items.toggle.set_text(toggle)?;
    items.quit.set_text(quit)?;
    Ok(())
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let [open, toggle, quit] = tray_labels();
    let open = MenuItem::with_id(app, "open", open, true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", toggle, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit, true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id("main")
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
    app.manage(TrayItems { open, toggle, quit });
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
    let state = app.state::<OverlayState>();
    let hidden = !state.user_hidden.fetch_xor(true, Ordering::Relaxed);
    // Without a card the entire window is transparent. Acknowledge both directions; while hidden
    // the chip names the key that shows the overlay again.
    let key = app.state::<AppState>().settings.lock().unwrap().hotkey_toggle.trim().to_string();
    let _ = app.emit_to("overlay", "overlay-feedback", serde_json::json!({ "hidden": hidden, "key": key }));
}

/// Keeps the overlay over the game window's chosen corner, shown only while the game is in front
/// and the player has not hidden it.
fn follow_game(app: AppHandle) {
    let Some(overlay) = app.get_webview_window("overlay") else { return };
    let state = app.state::<OverlayState>();
    let mut placed: Option<Rect> = None;
    let mut shown = false;
    loop {
        // Always look up the current foreground HWND. A previously visible client may
        // still exist when another game window comes to the front.
        let in_front = gamewin::foreground_game_window();
        guide::tick(&app, in_front.is_some());
        // Register and release on the main thread, like settings changes. Retry only
        // missing keys while focused and outstanding releases after Alt+Tab.
        let handle = app.clone();
        let window = in_front.clone();
        let _ = app.run_on_main_thread(move || hotkeys::gate_hotkeys(&handle, window));
        let target = in_front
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
