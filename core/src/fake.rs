//! An in-memory machine for tests: a disk, git, running apps and a clock.

use crate::domain::{Action, AllowedPath, Disk};
use crate::parse::claude_folder_name;
use crate::ports::{Clock, Entry, EntryKind, Fs, Git, Ports, Procs, Remover};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const NOW: i64 = 1_800_000_000;
pub const DAY: i64 = 86_400;
const HOME: &str = "/Users/me";

#[derive(Clone)]
enum Node {
    Dir {
        mtime: i64,
    },
    File {
        content: Vec<u8>,
        size: u64,
        mtime: i64,
    },
    Symlink,
}

#[derive(Clone, Default)]
pub struct World {
    nodes: BTreeMap<PathBuf, Node>,
    ignored: BTreeSet<PathBuf>,
    uncommitted: BTreeSet<PathBuf>,
    unpushed: BTreeSet<PathBuf>,
    detached: BTreeSet<PathBuf>,
    git_blind: BTreeSet<PathBuf>,
    resolved: BTreeMap<PathBuf, PathBuf>,
    alive: BTreeSet<u32>,
    cursor_running: bool,
    codex_running: bool,
    opencode_running: bool,
    unreadable: BTreeSet<PathBuf>,
}

/// A conversation id in the shape Claude Code uses, ending in a readable name.
pub fn sid(name: &str) -> String {
    format!("00000000-0000-4000-8000-{name:0>12}")
}

