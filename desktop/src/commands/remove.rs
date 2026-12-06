use crate::adapters::{RealClock, RealFs, RealGit, RealProcs, RealRemover};
use crate::removed_log::log_removed;
use crate::state::{home_dir, lock, AppState};
use deleste_core::domain::{repository_of, Action, Item, Kind};
use deleste_core::execute::{execute, Receipt};
use deleste_core::ports::{Clock, Ports};
use std::collections::BTreeSet;
use std::path::Path;
use tauri::{AppHandle, Manager};

/// Removes the items the user confirmed. Only ids from the scan the window is
/// showing are accepted, and the core checks each one again before touching it.
#[tauri::command(async)]
pub fn remove(
    app: AppHandle,
    ids: Vec<String>,
    scanned_at: i64,
    permanent: bool,
) -> Result<Receipt, String> {
    let state = app.state::<AppState>();
    let home = home_dir(&app)?;
    let confirmed: Vec<Item> = {
        let last = lock(&state.last_scan);
        let scan = last.as_ref().ok_or("Scan first.")?;
        if scan.scanned_at != scanned_at {
            return Err(
                "The list changed since you reviewed it. Nothing was removed. Review it again."
                    .to_string(),
            );
        }
        scan.items
            .iter()
            .filter(|item| ids.contains(&item.id))
            .cloned()
            .collect()
    };
    let (fs, procs, clock) = (RealFs::new(&home), RealProcs::default(), RealClock);
    let ports = Ports {
        fs: &fs,
        git: &RealGit,
        procs: &procs,
        clock: &clock,
    };
    let receipt = execute(ports, &RealRemover, &home, &confirmed, permanent);
    log_removed(&state.data_dir, clock.now(), &receipt);
    forget_deleted_worktrees(&confirmed, &receipt);
    Ok(receipt)
}

/// After a work copy was deleted for good, lets git drop its record of it.
/// Not after a move to the Trash: putting it back must still work.
fn forget_deleted_worktrees(confirmed: &[Item], receipt: &Receipt) {
    let deleted = |item: &&Item| {
        receipt
            .removed
            .iter()
            .any(|removed| removed.id == item.id && removed.action == Action::Delete)
    };
    let repositories: BTreeSet<&Path> = confirmed
        .iter()
        .filter(|item| item.kind == Kind::Worktree)
        .filter(deleted)
        .filter_map(|item| repository_of(&item.targets.first()?.root))
        .collect();
    for repository in repositories {
        RealGit::forget_deleted_worktrees(repository);
    }
}
