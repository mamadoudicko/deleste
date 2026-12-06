//! The real machine behind the core's ports: the disk, git, running apps,
//! the clock, and the one adapter that can remove anything. One file per port.
//! Shared by the app and the command-line tool, so both act the same way.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod clock;
mod fs;
mod git;
mod machine;
mod procs;
mod removed_log;
mod remover;
#[cfg(test)]
mod tests;

pub use clock::RealClock;
pub use fs::RealFs;
pub use git::RealGit;
pub use machine::{remove_reviewed, scan_now};
pub use procs::RealProcs;
pub use remover::RealRemover;
