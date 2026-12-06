//! The two things Deleste does to a real Mac: look, and remove what was reviewed.

use crate::removed_log::log_removed;
use crate::{RealClock, RealFs, RealGit, RealProcs, RealRemover};
use deleste_core::domain::{repository_of, Action, Item, Kind};
use deleste_core::execute::{execute, Receipt};
use deleste_core::ports::{Clock, Ports};
use deleste_core::scan::{scan, Scan};
use std::collections::BTreeSet;
use std::path::Path;

/// A read-only look at the disk.
pub fn scan_now(home: &Path) -> Scan {
    let (fs, procs) = (RealFs::new(home), RealProcs::default());
    let ports = Ports {
        fs: &fs,
        git: &RealGit,
        procs: &procs,
        clock: &RealClock,
    };
    scan(ports, home)
}

/// Removes items the user reviewed. The core checks each one again before
/// touching it. What was removed is written to `removed.log` in `data_dir`.
pub fn remove_reviewed(
    home: &Path,
    data_dir: &Path,
    reviewed: &[Item],
    permanent: bool,
) -> Receipt {
    let (fs, procs, clock) = (RealFs::new(home), RealProcs::default(), RealClock);
    let ports = Ports {
        fs: &fs,
        git: &RealGit,
        procs: &procs,
        clock: &clock,
    };
    let receipt = execute(ports, &RealRemover, home, reviewed, permanent);
    log_removed(data_dir, clock.now(), &receipt);
    forget_deleted_worktrees(reviewed, &receipt);
    receipt
}

/// After a work copy was deleted for good, lets git drop its record of it.
/// Not after a move to the Trash: putting it back must still work.
fn forget_deleted_worktrees(reviewed: &[Item], receipt: &Receipt) {
    let deleted = |item: &&Item| {
        receipt
            .removed
            .iter()
            .any(|removed| removed.id == item.id && removed.action == Action::Delete)
    };
    let repositories: BTreeSet<&Path> = reviewed
        .iter()
        .filter(|item| item.kind == Kind::Worktree)
        .filter(deleted)
        .filter_map(|item| repository_of(&item.targets.first()?.root))
        .collect();
    for repository in repositories {
        RealGit::forget_deleted_worktrees(repository);
    }
}
