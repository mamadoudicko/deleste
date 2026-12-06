//! Tolerant readers for other tools' files. Their formats are internal and
//! change between releases, so anything unexpected is skipped, never guessed.

use serde_json::Value;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ConversationFacts {
    /// Every working directory seen, in order, without repeats.
    pub cwds: Vec<String>,
    pub first_prompt: Option<String>,
    pub title: Option<String>,
    pub last_ts: Option<i64>,
}

/// Reads the start and end of a Claude Code transcript (JSON lines).
/// Cut-off lines at either edge simply fail to parse and are ignored.
pub fn claude_conversation(head: &[u8], tail: &[u8]) -> ConversationFacts {
    let mut facts = ConversationFacts::default();
    for record in records(head).chain(records(tail)) {
        if let Some(cwd) = record.get("cwd").and_then(Value::as_str) {
            if !cwd.is_empty() && !facts.cwds.iter().any(|c| c == cwd) {
                facts.cwds.push(cwd.to_string());
            }
        }
        if let Some(ts) = record
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_ts)
        {
            facts.last_ts = Some(facts.last_ts.map_or(ts, |t| t.max(ts)));
        }
        if let Some(title) = record.get("aiTitle").and_then(Value::as_str) {
            if !title.trim().is_empty() {
                facts.title = Some(one_line(title, 90));
            }
        }
        if facts.first_prompt.is_none() {
            facts.first_prompt = user_prompt(&record);
        }
    }
    facts
}

/// The session id and working directory in a Claude Code live-session file.
pub fn claude_live_session(bytes: &[u8]) -> (Option<String>, Option<String>) {
    let Ok(v) = serde_json::from_slice::<Value>(bytes) else {
        return (None, None);
    };
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    (text("sessionId"), text("cwd"))
}

/// Claude Code names a project's folder after its path, with every character
/// that isn't a letter or digit turned into a dash. It can't be reversed.
pub fn claude_folder_name(cwd: &str) -> String {
    cwd.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// Claude Code names conversations with an id like
/// `1f0c2a9e-7b3d-4c1a-9e2f-0a1b2c3d4e5f`. Any other file name is not a conversation.
pub fn is_session_id(name: &str) -> bool {
    name.len() == 36
        && name.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_alphanumeric(),
        })
}

/// The project a conversation belongs to: the working directory that matches
/// its folder. Without a match the project is unknown, never guessed.
pub fn project_of(facts: &ConversationFacts, folder: &str) -> Option<String> {
    facts
        .cwds
        .iter()
        .find(|c| claude_folder_name(c) == folder)
        .cloned()
}

/// The folder a git work copy's `.git` file points to.
pub fn gitdir(dot_git_file: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(dot_git_file).ok()?;
    let dir = text.lines().next()?.strip_prefix("gitdir:")?.trim();
    (!dir.is_empty()).then(|| dir.to_string())
}

fn records(bytes: &[u8]) -> impl Iterator<Item = Value> + '_ {
    bytes
        .split(|b| *b == b'\n')
        .filter(|line| !line.is_empty())
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
        .filter(Value::is_object)
}

fn user_prompt(record: &Value) -> Option<String> {
    if record.get("type").and_then(Value::as_str) != Some("user") {
        return None;
    }
    let flag = |k: &str| record.get(k).and_then(Value::as_bool).unwrap_or(false);
    if flag("isMeta") || flag("isSidechain") {
        return None;
    }
    let content = record.get("message")?.get("content")?;
    let text = match content {
        Value::String(s) => s.as_str(),
        Value::Array(parts) => parts
            .iter()
            .find_map(|p| p.get("text").and_then(Value::as_str))?,
        _ => return None,
    };
    let text = text.trim();
    // Lines starting with a tag are commands and tool output, not what the person wrote.
    if text.is_empty() || text.starts_with('<') {
        return None;
    }
    Some(one_line(text, 90))
}

fn one_line(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        flat
    } else {
        let cut: String = flat.chars().take(max).collect();
        format!("{}…", cut.trim_end())
    }
}

