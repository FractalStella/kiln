use super::*;

fn sections() -> Vec<(String, Vec<char>)> {
    vec![("Capitals".into(), vec!['A', 'B']), ("Numbers".into(), vec!['1'])]
}

fn letters(show: Show) -> String {
    let mark = |c: char| (c == 'A').then_some(marks::Mark::Checked);
    shown_sections(&sections(), &show, |_, c| show.keeps(c == 'A' || c == '1', mark(c))).iter().flat_map(|s| s.1.iter()).collect()
}

#[test]
fn the_grid_follows_what_the_sets_panel_picks() {
    assert_eq!(letters(Show::All), "AB1");
    assert_eq!(letters(Show::Set("Numbers".into())), "1");
    assert_eq!(letters(Show::Missing), "B");
    assert_eq!(letters(Show::Marked(marks::Mark::Checked)), "A");
    assert_eq!(letters(Show::Marked(marks::Mark::Redraw)), "");
    // A set that is no longer ticked shows everything rather than nothing.
    assert_eq!(letters(Show::Set("Greek".into())), "AB1");
}

#[test]
fn a_search_keeps_the_sections_it_finds_something_in() {
    let found = shown_sections(&sections(), &Show::All, |set, c| find::finds("numbers", c, &c.to_string(), set));
    assert_eq!(found, vec![("Numbers".to_string(), vec!['1'])]);
}
