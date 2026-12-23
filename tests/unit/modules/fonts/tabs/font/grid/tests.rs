use super::*;

fn sections() -> Vec<(String, Vec<char>)> {
    vec![("Capitals".into(), vec!['A', 'B']), ("Numbers".into(), vec!['1'])]
}

fn letters(show: Show) -> String {
    shown_sections(&sections(), &show, |c| c == 'A' || c == '1').iter().flat_map(|s| s.1.iter()).collect()
}

#[test]
fn the_grid_follows_what_the_sets_panel_picks() {
    assert_eq!(letters(Show::All), "AB1");
    assert_eq!(letters(Show::Set("Numbers".into())), "1");
    assert_eq!(letters(Show::Missing), "B");
    // A set that is no longer ticked shows everything rather than nothing.
    assert_eq!(letters(Show::Set("Greek".into())), "AB1");
}
