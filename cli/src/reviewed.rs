//! The list the user was shown, kept so that a number means the same item
//! when they come back to remove it.

use deleste_core::domain::{Item, Verdict};
use deleste_core::scan::Scan;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Shown {
    pub scanned_at: i64,
    /// Row 1 is first.
    pub rows: Vec<Row>,
}

/// What the user saw of one item: enough to tell whether it is still the same.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub verdict: String,
    pub reason: String,
    pub paths: Vec<PathBuf>,
}

/// The items that get a number: everything except Keep, in the scan's order.
pub fn numbered(scan: &Scan) -> Vec<&Item> {
    scan.items
        .iter()
        .filter(|item| item.verdict != Verdict::Keep)
        .collect()
}

pub fn shown(scan: &Scan) -> Shown {
    Shown {
        scanned_at: scan.scanned_at,
        rows: numbered(scan).into_iter().map(row).collect(),
    }
}

fn row(item: &Item) -> Row {
    Row {
        id: item.id.clone(),
        title: item.title.clone(),
        verdict: format!("{:?}", item.verdict),
        reason: item.reason.clone(),
        paths: item
            .targets
            .iter()
            .map(|target| target.path.clone())
            .collect(),
    }
}

/// The chosen rows that are exactly as shown, as they are on disk now, and
/// the titles of those that changed. A changed item is never removed.
pub fn still_as_shown(shown: &Shown, numbers: &[usize], now: &[Item]) -> (Vec<Item>, Vec<String>) {
    let mut same = Vec::new();
    let mut changed = Vec::new();
    for number in numbers {
        let Some(was) = shown.rows.get(number - 1) else {
            continue;
        };
        match now.iter().find(|item| row(item) == *was) {
            Some(item) => same.push(item.clone()),
            None => changed.push(was.title.clone()),
        }
    }
    (same, changed)
}

fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("cli-scan.json")
}

pub fn remember(data_dir: &Path, scan: &Scan) -> Result<(), String> {
    let text = serde_json::to_string(&shown(scan)).map_err(|error| error.to_string())?;
    fs::create_dir_all(data_dir)
        .and_then(|()| fs::write(file(data_dir), text))
        .map_err(|error| format!("Couldn't keep the list for later: {error}"))
}

pub fn recall(data_dir: &Path) -> Result<Shown, String> {
    let text = fs::read(file(data_dir)).map_err(|_| "Run `deleste-cli scan` first.".to_string())?;
    serde_json::from_slice(&text).map_err(|_| "Run `deleste-cli scan` again.".to_string())
}

pub fn forget(data_dir: &Path) {
    let _ = fs::remove_file(file(data_dir));
}
