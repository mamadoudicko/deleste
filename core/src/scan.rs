//! Looks at what AI tools have stored and gives each removable thing a verdict.
//! Read-only: it uses the read ports and nothing else.
//! What each tool stores comes from its module in [`crate::agents`].

use crate::agents::{self, tilde, Live};
use crate::domain::{is_agent_worktree, Disk, Footprint, Item, Kind, Target, Tool, Verdict};
use crate::parse;
use crate::ports::{Entry, EntryKind, Ports};
use crate::rules;
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// How deep to look for dependency folders inside a work copy.
const DEPTH: usize = 3;

#[derive(Debug, Clone, Serialize)]
pub struct Scan {
    pub footprint: Vec<Footprint>,
    pub items: Vec<Item>,
    pub disk: Disk,
    pub scanned_at: i64,
}

impl Scan {
    pub fn total(&self) -> u64 {
        self.footprint.iter().map(|f| f.bytes).sum()
    }

    /// Space held by items with a Safe verdict.
    pub fn recoverable(&self) -> u64 {
        self.items
            .iter()
            .filter(|i| i.verdict == Verdict::Safe)
            .map(|i| i.bytes)
            .sum()
    }

    /// How many items wait for the user's decision, and the space they hold.
    pub fn undecided(&self) -> (usize, u64) {
        let ask: Vec<&Item> = self
            .items
            .iter()
            .filter(|i| i.verdict == Verdict::Ask)
            .collect();
        // A folder inside a listed work copy is already counted with it.
        let inside_another = |i: &Item| {
            ask.iter().any(|o| {
                o.kind == Kind::Worktree
                    && o.id != i.id
                    && i.targets
                        .iter()
                        .all(|t| t.path.starts_with(&o.targets[0].path))
            })
        };
        let counted: Vec<&&Item> = ask.iter().filter(|i| !inside_another(i)).collect();
        (counted.len(), counted.iter().map(|i| i.bytes).sum())
    }
}

pub fn scan(ports: Ports, home: &Path) -> Scan {
    let found = find(ports, home, true);
    let mut footprint = footprint(ports, home, &found.worktrees);
    footprint.retain(|f| f.bytes > 0);
    let mut items = found.items;
    items.sort_by(|a, b| {
        a.verdict
            .cmp(&b.verdict)
            .then(b.bytes.cmp(&a.bytes))
            .then(a.id.cmp(&b.id))
    });
    Scan {
        footprint,
        items,
        disk: ports.fs.disk(),
        scanned_at: ports.clock.now(),
    }
}

/// The items as they are right now, without measuring them.
/// Used to check again just before anything is removed.
pub fn items_now(ports: Ports, home: &Path) -> Vec<Item> {
    find(ports, home, false).items
}

struct Found {
    items: Vec<Item>,
    worktrees: Vec<(Tool, PathBuf)>,
}

fn find(ports: Ports, home: &Path, measure: bool) -> Found {
    let agents = agents::all();
    let mut live = Live::default();
    for agent in agents {
        let open = agent.live(ports, home);
        live.sessions.extend(open.sessions);
        live.cwds.extend(open.cwds);
    }
    let mut items = Vec::new();
    let mut worktrees = Vec::new();
    for agent in agents {
        let found = agent.find(ports, home, &live);
        items.extend(found.items);
        // Whatever an adapter reports, only a real work copy in an agent's own place counts.
        let copies: BTreeSet<PathBuf> = found
            .worktrees
            .into_iter()
            .filter(|path| {
                is_agent_worktree(path, home)
                    && ports.fs.kind(&path.join(".git")) == Some(EntryKind::File)
                    // Reached through a link, it may be someone's own work copy elsewhere.
                    && ports.fs.canonical(path).as_deref() == Some(path.as_path())
            })
            .collect();
        for worktree in copies {
            items.extend(whole_worktree(ports, home, agent.tool(), &worktree, &live));
            items.extend(dependency_folders(
                ports,
                home,
                agent.tool(),
                &worktree,
                &live,
            ));
            worktrees.push((agent.tool(), worktree));
        }
    }
    if measure {
        for item in &mut items {
            item.bytes = item.targets.iter().map(|t| ports.fs.size(&t.path)).sum();
        }
    }
    Found { items, worktrees }
}

/// The work copy itself. Removing it takes everything inside, so it is never Safe.
fn whole_worktree(
    ports: Ports,
    home: &Path,
    tool: Tool,
    worktree: &Path,
    live: &Live,
) -> Option<Item> {
    let root = worktree.parent()?.to_path_buf();
    // Listed only where it could also be removed.
    if !crate::domain::is_approved_root(&root, home) {
        return None;
    }
    let name = worktree.file_name()?.to_string_lossy().into_owned();
    let facts = rules::WorktreeFacts {
        in_use: live.cwds.iter().any(|cwd| cwd.starts_with(worktree)),
        uncommitted: ports.git.uncommitted(worktree),
        unpushed: ports.git.unpushed(worktree),
        on_branch: ports.git.on_branch(worktree),
        tool_removes_saved_ones: tool == Tool::ClaudeCode,
    };
    let (verdict, reason) = rules::worktree(facts);
    Some(Item {
        id: format!("worktree:{}", worktree.display()),
        tool,
        kind: Kind::Worktree,
        action: Kind::Worktree.action(),
        verdict,
        reason,
        title: format!("Work copy “{name}”"),
        place: Some(tilde(worktree, home)),
        last_used: worktree_last_used(ports, worktree, &[]),
        bytes: 0,
        resume: None,
        targets: vec![Target {
            path: worktree.to_path_buf(),
            root,
        }],
    })
}

