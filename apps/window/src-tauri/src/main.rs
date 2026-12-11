//! The Ferret window app: main window, quick search pop-up, tray icon and hotkey.
//!
//! For now the engine crates run inside this process. The design splits them into
//! a separate background engine later; the screens won't need to change for that.

// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod deep;
mod storage;
mod organize;
mod files;
mod ai;
mod library;
mod places;
mod query;
mod state;
mod system;
mod hotkey;
mod thumbs;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn toggle_quick(app: &AppHandle) {
    let Some(w) = app.get_webview_window("quick") else { return };
    if w.is_visible().unwrap_or(false) {
        let _ = w.hide();
    } else {
        let _ = w.center();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit_to("quick", "quick-open", ());
    }
}


fn main() {
    let state = match state::AppState::open() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Ferret couldn't open its index: {e:#}");
            std::process::exit(1);
        }
    };

    let args: Vec<String> = std::env::args().collect();
    let to_tray = args.iter().any(|a| a == "--tray");
    system::set_startup_folder(system::open_arg(&args));
    system::refresh();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            show_main(app);
            if let Some(p) = system::open_arg(&args) {
                let _ = app.emit_to("main", "open-folder", p);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state == ShortcutState::Pressed && hotkey::is_current(shortcut) {
                        toggle_quick(app);
                    }
                })
                .build(),
        )
        .manage(state)
        .setup(move |app| {
            // Started with Windows: stay in the tray until the hotkey or a click.
            if to_tray {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            if let Some(q) = app.get_webview_window("quick") {
                if let Ok(hwnd) = q.hwnd() {
                    thumbs::round_corners(hwnd.0 as *mut std::ffi::c_void);
                }
            }
            // Load every file name off the window thread; screens refresh on "index-ready".
            let handle = app.handle().clone();
            std::thread::Builder::new().name("ferret-load".into()).spawn(move || {
                let st = handle.state::<state::AppState>();
                let _ = st.fix_installer_kinds();
                if let Err(e) = st.fix_project_flags() {
                    eprintln!("Ferret couldn't mark project files: {e:#}");
                }
                if let Err(e) = st.reload_index() {
                    eprintln!("Ferret couldn't load its index: {e:#}");
                }
                st.index_loading.store(false, std::sync::atomic::Ordering::SeqCst);
                // Fold a write log left big by an interrupted scan back into the database.
                if let Ok(s) = ferret_store::Store::open(&st.db_path) {
                    let _ = s.connection().query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
                }
                let _ = handle.emit("index-ready", ());
            })?;

            let (keys, sc) = hotkey::load();
            if let Err(e) = app.global_shortcut().register(sc) {
                eprintln!("{keys} is taken by another app: {e}");
            }

            let open = MenuItem::with_id(app, "open", "Open Ferret", true, None::<&str>)?;
            let quick = MenuItem::with_id(app, "quick", hotkey::tray_label(&keys), true, None::<&str>)?;
            app.manage(hotkey::TrayItem(quick.clone()));
            let rescan = MenuItem::with_id(app, "rescan", "Update index now", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Ferret", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quick, &rescan, &quit])?;
            TrayIconBuilder::with_id("ferret")
                .icon(app.default_window_icon().cloned().expect("app icon"))
                .tooltip("Ferret")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => show_main(app),
                    "quick" => toggle_quick(app),
                    "rescan" => {
                        let _ = app.emit_to("main", "rescan", ());
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| match (window.label(), event) {
            // Closing the main window keeps Ferret in the tray, ready for the hotkey.
            ("main", WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                let _ = window.hide();
            }
            // The pop-up goes away as soon as you click elsewhere.
            ("quick", WindowEvent::Focused(false)) => {
                let _ = window.hide();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::suggest_places,
            commands::pick_folder,
            commands::start_scan,
            commands::remove_root,
            commands::search,
            commands::details,
            commands::open_path,
            commands::reveal_path,
            commands::hide_quick,
            commands::show_main,
            commands::thumbnail,
            commands::show_quick,
            library::library,
            library::browse,
            library::toggle_star,
            library::starred_ids,
            library::important,
            library::cleanup,
            library::cleanup_items,
            library::recycle,
            deep::deep_scan,
            deep::deep_clean,
            storage::storage,
            storage::storage_children,
            organize::suggestions,
            organize::apply_suggestion,
            organize::undo_batch,
            organize::set_rule,
            organize::autopilot,
            files::list_dir,
            files::places,
            files::transfer,
            files::rename_paths,
            files::new_folder,
            files::recycle_paths,
            files::compress,
            files::open_with,
            files::properties,
            files::open_terminal,
            files::history,
            files::peek_text,
            ai::ai_settings,
            ai::set_ai_settings,
            system::integrations,
            system::set_integration,
            system::startup_folder,
            hotkey::get_hotkey,
            hotkey::set_hotkey,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Ferret");
}