/// `2026-12-05T10:00:00.000Z` to Unix seconds. Times are taken as UTC.
pub fn parse_ts(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let n = |from: usize, to: usize| s.get(from..to)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (h, mi, se) = (n(11, 13)?, n(14, 16)?, n(17, 19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * 86_400 + h * 3_600 + mi * 60 + se)
}

/// How many days Claude Code keeps conversations before removing them itself.
/// Thirty unless its settings file says otherwise.
pub fn claude_retention_days(settings: &[u8]) -> i64 {
    serde_json::from_slice::<Value>(settings)
        .ok()
        .and_then(|v| v.get("cleanupPeriodDays")?.as_i64())
        .filter(|days| *days > 0)
        .unwrap_or(30)
}

/// An extension Cursor has installed: its id and the folder it runs from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledExtension {
    pub id: String,
    pub folder: String,
}

/// Cursor's list of installed extensions. `None` when it can't be read, so
/// that nothing is judged from half a list.
pub fn cursor_extensions(registry: &[u8]) -> Option<Vec<InstalledExtension>> {
    let entries = serde_json::from_slice::<Value>(registry).ok()?;
    entries
        .as_array()?
        .iter()
        .map(|entry| {
            Some(InstalledExtension {
                id: entry.get("identifier")?.get("id")?.as_str()?.to_lowercase(),
                folder: entry.get("relativeLocation")?.as_str()?.to_string(),
            })
        })
        .collect()
}

/// The extension folders Cursor itself has marked as no longer used.
pub fn cursor_obsolete_extensions(file: &[u8]) -> Vec<String> {
    let Ok(Value::Object(marked)) = serde_json::from_slice::<Value>(file) else {
        return Vec::new();
    };
    marked
        .into_iter()
        .filter(|(_, obsolete)| obsolete.as_bool() == Some(true))
        .map(|(folder, _)| folder)
        .collect()
}

