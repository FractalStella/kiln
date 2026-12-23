use super::*;

fn full() -> Card {
    Card {
        points: 3,
        checks: vec![(true, "a".into()), (false, "b".into())],
        files: vec!["x.png".into()],
        comments: vec![Comment::default(), Comment::default()],
        ..Card::default()
    }
}

#[test]
fn a_plain_card_counts_nothing() {
    assert!(counts(&Show::default(), &Card::default(), (0, 0)).is_empty());
}

#[test]
fn estimates_and_types_show_only_when_asked_for() {
    let numbers = |s: &Show| counts(s, &full(), (4, 1)).into_iter().map(|c| c.number).collect::<Vec<_>>();
    let mut show = Show::default();
    assert!(!show.kind);
    assert_eq!(numbers(&show), ["1/2", "1/4", "1", "2"]);
    show.points = true;
    assert_eq!(numbers(&show)[0], "3 points");
    show.talk = false;
    show.checks = false;
    assert_eq!(numbers(&show), ["3 points"]);
}
