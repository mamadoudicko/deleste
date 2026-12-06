//! Removes what the user confirmed, and only that.
//!
//! Every item is looked at again first. If anything about it changed since the
//! scan, it is left alone and the receipt says why.

use crate::domain::{is_approved_root, Action, AllowedPath, Item, Target, Verdict};
use crate::ports::{EntryKind, Ports, Remover};
use crate::scan::items_now;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Removed {
    pub id: String,
    pub title: String,
    pub action: Action,
    pub bytes: u64,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    pub id: String,
    pub title: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Receipt {
    /// Deleted outright: this space is free now.
    pub freed_now: u64,
    /// Moved to the Trash: free once the Trash is emptied.
    pub in_trash: u64,
    pub removed: Vec<Removed>,
    pub skipped: Vec<Skipped>,
}

/// Why a removal stopped. A move to the Trash either happens or doesn't; a
/// delete can stop half-way through a folder, and the user must be told.
fn failure(action: Action, nothing_removed_yet: bool, error: &str) -> String {
    if !nothing_removed_yet {
        return format!("Only part of it was removed: {error}");
    }
    match action {
        Action::Trash => format!("macOS wouldn't remove it: {error}"),
        Action::Delete => {
            format!("It couldn't be deleted completely, so part of it may be gone: {error}")
        }
    }
}

/// `confirmed` are items from the scan the user reviewed.
///
/// `permanent` is the user's explicit choice, made in the review sheet, to
/// delete everything outright instead of moving it to the Trash. It changes
/// how things are removed, never which things or whether they are checked.
pub fn execute(
    ports: Ports,
    remover: &dyn Remover,
    home: &Path,
    confirmed: &[Item],
    permanent: bool,
) -> Receipt {
    let now = items_now(ports, home);
    let mut receipt = Receipt::default();
    for want in confirmed {
        let (removed, problem) = remove_one(ports, remover, home, want, &now, permanent);
        if !removed.paths.is_empty() {
            match removed.action {
                Action::Delete => receipt.freed_now += removed.bytes,
                Action::Trash => receipt.in_trash += removed.bytes,
            }
            receipt.removed.push(removed);
        }
        if let Some(reason) = problem {
            receipt.skipped.push(Skipped {
                id: want.id.clone(),
                title: want.title.clone(),
                reason,
            });
        }
    }
    receipt
}

fn remove_one(
    ports: Ports,
    remover: &dyn Remover,
    home: &Path,
    want: &Item,
    now: &[Item],
    permanent: bool,
) -> (Removed, Option<String>) {
    let mut removed = Removed {
        id: want.id.clone(),
        title: want.title.clone(),
        action: if permanent {
            Action::Delete
        } else {
            want.kind.action()
        },
        bytes: 0,
        paths: Vec::new(),
    };
    let allowed = match check(ports, home, want, now) {
        Ok(allowed) => allowed,
        Err(reason) => return (removed, Some(reason)),
    };
    for path in allowed {
        let bytes = ports.fs.size(path.as_path());
        let result = match removed.action {
            Action::Trash => remover.trash(&path),
            Action::Delete => remover.delete(&path),
        };
        if let Err(error) = result {
            let reason = failure(removed.action, removed.paths.is_empty(), &error);
            return (removed, Some(reason));
        }
        removed.bytes += bytes;
        removed.paths.push(path.as_path().to_path_buf());
    }
    (removed, None)
}

/// Confirms an item is still exactly what the user reviewed, and that every
/// path really sits inside an approved folder.
fn check(ports: Ports, home: &Path, want: &Item, now: &[Item]) -> Result<Vec<AllowedPath>, String> {
    let current = now
        .iter()
        .find(|i| i.id == want.id)
        .ok_or("It's no longer there.")?;
    if current.verdict == Verdict::Keep {
        return Err(current.reason.clone());
    }
    if want.verdict == Verdict::Keep
        || current.verdict != want.verdict
        || current.kind != want.kind
        || current.reason != want.reason
        || current.targets != want.targets
    {
        return Err("It changed since the scan, so it was left alone.".to_string());
    }
    current
        .targets
        .iter()
        .map(|t| approve(ports, home, t))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "Its location couldn't be confirmed, so it was left alone.".to_string())
}

