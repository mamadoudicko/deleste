use super::{item, scan_of};
use crate::reviewed::{numbered, shown, still_as_shown};
use deleste_core::domain::Verdict;

#[test]
fn keep_items_get_no_number() {
    let scan = scan_of(vec![
        item("a", Verdict::Safe, 1),
        item("b", Verdict::Keep, 1),
        item("c", Verdict::Ask, 1),
    ]);
    let titles: Vec<_> = numbered(&scan)
        .iter()
        .map(|item| item.title.as_str())
        .collect();
    assert_eq!(titles, ["a", "c"]);
    assert_eq!(shown(&scan).rows.len(), 2);
}

#[test]
fn a_number_only_matches_an_item_that_is_exactly_as_shown() {
    let before = scan_of(vec![
        item("a", Verdict::Safe, 1),
        item("c", Verdict::Ask, 1),
    ]);
    let list = shown(&before);

    let (same, changed) = still_as_shown(&list, &[1, 2], &before.items);
    assert_eq!((same.len(), changed.len()), (2, 0));

    // Since the list was shown: "a" came into use, and "c" is gone.
    let mut in_use = item("a", Verdict::Keep, 1);
    in_use.reason = "In use.".to_string();
    let (same, changed) = still_as_shown(&list, &[1, 2], &[in_use]);
    assert!(same.is_empty());
    assert_eq!(changed, ["a", "c"]);
}

#[test]
fn a_new_item_never_takes_the_number_of_another() {
    let before = scan_of(vec![item("a", Verdict::Safe, 1)]);
    let list = shown(&before);
    // The list now starts with something else: number 1 still means "a".
    let now = [item("new", Verdict::Safe, 1), item("a", Verdict::Safe, 1)];
    let (same, _) = still_as_shown(&list, &[1], &now);
    assert_eq!(same[0].title, "a");
}