fn dependency_folders(
    ports: Ports,
    home: &Path,
    tool: Tool,
    worktree: &Path,
    live: &Live,
) -> Vec<Item> {
    let mut candidates = Vec::new();
    collect_regenerable(ports, worktree, DEPTH, &mut candidates);
    if candidates.is_empty() {
        return Vec::new();
    }
    let in_use = live.cwds.iter().any(|cwd| cwd.starts_with(worktree));
    let skip: Vec<PathBuf> = candidates.iter().map(|e| e.path.clone()).collect();
    let worktree_used = worktree_last_used(ports, worktree, &skip);
    let name = worktree
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    candidates
        .into_iter()
        .map(|dir| {
            let last_used = match (worktree_used, ports.fs.mtime(&dir.path)) {
                (Some(a), Some(b)) => Some(a.max(b)),
                _ => None,
            };
            let facts = rules::DependencyFacts {
                ignored_by_git: ports.git.ignored_and_untracked(worktree, &dir.path),
                in_use,
                last_used,
            };
            let (verdict, reason) = rules::dependency_folder(facts, ports.clock.now());
            Item {
                id: format!("dependency:{}", dir.path.display()),
                tool,
                kind: Kind::DependencyFolder,
                action: Kind::DependencyFolder.action(),
                verdict,
                reason,
                title: format!("{} in work copy “{}”", dir.name, name),
                place: Some(tilde(&dir.path, home)),
                last_used,
                bytes: 0,
                resume: None,
                targets: vec![Target {
                    path: dir.path,
                    root: worktree.to_path_buf(),
                }],
            }
        })
        .collect()
}

fn collect_regenerable(ports: Ports, dir: &Path, depth: usize, out: &mut Vec<Entry>) {
    let entries = ports.fs.list(dir);
    let has = |name: &str| {
        entries
            .iter()
            .any(|e| e.name == name && e.kind == EntryKind::File)
    };
    for e in &entries {
        if e.kind != EntryKind::Dir || e.name == ".git" {
            continue;
        }
        if is_regenerable(ports, e, &has) {
            out.push(e.clone());
            continue;
        }
        if depth > 1 {
            collect_regenerable(ports, &e.path, depth - 1, out);
        }
    }
}

/// A short list of folders that tools recreate, each tied to the file that
/// proves what it is. Names alone are not enough: `build` or `vendor` can be
/// someone's source, so they are not here at all.
fn is_regenerable(ports: Ports, e: &Entry, sibling: &dyn Fn(&str) -> bool) -> bool {
    let inside = |name: &str| ports.fs.kind(&e.path.join(name)) == Some(EntryKind::File);
    let known = match e.name.as_str() {
        "node_modules" | ".next" | ".nuxt" | ".turbo" | ".svelte-kit" | ".parcel-cache" => {
            sibling("package.json")
        }
        "target" => sibling("Cargo.toml") && inside("CACHEDIR.TAG"),
        ".venv" | "venv" => inside("pyvenv.cfg"),
        ".build" => sibling("Package.swift"),
        ".gradle" => sibling("build.gradle") || sibling("build.gradle.kts"),
        _ => false,
    };
    // A git repository inside is someone's work, not a build product.
    known && ports.fs.kind(&e.path.join(".git")).is_none()
}

/// The latest sign of activity in a work copy: any file in it outside the
/// dependency folders, and its git state.
fn worktree_last_used(ports: Ports, worktree: &Path, skip: &[PathBuf]) -> Option<i64> {
    let mut latest = ports.fs.newest_change(worktree, skip)?;
    let gitdir = parse::gitdir(&ports.fs.head(&worktree.join(".git"), 4096)).map(PathBuf::from)?;
    // Without its git folder the work copy is orphaned and can't be judged.
    ports.fs.kind(&gitdir)?;
    for name in ["HEAD", "index", "logs/HEAD"] {
        if let Some(t) = ports.fs.mtime(&gitdir.join(name)) {
            latest = latest.max(t);
        }
    }
    Some(latest)
}

