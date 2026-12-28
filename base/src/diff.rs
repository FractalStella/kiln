//! Compares two texts line by line, and puts the edits of two people together.

use std::ops::Range;

use similar::{Algorithm, DiffTag, capture_diff_slices};

/// Lines that changed between two texts: the lines `old` of the first became the lines `new` of the second. They count
/// from 0 and the end is not included. An empty `old` means that lines were added, an empty `new` that they were removed.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

/// Lists the lines that changed from `old` to `new`, from top to bottom.
pub fn changes(old: &[&str], new: &[&str]) -> Vec<Change> {
    let steps = capture_diff_slices(Algorithm::Myers, old, new).into_iter();
    steps.filter(|s| s.tag() != DiffTag::Equal).map(|s| Change { old: s.old_range(), new: s.new_range() }).collect()
}

/// Puts the edits of two people on the same text together. None when both changed the same line in different ways.
/// Unlike git, it keeps both edits when they are on neighbouring lines.
pub fn merge(base: &str, mine: &str, theirs: &str) -> Option<String> {
    let [base, mine, theirs] = [base, mine, theirs].map(|text| text.split_inclusive('\n').collect::<Vec<_>>());
    let mut edits: Vec<(Range<usize>, &[&str])> = vec![];
    edits.extend(changes(&base, &mine).into_iter().map(|c| (c.old, &mine[c.new])));
    edits.extend(changes(&base, &theirs).into_iter().map(|c| (c.old, &theirs[c.new])));
    edits.sort_by_key(|(at, _)| (at.start, at.end));
    edits.dedup(); // Both made the same edit.
    let (mut merged, mut done, mut last) = (String::new(), 0, None);
    for (at, lines) in edits {
        if at.start < done || last == Some(at.start) {
            return None;
        }
        merged.extend(base[done..at.start].iter().chain(lines).copied());
        (done, last) = (at.end, Some(at.start));
    }
    merged.extend(base[done..].iter().copied());
    Some(merged)
}
