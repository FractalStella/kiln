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
    assert!(counts(&Show::default(), &Bd::default(), &Card::default(), false, (0, 0)).is_empty());
}

#[test]
fn estimates_and_types_show_only_when_asked_for() {
    let numbers = |s: &Show| counts(s, &Bd::default(), &full(), false, (4, 1)).into_iter().map(|c| c.number).collect::<Vec<_>>();
    let mut show = Show::default();
    assert!(!show.kind);
    assert_eq!(numbers(&show), ["1/2", "1/4", "1", "2"]);
    show.points = true;
    assert_eq!(numbers(&show)[0], "3 points");
    show.talk = false;
    show.checks = false;
    assert_eq!(numbers(&show), ["3 points"]);
}

#[test]
fn an_open_card_says_what_it_blocks() {
    let mut board = Board::fresh();
    let other = board.new_card(0, 0, "Crane", 0, None);
    let bd = &board.doc.boards[0];
    let c = Card { blocks: vec![other], ..Card::default() };
    let show = Show::default();
    let open = counts(&show, bd, &c, false, (0, 0));
    assert_eq!((open[0].icon, open[0].number.as_str()), ("lock", "1"));
    assert!(open[0].tip.contains("Crane"), "{}", open[0].tip);
    assert!(counts(&show, bd, &c, true, (0, 0)).is_empty(), "a finished card blocks nothing");
    assert!(counts(&Show { blocks: false, ..show }, bd, &c, false, (0, 0)).is_empty());
}

#[test]
fn only_finished_counts_are_marked_done() {
    let done = |kids| counts(&Show::default(), &Bd::default(), &full(), false, kids).iter().map(|c| c.done).collect::<Vec<_>>();
    assert_eq!(done((2, 2)), [false, true, false, false]);
    assert_eq!(done((2, 1)), [false; 4]);
}

#[test]
fn a_menu_is_about_one_card_or_all_picked_ones() {
    assert_eq!(alone(true, &[1, 2], 2), None);
    assert_eq!(alone(true, &[1, 2], 3), Some(3));
    assert_eq!(alone(true, &[1], 1), Some(1));
    assert_eq!(alone(false, &[1, 2], 2), Some(2), "a card of the other board");
}

#[test]
fn counts_fill_each_line_before_the_next() {
    assert_eq!(lines(&[40.0, 40.0, 40.0], 90.0), [0..2, 2..3]);
    assert_eq!(lines(&[200.0, 10.0], 90.0), [0..1, 1..2], "one too wide for any line still gets one");
    assert!(lines(&[], 90.0).is_empty());
}

#[test]
fn a_card_without_a_title_still_has_a_name() {
    assert_eq!(Card::default().name(), "Untitled");
    assert_eq!(Card { title: "Hero".into(), ..Card::default() }.name(), "Hero");
}
