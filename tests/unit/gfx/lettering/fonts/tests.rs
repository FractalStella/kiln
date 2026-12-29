use super::*;

#[test]
fn kilns_own_fonts_are_ready_at_once() {
    assert!(get(DEFAULT, false, false).is_some());
    assert_eq!(from_old(4).as_deref(), Some("kiln/JetBrains Mono"));
    assert!(list().iter().any(|e| e.id == DEFAULT && e.from == Source::Kiln));
}

#[test]
fn a_font_that_is_not_here_says_so() {
    assert!(matches!(state("pc/No such font"), State::Missing));
}