fn iso(ts: i64) -> String {
    // Enough of a calendar for tests: days since 2026-01-01 don't matter, only round-tripping.
    let days = ts.div_euclid(DAY);
    let secs = ts.rem_euclid(DAY);
    let (y, m, d) = civil(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn home(&self) -> PathBuf {
        PathBuf::from(HOME)
    }

    pub fn ports(&self) -> Ports<'_> {
        Ports {
            fs: self,
            git: self,
            procs: self,
            clock: self,
        }
    }

    fn abs(&self, rel: &str) -> PathBuf {
        if rel.starts_with('/') {
            PathBuf::from(rel)
        } else {
            self.home().join(rel)
        }
    }

    fn put(mut self, rel: &str, content: &[u8], size: u64, age_days: i64) -> Self {
        let path = self.abs(rel);
        let mtime = NOW - age_days * DAY;
        for dir in path.ancestors().skip(1) {
            let entry = self
                .nodes
                .entry(dir.to_path_buf())
                .or_insert(Node::Dir { mtime });
            if let Node::Dir { mtime: m } = entry {
                *m = (*m).max(mtime);
            }
        }
        self.nodes.insert(
            path,
            Node::File {
                content: content.to_vec(),
                size,
                mtime,
            },
        );
        self
    }

    pub fn file(self, rel: &str, content: &[u8], age_days: i64) -> Self {
        self.put(rel, content, content.len() as u64, age_days)
    }

    /// A file that takes `size` bytes on disk.
    pub fn sized(self, rel: &str, size: u64) -> Self {
        self.put(rel, b"", size, 60)
    }

    pub fn symlink(mut self, rel: &str) -> Self {
        let path = self.abs(rel);
        self.nodes.insert(path, Node::Symlink);
        self
    }

    pub fn touch(mut self, rel: &str, age_days: i64) -> Self {
        let path = self.abs(rel);
        match self.nodes.get_mut(&path) {
            Some(Node::File { mtime, .. } | Node::Dir { mtime }) => *mtime = NOW - age_days * DAY,
            _ => panic!("nothing to touch at {rel}"),
        }
        self
    }

    /// Makes a path's real location somewhere else, as a link would.
    pub fn resolves_to(mut self, rel: &str, real: &str) -> Self {
        let from = self.abs(rel);
        self.resolved.insert(from, PathBuf::from(real));
        self
    }

    pub fn raw_conversation(self, folder: &str, session: &str, cwd: &str, age_days: i64) -> Self {
        let session = sid(session);
        let ts = iso(NOW - age_days * DAY);
        let text = format!(
            "{{\"type\":\"mode\"}}\n{{\"type\":\"user\",\"cwd\":\"{cwd}\",\"timestamp\":\"{ts}\",\"message\":{{\"content\":\"Fix the login redirect\"}}}}\n"
        );
        self.file(
            &format!(".claude/projects/{folder}/{session}.jsonl"),
            text.as_bytes(),
            age_days,
        )
    }

    /// A Claude Code conversation in `~/code/<project>`.
    pub fn conversation(
        self,
        project: &str,
        session: &str,
        age_days: i64,
        project_exists: bool,
    ) -> Self {
        let cwd = format!("{HOME}/code/{project}");
        let w = self.raw_conversation(&claude_folder_name(&cwd), session, &cwd, age_days);
        if project_exists {
            w.file(&format!("code/{project}/README.md"), b"hello", 90)
        } else {
            w
        }
    }

    /// The folders Claude Code keeps beside a conversation.
    pub fn session_extras(self, project: &str, session: &str) -> Self {
        let session = sid(session);
        let folder = claude_folder_name(&format!("{HOME}/code/{project}"));
        self.file(
            &format!(".claude/projects/{folder}/{session}/subagents/agent-1.jsonl"),
            b"{}{}",
            40,
        )
        .file(
            &format!(".claude/file-history/{session}/abc@v1"),
            b"old text",
            40,
        )
        .file(&format!(".claude/session-env/{session}/env"), b"", 40)
    }

    pub fn live_session(mut self, pid: u32, session: &str, cwd: &str, alive: bool) -> Self {
        let session = sid(session);
        if alive {
            self.alive.insert(pid);
        }
        let text = format!("{{\"pid\":{pid},\"sessionId\":\"{session}\",\"cwd\":\"{cwd}\"}}");
        self.file(&format!(".claude/sessions/{pid}.json"), text.as_bytes(), 0)
    }

    /// A Claude Code work copy of `~/code/<app>` with a `node_modules` folder.
    pub fn worktree(self, app: &str, name: &str, age_days: i64) -> Self {
        let wt = format!("code/{app}/.claude/worktrees/{name}");
        let gitdir = format!("{HOME}/code/{app}/.git/worktrees/{name}");
        self.file(
            &format!("{wt}/.git"),
            format!("gitdir: {gitdir}\n").as_bytes(),
            age_days,
        )
        .file(&format!("{gitdir}/HEAD"), b"ref: refs/heads/x\n", age_days)
        .file(&format!("{gitdir}/index"), b"", age_days)
        .file(&format!("{wt}/package.json"), b"{}", age_days)
        .file(
            &format!("{wt}/node_modules/dep/index.js"),
            b"module.exports = 1",
            age_days,
        )
    }

    /// The work copy holds changes that were never committed.
    pub fn uncommitted(mut self, app: &str, name: &str) -> Self {
        let path = self.abs(&format!("code/{app}/.claude/worktrees/{name}"));
        self.uncommitted.insert(path);
        self
    }

    pub fn unpushed(mut self, app: &str, name: &str) -> Self {
        let path = self.abs(&format!("code/{app}/.claude/worktrees/{name}"));
        self.unpushed.insert(path);
        self
    }

    pub fn detached(mut self, app: &str, name: &str) -> Self {
        let path = self.abs(&format!("code/{app}/.claude/worktrees/{name}"));
        self.detached.insert(path);
        self
    }

    /// Git can't say anything about this work copy.
    pub fn git_blind(mut self, rel: &str) -> Self {
        let path = self.abs(rel);
        self.git_blind.insert(path);
        self
    }

    pub fn ignored(self, app: &str, name: &str, dir: &str) -> Self {
        self.ignore_path(&format!("code/{app}/.claude/worktrees/{name}/{dir}"))
    }

    pub fn unignored(mut self, app: &str, name: &str, dir: &str) -> Self {
        let path = self.abs(&format!("code/{app}/.claude/worktrees/{name}/{dir}"));
        assert!(self.ignored.remove(&path));
        self
    }

    pub fn ignore_path(mut self, rel: &str) -> Self {
        let path = self.abs(rel);
        self.ignored.insert(path);
        self
    }

    pub fn cursor_backup(self, backup_age_days: i64, database_age_days: i64) -> Self {
        let dir = "Library/Application Support/Cursor/User/globalStorage";
        self.put(&format!("{dir}/state.vscdb"), b"", 5_000, database_age_days)
            .put(
                &format!("{dir}/state.vscdb.backup"),
                b"",
                4_000,
                backup_age_days,
            )
    }

    /// A path that can't be looked at, as with a folder you have no access to.
    pub fn unreadable(mut self, rel: &str) -> Self {
        let path = self.abs(rel);
        self.unreadable.insert(path);
        self
    }

    pub fn cursor_running(mut self) -> Self {
        self.cursor_running = true;
        self
    }

    pub fn codex_running(mut self) -> Self {
        self.codex_running = true;
        self
    }

    pub fn opencode_running(mut self) -> Self {
        self.opencode_running = true;
        self
    }
}

impl Fs for World {
    fn list(&self, dir: &Path) -> Vec<Entry> {
        if !matches!(self.nodes.get(dir), Some(Node::Dir { .. })) {
            return Vec::new();
        }
        self.nodes
            .range(dir.to_path_buf()..)
            .take_while(|(path, _)| path.starts_with(dir))
            .filter(|(path, _)| path.parent() == Some(dir))
            .map(|(path, _)| Entry {
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                path: path.clone(),
                kind: self.kind(path).unwrap_or(EntryKind::File),
            })
            .collect()
    }

