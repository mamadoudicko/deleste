//! Everything the core needs from the outside world.

use crate::domain::{AllowedPath, Disk};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Dir,
    Symlink,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub kind: EntryKind,
}

/// Read-only view of the disk. Nothing here can change a file.
/// No method follows symbolic links.
pub trait Fs {
    /// Children of a folder. Empty when it can't be read.
    fn list(&self, dir: &Path) -> Vec<Entry>;
    /// What sits at this path, without following a link. `None` when nothing does.
    fn kind(&self, path: &Path) -> Option<EntryKind>;
    /// True only when it is certain nothing is there. A path that can't be
    /// looked at (no permission, a drive that went away) is not missing.
    fn is_missing(&self, path: &Path) -> bool;
    /// The latest change to anything inside a folder, leaving out `skip`.
    /// `None` when the folder can't be read or is too large to walk.
    fn newest_change(&self, dir: &Path, skip: &[PathBuf]) -> Option<i64>;
    /// Last change, in Unix seconds.
    fn mtime(&self, path: &Path) -> Option<i64>;
    /// Space taken on disk, including everything inside a folder.
    fn size(&self, path: &Path) -> u64;
    /// The first `max` bytes of a file.
    fn head(&self, path: &Path, max: usize) -> Vec<u8>;
    /// The last `max` bytes of a file.
    fn tail(&self, path: &Path, max: usize) -> Vec<u8>;
    /// The real location, with every link resolved.
    fn canonical(&self, path: &Path) -> Option<PathBuf>;
    fn disk(&self) -> Disk;
}

/// The only way anything leaves the disk.
pub trait Remover {
    fn trash(&self, path: &AllowedPath) -> Result<(), String>;
    /// Deletes a file, or a folder and everything in it. It cannot be undone.
    fn delete(&self, path: &AllowedPath) -> Result<(), String>;
}

pub trait Git {
    /// True only when git ignores `dir` and tracks nothing inside it.
    /// Any doubt or error is `false`.
    fn ignored_and_untracked(&self, worktree: &Path, dir: &Path) -> bool;
    /// Whether a work copy holds changes or new files that were never committed.
    /// `None` when git can't say.
    fn uncommitted(&self, worktree: &Path) -> Option<bool>;
    /// Whether a work copy has commits that are on no remote. `None` when git can't say.
    fn unpushed(&self, worktree: &Path) -> Option<bool>;
    /// Whether a work copy has a branch checked out. `Some(false)` when it sits
    /// on a commit with no branch; `None` when git can't say.
    fn on_branch(&self, worktree: &Path) -> Option<bool>;
}

pub trait Procs {
    fn cursor_running(&self) -> bool;
    fn codex_running(&self) -> bool;
    fn opencode_running(&self) -> bool;
    fn pid_alive(&self, pid: u32) -> bool;
}

pub trait Clock {
    /// Unix seconds.
    fn now(&self) -> i64;
}

/// The read-only ports, passed together.
#[derive(Clone, Copy)]
pub struct Ports<'a> {
    pub fs: &'a dyn Fs,
    pub git: &'a dyn Git,
    pub procs: &'a dyn Procs,
    pub clock: &'a dyn Clock,
}
