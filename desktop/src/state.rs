//! What the running app holds between calls.

use crate::menu_bar::MenuBar;
use crate::settings::Settings;
use deleste_core::scan::Scan;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Manager};

pub struct AppState {
    pub data_dir: PathBuf,
    pub settings: Mutex<Settings>,
    /// What the window is showing. Removal accepts only ids from here.
    pub last_scan: Mutex<Option<Scan>>,
    pub menu_bar: Mutex<Option<MenuBar>>,
}

/// A lock that still opens if another thread panicked while holding it.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn home_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().home_dir().map_err(|e| e.to_string())
}
