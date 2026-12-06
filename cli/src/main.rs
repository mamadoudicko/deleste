//! Deleste from the command line: `scan` prints a numbered list, `remove`
//! takes the numbers the user chose. Same rules and same removal as the app.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod recap;
mod reviewed;
mod selection;
#[cfg(test)]
mod tests;

use deleste_adapters::{remove_reviewed, scan_now};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
deleste-cli scan              List what AI tools store, with a number for each removable item.
deleste-cli scan --json       The same scan as JSON. Changes nothing.
deleste-cli remove 1 2 5-8    Remove the numbered items as the list says for each:
                              most go to the Trash, what a tool recreates is deleted.
deleste-cli remove 3 --permanent
                              Delete all of them for good. This can't be undone.

Nothing is removed by scan. remove only accepts numbers from the last scan,
and checks each item again before touching it.";

/// A list older than this is not acted on: too much may have changed.
const LIST_IS_GOOD_FOR: i64 = 30 * 60;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<String, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME is not set.")?;
    // The app's own folder, so both write the same record of what was removed.
    let data_dir = home.join("Library/Application Support/app.deleste.desktop");
    let has = |flag: &str| arguments.iter().any(|argument| argument == flag);
    match arguments.first().map(String::as_str) {
        Some("scan") if has("--json") => as_json(&home),
        Some("scan") => scan(&home, &data_dir),
        Some("remove") => remove(&home, &data_dir, &arguments[1..], has(selection::PERMANENT)),
        _ => Ok(USAGE.to_string()),
    }
}

fn as_json(home: &Path) -> Result<String, String> {
    serde_json::to_string_pretty(&scan_now(home)).map_err(|error| error.to_string())
}

fn scan(home: &Path, data_dir: &Path) -> Result<String, String> {
    let scan = scan_now(home);
    reviewed::remember(data_dir, &scan)?;
    Ok(recap::list(&scan))
}

fn remove(
    home: &Path,
    data_dir: &Path,
    arguments: &[String],
    permanent: bool,
) -> Result<String, String> {
    let shown = reviewed::recall(data_dir)?;
    let numbers = selection::numbers(arguments, shown.rows.len())?;
    let now = scan_now(home);
    if now.scanned_at - shown.scanned_at > LIST_IS_GOOD_FOR {
        return Err(
            "That list is more than 30 minutes old. Run `deleste-cli scan` again.".to_string(),
        );
    }
    let (same, changed) = reviewed::still_as_shown(&shown, &numbers, &now.items);
    let receipt = remove_reviewed(home, data_dir, &same, permanent);
    // The numbers no longer match what is on disk.
    reviewed::forget(data_dir);
    Ok(recap::receipt(&receipt, &changed))
}
