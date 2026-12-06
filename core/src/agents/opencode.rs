//! OpenCode: its data in `~/.local/share/opencode`, its program in
//! `~/.opencode`. Conversations sit in one database and are measured only;
//! OpenCode removes one with `opencode session delete`.

use super::{dirs, tilde, Agent, Found, Live, CONVERSATIONS, OTHER};
use crate::domain::{opencode_data, Item, Kind, Target, Tool};
use crate::ports::Ports;
use crate::rules::{self, Judged};
use std::path::{Path, PathBuf};

pub struct OpenCode;

impl Agent for OpenCode {
    fn tool(&self) -> Tool {
        Tool::OpenCode
    }

    fn find(&self, ports: Ports, home: &Path, _live: &Live) -> Found {
        let running = ports.procs.opencode_running();
        let logs = folder(
            ports,
            home,
            "log",
            Kind::Cache,
            "OpenCode’s logs",
            rules::opencode_logs(running),
        );
        let snapshots = folder(
            ports,
            home,
            "snapshot",
            Kind::UndoHistory,
            "OpenCode’s undo snapshots",
            rules::opencode_snapshots(running),
        );
        Found {
            items: logs.into_iter().chain(snapshots).collect(),
            worktrees: Vec::new(),
        }
    }

    fn footprint(
        &self,
        ports: Ports,
        home: &Path,
        _worktrees: &[PathBuf],
    ) -> Vec<(&'static str, u64)> {
        let mut out = vec![("Program", ports.fs.size(&home.join(".opencode")))];
        for elsewhere in [
            ".config/opencode",
            ".cache/opencode",
            ".local/state/opencode",
        ] {
            out.push((OTHER, ports.fs.size(&home.join(elsewhere))));
        }
        for entry in ports.fs.list(&opencode_data(home)) {
            let category = match entry.name.as_str() {
                "log" => "Logs",
                "snapshot" => "Undo snapshots",
                name if name.starts_with("opencode.db") => CONVERSATIONS,
                _ => OTHER,
            };
            out.push((category, ports.fs.size(&entry.path)));
        }
        out
    }
}

/// One named folder of OpenCode's data, as one item.
fn folder(
    ports: Ports,
    home: &Path,
    name: &str,
    kind: Kind,
    title: &str,
    (verdict, reason): Judged,
) -> Option<Item> {
    let root = opencode_data(home);
    let found = dirs(ports, &root)
        .into_iter()
        .find(|dir| dir.name == name)?;
    Some(Item {
        id: format!("opencode-{name}:{}", found.path.display()),
        tool: Tool::OpenCode,
        kind,
        action: kind.action(),
        verdict,
        reason,
        title: title.to_string(),
        place: Some(tilde(&found.path, home)),
        last_used: ports.fs.mtime(&found.path),
        bytes: 0,
        resume: None,
        targets: vec![Target {
            path: found.path,
            root,
        }],
    })
}
