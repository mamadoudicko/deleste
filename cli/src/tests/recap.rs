use super::{item, scan_of};
use crate::recap::list;
use deleste_core::domain::Verdict;

#[test]
fn removable_items_are_numbered_and_keep_items_are_not() {
    let scan = scan_of(vec![
        item("logs", Verdict::Safe, 3_000_000),
        item("open | now", Verdict::Keep, 1_000_000),
        item("old", Verdict::Ask, 2_000_000),
    ]);
    let text = list(&scan);
    assert!(
        text.starts_with("AI footprint: 5 MB. Free space: 10.0 GB of 500 GB."),
        "{text}"
    );
    assert!(
        text.contains("| 1 | Safe | 3 MB | Codex | logs | Reason for logs. | Deleted for good |"),
        "{text}"
    );
    assert!(
        text.contains("| 2 | Ask | 2 MB | Codex | old | Reason for old. | Deleted for good |"),
        "{text}"
    );
    // No number, and a title can't break the table.
    assert!(
        text.contains("| - | Keep | 1 MB | Codex | open / now |"),
        "{text}"
    );
}

#[test]
fn an_empty_list_says_so() {
    assert!(list(&scan_of(Vec::new())).ends_with("Nothing can be removed right now."));
}
