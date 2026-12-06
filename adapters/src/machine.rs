//! The two things Deleste does to a real Mac: look, and remove what was reviewed.

use crate::removed_log::log_removed;
use crate::{RealClock, RealFs, RealGit, RealProcs, RealRemover};
use deleste_core::domain::Item;
use deleste_core::execute::{execute, Receipt};
use deleste_core::ports::{Clock, Ports};
use deleste_core::scan::{scan, Scan};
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
    receipt
}