    fn kind(&self, path: &Path) -> Option<EntryKind> {
        self.nodes.get(path).map(|n| match n {
            Node::Dir { .. } => EntryKind::Dir,
            Node::File { .. } => EntryKind::File,
            Node::Symlink => EntryKind::Symlink,
        })
    }

    fn is_missing(&self, path: &Path) -> bool {
        !self.nodes.contains_key(path) && !self.unreadable.contains(path)
    }

    fn newest_change(&self, dir: &Path, skip: &[PathBuf]) -> Option<i64> {
        self.nodes.get(dir)?;
        self.nodes
            .keys()
            .filter(|path| path.starts_with(dir) && !skip.iter().any(|s| path.starts_with(s)))
            .filter_map(|path| self.mtime(path))
            .max()
    }

    fn mtime(&self, path: &Path) -> Option<i64> {
        match self.nodes.get(path)? {
            Node::Dir { mtime } | Node::File { mtime, .. } => Some(*mtime),
            Node::Symlink => None,
        }
    }

    fn size(&self, path: &Path) -> u64 {
        self.nodes
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(_, n)| {
                if let Node::File { size, .. } = n {
                    *size
                } else {
                    0
                }
            })
            .sum()
    }

    fn head(&self, path: &Path, max: usize) -> Vec<u8> {
        match self.nodes.get(path) {
            Some(Node::File { content, .. }) => content[..content.len().min(max)].to_vec(),
            _ => Vec::new(),
        }
    }

    fn tail(&self, path: &Path, max: usize) -> Vec<u8> {
        match self.nodes.get(path) {
            Some(Node::File { content, .. }) => {
                content[content.len().saturating_sub(max)..].to_vec()
            }
            _ => Vec::new(),
        }
    }

    fn canonical(&self, path: &Path) -> Option<PathBuf> {
        self.nodes.get(path)?;
        for (from, to) in &self.resolved {
            if let Ok(rest) = path.strip_prefix(from) {
                return Some(to.join(rest));
            }
        }
        Some(path.to_path_buf())
    }

    fn disk(&self) -> Disk {
        Disk {
            total: 500_000_000_000,
            available: 100_000_000_000,
        }
    }
}

impl Git for World {
    fn ignored_and_untracked(&self, _worktree: &Path, dir: &Path) -> bool {
        self.ignored.contains(dir)
    }
    fn uncommitted(&self, worktree: &Path) -> Option<bool> {
        (!self.git_blind.contains(worktree)).then(|| self.uncommitted.contains(worktree))
    }
    fn unpushed(&self, worktree: &Path) -> Option<bool> {
        (!self.git_blind.contains(worktree)).then(|| self.unpushed.contains(worktree))
    }
    fn on_branch(&self, worktree: &Path) -> Option<bool> {
        (!self.git_blind.contains(worktree)).then(|| !self.detached.contains(worktree))
    }
}

impl Procs for World {
    fn cursor_running(&self) -> bool {
        self.cursor_running
    }

    fn codex_running(&self) -> bool {
        self.codex_running
    }

    fn opencode_running(&self) -> bool {
        self.opencode_running
    }

    fn pid_alive(&self, pid: u32) -> bool {
        self.alive.contains(&pid)
    }
}

impl Clock for World {
    fn now(&self) -> i64 {
        NOW
    }
}

/// A remover that only writes down what it was asked to do.
#[derive(Default)]
pub struct Recorder {
    calls: RefCell<Vec<(Action, PathBuf)>>,
    fail_after: Option<usize>,
}

impl Recorder {
    pub fn failing_after(calls: usize) -> Self {
        Self {
            calls: RefCell::default(),
            fail_after: Some(calls),
        }
    }

    pub fn calls(&self) -> Vec<(Action, PathBuf)> {
        self.calls.borrow().clone()
    }

    fn record(&self, action: Action, path: &AllowedPath) -> Result<(), String> {
        if self
            .fail_after
            .is_some_and(|n| self.calls.borrow().len() >= n)
        {
            return Err("not permitted".to_string());
        }
        self.calls
            .borrow_mut()
            .push((action, path.as_path().to_path_buf()));
        Ok(())
    }
}

impl Remover for Recorder {
    fn trash(&self, path: &AllowedPath) -> Result<(), String> {
        self.record(Action::Trash, path)
    }

    fn delete(&self, path: &AllowedPath) -> Result<(), String> {
        self.record(Action::Delete, path)
    }
}