/// True when `folder` is another version of the installed extension `id`:
/// the id, a dash, then a version number.
pub fn is_version_of(folder: &str, id: &str) -> bool {
    let folder = folder.to_lowercase();
    folder
        .strip_prefix(id)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|version| version.starts_with(|c: char| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = r#"{"type":"mode","mode":"default"}
{"type":"user","isMeta":true,"cwd":"/Users/a/my-app","timestamp":"2026-11-01T09:00:00.000Z","message":{"content":"<system>hidden</system>"}}
{"type":"user","cwd":"/Users/a/my-app","timestamp":"2026-11-01T09:00:05.000Z","message":{"content":"<command-name>/clear</command-name>"}}

{"type":"user","cwd":"/Users/a/my-app/src","timestamp":"2026-11-01T09:01:00.000Z","message":{"content":"Fix the   login\nredirect"}}
{"type":"ai-title","aiTitle":"Fix login redirect"}
{"type":"user","cwd":"/Users/a/my-app","mess"#;

    const TAIL: &str = r#"ge":{"content":"cut off"}}
{"type":"assistant","cwd":"/tmp/elsewhere","timestamp":"2026-11-03T18:30:00.000Z"}
not json at all
[1,2,3]
"#;

    #[test]
    fn reads_a_transcript() {
        let facts = claude_conversation(HEAD.as_bytes(), TAIL.as_bytes());
        assert_eq!(
            facts.cwds,
            ["/Users/a/my-app", "/Users/a/my-app/src", "/tmp/elsewhere"]
        );
        assert_eq!(
            facts.first_prompt.as_deref(),
            Some("Fix the login redirect")
        );
        assert_eq!(facts.title.as_deref(), Some("Fix login redirect"));
        assert_eq!(facts.last_ts, parse_ts("2026-11-03T18:30:00Z"));
    }

    #[test]
    fn garbage_gives_no_facts() {
        for bytes in [
            &b""[..],
            b"\n\n",
            b"\xff\xfe\x00",
            b"{\"cwd\":",
            b"null\n42\n\"x\"",
        ] {
            assert_eq!(
                claude_conversation(bytes, bytes),
                ConversationFacts::default()
            );
        }
    }

    #[test]
    fn project_prefers_the_cwd_matching_the_folder() {
        let facts = ConversationFacts {
            cwds: vec!["/tmp/x".into(), "/Users/a/my-app".into()],
            ..Default::default()
        };
        assert_eq!(
            project_of(&facts, "-Users-a-my-app").as_deref(),
            Some("/Users/a/my-app")
        );
        assert_eq!(project_of(&facts, "-somewhere-else"), None);
        assert_eq!(project_of(&ConversationFacts::default(), "-x"), None);
    }

    #[test]
    fn session_ids() {
        assert!(is_session_id("1f0c2a9e-7b3d-4c1a-9e2f-0a1b2c3d4e5f"));
        for bad in [
            "",
            "memory",
            "..",
            "1f0c2a9e-7b3d-4c1a-9e2f-0a1b2c3d4e5",
            "1f0c2a9e/7b3d-4c1a-9e2f-0a1b2c3d4e5f",
            "1f0c2a9e-7b3d-4c1a-9e2f-0a1b2c3d4e5f.bak",
        ] {
            assert!(!is_session_id(bad), "{bad}");
        }
    }

    #[test]
    fn folder_names() {
        assert_eq!(
            claude_folder_name("/Users/a/my_app v2.1"),
            "-Users-a-my-app-v2-1"
        );
    }

    #[test]
    fn timestamps() {
        assert_eq!(parse_ts("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_ts("2000-03-01T00:00:00.000Z"), Some(951_868_800));
        assert_eq!(parse_ts("2026-12-06T12:34:56.789Z"), Some(1_796_560_496));
        assert_eq!(parse_ts("2026-13-06T12:34:56Z"), None);
        assert_eq!(parse_ts("yesterday"), None);
        assert_eq!(parse_ts("2026-12-06 12:34:56"), None);
    }

    #[test]
    fn long_prompts_are_cut() {
        let long = "word ".repeat(60);
        let line = format!(r#"{{"type":"user","message":{{"content":"{long}"}}}}"#);
        let prompt = claude_conversation(line.as_bytes(), b"")
            .first_prompt
            .unwrap();
        assert!(prompt.chars().count() <= 91 && prompt.ends_with('…'));
    }

    #[test]
    fn reads_gitdir() {
        assert_eq!(
            gitdir(b"gitdir: /r/.git/worktrees/x\n").as_deref(),
            Some("/r/.git/worktrees/x")
        );
        assert_eq!(gitdir(b"something else"), None);
        assert_eq!(gitdir(b"gitdir:   "), None);
    }

    #[test]
    fn reads_live_session() {
        let (sid, cwd) = claude_live_session(br#"{"pid":7,"sessionId":"abc","cwd":"/x"}"#);
        assert_eq!((sid.as_deref(), cwd.as_deref()), (Some("abc"), Some("/x")));
        assert_eq!(claude_live_session(b"nope"), (None, None));
    }

    #[test]
    fn claude_retention_is_thirty_days_unless_set() {
        assert_eq!(claude_retention_days(b""), 30);
        assert_eq!(claude_retention_days(b"{not json"), 30);
        assert_eq!(claude_retention_days(br#"{"cleanupPeriodDays":0}"#), 30);
        assert_eq!(claude_retention_days(br#"{"cleanupPeriodDays":90}"#), 90);
    }

    #[test]
    fn cursor_extension_list_is_all_or_nothing() {
        let good = br#"[{"identifier":{"id":"Ms-Python.Python"},"relativeLocation":"ms-python.python-2.0.0"}]"#;
        assert_eq!(
            cursor_extensions(good),
            Some(vec![InstalledExtension {
                id: "ms-python.python".to_string(),
                folder: "ms-python.python-2.0.0".to_string()
            }])
        );
        // One entry that can't be read spoils the list: nothing is judged from it.
        let partial =
            br#"[{"identifier":{"id":"a.b"},"relativeLocation":"a.b-1.0.0"},{"identifier":{}}]"#;
        assert_eq!(cursor_extensions(partial), None);
        assert_eq!(cursor_extensions(b"{}"), None);
        assert_eq!(cursor_extensions(b""), None);
    }

    #[test]
    fn only_folders_cursor_marked_true_are_obsolete() {
        let marked = cursor_obsolete_extensions(br#"{"a.b-1.0.0":true,"c.d-1.0.0":false}"#);
        assert_eq!(marked, vec!["a.b-1.0.0".to_string()]);
        assert!(cursor_obsolete_extensions(b"oops").is_empty());
    }

    #[test]
    fn another_version_needs_the_same_id_and_a_version_number() {
        assert!(is_version_of(
            "ms-python.python-1.9.0-darwin-arm64",
            "ms-python.python"
        ));
        assert!(is_version_of("MS-Python.Python-1.9.0", "ms-python.python"));
        // A different extension whose name starts the same way.
        assert!(!is_version_of(
            "ms-python.python-debugger-1.0.0",
            "ms-python.python"
        ));
        assert!(!is_version_of("ms-python.python", "ms-python.python"));
        assert!(!is_version_of("other.thing-1.0.0", "ms-python.python"));
    }
}
