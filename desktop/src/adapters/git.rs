//! Questions for git, asked so that a repository can't run anything of its own.

use deleste_core::ports::Git;
use std::path::Path;
use std::process::{Command, Stdio};

pub struct RealGit;

impl RealGit {
    /// Runs git so that a repository's own settings can't start other programs.
    fn run(worktree: &Path, args: &[&str], dir: &Path) -> Option<std::process::Output> {
        Command::new("/usr/bin/git")
            .arg("--no-optional-locks")
            .args([
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .arg("-C")
            .arg(worktree)
            .args(args)
            .arg("--")
            .arg(dir)
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
    }
}

impl RealGit {
    /// Tells git that work copies deleted from `repository` are gone, so their
    /// branches can be used again. Git only drops its record of folders that
    /// no longer exist; it touches no work copy that is still there.
    pub fn forget_deleted_worktrees(repository: &Path) {
        let _ = Command::new("/usr/bin/git")
            .arg("--no-optional-locks")
            .args(["-c", "core.hooksPath=/dev/null"])
            .arg("-C")
            .arg(repository)
            .args(["worktree", "prune"])
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

impl Git for RealGit {
    fn ignored_and_untracked(&self, worktree: &Path, dir: &Path) -> bool {
        // Exit code 0 means ignored; 1 means not ignored; anything else is an error.
        let ignored = Self::run(worktree, &["check-ignore", "-q"], dir)
            .is_some_and(|o| o.status.code() == Some(0));
        if !ignored {
            return false;
        }
        Self::run(worktree, &["ls-files", "-z"], dir)
            .is_some_and(|o| o.status.success() && o.stdout.is_empty())
    }

    fn uncommitted(&self, worktree: &Path) -> Option<bool> {
        // One line per changed or new file. Nothing printed means nothing uncommitted.
        let status = Self::run(worktree, &["status", "--porcelain"], worktree)?;
        status.status.success().then_some(!status.stdout.is_empty())
    }

    fn unpushed(&self, worktree: &Path) -> Option<bool> {
        // Counts the commits the work copy is on that no remote has.
        let count = Self::run(
            worktree,
            &["rev-list", "--count", "HEAD", "--not", "--remotes"],
            worktree,
        )?;
        if !count.status.success() {
            return None;
        }
        let commits: u64 = String::from_utf8_lossy(&count.stdout).trim().parse().ok()?;
        Some(commits > 0)
    }
}
