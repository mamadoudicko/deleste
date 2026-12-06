//! The real machine behind the core's ports: the disk, git, running apps,
//! the clock, and the one adapter that can remove anything. One file per port.

mod clock;
mod fs;
mod git;
mod procs;
mod remover;

pub use clock::RealClock;
pub use fs::RealFs;
pub use git::RealGit;
pub use procs::RealProcs;
pub use remover::RealRemover;
