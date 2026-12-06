//! Claude Code: conversations in `~/.claude`, work copies inside each project.

use super::{dirs, files, tilde, Agent, Found, Live, CONVERSATIONS, OTHER, WORK_COPIES};
use crate::domain::{claude_versions, Item, Kind, Target, Tool, Verdict};
use crate::parse;
use crate::ports::{EntryKind, Ports};
use crate::rules::{self, Project};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const HEAD_BYTES: usize = 512 * 1024;
const TAIL_BYTES: usize = 128 * 1024;

pub struct ClaudeCode;

impl Agent for ClaudeCode {
    fn tool(&self) -> Tool {
        Tool::ClaudeCode
    }

    fn live(&self, ports: Ports, home: &Path) -> Live {
        live_sessions(ports, home)
    }

    fn find(&self, ports: Ports, home: &Path, live: &Live) -> Found {
        let mut projects = BTreeSet::new();
        let mut items = conversations(ports, home, live, &mut projects);
        items.extend(old_versions(ports, home));
        Found {
            items,
            worktrees: worktrees(ports, home, &projects),
        }
    }

    fn footprint(
        &self,
        ports: Ports,
        home: &Path,
        worktrees: &[PathBuf],
    ) -> Vec<(&'static str, u64)> {
        let mut out = Vec::new();
        for e in ports.fs.list(&home.join(".claude")) {
            let category = match e.name.as_str() {
                "projects" | "file-history" => CONVERSATIONS,
                _ => OTHER,
            };
            out.push((category, ports.fs.size(&e.path)));
        }
        out.push((
            "App versions",
            ports.fs.size(&home.join(".local/share/claude")),
        ));
        // Work copies live inside each project, outside Claude Code's own folder.
        out.extend(worktrees.iter().map(|w| (WORK_COPIES, ports.fs.size(w))));
        out
    }
}

/// Conversations that Claude Code has open right now.
fn live_sessions(ports: Ports, home: &Path) -> Live {
    let mut live = Live::default();
    for e in files(ports, &home.join(".claude/sessions")) {
        let Some(stem) = e.name.strip_suffix(".json") else {
            continue;
        };
        // The file is named after the process. If we can't read that, assume it's alive.
        if stem
            .parse::<u32>()
            .is_ok_and(|pid| !ports.procs.pid_alive(pid))
        {
            continue;
        }
        let (session, cwd) = parse::claude_live_session(&ports.fs.head(&e.path, 64 * 1024));
        live.sessions.extend(session);
        live.cwds.extend(cwd.map(PathBuf::from));
    }
    live
}

fn conversations(
    ports: Ports,
    home: &Path,
    live: &Live,
    projects: &mut BTreeSet<PathBuf>,
) -> Vec<Item> {
    let claude = home.join(".claude");
    let root = claude.join("projects");
    let mut items: Vec<Item> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let settings = ports.fs.head(&claude.join("settings.json"), HEAD_BYTES);
    let retention = parse::claude_retention_days(&settings) * rules::DAY;
    for folder in dirs(ports, &root) {
        for file in files(ports, &folder.path) {
            let Some(session) = file.name.strip_suffix(".jsonl") else {
                continue;
            };
            // Anything not named like a conversation is left alone, unlisted.
            if !parse::is_session_id(session) {
                continue;
            }
            ids.push(session.to_string());
            let facts = parse::claude_conversation(
                &ports.fs.head(&file.path, HEAD_BYTES),
                &ports.fs.tail(&file.path, TAIL_BYTES),
            );
            let project = parse::project_of(&facts, &folder.name).map(PathBuf::from);
            let state = project
                .as_deref()
                .map_or(Project::Unknown, |path| project_state(ports, path));
            if let (Project::Exists, Some(path)) = (state, &project) {
                projects.insert(path.clone());
            }
            // The later of the last message and the last write: if either is recent, it stays.
            let last_used = match (facts.last_ts, ports.fs.mtime(&file.path)) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
            let (verdict, reason) = rules::conversation(
                rules::ConversationFacts {
                    project: state,
                    open_now: live.sessions.contains(session),
                    last_used,
                    retention: Some(retention),
                },
                ports.clock.now(),
            );

            // A conversation is the transcript plus what Claude Code keeps beside it.
            let mut targets = vec![Target {
                path: file.path.clone(),
                root: root.clone(),
            }];
            let side = folder.path.join(session);
            if ports.fs.kind(&side) == Some(EntryKind::Dir) {
                targets.push(Target {
                    path: side,
                    root: root.clone(),
                });
            }
            for extra in ["file-history", "session-env"] {
                let extra_root = claude.join(extra);
                let path = extra_root.join(session);
                if ports.fs.kind(&path) == Some(EntryKind::Dir) {
                    targets.push(Target {
                        path,
                        root: extra_root,
                    });
                }
            }

            let short: String = session.chars().take(8).collect();
            items.push(Item {
                id: format!("conversation:{}", file.path.display()),
                tool: Tool::ClaudeCode,
                kind: Kind::Conversation,
                action: Kind::Conversation.action(),
                verdict,
                reason,
                title: facts
                    .title
                    .or(facts.first_prompt)
                    .unwrap_or_else(|| format!("Conversation {short}")),
                place: project.as_deref().map(|path| tilde(path, home)),
                last_used,
                bytes: 0,
                resume: resume_command(
                    session,
                    project.as_deref().filter(|_| state == Project::Exists),
                ),
                targets,
            });
        }
    }
    // Side folders are found by id. If two conversations share one, removing
    // either could take the other's files, so both stay.
    for (item, id) in items.iter_mut().zip(&ids) {
        if ids.iter().filter(|other| *other == id).count() > 1 {
            item.verdict = Verdict::Keep;
            item.reason = "Another conversation has the same id, so it stays.".to_string();
        }
    }
    items
}

