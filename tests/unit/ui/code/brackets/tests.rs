use super::*;

#[test]
fn pairs_across_lines_and_nesting() {
    let text: &str = "f(a, [1, 2],\n  g(b))\n";
    assert_eq!(matching(text, Style::Indented, 1), Some((1, 19)));
    assert_eq!(matching(text, Style::Indented, 19), Some((19, 1)));
    assert_eq!(matching(text, Style::Indented, 4), None);
}

#[test]
fn caret_after_a_closer_matches_it() {
    assert_eq!(matching("(x)", Style::Indented, 3), Some((2, 0)));
}

#[test]
fn strings_and_comments_do_not_count() {
    assert_eq!(matching("f(\")\")", Style::Indented, 1), Some((1, 5)));
    assert_eq!(matching("f( # )\n)", Style::Indented, 1), Some((1, 7)));
    assert_eq!(matching("f( // )\n)", Style::Braces, 1), Some((1, 8)));
    assert_eq!(matching("f( /* ) */ )", Style::Braces, 1), Some((1, 11)));
    assert_eq!(matching("f( # )\n)", Style::Braces, 1), Some((1, 5)));
}

#[test]
fn unbalanced_has_no_partner() {
    assert_eq!(matching("f(a", Style::Indented, 1), None);
    assert_eq!(matching("a)", Style::Indented, 2), None);
}

#[test]
fn mixed_kinds_do_not_pair_with_each_other() {
    assert_eq!(matching("([)]", Style::Indented, 0), Some((0, 2)));
    assert_eq!(matching("{ [ } ]", Style::Indented, 2), Some((2, 6)));
}

#[test]
fn bracket_pairs_take_colours_by_depth() {
    let spans = pair_colours("f(a[1], \"(\") // (", Style::Braces);
    assert_eq!(spans.len(), 4);
    assert_eq!(spans[0].2, PAIR_COLOURS[0]);
    assert_eq!(spans[1].2, PAIR_COLOURS[1]);
    assert_eq!(spans[2].2, PAIR_COLOURS[1]);
    assert_eq!(spans[3].2, PAIR_COLOURS[0]);
}
