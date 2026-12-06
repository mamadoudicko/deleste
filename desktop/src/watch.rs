use crate::scanning::scan_and_show;
use crate::state::{lock, AppState};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const CHECK_EVERY: Duration = Duration::from_secs(3 * 60 * 60);

/// The background watch: a look every few hours, and a notification only
/// when free space is low and something can be recovered. It never removes anything.
pub fn start_watch(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(CHECK_EVERY);
        let watching = lock(&app.state::<AppState>().settings).watch;
        if watching {
            let _ = scan_and_show(&app, true);
        }
    });
}
