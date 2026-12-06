//! Opening Finder. Nothing here changes a file.

use crate::state::{home_dir, lock, AppState};
use tauri::{AppHandle, Manager};

/// Shows an item from the last scan in Finder. Takes an id, never a path.
#[tauri::command]
pub fn reveal(app: AppHandle, id: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let path = {
        let last = lock(&state.last_scan);
        let item = last
            .as_ref()
            .and_then(|scan| scan.items.iter().find(|item| item.id == id));
        item.and_then(|item| item.targets.first())
            .map(|target| target.path.clone())
            .ok_or("Scan again first.")?
    };
    std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_trash(app: AppHandle) -> Result<(), String> {
    let trash = home_dir(&app)?.join(".Trash");
    std::process::Command::new("/usr/bin/open")
        .arg(trash)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
