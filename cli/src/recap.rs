//! What the user reads: the numbered list, and what a removal did.

use crate::reviewed::numbered;
use deleste_core::domain::{Action, Item, Tool, Verdict};
use deleste_core::execute::Receipt;
use deleste_core::format_bytes;
use deleste_core::scan::Scan;

/// The footprint, then one table row per item. Removable items are numbered;
/// Keep items are listed without a number, so they can't be chosen.
pub fn list(scan: &Scan) -> String {
    let mut lines = vec![
        format!(
            "AI footprint: {}. Free space: {} of {}.",
            format_bytes(scan.total()),
            format_bytes(scan.disk.available),
            format_bytes(scan.disk.total)
        ),
        by_tool(scan),
        String::new(),
    ];
    if scan.items.is_empty() {
        lines.push("Nothing can be removed right now.".to_string());
        return lines.join("\n");
    }
    lines.push("| # | Verdict | Size | Tool | What | Why | On removal |".to_string());
    lines.push("|---|---|---|---|---|---|---|".to_string());
    let removable = numbered(scan);
    for (index, item) in removable.iter().enumerate() {
        lines.push(table_row(&(index + 1).to_string(), item));
    }
    for item in scan
        .items
        .iter()
        .filter(|item| item.verdict == Verdict::Keep)
    {
        lines.push(table_row("-", item));
    }
    lines.push(String::new());
    lines.push("Safe: no longer needed. Ask: yours to decide. Keep: in use or unverified, so it has no number.".to_string());
    lines.push("To remove, give the numbers: `deleste-cli remove 1 2 5-8`. The last column says what happens to each.".to_string());
    lines.push("Add `--permanent` to delete everything you chose for good.".to_string());
    lines.join("\n")
}

fn by_tool(scan: &Scan) -> String {
    let mut tools: Vec<(Tool, u64)> = Vec::new();
    for entry in &scan.footprint {
        match tools.iter_mut().find(|(tool, _)| *tool == entry.tool) {
            Some((_, bytes)) => *bytes += entry.bytes,
            None => tools.push((entry.tool, entry.bytes)),
        }
    }
    tools
        .iter()
        .map(|(tool, bytes)| format!("{} {}", tool.name(), format_bytes(*bytes)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn table_row(number: &str, item: &Item) -> String {
    format!(
        "| {number} | {:?} | {} | {} | {} | {} | {} |",
        item.verdict,
        format_bytes(item.bytes),
        item.tool.name(),
        cell(&item.title),
        cell(&item.reason),
        on_removal(item)
    )
}

/// What `remove` does to an item unless the user asks for permanent deletion.
fn on_removal(item: &Item) -> &'static str {
    if item.verdict == Verdict::Keep {
        return "Can't be removed now";
    }
    match item.action {
        Action::Trash => "Trash",
        Action::Delete => "Deleted for good",
    }
}

/// Text that stays inside one table cell.
fn cell(text: &str) -> String {
    text.replace('|', "/").replace(['\n', '\r'], " ")
}

/// What a removal did, and what it left alone and why.
pub fn receipt(receipt: &Receipt, changed: &[String]) -> String {
    let mut lines = Vec::new();
    for removed in &receipt.removed {
        let how = match removed.action {
            Action::Trash => "Moved to the Trash",
            Action::Delete => "Deleted",
        };
        lines.push(format!(
            "{how}: {} ({})",
            removed.title,
            format_bytes(removed.bytes)
        ));
    }
    for skipped in &receipt.skipped {
        lines.push(format!("Left alone: {}. {}", skipped.title, skipped.reason));
    }
    for title in changed {
        lines.push(format!(
            "Left alone: {title}. It changed since the list was shown."
        ));
    }
    if receipt.removed.is_empty() {
        lines.push("Nothing was removed.".to_string());
        return lines.join("\n");
    }
    lines.push(String::new());
    lines.push(format!("Freed now: {}.", format_bytes(receipt.freed_now)));
    if receipt.in_trash > 0 {
        lines.push(format!(
            "In the Trash: {}. That space is free once you empty the Trash.",
            format_bytes(receipt.in_trash)
        ));
    }
    lines.join("\n")
}
