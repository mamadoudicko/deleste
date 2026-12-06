//! Cursor: its chat database and old backup in Application Support, the rest in `~/.cursor`.

use super::{dirs, tilde, worktrees_under, Agent, Found, Live, OTHER, WORK_COPIES};
use crate::domain::{
    cursor_extensions, cursor_global_storage, cursor_support, Item, Kind, Target, Tool,
};
use crate::parse;
use crate::ports::{EntryKind, Ports};
use crate::rules;
use std::path::{Path, PathBuf};

pub struct Cursor;

impl Agent for Cursor {
    fn tool(&self) -> Tool {
        Tool::Cursor
    }

    fn find(&self, ports: Ports, home: &Path, _live: &Live) -> Found {
        Found {
            items: cursor_backup(ports, home)
                .into_iter()
                .chain(caches(ports, home))
                .chain(old_extensions(ports, home))
                .collect(),
            worktrees: worktrees_under(ports, &home.join(".cursor/worktrees")),
        }
    }

    fn footprint(
        &self,
        ports: Ports,
        home: &Path,
        _worktrees: &[PathBuf],
    ) -> Vec<(&'static str, u64)> {
        let storage = cursor_global_storage(home);
        let database: u64 = ["state.vscdb", "state.vscdb-wal"]
            .iter()
            .map(|f| ports.fs.size(&storage.join(f)))
            .sum();
        let backup = ports.fs.size(&storage.join("state.vscdb.backup"));
        let support = ports
            .fs
            .size(&home.join("Library/Application Support/Cursor"));
        let mut out = vec![
            ("Chat database", database),
            ("Old backup of the chat database", backup),
            (OTHER, support.saturating_sub(database + backup)),
        ];
        for e in ports.fs.list(&home.join(".cursor")) {
            let category = match e.name.as_str() {
                "extensions" => "Extensions",
                "worktrees" => WORK_COPIES,
                _ => OTHER,
            };
            out.push((category, ports.fs.size(&e.path)));
        }
        out
    }
}

fn cursor_backup(ports: Ports, home: &Path) -> Option<Item> {
    let root = cursor_global_storage(home);
    let backup = root.join("state.vscdb.backup");
    if ports.fs.kind(&backup) != Some(EntryKind::File) {
        return None;
    }
    let database = root.join("state.vscdb");
    // The database is written through a side file while Cursor works.
    let database_changed = [database.clone(), root.join("state.vscdb-wal")]
        .iter()
        .filter_map(|f| ports.fs.mtime(f))
        .max()
        .filter(|_| ports.fs.kind(&database) == Some(EntryKind::File));
    let backup_changed = ports.fs.mtime(&backup);
    let (verdict, reason) = rules::cursor_backup(rules::CursorBackupFacts {
        cursor_running: ports.procs.cursor_running(),
        backup_changed,
        database_changed,
    });
    Some(Item {
        id: format!("cursor-backup:{}", backup.display()),
        tool: Tool::Cursor,
        kind: Kind::CursorBackup,
        action: Kind::CursorBackup.action(),
        verdict,
        reason,
        title: "Old backup of Cursor’s chat database".to_string(),
        place: Some(tilde(&backup, home)),
        last_used: backup_changed,
        bytes: 0,
        resume: None,
        targets: vec![Target { path: backup, root }],
    })
}

/// Folders in Cursor's own folder that it rebuilds: caches, downloaded
/// extension installers and logs. Nothing else in there is ever listed.
const REBUILT: [&str; 6] = [
    "Cache",
    "CachedData",
    "CachedExtensionVSIXs",
    "Code Cache",
    "GPUCache",
    "logs",
];

fn caches(ports: Ports, home: &Path) -> Option<Item> {
    let root = cursor_support(home);
    let targets: Vec<Target> = dirs(ports, &root)
        .into_iter()
        .filter(|dir| REBUILT.contains(&dir.name.as_str()))
        .map(|dir| Target {
            path: dir.path,
            root: root.clone(),
        })
        .collect();
    if targets.is_empty() {
        return None;
    }
    let (verdict, reason) = rules::cursor_cache(ports.procs.cursor_running());
    Some(Item {
        id: format!("cache:{}", root.display()),
        tool: Tool::Cursor,
        kind: Kind::Cache,
        action: Kind::Cache.action(),
        verdict,
        reason,
        title: "Cursor’s caches and logs".to_string(),
        place: Some(tilde(&root, home)),
        last_used: targets.iter().filter_map(|t| ports.fs.mtime(&t.path)).max(),
        bytes: 0,
        resume: None,
        targets,
    })
}

/// Extension folders left behind by an update: Cursor's own list points to
/// another version of the same extension, and not to this folder.
fn old_extensions(ports: Ports, home: &Path) -> Vec<Item> {
    const LIST_BYTES: usize = 8 * 1024 * 1024;
    let root = cursor_extensions(home);
    let list = ports.fs.head(&root.join("extensions.json"), LIST_BYTES);
    // Without Cursor's list there is no telling which folders it runs.
    let Some(installed) = parse::cursor_extensions(&list) else {
        return Vec::new();
    };
    let marked =
        parse::cursor_obsolete_extensions(&ports.fs.head(&root.join(".obsolete"), LIST_BYTES));
    let cursor_running = ports.procs.cursor_running();

    let mut items = Vec::new();
    for dir in dirs(ports, &root) {
        if installed.iter().any(|running| running.folder == dir.name) {
            continue;
        }
        let Some(newer) = installed
            .iter()
            .find(|running| parse::is_version_of(&dir.name, &running.id))
        else {
            continue;
        };
        // The version Cursor runs must really be there before this one can go.
        if ports.fs.kind(&root.join(&newer.folder)) != Some(EntryKind::Dir) {
            continue;
        }
        let (verdict, reason) = rules::old_extension(cursor_running, marked.contains(&dir.name));
        items.push(Item {
            id: format!("old-extension:{}", dir.path.display()),
            tool: Tool::Cursor,
            kind: Kind::OldExtension,
            action: Kind::OldExtension.action(),
            verdict,
            reason,
            title: format!("Unused version of the extension {}", dir.name),
            place: Some(tilde(&dir.path, home)),
            last_used: ports.fs.mtime(&dir.path),
            bytes: 0,
            resume: None,
            targets: vec![Target {
                path: dir.path,
                root: root.clone(),
            }],
        });
    }
    items
}
