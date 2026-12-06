//! Codex: everything in `~/.codex`. Its conversations are one file each,
//! filed by date.

use super::{
    dirs, files, tilde, worktrees_under, Agent, Found, Live, CONVERSATIONS, OTHER, WORK_COPIES,
};
use crate::domain::{Item, Kind, Target, Tool};
use crate::ports::Ports;
use crate::rules;
use std::path::{Path, PathBuf};

/// Conversations are filed as year/month/day/file.
const DATE_FOLDERS: usize = 3;

pub struct Codex;

impl Agent for Codex {
    fn tool(&self) -> Tool {
        Tool::Codex
    }

    fn find(&self, ports: Ports, home: &Path, _live: &Live) -> Found {
        let codex = home.join(".codex");
        let mut items = Vec::new();
        for folder in ["sessions", "archived_sessions"] {
            let root = codex.join(folder);
            let mut found = Vec::new();
            conversation_files(ports, &root, DATE_FOLDERS, &mut found);
            items.extend(
                found
                    .into_iter()
                    .map(|path| conversation(ports, home, &root, path)),
            );
        }
        items.extend(logs(ports, home, &codex));
        items.extend(temporary_files(ports, home, &codex));
        Found {
            items,
            worktrees: worktrees_under(ports, &codex.join("worktrees")),
        }
    }

    fn footprint(
        &self,
        ports: Ports,
        home: &Path,
        _worktrees: &[PathBuf],
    ) -> Vec<(&'static str, u64)> {
        let mut out = Vec::new();
        for e in ports.fs.list(&home.join(".codex")) {
            let category = match e.name.as_str() {
                "sessions" | "archived_sessions" => CONVERSATIONS,
                "worktrees" => WORK_COPIES,
                name if is_log(name) => "Logs",
                ".tmp" => "Temporary files",
                _ => OTHER,
            };
            out.push((category, ports.fs.size(&e.path)));
        }
        out
    }
}

/// A log database or one of its side files, such as `logs_1.sqlite-wal`.
/// They are only ever removed together.
fn is_log(name: &str) -> bool {
    name.starts_with("logs_")
        && [".sqlite", ".sqlite-wal", ".sqlite-shm"]
            .iter()
            .any(|ending| name.ends_with(ending))
}

fn logs(ports: Ports, home: &Path, codex: &Path) -> Option<Item> {
    let targets: Vec<Target> = files(ports, codex)
        .into_iter()
        .filter(|file| is_log(&file.name))
        .map(|file| Target {
            path: file.path,
            root: codex.to_path_buf(),
        })
        .collect();
    let (verdict, reason) = rules::codex_logs(ports.procs.codex_running());
    rebuilt(
        ports,
        home,
        codex,
        "logs",
        "Codex’s logs",
        (verdict, reason),
        targets,
    )
}

fn temporary_files(ports: Ports, home: &Path, codex: &Path) -> Option<Item> {
    let targets: Vec<Target> = dirs(ports, codex)
        .into_iter()
        .filter(|dir| dir.name == ".tmp")
        .map(|dir| Target {
            path: dir.path,
            root: codex.to_path_buf(),
        })
        .collect();
    let judged = rules::codex_temporary_files(ports.procs.codex_running());
    rebuilt(
        ports,
        home,
        codex,
        "tmp",
        "Codex’s temporary files",
        judged,
        targets,
    )
}

/// One item for a group of things Codex makes again by itself.
fn rebuilt(
    ports: Ports,
    home: &Path,
    codex: &Path,
    name: &str,
    title: &str,
    (verdict, reason): rules::Judged,
    targets: Vec<Target>,
) -> Option<Item> {
    if targets.is_empty() {
        return None;
    }
    Some(Item {
        id: format!("codex-{name}:{}", codex.display()),
        tool: Tool::Codex,
        kind: Kind::Cache,
        action: Kind::Cache.action(),
        verdict,
        reason,
        title: title.to_string(),
        place: Some(tilde(codex, home)),
        last_used: targets
            .iter()
            .filter_map(|target| ports.fs.mtime(&target.path))
            .max(),
        bytes: 0,
        resume: None,
        targets,
    })
}

fn conversation_files(ports: Ports, dir: &Path, deeper: usize, out: &mut Vec<PathBuf>) {
    out.extend(
        files(ports, dir)
            .into_iter()
            .filter(|file| file.name.ends_with(".jsonl"))
            .map(|file| file.path),
    );
    if deeper == 0 {
        return;
    }
    for sub in dirs(ports, dir) {
        conversation_files(ports, &sub.path, deeper - 1, out);
    }
}

fn conversation(ports: Ports, home: &Path, root: &Path, path: PathBuf) -> Item {
    let last_used = ports.fs.mtime(&path);
    let (verdict, reason) =
        rules::codex_conversation(last_used, ports.clock.now(), ports.procs.codex_running());
    Item {
        id: format!("codex-conversation:{}", path.display()),
        tool: Tool::Codex,
        kind: Kind::Conversation,
        action: Kind::Conversation.action(),
        verdict,
        reason,
        title: title(root, &path),
        place: Some(tilde(&path, home)),
        last_used,
        bytes: 0,
        resume: None,
        targets: vec![Target {
            path,
            root: root.to_path_buf(),
        }],
    }
}

/// Named after the day it is filed under, such as "Codex conversation from 2026-03-20".
fn title(root: &Path, path: &Path) -> String {
    let filed_under: Vec<String> = path
        .parent()
        .and_then(|folder| folder.strip_prefix(root).ok())
        .map(|date| {
            date.iter()
                .map(|part| part.to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    if filed_under.len() != DATE_FOLDERS {
        return "Codex conversation".to_string();
    }
    format!("Codex conversation from {}", filed_under.join("-"))
}
