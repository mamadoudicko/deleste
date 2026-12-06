use serde::Serialize;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    ClaudeCode,
    Codex,
    Cursor,
    OpenCode,
    Ollama,
    LmStudio,
    HuggingFace,
}

impl Tool {
    /// The tool's name as people write it.
    pub fn name(self) -> &'static str {
        match self {
            Tool::ClaudeCode => "Claude Code",
            Tool::Codex => "Codex",
            Tool::Cursor => "Cursor",
            Tool::OpenCode => "OpenCode",
            Tool::Ollama => "Ollama",
            Tool::LmStudio => "LM Studio",
            Tool::HuggingFace => "Hugging Face",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Conversation,
    DependencyFolder,
    CursorBackup,
    /// A whole work copy created by an agent.
    Worktree,
    /// Caches and logs a tool recreates.
    Cache,
    /// An extension folder left behind after a newer version was installed.
    OldExtension,
    /// An older copy of a tool's own program.
    AppVersion,
    /// A model downloaded to run on this Mac.
    Model,
    /// Snapshots a tool keeps so its changes can be undone.
    UndoHistory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Moved to the Trash: can be put back until the Trash is emptied.
    Trash,
    /// Deleted right away. Without the user's choice to delete permanently,
    /// only things a tool recreates are deleted.
    Delete,
}

impl Kind {
    /// What happens to each kind unless the user asks for permanent deletion:
    /// only folders that can be recreated are deleted; everything else goes to the Trash.
    pub fn action(self) -> Action {
        match self {
            Kind::DependencyFolder | Kind::Cache => Action::Delete,
            Kind::Conversation
            | Kind::CursorBackup
            | Kind::Worktree
            | Kind::OldExtension
            | Kind::AppVersion
            | Kind::Model
            | Kind::UndoHistory => Action::Trash,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Proven to be no longer needed. Selected by default.
    Safe,
    /// The user decides. Listed, not selected.
    Ask,
    /// Protected. Cannot be selected.
    Keep,
}

/// One file or folder an item is made of, and the folder it must stay inside.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    pub path: PathBuf,
    #[serde(skip)]
    pub root: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub id: String,
    pub tool: Tool,
    pub kind: Kind,
    pub action: Action,
    pub verdict: Verdict,
    pub reason: String,
    pub title: String,
    /// Where it belongs, shown under the title.
    pub place: Option<String>,
    /// Unix seconds.
    pub last_used: Option<i64>,
    pub bytes: u64,
    /// A command that reopens this conversation in its tool, for the user to copy.
    pub resume: Option<String>,
    pub targets: Vec<Target>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Footprint {
    pub tool: Tool,
    pub category: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Disk {
    pub total: u64,
    pub available: u64,
}

/// A path that has been proven to sit strictly inside an approved folder.
/// The remover accepts nothing else, so read paths cannot delete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowedPath(PathBuf);

impl AllowedPath {
    /// `path` and `root` must already be resolved (no symlinks, no `..`).
    pub fn new(path: &Path, root: &Path) -> Option<Self> {
        if !is_plain_absolute(path) || !is_plain_absolute(root) {
            return None;
        }
        // "/", "/Users", "/Users/name" are never roots: a root is at least
        // one folder below a home directory.
        if root.components().count() < 4 {
            return None;
        }
        if path == root || !path.starts_with(root) {
            return None;
        }
        Some(Self(path.to_path_buf()))
    }

    pub fn as_path(&self) -> &Path {
        &self.0
    }
}

fn is_plain_absolute(p: &Path) -> bool {
    let mut parts = p.components();
    matches!(parts.next(), Some(Component::RootDir))
        && parts.all(|c| matches!(c, Component::Normal(_)))
}

/// The only folders Deleste may remove things from.
pub fn is_approved_root(root: &Path, home: &Path) -> bool {
    let claude = home.join(".claude");
    let codex = home.join(".codex");
    let fixed = [
        claude.join("projects"),
        claude.join("file-history"),
        claude.join("session-env"),
        cursor_global_storage(home),
        cursor_support(home),
        cursor_extensions(home),
        claude_versions(home),
        // Only its logs and temporary files are ever listed from the folder itself.
        codex.clone(),
        codex.join("sessions"),
        codex.join("archived_sessions"),
        opencode_data(home),
        lm_studio_models(home),
        home.join(".cache/lm-studio/models"),
        hugging_face_hub(home),
    ];
    fixed.iter().any(|f| f == root)
        || is_agent_worktree(root, home)
        || holds_agent_worktrees(root, home)
}

/// A folder whose children are work copies created by agents, such as
/// `<repo>/.claude/worktrees`. A whole work copy is removed from here.
pub fn holds_agent_worktrees(root: &Path, home: &Path) -> bool {
    root.ends_with(".claude/worktrees") && is_agent_worktree(&root.join("name"), home)
}

/// Cursor's own folder. Only its caches and logs are ever listed from here.
pub fn cursor_support(home: &Path) -> PathBuf {
    home.join("Library/Application Support/Cursor")
}

pub fn cursor_extensions(home: &Path) -> PathBuf {
    home.join(".cursor/extensions")
}

/// Where Claude Code keeps each version of its own program.
pub fn claude_versions(home: &Path) -> PathBuf {
    home.join(".local/share/claude/versions")
}

/// The repository a folder of work copies belongs to: `<repo>` for
/// `<repo>/.claude/worktrees`. `None` for any other folder.
pub fn repository_of(worktrees: &Path) -> Option<&Path> {
    if !worktrees.ends_with(".claude/worktrees") {
        return None;
    }
    worktrees.parent()?.parent()
}

/// OpenCode's data folder. Only its logs and undo snapshots are ever listed from here.
pub fn opencode_data(home: &Path) -> PathBuf {
    home.join(".local/share/opencode")
}

pub fn lm_studio_models(home: &Path) -> PathBuf {
    home.join(".lmstudio/models")
}

/// Where Hugging Face tools keep each downloaded model and dataset.
pub fn hugging_face_hub(home: &Path) -> PathBuf {
    home.join(".cache/huggingface/hub")
}

pub fn cursor_global_storage(home: &Path) -> PathBuf {
    home.join("Library/Application Support/Cursor/User/globalStorage")
}

/// A work copy created by an agent, recognised by where it lives.
pub fn is_agent_worktree(path: &Path, home: &Path) -> bool {
    if !is_plain_absolute(path) || !path.starts_with(home) || path == home {
        return false;
    }
    for base in [
        home.join(".cursor/worktrees"),
        home.join(".codex/worktrees"),
    ] {
        if path.starts_with(&base) && path != base {
            return true;
        }
    }
    // <repo>/.claude/worktrees/<name>
    let parts: Vec<_> = path.components().collect();
    let n = parts.len();
    n >= 3 && parts[n - 3].as_os_str() == ".claude" && parts[n - 2].as_os_str() == "worktrees"
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn allowed_path_needs_to_be_strictly_inside() {
        let root = p("/Users/a/.claude/projects");
        assert!(AllowedPath::new(&p("/Users/a/.claude/projects/x/s.jsonl"), &root).is_some());
        assert!(AllowedPath::new(&root, &root).is_none());
        assert!(AllowedPath::new(&p("/Users/a/.claude/projects-old/x"), &root).is_none());
        assert!(
            AllowedPath::new(&p("/Users/a/.claude/projects/../settings.json"), &root).is_none()
        );
        assert!(AllowedPath::new(&p("relative/x"), &root).is_none());
    }

    #[test]
    fn a_folder_of_work_copies_names_its_repository() {
        assert_eq!(
            repository_of(&p("/Users/a/code/app/.claude/worktrees")),
            Some(p("/Users/a/code/app").as_path())
        );
        assert_eq!(repository_of(&p("/Users/a/.cursor/worktrees")), None);
    }

    #[test]
    fn each_tools_own_removable_folders_are_approved_and_their_parents_are_not() {
        let home = p("/Users/a");
        for ok in [
            "/Users/a/Library/Application Support/Cursor",
            "/Users/a/.cursor/extensions",
            "/Users/a/.local/share/claude/versions",
            "/Users/a/.codex",
            "/Users/a/.codex/sessions",
            "/Users/a/.codex/archived_sessions",
            "/Users/a/.local/share/opencode",
            "/Users/a/.lmstudio/models",
            "/Users/a/.cache/lm-studio/models",
            "/Users/a/.cache/huggingface/hub",
        ] {
            assert!(is_approved_root(&p(ok), &home), "{ok}");
        }
        for no in [
            "/Users/a/Library/Application Support",
            "/Users/a/Library",
            "/Users/a/.local/share/claude",
            "/Users/a/.local/share",
            "/Users/a/.cursor",
            "/Users/a/.lmstudio",
            "/Users/a/.cache",
            "/Users/a/.cache/huggingface",
            "/Users/a/.ollama/models",
            "/Users/a/.config/opencode",
            "/Users/b/.cursor/extensions",
        ] {
            assert!(!is_approved_root(&p(no), &home), "{no}");
        }
    }

    #[test]
    fn folders_that_hold_work_copies_are_approved_and_nothing_above_them() {
        let home = p("/Users/a");
        for ok in [
            "/Users/a/code/app/.claude/worktrees",
            "/Users/a/.cursor/worktrees/app",
            "/Users/a/.codex/worktrees/app",
        ] {
            assert!(is_approved_root(&p(ok), &home), "{ok}");
        }
        for no in [
            "/Users/a",
            "/Users/a/code",
            "/Users/a/code/app",
            "/Users/a/code/app/.claude",
            "/Users/a/.cursor",
            "/Users/a/.cursor/worktrees",
            "/Users/a/.codex/worktrees",
            "/Users/a/code/app/worktrees",
            "/Users/b/code/app/.claude/worktrees",
        ] {
            assert!(!is_approved_root(&p(no), &home), "{no}");
        }
    }

    #[test]
    fn shallow_roots_are_refused() {
        for root in ["/", "/Users", "/Users/a"] {
            assert!(
                AllowedPath::new(&p("/Users/a/Documents/x"), &p(root)).is_none(),
                "{root}"
            );
        }
    }

    #[test]
    fn approved_roots() {
        let home = p("/Users/a");
        assert!(is_approved_root(&p("/Users/a/.claude/projects"), &home));
        assert!(is_approved_root(
            &p("/Users/a/Documents/app/.claude/worktrees/fix"),
            &home
        ));
        assert!(is_approved_root(
            &p("/Users/a/.cursor/worktrees/app/one"),
            &home
        ));
        assert!(!is_approved_root(&p("/Users/a/.claude"), &home));
        assert!(!is_approved_root(&p("/Users/a/Documents/app"), &home));
        assert!(!is_approved_root(&p("/Users/a/.cursor/worktrees"), &home));
        assert!(!is_approved_root(
            &p("/Users/b/app/.claude/worktrees/fix"),
            &home
        ));
        assert!(!is_approved_root(&home, &home));
    }

    #[test]
    fn unless_asked_only_recreatable_kinds_are_deleted() {
        assert_eq!(Kind::Conversation.action(), Action::Trash);
        assert_eq!(Kind::CursorBackup.action(), Action::Trash);
        assert_eq!(Kind::DependencyFolder.action(), Action::Delete);
    }

    proptest! {
        #[test]
        fn allowed_path_is_always_under_its_root(
            path in "(/|\\.\\./|[a-z.]{1,6}/){0,6}[a-z.]{0,6}",
            root in "(/[a-z.]{1,6}){0,6}",
        ) {
            let (path, root) = (PathBuf::from(path), PathBuf::from(root));
            if let Some(ok) = AllowedPath::new(&path, &root) {
                prop_assert!(ok.as_path().starts_with(&root));
                prop_assert!(ok.as_path() != root);
                prop_assert!(root.components().count() >= 4);
                prop_assert!(!ok.as_path().components().any(|c| matches!(c, Component::ParentDir)));
            }
        }
    }
}
