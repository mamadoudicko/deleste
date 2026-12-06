//! Questions for git, asked so that a repository can't run anything of its own.

use deleste_core::ports::Git;
use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};

pub struct RealGit;

/// Settings a parent program may have exported for its own repository.
/// Left in place, git would answer for that repository instead of the one asked about.
const INHERITED: [&str; 6] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_NAMESPACE",
];

impl RealGit {
    /// Runs git so that a repository's own settings can't start other programs.
    fn run(worktree: &Path, arguments: &[&OsStr]) -> Option<std::process::Output> {
        let mut git = Command::new("/usr/bin/git");
        for setting in INHERITED {
            git.env_remove(setting);
        }
        git.arg("--no-optional-locks")
            .args([
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .arg("-C")
            .arg(worktree)
            .args(arguments)
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
    }

    /// A git question about one path inside the work copy.
    fn about(worktree: &Path, question: &[&str], path: &Path) -> Option<std::process::Output> {
        let mut arguments: Vec<&OsStr> = question.iter().map(OsStr::new).collect();
        arguments.push(OsStr::new("--"));
        arguments.push(path.as_os_str());
        Self::run(worktree, &arguments)
    }

    /// A git question about the work copy as a whole.
    fn ask(worktree: &Path, question: &[&str]) -> Option<std::process::Output> {
        let arguments: Vec<&OsStr> = question.iter().map(OsStr::new).collect();
        Self::run(worktree, &arguments)
    }
}

impl Git for RealGit {
    fn ignored_and_untracked(&self, worktree: &Path, dir: &Path) -> bool {
        // Exit code 0 means ignored; 1 means not ignored; anything else is an error.
        let ignored = Self::about(worktree, &["check-ignore", "-q"], dir)
            .is_some_and(|o| o.status.code() == Some(0));
        if !ignored {
            return false;
        }
        Self::about(worktree, &["ls-files", "-z"], dir)
            .is_some_and(|o| o.status.success() && o.stdout.is_empty())
    }

    fn uncommitted(&self, worktree: &Path) -> Option<bool> {
        // One line per changed or new file. Nothing printed means nothing uncommitted.
        let status = Self::ask(worktree, &["status", "--porcelain"])?;
        status.status.success().then_some(!status.stdout.is_empty())
    }

    fn unpushed(&self, worktree: &Path) -> Option<bool> {
        // Counts the commits the work copy is on that no remote has.
        let count = Self::ask(
            worktree,
            &["rev-list", "--count", "HEAD", "--not", "--remotes"],
        )?;
        if !count.status.success() {
            return None;
        }
        let commits: u64 = String::from_utf8_lossy(&count.stdout).trim().parse().ok()?;
        Some(commits > 0)
    }

    fn on_branch(&self, worktree: &Path) -> Option<bool> {
        // Succeeds with the branch's name; fails quietly when no branch is checked out.
        let branch = Self::ask(worktree, &["symbolic-ref", "-q", "HEAD"])?;
        match branch.status.code() {
            Some(0) => Some(true),
            Some(1) => Some(false),
            _ => None,
        }
    }
}
