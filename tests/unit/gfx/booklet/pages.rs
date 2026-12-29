use super::*;

const W: Part = Part::Whole;

#[test]
fn covers_go_outside_and_blanks_fill_the_sheet() {
    use Role::*;
    let f = faces(&[Cover, Page, Page, Page, BackCover]);
    assert_eq!(f, [Some((0, W)), None, Some((1, W)), Some((2, W)), Some((3, W)), None, None, Some((4, W))]);
    assert_eq!(blanks_added(&[Cover, Page, Page, Page, BackCover]), 1);
    assert_eq!(faces(&[Page; 4]), [0, 1, 2, 3].map(|k| Some((k, W))));
    assert_eq!(blanks_added(&[Page; 4]), 0);
    assert_eq!(faces(&[]), []);
    for n in 1..30 {
        assert_eq!(faces(&vec![Page; n]).len(), n.next_multiple_of(4));
    }
}

/// Wherever a double page stands, its halves face each other.
#[test]
fn a_double_page_never_breaks_over_a_leaf() {
    for before in 0..6 {
        let mut roles = vec![Role::Page; before];
        roles.push(Role::Double);
        roles.push(Role::Page);
        let f = faces(&roles);
        let first = f.iter().position(|x| *x == Some((before, Part::First))).unwrap();
        assert_eq!(first % 2, 1, "{before} pages before it: {f:?}");
        assert_eq!(f[first + 1], Some((before, Part::Second)));
        assert_eq!(showing(f.len(), turned_to(first)), [Some(first), Some(first + 1)]);
    }
    assert_eq!(Part::First.span(false), [0.0, 0.5]);
    assert_eq!(Part::First.span(true), [0.5, 1.0], "read from the right, the right half comes first");
}

#[test]
fn a_folded_booklet_reads_in_order() {
    assert_eq!(folded(8, false), [[7, 0], [1, 6], [5, 2], [3, 4]]);
    assert_eq!(folded(4, true), [[0, 3], [2, 1]]);
    for n in [4, 8, 12, 40] {
        let mut all: Vec<usize> = folded(n, false).into_iter().flatten().collect();
        all.sort_unstable();
        assert_eq!(all, (0..n).collect::<Vec<_>>(), "every page is printed once");
    }
}

#[test]
fn the_covers_show_alone() {
    assert_eq!(showing(8, 0), [None, Some(0)]);
    assert_eq!(showing(8, 1), [Some(1), Some(2)]);
    assert_eq!(showing(8, 4), [Some(7), None]);
    assert_eq!([0, 1, 2, 3, 7].map(turned_to), [0, 1, 1, 2, 4]);
}
