//! The shell's tests, apart from the code they test. They work in temp
//! folders and never touch the user's own files.

mod fs;
mod git;
mod procs;
mod remover;
mod settings;

use deleste_core::domain::AllowedPath;
use std::path::{Path, PathBuf};

fn allowed(path: &Path, root: &Path) -> AllowedPath {
    AllowedPath::new(path, root).expect("inside root")
}

/// A temp folder deep enough to be accepted as a root.
fn sandbox() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = std::fs::canonicalize(dir.path())
        .expect("real path")
        .join("a/b");
    std::fs::create_dir_all(&root).expect("create");
    (dir, root)
}
