//! Running a scan with the real adapters and showing what it found.

use crate::adapters::{RealClock, RealFs, RealGit, RealProcs};
use crate::menu_bar::show_in_menu_bar;
use crate::notify::notify;
use crate::state::{home_dir, lock, AppState};
use deleste_core::format_bytes;
use deleste_core::ports::Ports;
use deleste_core::scan::{scan as scan_disk, Scan};
use deleste_core::watch;
use serde::Serialize;
use std::path::Path;
use tauri::{AppHandle, Manager};

/// What the window shows after a scan.
#[derive(Serialize)]
pub struct ScanView {
    #[serde(flatten)]
    scan: Scan,
    total: u64,
    recoverable: u64,
    floor_bytes: u64,
    low: bool,
    watch: bool,
    permanent: bool,
}

/// A read-only look at the disk.
pub fn scan_now(home: &Path) -> Scan {
    let (fs, procs) = (RealFs::new(home), RealProcs::default());
    scan_disk(
        Ports {
            fs: &fs,
            git: &RealGit,
            procs: &procs,
            clock: &RealClock,
        },
        home,
    )
}

/// Scans, remembers the result, and refreshes the menu bar.
/// Only the background check (`may_notify`) can send a notification.
pub fn scan_and_show(app: &AppHandle, may_notify: bool) -> Result<ScanView, String> {
    let scan = scan_now(&home_dir(app)?);
    let state = app.state::<AppState>();
    let (total, recoverable) = (scan.total(), scan.recoverable());
    let (undecided, undecided_bytes) = scan.undecided();

    let (view, alert) = {
        let mut settings = lock(&state.settings);
        let floor_bytes = settings
            .floor_bytes
            .unwrap_or_else(|| watch::default_floor(scan.disk.total));
        // If the disk couldn't be read, its numbers mean nothing: leave the watch as it was.
        let (mut next, alert) = if scan.disk.total == 0 {
            (settings.state, None)
        } else {
            watch::next(
                settings.state,
                scan.disk.available,
                floor_bytes,
                recoverable + undecided_bytes,
                scan.scanned_at,
            )
        };
        let alert = alert.filter(|_| may_notify && settings.watch);
        if alert.is_none() {
            // No message was shown, so the time of the last one stands.
            next.last_alert = settings.state.last_alert;
        }
        settings.state = next;
        settings.save(&state.data_dir);
        let view = ScanView {
            scan: scan.clone(),
            total,
            recoverable,
            floor_bytes,
            low: next.low,
            watch: settings.watch,
            permanent: settings.permanent,
        };
        (view, alert)
    };
    show_in_menu_bar(
        app,
        total,
        &summary(recoverable, undecided, undecided_bytes),
        view.low,
    );
    *lock(&state.last_scan) = Some(scan);
    if let Some(alert) = alert {
        notify(app, alert);
    }
    Ok(view)
}

/// The line under the footprint in the menu bar.
fn summary(recoverable: u64, undecided: usize, undecided_bytes: u64) -> String {
    if recoverable > 0 {
        return format!(
            "About {} can be safely recovered",
            format_bytes(recoverable)
        );
    }
    if undecided == 0 {
        return "Nothing to recover right now".to_string();
    }
    let items = if undecided == 1 { "item" } else { "items" };
    format!(
        "{undecided} {items} to review, about {}",
        format_bytes(undecided_bytes)
    )
}