fn approve(ports: Ports, home: &Path, target: &Target) -> Option<AllowedPath> {
    if !is_approved_root(&target.root, home) {
        return None;
    }
    // A link could point anywhere: never remove through one.
    if matches!(ports.fs.kind(&target.path), None | Some(EntryKind::Symlink)) {
        return None;
    }
    let path = ports.fs.canonical(&target.path)?;
    let root = ports.fs.canonical(&target.root)?;
    // An approved folder reached through a link is some other folder.
    if root != target.root {
        return None;
    }
    AllowedPath::new(&path, &root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Recorder, World};
    use crate::scan::scan;

    fn world() -> World {
        World::new()
            .conversation("gone", "s1", 40, false)
            .session_extras("gone", "s1")
            .conversation("app", "ask", 40, true)
            .conversation("app", "open", 1, true)
            .live_session(55, "open", "/Users/me/code/app", true)
            .worktree("app", "fix", 30)
            .ignored("app", "fix", "node_modules")
            .cursor_backup(190, 1)
    }

    fn pick(w: &World, needles: &[&str]) -> Vec<Item> {
        let scan = scan(w.ports(), &w.home());
        needles
            .iter()
            .map(|n| {
                scan.items
                    .iter()
                    .find(|i| i.id.contains(n))
                    .unwrap_or_else(|| panic!("no item {n}"))
                    .clone()
            })
            .collect()
    }

    #[test]
    fn trashes_conversations_and_deletes_dependency_folders() {
        let w = world();
        let confirmed = pick(
            &w,
            &[
                "s1.jsonl",
                "node_modules",
                "state.vscdb.backup",
                "ask.jsonl",
            ],
        );
        let remover = Recorder::default();
        let receipt = execute(w.ports(), &remover, &w.home(), &confirmed, false);

        assert!(receipt.skipped.is_empty(), "{:?}", receipt.skipped);
        assert_eq!(receipt.removed.len(), 4);
        let calls = remover.calls();
        let trashed = calls.iter().filter(|(a, _)| *a == Action::Trash).count();
        let deleted: Vec<_> = calls.iter().filter(|(a, _)| *a == Action::Delete).collect();
        assert_eq!(trashed, 6); // s1 and its three side folders, the backup, the Ask conversation
        assert_eq!(deleted.len(), 1);
        assert!(deleted[0].1.ends_with("worktrees/fix/node_modules"));
        assert!(receipt.freed_now > 0 && receipt.in_trash > 0);
        assert_eq!(
            receipt.freed_now + receipt.in_trash,
            confirmed.iter().map(|i| i.bytes).sum::<u64>()
        );
    }

    #[test]
    fn a_whole_work_copy_goes_to_the_trash_unless_permanent() {
        let w = world();
        let confirmed = pick(&w, &["worktree:"]);
        for (permanent, action) in [(false, Action::Trash), (true, Action::Delete)] {
            let remover = Recorder::default();
            let receipt = execute(w.ports(), &remover, &w.home(), &confirmed, permanent);
            assert!(receipt.skipped.is_empty(), "{:?}", receipt.skipped);
            let calls = remover.calls();
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0].0, action);
            assert!(calls[0].1.ends_with("code/app/.claude/worktrees/fix"));
        }
    }

    #[test]
    fn a_work_copy_that_gained_uncommitted_changes_since_the_scan_is_left_alone() {
        let confirmed = pick(&world(), &["worktree:"]);
        let later = world().uncommitted("app", "fix");
        let remover = Recorder::default();
        let receipt = execute(later.ports(), &remover, &later.home(), &confirmed, true);
        assert!(remover.calls().is_empty());
        assert_eq!(receipt.skipped.len(), 1);
    }

    #[test]
    fn a_work_copy_someone_started_using_since_the_scan_is_left_alone() {
        let confirmed = pick(&world(), &["worktree:"]);
        let later =
            world().live_session(77, "zzz", "/Users/me/code/app/.claude/worktrees/fix", true);
        let remover = Recorder::default();
        let receipt = execute(later.ports(), &remover, &later.home(), &confirmed, false);
        assert!(remover.calls().is_empty());
        assert_eq!(receipt.skipped.len(), 1);
    }

    #[test]
    fn permanent_removal_deletes_instead_of_trashing_and_still_checks_everything() {
        let w = world();
        let confirmed = pick(&w, &["s1.jsonl", "node_modules", "open.jsonl"]);
        let remover = Recorder::default();
        let receipt = execute(w.ports(), &remover, &w.home(), &confirmed, true);

        let calls = remover.calls();
        assert_eq!(calls.len(), 5); // s1 and its three side folders, node_modules
        assert!(calls.iter().all(|(action, _)| *action == Action::Delete));
        assert_eq!(receipt.in_trash, 0);
        assert!(receipt.freed_now > 0);
        // The Keep item is refused exactly as before.
        assert_eq!(receipt.skipped.len(), 1);
        assert_eq!(
            receipt.skipped[0].reason,
            "Open in Claude Code right now. Close it, then click Scan Again."
        );
    }

    #[test]
    fn a_keep_item_is_never_removed() {
        let w = world();
        let confirmed = pick(&w, &["open.jsonl"]);
        let remover = Recorder::default();
        let receipt = execute(w.ports(), &remover, &w.home(), &confirmed, false);
        assert!(remover.calls().is_empty());
        assert_eq!(
            receipt.skipped[0].reason,
            "Open in Claude Code right now. Close it, then click Scan Again."
        );
    }

    #[test]
    fn an_item_that_changed_since_the_scan_is_left_alone() {
        let before = world();
        let confirmed = pick(
            &before,
            &[
                "s1.jsonl",
                "ask.jsonl",
                "node_modules",
                "state.vscdb.backup",
            ],
        );
        let after = before
            // Used again, project came back, git no longer sure, Cursor opened.
            .touch(".claude/projects/-Users-me-code-gone/00000000-0000-4000-8000-0000000000s1.jsonl", 0)
            .file(
                ".claude/projects/-Users-me-code-app/00000000-0000-4000-8000-000000000ask/subagents/new.jsonl",
                b"{}",
                40,
            )
            .unignored("app", "fix", "node_modules")
            .cursor_running();
        let remover = Recorder::default();
        let receipt = execute(after.ports(), &remover, &after.home(), &confirmed, false);
        assert!(remover.calls().is_empty(), "{:?}", remover.calls());
        assert_eq!(receipt.skipped.len(), 4);
        assert_eq!(receipt.freed_now + receipt.in_trash, 0);
    }

    #[test]
    fn a_safe_item_that_became_ask_is_left_alone() {
        let before = world();
        let confirmed = pick(&before, &["s1.jsonl"]);
        let after = before.file("code/gone/README.md", b"back", 1);
        let remover = Recorder::default();
        let receipt = execute(after.ports(), &remover, &after.home(), &confirmed, false);
        assert!(remover.calls().is_empty());
        assert_eq!(
            receipt.skipped[0].reason,
            "It changed since the scan, so it was left alone."
        );
    }

    #[test]
    fn something_already_gone_is_reported() {
        let confirmed = pick(&world(), &["s1.jsonl"]);
        let after = World::new();
        let remover = Recorder::default();
        let receipt = execute(after.ports(), &remover, &after.home(), &confirmed, false);
        assert!(remover.calls().is_empty());
        assert_eq!(receipt.skipped[0].reason, "It's no longer there.");
    }

    #[test]
    fn nothing_is_removed_through_a_link_that_leaves_the_folder() {
        let w = world().resolves_to(
            ".claude/projects/-Users-me-code-gone",
            "/Users/me/Documents/thesis",
        );
        let confirmed = pick(&w, &["s1.jsonl"]);
        let remover = Recorder::default();
        let receipt = execute(w.ports(), &remover, &w.home(), &confirmed, false);
        assert!(remover.calls().is_empty());
        assert_eq!(receipt.skipped.len(), 1);
    }

    #[test]
    fn nothing_is_removed_when_an_approved_folder_is_itself_a_link() {
        let w = world().resolves_to(".claude", "/Users/me/elsewhere/claude");
        let confirmed = pick(&w, &["s1.jsonl"]);
        let remover = Recorder::default();
        let receipt = execute(w.ports(), &remover, &w.home(), &confirmed, false);
        assert!(remover.calls().is_empty());
        assert_eq!(receipt.skipped.len(), 1);
    }

    #[test]
    fn an_item_with_a_made_up_root_is_refused() {
        let w = world();
        let mut forged = pick(&w, &["s1.jsonl"]);
        for t in &mut forged[0].targets {
            t.root = w.home();
        }
        let remover = Recorder::default();
        let receipt = execute(w.ports(), &remover, &w.home(), &forged, false);
        assert!(remover.calls().is_empty());
        assert_eq!(receipt.skipped.len(), 1);
    }

    #[test]
    fn a_failure_part_way_is_reported_with_what_was_removed() {
        let w = world();
        let confirmed = pick(&w, &["s1.jsonl"]);
        let remover = Recorder::failing_after(1);
        let receipt = execute(w.ports(), &remover, &w.home(), &confirmed, false);
        assert_eq!(receipt.removed[0].paths.len(), 1);
        assert!(receipt.skipped[0]
            .reason
            .starts_with("Only part of it was removed"));
        assert!(receipt.in_trash > 0);
    }
}
