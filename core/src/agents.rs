//! One adapter per AI tool: where it keeps things, what could be removed,
//! and what it takes on disk. Read-only, like the scan that calls them.
//!
//! To support another tool: add it to [`Tool`], write a file here that
//! implements [`Agent`], and list it in [`all`]. If it removes anything from a
//! new folder, that folder must also be approved in `domain.rs`.

pub(crate) mod claude_code;
mod codex;
mod cursor;

use crate::domain::{Item, Tool};
use crate::ports::{Entry, EntryKind, Ports};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) const CONVERSATIONS: &str = "Conversations";
pub(crate) const WORK_COPIES: &str = "Work copies created by agents";
pub(crate) const OTHER: &str = "Settings, caches and other";

pub trait Agent {
    fn tool(&self) -> Tool;

    /// What the tool has open right now. Most tools can't say.
    fn live(&self, _ports: Ports, _home: &Path) -> Live {
        Live::default()
    }

    /// What the tool stores that could be removed, and where its work copies are.
    /// The scan checks each work copy itself and lists what is inside it.
    fn find(&self, ports: Ports, home: &Path, live: &Live) -> Found;

    /// Everything the tool keeps on disk, by category, so the total matches Finder.
    /// `worktrees` are this tool's work copies, in case they sit outside its own folder.
    fn footprint(
        &self,
        ports: Ports,
        home: &Path,
        worktrees: &[PathBuf],
    ) -> Vec<(&'static str, u64)>;
}

/// Every supported tool.
pub fn all() -> [&'static dyn Agent; 3] {
    [&claude_code::ClaudeCode, &codex::Codex, &cursor::Cursor]
}

#[derive(Default)]
pub struct Found {
    pub items: Vec<Item>,
    pub worktrees: Vec<PathBuf>,
}

/// Conversations that are open, and the folders they are working in.
#[derive(Default)]
pub struct Live {
    pub sessions: BTreeSet<String>,
    pub cwds: Vec<PathBuf>,
}

/// Work copies kept in one folder, either directly or grouped by repository.
pub(crate) fn worktrees_under(ports: Ports, base: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for dir in dirs(ports, base) {
        if ports.fs.kind(&dir.path.join(".git")).is_some() {
            found.push(dir.path);
        } else {
            found.extend(dirs(ports, &dir.path).into_iter().map(|d| d.path));
        }
    }
    found
}

pub(crate) fn dirs(ports: Ports, dir: &Path) -> Vec<Entry> {
    ports
        .fs
        .list(dir)
        .into_iter()
        .filter(|e| e.kind == EntryKind::Dir)
        .collect()
}

pub(crate) fn files(ports: Ports, dir: &Path) -> Vec<Entry> {
    ports
        .fs
        .list(dir)
        .into_iter()
        .filter(|e| e.kind == EntryKind::File)
        .collect()
}

pub(crate) fn tilde(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}