fn project_state(ports: Ports, project: &Path) -> Project {
    if !project.is_absolute() {
        return Project::Unknown;
    }
    if ports.fs.kind(project).is_some() {
        return Project::Exists;
    }
    // "Couldn't look" is not "deleted".
    if !ports.fs.is_missing(project) {
        return Project::Unknown;
    }
    // A project on an external drive that isn't plugged in has not been deleted.
    let mut parts = project.components().skip(1);
    if parts.next().is_some_and(|c| c.as_os_str() == "Volumes") {
        let drive = parts.next().map(|name| Path::new("/Volumes").join(name));
        if drive.is_none_or(|d| ports.fs.kind(&d).is_none()) {
            return Project::DriveMissing;
        }
    }
    Project::Gone
}

/// Older copies of Claude Code's own program. The one its launcher points to
/// is never listed, and if that can't be worked out, nothing is.
fn old_versions(ports: Ports, home: &Path) -> Vec<Item> {
    let root = claude_versions(home);
    let Some(current) = ports.fs.canonical(&home.join(".local/bin/claude")) else {
        return Vec::new();
    };
    if current.parent() != Some(root.as_path()) {
        return Vec::new();
    }
    let (verdict, reason) = rules::old_app_version();
    files(ports, &root)
        .into_iter()
        .filter(|version| version.path != current)
        .map(|version| Item {
            id: format!("app-version:{}", version.path.display()),
            tool: Tool::ClaudeCode,
            kind: Kind::AppVersion,
            action: Kind::AppVersion.action(),
            verdict,
            reason: reason.clone(),
            title: format!("Claude Code {}, a version not in use", version.name),
            place: Some(tilde(&version.path, home)),
            last_used: ports.fs.mtime(&version.path),
            bytes: 0,
            resume: None,
            targets: vec![Target {
                path: version.path,
                root: root.clone(),
            }],
        })
        .collect()
}

/// Work copies sit in `.claude/worktrees` inside the projects conversations were held in.
fn worktrees(ports: Ports, home: &Path, projects: &BTreeSet<PathBuf>) -> Vec<PathBuf> {
    let mut bases = BTreeSet::new();
    for project in projects {
        // A conversation may have started in a subfolder: look a few levels up, never above home.
        for dir in project
            .ancestors()
            .take(6)
            .take_while(|d| d.starts_with(home) && *d != home)
        {
            bases.insert(dir.join(".claude/worktrees"));
        }
    }
    bases
        .iter()
        .flat_map(|base| dirs(ports, base))
        .map(|dir| dir.path)
        .collect()
}

/// The command that reopens a conversation in Claude Code. Deleste never runs
/// it: it is shown for the user to copy. Unusual ids are left out rather than quoted.
pub(crate) fn resume_command(session: &str, project: Option<&Path>) -> Option<String> {
    if session.is_empty()
        || !session
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return None;
    }
    let resume = format!("claude --resume {session}");
    Some(match project {
        Some(dir) => format!(
            "cd '{}' && {resume}",
            dir.display().to_string().replace('\'', "'\\''")
        ),
        None => resume,
    })
}
