use deleste_core::domain::Action;
use deleste_core::execute::Receipt;
use std::fs;
use std::io::Write;
use std::path::Path;

/// A plain-text record of everything removed, kept on this Mac.
pub fn log_removed(data_dir: &Path, at: i64, receipt: &Receipt) {
    let _ = fs::create_dir_all(data_dir);
    let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(data_dir.join("removed.log"))
    else {
        return;
    };
    for removed in &receipt.removed {
        let how = match removed.action {
            Action::Trash => "moved to Trash",
            Action::Delete => "deleted",
        };
        for path in &removed.paths {
            let _ = writeln!(file, "{at}\t{how}\t{}", path.display());
        }
    }
}
