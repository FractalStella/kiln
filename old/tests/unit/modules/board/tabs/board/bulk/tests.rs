use super::*;

#[test]
fn a_value_shows_only_when_every_card_has_it() {
    let card = |priority, who: &str| Card { priority, who: who.into(), ..Card::default() };
    let (a, b) = (card(2, "Ash"), card(2, "Kit"));
    let cards = [&a, &b];
    assert_eq!(same(&cards, |c| c.priority), Some(2));
    assert_eq!(same(&cards, |c| c.who.clone()), None);
    assert_eq!(same(&[], |c| c.priority), None);
}
