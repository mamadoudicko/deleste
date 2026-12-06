//! Verdict rules. Plain functions from facts to a verdict and its reason.
//!
//! Safe needs proof. Keep is only for what is in use right now or what git
//! can't vouch for. Everything else is Ask: the user decides.

use crate::domain::Verdict;

pub const DAY: i64 = 86_400;
/// Used more recently than this, nothing is selected for the user.
pub const RECENT: i64 = 7 * DAY;

pub type Judged = (Verdict, String);

fn judged(verdict: Verdict, reason: impl Into<String>) -> Judged {
    (verdict, reason.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Project {
    Exists,
    Gone,
    /// On an external drive that isn't connected: not the same as deleted.
    DriveMissing,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConversationFacts {
    pub project: Project,
    pub open_now: bool,
    pub last_used: Option<i64>,
    /// How long its tool keeps a conversation before removing it itself, in
    /// seconds. `None` when the tool never does.
    pub retention: Option<i64>,
}

pub fn conversation(facts: ConversationFacts, now: i64) -> Judged {
    if facts.open_now {
        return judged(
            Verdict::Keep,
            "Open in Claude Code right now. Close it, then click Scan Again.",
        );
    }
    let Some(age) = age(facts.last_used, now) else {
        return judged(Verdict::Ask, "Couldn't tell when it was last used.");
    };
    let about_project = match facts.project {
        Project::Gone if age >= RECENT => {
            return judged(Verdict::Safe, "Its project folder no longer exists.");
        }
        Project::Gone => "Its project folder no longer exists.",
        Project::Exists => "Its project still exists.",
        Project::DriveMissing => "Its project is on a drive that isn't connected.",
        Project::Unknown => "Couldn't tell which project it belongs to.",
    };
    let reason = format!("{}. {about_project}", used(age));
    let Some(retention) = facts.retention else {
        return judged(Verdict::Ask, reason);
    };
    // Rounded up: with a few hours left it still says one day.
    let days_left = (retention - age + DAY - 1).div_euclid(DAY);
    let by_itself = match days_left {
        ..=0 => "Claude Code is due to remove it by itself.".to_string(),
        1 => "Claude Code removes it by itself within a day.".to_string(),
        days => format!("Claude Code removes it by itself in about {days} days."),
    };
    judged(Verdict::Ask, format!("{reason} {by_itself}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DependencyFacts {
    /// Git ignores the folder and tracks nothing inside it.
    pub ignored_by_git: bool,
    /// An open conversation is working in this work copy.
    pub in_use: bool,
    pub last_used: Option<i64>,
}

pub fn dependency_folder(facts: DependencyFacts, now: i64) -> Judged {
    if !facts.ignored_by_git {
        return judged(
            Verdict::Keep,
            "Couldn't confirm that git ignores this folder, so it may hold your work.",
        );
    }
    if facts.in_use {
        return judged(
            Verdict::Keep,
            "An open conversation is using this work copy. Close it, then click Scan Again.",
        );
    }
    match age(facts.last_used, now) {
        None => judged(
            Verdict::Ask,
            "Couldn't tell when its work copy was last used.",
        ),
        Some(a) if a < RECENT => {
            judged(Verdict::Ask, format!("Its work copy changed {}.", when(a)))
        }
        Some(_) => judged(
            Verdict::Safe,
            "Recreated the next time you install or build.",
        ),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorktreeFacts {
    /// An open conversation is working in this work copy.
    pub in_use: bool,
    /// Whether it holds work that was never committed. `None` when git can't say.
    pub uncommitted: Option<bool>,
    /// Whether it has commits that are on no remote. `None` when git can't say.
    pub unpushed: Option<bool>,
    /// Whether a branch is checked out in it. `None` when git can't say.
    pub on_branch: Option<bool>,
    /// Its tool removes old work copies itself, but only ones with nothing unsaved.
    pub tool_removes_saved_ones: bool,
}

/// A whole work copy is never Safe: it can always hold files git doesn't track.
pub fn worktree(facts: WorktreeFacts) -> Judged {
    if facts.in_use {
        return judged(
            Verdict::Keep,
            "An open conversation is using this work copy. Close it, then click Scan Again.",
        );
    }
    judged(Verdict::Ask, what_git_found(facts))
}

fn what_git_found(facts: WorktreeFacts) -> &'static str {
    let Some(uncommitted) = facts.uncommitted else {
        return "Git couldn't check it, so it may hold work that isn't saved anywhere else.";
    };
    if uncommitted && facts.tool_removes_saved_ones {
        return "It has changes that were never committed. They would go with it. Claude Code won't remove it by itself for that reason.";
    }
    if uncommitted {
        return "It has changes that were never committed. They would go with it.";
    }
    if facts.unpushed == Some(true) && facts.on_branch == Some(true) {
        return "Everything in it is committed, but some commits were never pushed: they stay on its branch, on this Mac only. Files git ignores, such as .env, would go with it.";
    }
    if facts.unpushed == Some(true) {
        return "It has commits that are on no branch and were never pushed. They would be lost with it.";
    }
    "Everything in it is committed. Files git ignores, such as .env, would go with it."
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorBackupFacts {
    pub cursor_running: bool,
    pub backup_changed: Option<i64>,
    pub database_changed: Option<i64>,
}

/// The backup is never Keep: Cursor doesn't read it while it runs. With Cursor
/// open it is Ask, because Cursor could still write a new one at any moment.
pub fn cursor_backup(facts: CursorBackupFacts) -> Judged {
    match (facts.backup_changed, facts.database_changed) {
        (Some(backup), Some(database)) if database - backup >= RECENT && facts.cursor_running => {
            judged(
                Verdict::Ask,
                "A stale copy that Cursor no longer updates. Cursor is open, so it's yours to decide.",
            )
        }
        (Some(backup), Some(database)) if database - backup >= RECENT => judged(
            Verdict::Safe,
            "A stale copy that Cursor no longer updates. Your chats aren't affected.",
        ),
        (Some(_), Some(_)) => judged(Verdict::Ask, "Cursor updated this backup recently."),
        _ => judged(
            Verdict::Ask,
            "Couldn't compare it with Cursor's chat database.",
        ),
    }
}

const CURSOR_IS_OPEN: &str = "Cursor is open. Quit Cursor (⌘Q), then click Scan Again.";

/// Caches and logs: recreated, so Safe once the tool that writes them is closed.
/// Kept while Cursor is open: it is reading and writing them right now.
pub fn cursor_cache(cursor_running: bool) -> Judged {
    if cursor_running {
        return judged(Verdict::Keep, CURSOR_IS_OPEN);
    }
    judged(
        Verdict::Safe,
        "Cursor rebuilds its caches the next time it opens. Its logs start again.",
    )
}

/// An extension folder that Cursor's own list no longer points to, while it
/// points to another version of the same extension.
pub fn old_extension(cursor_running: bool, marked_by_cursor: bool) -> Judged {
    if cursor_running {
        return judged(
            Verdict::Ask,
            "Cursor runs another version. A Cursor window opened before the update may still use this one until it reloads.",
        );
    }
    if !marked_by_cursor {
        return judged(
            Verdict::Ask,
            "Cursor runs another version of this extension, but hasn't marked this one as unused.",
        );
    }
    judged(
        Verdict::Safe,
        "Cursor runs another version and has marked this one as unused.",
    )
}

/// An older copy of Claude Code's own program. Never Safe: a session that is
/// still running may have been started from it.
pub fn old_app_version() -> Judged {
    judged(
        Verdict::Ask,
        "Not the version Claude Code starts. It keeps older ones to fall back on.",
    )
}

const CODEX_IS_RUNNING: &str = "Codex is running. Quit it, then click Scan Again.";

/// Codex's diagnostic logs: they hold no conversations and Codex starts them
/// again. Kept while Codex runs, because it has the files open.
pub fn codex_logs(codex_running: bool) -> Judged {
    if codex_running {
        return judged(Verdict::Keep, CODEX_IS_RUNNING);
    }
    judged(
        Verdict::Safe,
        "Diagnostic logs. They hold no conversations, and Codex starts them again.",
    )
}

/// Codex's temporary folder. Never Safe: nothing published says what Codex
/// expects to find there.
pub fn codex_temporary_files(codex_running: bool) -> Judged {
    if codex_running {
        return judged(Verdict::Keep, CODEX_IS_RUNNING);
    }
    judged(
        Verdict::Ask,
        "Temporary files Codex left behind. Codex doesn't document whether it reuses them.",
    )
}

const OPENCODE_IS_RUNNING: &str = "OpenCode is running. Quit it, then click Scan Again.";

/// OpenCode's logs: it starts them again. Kept while it runs.
pub fn opencode_logs(opencode_running: bool) -> Judged {
    if opencode_running {
        return judged(Verdict::Keep, OPENCODE_IS_RUNNING);
    }
    judged(
        Verdict::Safe,
        "Logs. They hold no conversations, and OpenCode starts them again.",
    )
}

/// The snapshots OpenCode takes so its changes can be undone. Never Safe:
/// without them, past changes can't be undone from OpenCode.
pub fn opencode_snapshots(opencode_running: bool) -> Judged {
    if opencode_running {
        return judged(Verdict::Keep, OPENCODE_IS_RUNNING);
    }
    judged(
        Verdict::Ask,
        "Snapshots of your projects that OpenCode keeps so its changes can be undone.",
    )
}

/// A model downloaded to run on this Mac. Never Safe: the user chose to
/// download it, and getting it back means downloading it again.
pub fn local_model(last_changed: Option<i64>, now: i64) -> Judged {
    let Some(age) = age(last_changed, now) else {
        return judged(
            Verdict::Ask,
            "You downloaded it. Getting it back means downloading it again.",
        );
    };
    judged(
        Verdict::Ask,
        format!(
            "Downloaded or updated {}. Getting it back means downloading it again.",
            when(age)
        ),
    )
}

pub const HOUR: i64 = 3_600;

/// A Codex conversation. Codex doesn't say which one is open, so one that
/// changed in the last hour is treated as open, and so is one that changed
/// in the last day while Codex runs.
pub fn codex_conversation(last_used: Option<i64>, now: i64, codex_running: bool) -> Judged {
    let Some(age) = age(last_used, now) else {
        return judged(Verdict::Ask, "Couldn't tell when it was last used.");
    };
    if codex_running && age < DAY {
        return judged(
            Verdict::Keep,
            "Codex is running and this changed in the last day, so it may be open. Quit Codex, then click Scan Again.",
        );
    }
    if age < HOUR {
        return judged(
            Verdict::Keep,
            "Changed in the last hour, so it may be open in Codex. Scan again later.",
        );
    }
    judged(Verdict::Ask, format!("{}.", used(age)))
}

/// Seconds since last use. A time in the future counts as "just now".
fn age(last_used: Option<i64>, now: i64) -> Option<i64> {
    last_used.map(|t| (now - t).max(0))
}

fn when(age: i64) -> String {
    match age / DAY {
        0 => "today".to_string(),
        1 => "yesterday".to_string(),
        days => format!("{days} days ago"),
    }
}

fn used(age: i64) -> String {
    match age / DAY {
        0 | 1 => format!("Used {}", when(age)),
        _ => format!("Last used {}", when(age)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use Verdict::{Ask, Keep, Safe};

    const NOW: i64 = 1_800_000_000;
    const OLD: Option<i64> = Some(NOW - 40 * DAY);

    #[test]
    fn conversations() {
        let cases = [
            (Project::Gone, false, OLD, Safe),
            (Project::Gone, false, Some(NOW - RECENT), Safe),
            (Project::Exists, false, OLD, Ask),
            (Project::Gone, true, OLD, Keep),
            (Project::Exists, true, Some(NOW), Keep),
            // Recent or unclear: never selected for the user, never locked.
            (Project::Gone, false, Some(NOW - RECENT + 1), Ask),
            (Project::Gone, false, Some(NOW - 2 * DAY), Ask),
            (Project::Gone, false, Some(NOW + DAY), Ask),
            (Project::Gone, false, None, Ask),
            (Project::DriveMissing, false, OLD, Ask),
            (Project::Unknown, false, OLD, Ask),
            (Project::Exists, false, Some(NOW - DAY), Ask),
        ];
        for (project, open_now, last_used, want) in cases {
            let facts = ConversationFacts {
                project,
                open_now,
                last_used,
                retention: None,
            };
            let (got, reason) = conversation(facts, NOW);
            assert_eq!(got, want, "{facts:?}");
            assert!(!reason.is_empty());
        }
    }

    #[test]
    fn reasons_say_how_old_and_what_is_known() {
        let reason = |project, days: i64| {
            let facts = ConversationFacts {
                project,
                open_now: false,
                last_used: Some(NOW - days * DAY),
                retention: None,
            };
            conversation(facts, NOW).1
        };
        assert_eq!(
            reason(Project::Exists, 40),
            "Last used 40 days ago. Its project still exists."
        );
        assert_eq!(
            reason(Project::Exists, 0),
            "Used today. Its project still exists."
        );
        assert_eq!(
            reason(Project::Gone, 1),
            "Used yesterday. Its project folder no longer exists."
        );
        assert_eq!(
            reason(Project::Unknown, 3),
            "Last used 3 days ago. Couldn't tell which project it belongs to."
        );
    }

    #[test]
    fn dependency_folders() {
        let cases = [
            (true, false, OLD, Safe),
            (false, false, OLD, Keep),
            (true, true, OLD, Keep),
            (true, false, Some(NOW - DAY), Ask),
            (true, false, None, Ask),
            (false, false, None, Keep),
        ];
        for (ignored_by_git, in_use, last_used, want) in cases {
            let facts = DependencyFacts {
                ignored_by_git,
                in_use,
                last_used,
            };
            assert_eq!(dependency_folder(facts, NOW).0, want, "{facts:?}");
        }
    }

    #[test]
    fn cursor_backups() {
        let cases = [
            (false, Some(NOW - 200 * DAY), Some(NOW - DAY), Safe),
            (true, Some(NOW - 200 * DAY), Some(NOW - DAY), Ask),
            (true, Some(NOW - 2 * DAY), Some(NOW - DAY), Ask),
            (true, None, Some(NOW), Ask),
            (false, Some(NOW - 2 * DAY), Some(NOW - DAY), Ask),
            (false, Some(NOW), Some(NOW - 30 * DAY), Ask),
            (false, None, Some(NOW), Ask),
            (false, Some(NOW - 200 * DAY), None, Ask),
        ];
        for (cursor_running, backup_changed, database_changed, want) in cases {
            let facts = CursorBackupFacts {
                cursor_running,
                backup_changed,
                database_changed,
            };
            assert_eq!(cursor_backup(facts).0, want, "{facts:?}");
        }
    }

    fn any_project() -> impl Strategy<Value = Project> {
        prop_oneof![
            Just(Project::Exists),
            Just(Project::Gone),
            Just(Project::DriveMissing),
            Just(Project::Unknown)
        ]
    }

    fn any_time() -> impl Strategy<Value = Option<i64>> {
        proptest::option::of(NOW - 400 * DAY..NOW + 10 * DAY)
    }

    proptest! {
        #[test]
        fn a_conversation_is_safe_only_when_old_closed_and_orphaned(
            project in any_project(), open_now: bool, last_used in any_time(),
        ) {
            let (verdict, reason) = conversation(ConversationFacts { project, open_now, last_used, retention: None }, NOW);
            prop_assert!(!reason.is_empty());
            if verdict == Safe {
                prop_assert_eq!(project, Project::Gone);
                prop_assert!(!open_now);
                prop_assert!(last_used.is_some_and(|t| NOW - t >= RECENT));
            }
            // Keep means in use right now, and nothing else.
            prop_assert_eq!(verdict == Keep, open_now);
        }

        #[test]
        fn a_dependency_folder_is_safe_only_when_proven_and_idle(
            ignored_by_git: bool, in_use: bool, last_used in any_time(),
        ) {
            let (verdict, _) = dependency_folder(DependencyFacts { ignored_by_git, in_use, last_used }, NOW);
            if verdict == Safe {
                prop_assert!(ignored_by_git && !in_use);
                prop_assert!(last_used.is_some_and(|t| NOW - t >= RECENT));
            }
            // Without git's word, or while in use, it can't be removed at all.
            prop_assert_eq!(verdict == Keep, !ignored_by_git || in_use);
        }

        #[test]
        fn a_cursor_backup_is_never_kept_and_never_safe_while_cursor_runs(
            cursor_running: bool, backup_changed in any_time(), database_changed in any_time(),
        ) {
            let facts = CursorBackupFacts { cursor_running, backup_changed, database_changed };
            let verdict = cursor_backup(facts).0;
            prop_assert_ne!(verdict, Keep);
            prop_assert!(!(cursor_running && verdict == Safe));
        }
    }

    #[test]
    fn a_conversation_says_when_its_tool_will_remove_it() {
        let reason = |days: i64| {
            let facts = ConversationFacts {
                project: Project::Exists,
                open_now: false,
                last_used: Some(NOW - days * DAY),
                retention: Some(30 * DAY),
            };
            conversation(facts, NOW).1
        };
        assert!(reason(8).ends_with("Claude Code removes it by itself in about 22 days."));
        assert!(reason(29).ends_with("Claude Code removes it by itself within a day."));
        assert!(reason(31).ends_with("Claude Code is due to remove it by itself."));
    }

    #[test]
    fn only_what_cursor_is_using_is_kept_while_cursor_is_open() {
        assert_eq!(cursor_cache(true).0, Keep);
        assert_eq!(cursor_cache(false).0, Safe);
        // Old extension versions aren't in use: listed, never selected, while Cursor is open.
        assert_eq!(old_extension(true, true).0, Ask);
        assert_eq!(old_extension(true, false).0, Ask);
        assert_eq!(old_extension(false, true).0, Safe);
        // Cursor's list alone is not proof enough to select it for the user.
        assert_eq!(old_extension(false, false).0, Ask);
    }

    #[test]
    fn codex_logs_and_temporary_files_are_kept_while_codex_runs() {
        assert_eq!(codex_logs(true).0, Keep);
        assert_eq!(codex_logs(false).0, Safe);
        assert_eq!(codex_temporary_files(true).0, Keep);
        assert_eq!(codex_temporary_files(false).0, Ask);
    }

    #[test]
    fn opencode_logs_and_snapshots_are_kept_while_opencode_runs() {
        assert_eq!(opencode_logs(true).0, Keep);
        assert_eq!(opencode_logs(false).0, Safe);
        assert_eq!(opencode_snapshots(true).0, Keep);
        assert_eq!(opencode_snapshots(false).0, Ask);
    }

    #[test]
    fn a_downloaded_model_is_never_safe() {
        assert_eq!(local_model(Some(NOW - 400 * DAY), NOW).0, Ask);
        assert_eq!(local_model(None, NOW).0, Ask);
    }

    #[test]
    fn old_program_versions_and_codex_conversations_are_never_safe() {
        assert_eq!(old_app_version().0, Ask);
        assert_eq!(codex_conversation(Some(NOW - 90 * DAY), NOW, true).0, Ask);
        // Open but quiet for a few hours: still kept while Codex runs.
        assert_eq!(codex_conversation(Some(NOW - 5 * HOUR), NOW, true).0, Keep);
        assert_eq!(codex_conversation(Some(NOW - 5 * HOUR), NOW, false).0, Ask);
        assert_eq!(codex_conversation(None, NOW, false).0, Ask);
        assert_eq!(codex_conversation(Some(NOW - 60), NOW, false).0, Keep);
    }
}
