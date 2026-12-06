use tauri::{AppHandle, Manager};

/// Brings the window to the front, and the Dock icon with it.
pub fn show_window(app: &AppHandle) {
    let _ = app.set_dock_visibility(true);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
