use crate::selection::numbers;

fn typed(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn numbers_ranges_and_commas_are_read_in_order_without_repeats() {
    assert_eq!(
        numbers(&typed(&["1", "3-5", "2,3"]), 9),
        Ok(vec![1, 3, 4, 5, 2])
    );
    assert_eq!(numbers(&typed(&["2", "--permanent"]), 9), Ok(vec![2]));
}

#[test]
fn anything_outside_the_list_removes_nothing() {
    for wrong in [
        &["0"][..],
        &["10"],
        &["5-3"],
        &["two"],
        &["1", "all"],
        &["-1"],
        // A mistyped or unknown option must never be read as "go ahead".
        &["3", "--dry-run"],
        &["3", "--help"],
        &["3", "--permanent=false"],
        &["3", "-n"],
        &[],
    ] {
        assert!(numbers(&typed(wrong), 9).is_err(), "{wrong:?}");
    }
}
