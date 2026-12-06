//! The command-line tool's tests, apart from the code they test.

mod recap;
mod reviewed;
mod selection;

use deleste_core::domain::{Disk, Footprint, Item, Kind, Target, Tool, Verdict};
use deleste_core::scan::Scan;
use std::path::PathBuf;

fn item(name: &str, verdict: Verdict, bytes: u64) -> Item {
    Item {
        id: format!("id:{name}"),
        tool: Tool::Codex,
        kind: Kind::Cache,
        action: Kind::Cache.action(),
        verdict,
        reason: format!("Reason for {name}."),
        title: name.to_string(),
        place: None,
        last_used: None,
        bytes,
        resume: None,
        targets: vec![Target {
            path: PathBuf::from(format!("/Users/me/.codex/{name}")),
            root: PathBuf::from("/Users/me/.codex"),
        }],
    }
}

fn scan_of(items: Vec<Item>) -> Scan {
    Scan {
        footprint: vec![Footprint {
            tool: Tool::Codex,
            category: "Logs".to_string(),
            bytes: 5_000_000,
        }],
        items,
        disk: Disk {
            total: 500_000_000_000,
            available: 10_000_000_000,
        },
        scanned_at: 1_000,
    }
}
