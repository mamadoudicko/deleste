//! The desktop shell: builds the real adapters, hands them to the core, and
//! shows the result in a window and in the menu bar. No rules live here.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod adapters;
mod commands;
mod menu_bar;
mod notify;
mod removed_log;
mod scanning;
mod settings;
mod state;
#[cfg(test)]
mod tests;
mod watch;
mod window;

use settings::Settings;
use state::AppState;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Manager, WindowEvent};
use window::show_window;

/// Passed when macOS starts the app at login.
const HIDDEN: &str = "--hidden";

/// `deleste --print-scan` prints what a scan finds and exits. It changes nothing.
fn print_scan() {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        eprintln!("HOME is not set");
        std::process::exit(1);
    };
    match serde_json::to_string_pretty(&scanning::scan_now(&home)) {
        Ok(json) => println!("{json}"),
        Err(error) => eprintln!("{error}"),
    }
}

fn main() {
    if std::env::args().any(|arg| arg == "--print-scan") {
        print_scan();
        return;
    }

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_window(app)
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN]),
        ))
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let settings = Settings::load(&data_dir);
            let menu_bar = menu_bar::build_menu_bar(app.handle())?;
            app.manage(AppState {
                data_dir,
                settings: Mutex::new(settings),
                last_scan: Mutex::new(None),
                menu_bar: Mutex::new(Some(menu_bar)),
            });
            watch::start_watch(app.handle().clone());
            // Started at login, Deleste stays in the menu bar until it is opened.
            if std::env::args().any(|arg| arg == HIDDEN) {
                let _ = app.handle().set_dock_visibility(false);
            } else {
                show_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window leaves Deleste in the menu bar.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
                let _ = window.app_handle().set_dock_visibility(false);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::scan::scan,
            commands::remove::remove,
            commands::settings::set_watch,
            commands::settings::set_permanent,
            commands::finder::open_trash,
            commands::finder::reveal
        ])
        .build(tauri::generate_context!());

    match app {
        Ok(app) => app.run(|app, event| {
            // Clicking the Dock icon brings the window back.
            if let tauri::RunEvent::Reopen { .. } = event {
                show_window(app);
            }
        }),
        Err(error) => {
            eprintln!("Deleste could not start: {error}");
            std::process::exit(1);
        }
    }
}