fn footprint(ports: Ports, home: &Path, worktrees: &[(Tool, PathBuf)]) -> Vec<Footprint> {
    let mut out: Vec<Footprint> = Vec::new();
    for agent in agents::all() {
        let tool = agent.tool();
        let own: Vec<PathBuf> = worktrees
            .iter()
            .filter(|(t, _)| *t == tool)
            .map(|(_, path)| path.clone())
            .collect();
        for (category, bytes) in agent.footprint(ports, home, &own) {
            match out
                .iter_mut()
                .find(|f| f.tool == tool && f.category == category)
            {
                Some(f) => f.bytes += bytes,
                None => out.push(Footprint {
                    tool,
                    category: category.to_string(),
                    bytes,
                }),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::claude_code::resume_command;
    use crate::domain::Action;
    use crate::fake::{World, NOW};

    fn item<'a>(scan: &'a Scan, needle: &str) -> &'a Item {
        scan.items
            .iter()
            .find(|i| i.id.contains(needle))
            .unwrap_or_else(|| panic!("no item {needle}"))
    }

    #[test]
    fn an_old_conversation_whose_project_is_gone_is_safe() {
        let w = World::new().conversation("gone-app", "s1", 40, false);
        let scan = scan(w.ports(), &w.home());
        let it = item(&scan, "s1.jsonl");
        assert_eq!((it.verdict, it.action), (Verdict::Safe, Action::Trash));
        assert_eq!(it.title, "Fix the login redirect");
        assert_eq!(it.place.as_deref(), Some("~/code/gone-app"));
        assert_eq!(scan.recoverable(), it.bytes);
        assert!(it.bytes > 0);
    }

    #[test]
    fn conversations_carry_a_command_to_reopen_them() {
        let w = World::new()
            .conversation("app", "abc123", 40, true)
            .conversation("gone", "s1", 40, false)
            .cursor_backup(190, 1);
        let scan = scan(w.ports(), &w.home());
        assert_eq!(
            item(&scan, "abc123.jsonl").resume.as_deref(),
            Some("cd '/Users/me/code/app' && claude --resume 00000000-0000-4000-8000-000000abc123")
        );
        assert_eq!(
            item(&scan, "s1.jsonl").resume.as_deref(),
            Some("claude --resume 00000000-0000-4000-8000-0000000000s1")
        );
        assert_eq!(item(&scan, "state.vscdb.backup").resume, None);
        assert_eq!(resume_command("a; rm -rf ~", None), None);
        assert_eq!(
            resume_command("s1", Some(Path::new("/x/it's"))).as_deref(),
            Some("cd '/x/it'\\''s' && claude --resume s1")
        );
    }

    #[test]
    fn a_conversation_takes_its_side_files_with_it() {
        let w = World::new()
            .conversation("gone-app", "s1", 40, false)
            .session_extras("gone-app", "s1");
        let scan = scan(w.ports(), &w.home());
        let paths: Vec<String> = item(&scan, "s1.jsonl")
            .targets
            .iter()
            .map(|t| tilde(&t.path, &w.home()))
            .collect();
        assert_eq!(
            paths,
            [
                "~/.claude/projects/-Users-me-code-gone-app/00000000-0000-4000-8000-0000000000s1.jsonl",
                "~/.claude/projects/-Users-me-code-gone-app/00000000-0000-4000-8000-0000000000s1",
                "~/.claude/file-history/00000000-0000-4000-8000-0000000000s1",
                "~/.claude/session-env/00000000-0000-4000-8000-0000000000s1",
            ]
        );
    }

    #[test]
    fn only_an_open_conversation_is_kept_and_only_an_old_orphan_is_safe() {
        let w = World::new()
            .conversation("app", "old", 40, true)
            .conversation("app", "fresh", 2, true)
            .conversation("gone", "open", 40, false)
            .live_session(77, "open", "/Users/me/code/gone", true)
            .conversation("gone", "closed", 40, false)
            .live_session(78, "closed", "/Users/me/code/gone", false);
        let scan = scan(w.ports(), &w.home());
        assert_eq!(item(&scan, "old.jsonl").verdict, Verdict::Ask);
        assert_eq!(item(&scan, "fresh.jsonl").verdict, Verdict::Ask);
        assert_eq!(item(&scan, "open.jsonl").verdict, Verdict::Keep);
        assert_eq!(item(&scan, "closed.jsonl").verdict, Verdict::Safe);
    }

    #[test]
    fn a_recently_written_file_is_not_safe_even_if_its_last_message_is_old() {
        let w = World::new().conversation("gone", "s1", 40, false).touch(
            ".claude/projects/-Users-me-code-gone/00000000-0000-4000-8000-0000000000s1.jsonl",
            0,
        );
        assert_eq!(
            item(&scan(w.ports(), &w.home()), "s1.jsonl").verdict,
            Verdict::Ask
        );
    }

    #[test]
    fn unreadable_conversations_and_unplugged_drives_are_never_safe() {
        let w = World::new()
            .file(
                ".claude/projects/-x/00000000-0000-4000-8000-000000broken.jsonl",
                b"\x00\x01 not json",
                40,
            )
            .raw_conversation("-Volumes-Ext-app", "ext", "/Volumes/Ext/app", 40);
        let scan = scan(w.ports(), &w.home());
        assert_eq!(item(&scan, "broken.jsonl").verdict, Verdict::Ask);
        assert_eq!(item(&scan, "ext.jsonl").verdict, Verdict::Ask);
        assert_eq!(scan.recoverable(), 0);
    }

    #[test]
    fn files_not_named_like_a_conversation_are_never_items() {
        let folder = ".claude/projects/-Users-me-code-gone";
        let line = br#"{"type":"user","cwd":"/Users/me/code/gone","timestamp":"2020-01-01T00:00:00Z","message":{"content":"hi"}}"#;
        let w = World::new()
            .conversation("gone", "today", 0, false)
            .file(&format!("{folder}/.jsonl"), line, 400)
            .file(&format!("{folder}/memory.jsonl"), line, 400)
            .file(&format!("{folder}/memory/MEMORY.md"), b"notes", 400)
            .file(&format!("{folder}/notes.jsonl"), line, 400);
        let scan = scan(w.ports(), &w.home());
        assert_eq!(scan.items.len(), 1);
        assert_eq!(scan.items[0].verdict, Verdict::Ask);
        assert_eq!(scan.items[0].targets.len(), 1);
    }

    #[test]
    fn conversations_sharing_an_id_both_stay() {
        let w = World::new()
            .conversation("gone", "dup", 40, false)
            .conversation("app", "dup", 40, true)
            .session_extras("gone", "dup");
        let scan = scan(w.ports(), &w.home());
        assert_eq!(scan.items.len(), 2);
        assert!(
            scan.items.iter().all(|i| i.verdict == Verdict::Keep),
            "{:?}",
            scan.items
        );
    }

    #[test]
    fn a_project_that_cannot_be_identified_or_looked_at_is_not_gone() {
        let w = World::new()
            // The folder says one project, the transcript another (a renamed project).
            .raw_conversation("-Users-me-code-new", "renamed", "/Users/me/code/old", 40)
            .conversation("locked", "noaccess", 40, false)
            .unreadable("code/locked");
        let scan = scan(w.ports(), &w.home());
        assert_eq!(item(&scan, "renamed.jsonl").verdict, Verdict::Ask);
        assert_eq!(item(&scan, "noaccess.jsonl").verdict, Verdict::Ask);
    }

    #[test]
    fn a_work_copy_with_a_recent_edit_deep_inside_is_not_safe() {
        let w = World::new()
            .conversation("app", "s1", 40, true)
            .worktree("app", "fix", 30)
            .ignored("app", "fix", "node_modules")
            .file("code/app/.claude/worktrees/fix/src/deep/down/a.ts", b"x", 0);
        assert_eq!(
            item(&scan(w.ports(), &w.home()), "node_modules").verdict,
            Verdict::Ask
        );
        // A change inside the dependency folder itself is not work.
        let w = World::new()
            .conversation("app", "s1", 40, true)
            .worktree("app", "fix", 30)
            .ignored("app", "fix", "node_modules")
            .file(
                "code/app/.claude/worktrees/fix/node_modules/dep/cache/x",
                b"x",
                20,
            );
        assert_eq!(
            item(&scan(w.ports(), &w.home()), "node_modules").verdict,
            Verdict::Safe
        );
    }

    #[test]
    fn a_work_copy_reached_through_a_link_is_ignored() {
        let w = World::new()
            .conversation("app", "s1", 40, true)
            .worktree("app", "fix", 30)
            .ignored("app", "fix", "node_modules")
            .resolves_to("code/app/.claude/worktrees", "/Users/me/my-own-worktrees");
        let scan = scan(w.ports(), &w.home());
        assert!(scan.items.iter().all(|i| i.kind != Kind::DependencyFolder));
    }

    #[test]
    fn memory_and_other_files_are_never_items() {
        let w = World::new()
            .conversation("gone", "s1", 40, false)
            .file(
                ".claude/projects/-Users-me-code-gone/memory/MEMORY.md",
                b"notes",
                40,
            )
            .file(".claude/settings.json", b"{}", 40)
            .file(".claude/history.jsonl", b"{}", 40);
        let scan = scan(w.ports(), &w.home());
        assert_eq!(scan.items.len(), 1);
        assert!(scan.items[0]
            .targets
            .iter()
            .all(|t| !t.path.to_string_lossy().contains("memory")));
    }

    #[test]
    fn dependency_folders_in_idle_work_copies_are_safe() {
        let w = World::new()
            .conversation("app", "s1", 40, true)
            .worktree("app", "fix", 30)
            .ignored("app", "fix", "node_modules");
        let scan = scan(w.ports(), &w.home());
        let it = item(&scan, "node_modules");
        assert_eq!(
            (it.verdict, it.action, it.tool),
            (Verdict::Safe, Action::Delete, Tool::ClaudeCode)
        );
        assert_eq!(it.title, "node_modules in work copy “fix”");
        assert_eq!(
            it.targets[0].root,
            w.home().join("code/app/.claude/worktrees/fix")
        );
    }

    #[test]
    fn dependency_folders_keep_when_git_is_unsure_or_a_conversation_is_open_there() {
        let w = World::new()
            .conversation("app", "s1", 40, true)
            .worktree("app", "tracked", 30)
            .worktree("app", "busy", 1)
            .ignored("app", "busy", "node_modules")
            .worktree("app", "open", 30)
            .ignored("app", "open", "node_modules")
            .live_session(
                9,
                "zzz",
                "/Users/me/code/app/.claude/worktrees/open/src",
                true,
            );
        let scan = scan(w.ports(), &w.home());
        for (name, want) in [
            ("tracked", Verdict::Keep),
            ("busy", Verdict::Ask),
            ("open", Verdict::Keep),
        ] {
            assert_eq!(
                item(&scan, &format!("worktrees/{name}/node_modules")).verdict,
                want,
                "{name}"
            );
        }
    }

    #[test]
    fn a_whole_work_copy_is_ask_and_says_what_git_found() {
        let base = || {
            World::new()
                .conversation("app", "s1", 40, true)
                .worktree("app", "fix", 30)
                .ignored("app", "fix", "node_modules")
        };
        let cases = [
            (base(), "Everything in it is committed."),
            (
                base().uncommitted("app", "fix"),
                "It has changes that were never committed.",
            ),
            (
                base().unpushed("app", "fix"),
                "Everything in it is committed, but some commits were never pushed",
            ),
            (
                base().unpushed("app", "fix").detached("app", "fix"),
                "It has commits that are on no branch and were never pushed. They would be lost with it.",
            ),
            (
                base().git_blind("code/app/.claude/worktrees/fix"),
                "Git couldn't check it",
            ),
        ];
        for (w, reason) in cases {
            let scan = scan(w.ports(), &w.home());
            let copy = item(&scan, "worktree:");
            assert_eq!(copy.kind, Kind::Worktree);
            assert_eq!(copy.verdict, Verdict::Ask, "{reason}");
            assert_eq!(copy.action, Action::Trash);
            assert!(copy.reason.starts_with(reason), "{}", copy.reason);
            assert!(copy.targets[0].path.ends_with(".claude/worktrees/fix"));
            assert!(copy.targets[0].root.ends_with(".claude/worktrees"));
            // Old and fully committed is still not Safe: it is never selected for the user.
            assert_eq!(scan.recoverable(), item(&scan, "node_modules").bytes);
            // The folder inside it is counted once.
            let conversation = item(&scan, "s1.jsonl").bytes;
            assert_eq!(scan.undecided(), (2, copy.bytes + conversation));
            assert!(copy.bytes > item(&scan, "node_modules").bytes);
        }
    }

    #[test]
    fn a_work_copy_an_open_conversation_is_using_is_kept() {
        let w = World::new()
            .conversation("app", "s1", 40, true)
            .worktree("app", "fix", 30)
            .live_session(
                9,
                "zzz",
                "/Users/me/code/app/.claude/worktrees/fix/src",
                true,
            );
        let scan = scan(w.ports(), &w.home());
        assert_eq!(item(&scan, "worktree:").verdict, Verdict::Keep);
    }

    #[test]
    fn only_proven_dependency_folders_are_listed() {
        let w = World::new()
            .conversation("app", "s1", 40, true)
            .worktree("app", "fix", 30)
            // Names that are often source, a target folder without cargo's marker,
            // a node_modules with no package.json beside it, and one holding a repository.
            .file("code/app/.claude/worktrees/fix/build/main.c", b"x", 30)
            .file("code/app/.claude/worktrees/fix/vendor/lib.go", b"x", 30)
            .file("code/app/.claude/worktrees/fix/rust/Cargo.toml", b"x", 30)
            .file(
                "code/app/.claude/worktrees/fix/rust/target/notes.txt",
                b"x",
                30,
            )
            .file(
                "code/app/.claude/worktrees/fix/docs/node_modules/x.js",
                b"x",
                30,
            )
            .file("code/app/.claude/worktrees/fix/web/package.json", b"{}", 30)
            .file(
                "code/app/.claude/worktrees/fix/web/node_modules/.git/HEAD",
                b"x",
                30,
            );
        let scan = scan(w.ports(), &w.home());
        let listed: Vec<&str> = scan
            .items
            .iter()
            .filter(|i| i.kind == Kind::DependencyFolder)
            .map(|i| i.title.as_str())
            .collect();
        assert_eq!(listed, ["node_modules in work copy “fix”"]);
    }

    #[test]
    fn an_orphaned_work_copy_keeps_its_folders() {
        let w = World::new()
            .file(
                ".cursor/worktrees/app/one/.git",
                b"gitdir: /Users/me/code/deleted/.git/worktrees/one\n",
                90,
            )
            .file(".cursor/worktrees/app/one/package.json", b"{}", 90)
            // Its repository is gone, so git can't say anything about it.
            .file(".cursor/worktrees/app/one/node_modules/a.js", b"x", 90);
        let scan = scan(w.ports(), &w.home());
        let it = item(&scan, "node_modules");
        assert_eq!((it.verdict, it.tool), (Verdict::Keep, Tool::Cursor));
    }

    #[test]
    fn folders_that_only_look_like_work_copies_are_ignored() {
        let w = World::new()
            .conversation("app", "s1", 40, true)
            // No .git file: not a work copy.
            .file("code/app/.claude/worktrees/plain/package.json", b"{}", 90)
            .file(
                "code/app/.claude/worktrees/plain/node_modules/a.js",
                b"x",
                90,
            )
            // A link where a work copy would be.
            .symlink("code/app/.claude/worktrees/linked");
        let scan = scan(w.ports(), &w.home());
        assert!(scan.items.iter().all(|i| i.kind != Kind::DependencyFolder));
    }

    #[test]
    fn cursor_backup_is_not_selected_for_you_while_cursor_is_open() {
        let w = World::new().cursor_backup(190, 1);
        assert_eq!(
            item(&scan(w.ports(), &w.home()), "state.vscdb.backup").verdict,
            Verdict::Safe
        );
        // Still removable with Cursor open, but no longer selected for the user.
        let w = w.cursor_running();
        assert_eq!(
            item(&scan(w.ports(), &w.home()), "state.vscdb.backup").verdict,
            Verdict::Ask
        );
        let w = World::new().cursor_backup(2, 1);
        assert_eq!(
            item(&scan(w.ports(), &w.home()), "state.vscdb.backup").verdict,
            Verdict::Ask
        );
    }

    const CURSOR: &str = "Library/Application Support/Cursor";
    const EXTENSIONS: &str = ".cursor/extensions";
    const INSTALLED: &[u8] =
        br#"[{"identifier":{"id":"ms.python"},"relativeLocation":"ms.python-2.0.0"}]"#;

    fn titled<'a>(scan: &'a Scan, start: &str) -> Vec<&'a Item> {
        scan.items
            .iter()
            .filter(|i| i.title.starts_with(start))
            .collect()
    }

    #[test]
    fn cursors_caches_are_one_item_that_never_reaches_its_chats_or_settings() {
        let w = World::new()
            .sized(&format!("{CURSOR}/Cache/data"), 100)
            .sized(&format!("{CURSOR}/logs/today/main.log"), 10)
            .sized(&format!("{CURSOR}/User/settings.json"), 5)
            .sized(&format!("{CURSOR}/WebStorage/data"), 7);
        let scan = scan(w.ports(), &w.home());
        let caches = item(&scan, "Application Support/Cursor");
        assert_eq!(
            (caches.verdict, caches.action),
            (Verdict::Safe, Action::Delete)
        );
        assert_eq!(caches.bytes, 110);
        let names: Vec<_> = caches
            .targets
            .iter()
            .map(|t| t.path.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(names, ["Cache", "logs"]);

        let w = w.cursor_running();
        let scan = scan_again(&w);
        assert_eq!(
            item(&scan, "Application Support/Cursor").verdict,
            Verdict::Keep
        );
    }

    fn scan_again(w: &World) -> Scan {
        scan(w.ports(), &w.home())
    }

    #[test]
    fn only_an_extension_version_cursor_has_replaced_is_listed() {
        let w = World::new()
            .file(&format!("{EXTENSIONS}/extensions.json"), INSTALLED, 3)
            .file(
                &format!("{EXTENSIONS}/.obsolete"),
                br#"{"ms.python-1.0.0":true}"#,
                3,
            )
            .sized(&format!("{EXTENSIONS}/ms.python-2.0.0/main.js"), 50)
            .sized(&format!("{EXTENSIONS}/ms.python-1.0.0/main.js"), 40)
            .sized(&format!("{EXTENSIONS}/ms.python-1.5.0/main.js"), 30)
            // Not a version of anything Cursor runs.
            .sized(
                &format!("{EXTENSIONS}/ms.python-debugger-1.0.0/main.js"),
                20,
            )
            .sized(&format!("{EXTENSIONS}/other.thing-1.0.0/main.js"), 20);
        let scan = scan_again(&w);
        let old = titled(&scan, "Unused version of the extension");
        assert_eq!(old.len(), 2);
        // Marked as unused by Cursor itself: Safe. Only missing from its list: Ask.
        assert_eq!(item(&scan, "ms.python-1.0.0").verdict, Verdict::Safe);
        assert_eq!(item(&scan, "ms.python-1.5.0").verdict, Verdict::Ask);
        assert!(old.iter().all(|i| i.action == Action::Trash));

        let scan = scan_again(&w.cursor_running());
        assert!(titled(&scan, "Unused version of the extension")
            .iter()
            .all(|i| i.verdict == Verdict::Ask));
    }

    #[test]
    fn no_extension_is_listed_when_cursors_list_is_unreadable_or_points_nowhere() {
        let unreadable = World::new()
            .file(&format!("{EXTENSIONS}/extensions.json"), b"[{", 3)
            .sized(&format!("{EXTENSIONS}/ms.python-2.0.0/main.js"), 50)
            .sized(&format!("{EXTENSIONS}/ms.python-1.0.0/main.js"), 40);
        assert!(titled(&scan_again(&unreadable), "Unused version").is_empty());

        // The version Cursor says it runs isn't on disk: the old one stays.
        let missing = World::new()
            .file(&format!("{EXTENSIONS}/extensions.json"), INSTALLED, 3)
            .sized(&format!("{EXTENSIONS}/ms.python-1.0.0/main.js"), 40);
        assert!(titled(&scan_again(&missing), "Unused version").is_empty());
    }

    #[test]
    fn the_claude_code_version_in_use_is_never_listed() {
        let versions = ".local/share/claude/versions";
        let w = World::new()
            .sized(&format!("{versions}/2.0.0"), 400)
            .sized(&format!("{versions}/1.9.0"), 300)
            .file(".local/bin/claude", b"", 3)
            .resolves_to(
                ".local/bin/claude",
                "/Users/me/.local/share/claude/versions/2.0.0",
            );
        let scan = scan_again(&w);
        let old = titled(&scan, "Claude Code ");
        assert_eq!(old.len(), 1);
        assert_eq!(old[0].title, "Claude Code 1.9.0, a version not in use");
        assert_eq!((old[0].verdict, old[0].bytes), (Verdict::Ask, 300));

        // Without knowing which one is in use, none is listed.
        let unknown = World::new()
            .sized(&format!("{versions}/2.0.0"), 400)
            .sized(&format!("{versions}/1.9.0"), 300);
        assert!(titled(&scan_again(&unknown), "Claude Code ").is_empty());
        let elsewhere = unknown
            .file(".local/bin/claude", b"", 3)
            .resolves_to(".local/bin/claude", "/opt/claude/2.0.0");
        assert!(titled(&scan_again(&elsewhere), "Claude Code ").is_empty());
    }

    #[test]
    fn codex_conversations_are_ask_and_one_that_just_changed_is_kept() {
        let w = World::new()
            .file(".codex/sessions/2026/03/20/rollout-a.jsonl", b"{}", 90)
            .file(".codex/sessions/2026/03/21/rollout-b.jsonl", b"{}", 0)
            .file(".codex/archived_sessions/rollout-c.jsonl", b"{}", 200)
            .file(".codex/sessions/2026/03/20/notes.txt", b"x", 90)
            .file(".codex/config.toml", b"x", 90);
        let scan = scan_again(&w);
        let found = titled(&scan, "Codex conversation");
        assert_eq!(found.len(), 3);
        assert_eq!(item(&scan, "rollout-a").verdict, Verdict::Ask);
        assert_eq!(
            item(&scan, "rollout-a").title,
            "Codex conversation from 2026-03-20"
        );
        assert_eq!(item(&scan, "rollout-b").verdict, Verdict::Keep);
        assert_eq!(item(&scan, "rollout-c").title, "Codex conversation");
        assert!(found.iter().all(|i| i.verdict != Verdict::Safe));
    }

    #[test]
    fn codex_logs_go_together_and_nothing_else_in_its_folder_is_listed() {
        let w = World::new()
            .sized(".codex/logs_1.sqlite", 70)
            .sized(".codex/logs_1.sqlite-wal", 20)
            .sized(".codex/logs_1.sqlite-shm", 1)
            .sized(".codex/.tmp/a/b", 100)
            .sized(".codex/state_5.sqlite", 9)
            .sized(".codex/auth.json", 1)
            .sized(".codex/plugins/tool", 30);
        let scan = scan_again(&w);
        let logs = item(&scan, "codex-logs");
        assert_eq!(
            (logs.verdict, logs.bytes, logs.targets.len()),
            (Verdict::Safe, 91, 3)
        );
        let temporary = item(&scan, "codex-tmp");
        assert_eq!((temporary.verdict, temporary.bytes), (Verdict::Ask, 100));
        let listed: Vec<_> = scan
            .items
            .iter()
            .flat_map(|i| &i.targets)
            .map(|t| t.path.file_name().unwrap().to_str().unwrap())
            .collect();
        assert!(!listed
            .iter()
            .any(|name| ["state_5.sqlite", "auth.json", "plugins"].contains(name)));

        let scan = scan_again(&w.codex_running());
        assert_eq!(item(&scan, "codex-logs").verdict, Verdict::Keep);
        assert_eq!(item(&scan, "codex-tmp").verdict, Verdict::Keep);
    }

    #[test]
    fn opencode_lists_its_logs_and_snapshots_and_never_its_database_or_keys() {
        let data = ".local/share/opencode";
        let w = World::new()
            .sized(&format!("{data}/log/a.log"), 50)
            .sized(&format!("{data}/snapshot/p/objects/x"), 80)
            .sized(&format!("{data}/opencode.db"), 900)
            .sized(&format!("{data}/auth.json"), 1)
            .sized(".opencode/bin/opencode", 300);
        let scan = scan_again(&w);
        let logs = item(&scan, "opencode-log");
        assert_eq!(
            (logs.verdict, logs.action, logs.bytes),
            (Verdict::Safe, Action::Delete, 50)
        );
        let snapshots = item(&scan, "opencode-snapshot");
        assert_eq!(
            (snapshots.verdict, snapshots.kind),
            (Verdict::Ask, Kind::UndoHistory)
        );
        assert_eq!(titled(&scan, "OpenCode").len(), 2);
        let total: u64 = scan
            .footprint
            .iter()
            .filter(|f| f.tool == Tool::OpenCode)
            .map(|f| f.bytes)
            .sum();
        assert_eq!(total, 1_331);

        let scan = scan_again(&w.opencode_running());
        assert!(titled(&scan, "OpenCode")
            .iter()
            .all(|i| i.verdict == Verdict::Keep));
    }

    #[test]
    fn each_downloaded_model_is_listed_as_ask_and_ollama_is_only_measured() {
        let w = World::new()
            .sized(".lmstudio/models/pub/big-model/weights.gguf", 4_000)
            .sized(".lmstudio/settings.json", 5)
            .sized(".cache/huggingface/hub/models--org--tiny/blobs/a", 700)
            .sized(".cache/huggingface/hub/datasets--org--set/blobs/a", 200)
            .sized(".cache/huggingface/hub/.locks/x", 1)
            .sized(".cache/huggingface/token", 1)
            .sized(".ollama/models/blobs/sha256-a", 9_000)
            .sized(".ollama/id_ed25519", 1);
        let scan = scan_again(&w);
        let models: Vec<_> = scan
            .items
            .iter()
            .filter(|i| i.kind == Kind::Model)
            .collect();
        assert_eq!(models.len(), 3);
        assert!(models.iter().all(|i| i.verdict == Verdict::Ask));
        // A dataset is not called a model.
        assert_eq!(item(&scan, "datasets--org--set").title, "Dataset org/set");
        assert_eq!(item(&scan, "big-model").title, "Model pub/big-model");
        assert_eq!(item(&scan, "big-model").bytes, 4_000);
        assert_eq!(item(&scan, "models--org--tiny").title, "Model org/tiny");
        assert_eq!(scan.recoverable(), 0);
        // Ollama's models are counted in the footprint and never listed.
        assert!(scan.items.iter().all(|i| i.tool != Tool::Ollama));
        let ollama: u64 = scan
            .footprint
            .iter()
            .filter(|f| f.tool == Tool::Ollama)
            .map(|f| f.bytes)
            .sum();
        assert_eq!(ollama, 9_001);
    }

    #[test]
    fn a_claude_code_conversation_says_when_claude_code_removes_it() {
        let w = World::new()
            .file(".claude/settings.json", br#"{"cleanupPeriodDays":60}"#, 3)
            .conversation("app", "a", 20, true);
        let scan = scan_again(&w);
        let conversation = scan
            .items
            .iter()
            .find(|i| i.kind == Kind::Conversation)
            .unwrap();
        assert!(
            conversation
                .reason
                .ends_with("Claude Code removes it by itself in about 40 days."),
            "{}",
            conversation.reason
        );
    }

    #[test]
    fn footprint_is_grouped_by_tool_and_category() {
        let w = World::new()
            .conversation("gone", "s1", 40, false)
            .sized(".claude/settings.json", 500)
            .sized(".codex/sessions/2026/rollout.jsonl", 7_000)
            .sized(".codex/logs_2.sqlite", 300)
            .sized(".codex/config.toml", 10)
            .sized(".cursor/extensions/a/b.js", 2_000)
            .sized("Library/Application Support/Cursor/Cache/x", 400)
            .cursor_backup(190, 1);
        let scan = scan(w.ports(), &w.home());
        let get = |tool, category: &str| {
            scan.footprint
                .iter()
                .find(|f| f.tool == tool && f.category == category)
                .map(|f| f.bytes)
        };
        assert_eq!(get(Tool::Codex, "Conversations"), Some(7_000));
        assert_eq!(get(Tool::Codex, "Logs"), Some(300));
        assert_eq!(get(Tool::Codex, "Settings, caches and other"), Some(10));
        assert_eq!(
            get(Tool::ClaudeCode, "Settings, caches and other"),
            Some(500)
        );
        assert_eq!(get(Tool::Cursor, "Extensions"), Some(2_000));
        assert_eq!(get(Tool::Cursor, "Chat database"), Some(5_000));
        assert_eq!(
            get(Tool::Cursor, "Old backup of the chat database"),
            Some(4_000)
        );
        assert_eq!(get(Tool::Cursor, "Settings, caches and other"), Some(400));
        assert_eq!(
            scan.total(),
            scan.footprint.iter().map(|f| f.bytes).sum::<u64>()
        );
        assert!(scan.footprint.iter().all(|f| f.bytes > 0));
    }

    #[test]
    fn items_are_sorted_safe_first_then_largest() {
        let w = World::new()
            .conversation("app", "ask", 40, true)
            .conversation("gone", "safe", 40, false)
            .conversation("app", "keep", 1, true)
            .live_session(5, "keep", "/Users/me/code/app", true)
            .cursor_backup(190, 1);
        let scan = scan(w.ports(), &w.home());
        let verdicts: Vec<Verdict> = scan.items.iter().map(|i| i.verdict).collect();
        assert_eq!(
            verdicts,
            [Verdict::Safe, Verdict::Safe, Verdict::Ask, Verdict::Keep]
        );
        assert!(scan.items[0].bytes >= scan.items[1].bytes);
        assert_eq!(scan.scanned_at, NOW);
        assert_eq!(scan.undecided().0, 1);
        assert_eq!(scan.undecided().1, scan.items[2].bytes);
    }

    #[test]
    fn every_target_sits_under_an_approved_root() {
        let w = World::new()
            .conversation("gone", "s1", 40, false)
            .session_extras("gone", "s1")
            .conversation("app", "s2", 40, true)
            .worktree("app", "fix", 30)
            .ignored("app", "fix", "node_modules")
            .cursor_backup(190, 1);
        let scan = scan(w.ports(), &w.home());
        assert!(scan.items.len() >= 4);
        for it in &scan.items {
            assert!(!it.reason.is_empty() && !it.targets.is_empty());
            for t in &it.targets {
                assert!(
                    crate::domain::is_approved_root(&t.root, &w.home()),
                    "{:?}",
                    t.root
                );
                assert!(
                    crate::domain::AllowedPath::new(&t.path, &t.root).is_some(),
                    "{:?}",
                    t.path
                );
            }
        }
    }
}
