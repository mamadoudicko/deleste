use crate::state::{lock, AppState};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_notification::NotificationExt as _;

#[derive(Serialize)]
pub struct WatchView {
    watch: bool,
    floor_bytes: Option<u64>,
}

/// Turns the background watch on or off and sets the free space to keep.
#[tauri::command(async)]
pub fn set_watch(
    app: AppHandle,
    enabled: bool,
    floor_gb: Option<u64>,
) -> Result<WatchView, String> {
    let state = app.state::<AppState>();
    if enabled {
        let _ = app.notification().request_permission();
    }
    // Starting at login is for the installed app, not for a development build.
    if !cfg!(debug_assertions) {
        let autostart = app.autolaunch();
        let _ = if enabled {
            autostart.enable()
        } else {
            autostart.disable()
        };
    }
    let mut settings = lock(&state.settings);
    settings.watch = enabled;
    if let Some(gb) = floor_gb {
        settings.floor_bytes = Some(gb.clamp(1, 2_000) * 1_000_000_000);
    }
    settings.save(&state.data_dir);
    Ok(WatchView {
        watch: settings.watch,
        floor_bytes: settings.floor_bytes,
    })
}

/// Remembers whether the user wants removals to skip the Trash.
#[tauri::command]
pub fn set_permanent(app: AppHandle, permanent: bool) {
    let state = app.state::<AppState>();
    let mut settings = lock(&state.settings);
    settings.permanent = permanent;
    settings.save(&state.data_dir);
}
