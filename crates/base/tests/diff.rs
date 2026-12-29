use kiln_base::diff::*;

/// The changes between two texts that have one letter on each line, as (old lines, new lines).
fn letters(old: &str, new: &str) -> Vec<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let [old, new] = [old, new].map(|text| text.split("").filter(|letter| !letter.is_empty()).collect::<Vec<_>>());
    changes(&old, &new).into_iter().map(|c| (c.old, c.new)).collect()
}

#[test]
fn added_changed_and_removed_lines_are_found() {
    assert_eq!(letters("abcd", "aBcxde"), [(1..2, 1..2), (3..3, 3..4), (4..4, 5..6)]);
    assert_eq!(letters("abc", "ac"), [(1..2, 1..1)]);
    assert_eq!(letters("", "ab"), [(0..0, 0..2)]);
    assert_eq!(letters("abc", "abc"), []);
}

#[test]
fn a_very_big_text_is_compared_too() {
    let old: Vec<String> = (0..50_000).map(|i| format!("line {i}")).collect();
    let mut new = old.clone();
    for i in (0..50_000).step_by(100) {
        new[i] = "changed".into();
    }
    let [old, new] = [&old, &new].map(|lines| lines.iter().map(String::as_str).collect::<Vec<_>>());
    let found = changes(&old, &new);
    assert_eq!(found.len(), 500);
    assert_eq!(found[3], Change { old: 300..301, new: 300..301 });
}

#[test]
fn edits_in_different_places_are_put_together() {
    for (base, mine, theirs, merged) in [
        ("a\nb\nc\nd\n", "A\nb\nc\nd\n", "a\nb\nc\nD\n", "A\nb\nc\nD\n"),
        ("a\nb\nc\n", "A\nb\nc\n", "a\nB\nc\n", "A\nB\nc\n"), // Neighbouring lines.
        ("a\nb\nc\n", "b\nc\n", "a\nb\nc\nd\n", "b\nc\nd\n"),
        ("a\nb\nc\n", "a\nx\nb\nc\n", "a\nb\n", "a\nx\nb\n"),
        ("a\nb\n", "a\nc\n", "a\nc\n", "a\nc\n"), // The same edit.
        ("a\nb\n", "a\nb\n", "", ""),
        ("", "a\n", "", "a\n"),
        ("", "", "", ""),
    ] {
        assert_eq!(merge(base, mine, theirs).as_deref(), Some(merged), "{base:?} {mine:?} {theirs:?}");
        assert_eq!(merge(base, theirs, mine).as_deref(), Some(merged), "the other way: {base:?} {mine:?} {theirs:?}");
    }
}

#[test]
fn the_same_line_changed_in_two_ways_is_a_clash() {
    for (base, mine, theirs) in [
        ("a\nb\nc\n", "a\nx\nc\n", "a\ny\nc\n"),
        ("a\nb\nc\n", "a\nc\n", "a\ny\nc\n"),          // One removed what the other changed.
        ("a\nb\n", "a\nx\nb\n", "a\ny\nb\n"),          // Both added a line in one place.
        ("a\nb\nc\nd\n", "a\nx\nd\n", "a\nb\ny\nd\n"), // One edit covers the other.
        ("", "a", "b"),
    ] {
        assert_eq!(merge(base, mine, theirs), None, "{base:?} {mine:?} {theirs:?}");
        assert_eq!(merge(base, theirs, mine), None, "the other way: {base:?} {mine:?} {theirs:?}");
    }
}

#[test]
fn line_endings_stay_as_they_are() {
    assert_eq!(merge("a\r\nb\r\nc\r\n", "A\r\nb\r\nc\r\n", "a\r\nb\r\nC\r\n").unwrap(), "A\r\nb\r\nC\r\n");
    assert_eq!(merge("a\nb\nc", "A\nb\nc", "a\nb\nC").unwrap(), "A\nb\nC");
    assert_eq!(merge("a\nb\nc\n", "A\nb\nc\n", "a\nb\nc").unwrap(), "A\nb\nc");
}

#[test]
fn a_last_line_without_an_ending_is_not_glued_to_the_next() {
    for (base, mine, theirs, merged) in [
        ("a\nb\n", "a\nb", "a\nb\nc\n", "a\nb\nc"),
        ("a\nb", "a\nb\nc", "a\nB", "a\nB\nc"),
        ("a", "a\n", "a\nb", "a\nb\n"),
        ("a\n\n", "a\n\n", "A\n\n", "A\n\n"),
    ] {
        assert_eq!(merge(base, mine, theirs).as_deref(), Some(merged), "{base:?} {mine:?} {theirs:?}");
        assert_eq!(merge(base, theirs, mine).as_deref(), Some(merged), "the other way: {base:?} {mine:?} {theirs:?}");
    }
}
