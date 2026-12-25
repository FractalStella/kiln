use super::*;

fn dots(l: &Letters, text: &str) -> usize {
    let mut n = 0;
    l.draw(text, (0.0, 40.0), 32.0, |_, _, v| n += usize::from(v > 0.5));
    n
}

#[test]
fn a_letter_the_first_font_lacks_comes_from_another() {
    let own = FontArc::try_from_slice(include_bytes!("../../../../assets/fonts/ChakraPetch-Regular.ttf")).unwrap();
    assert_eq!(own.glyph_id('\u{1f600}').0, 0, "choose another sign for this test");
    let l = Letters::with(own);
    assert!(l.has('\u{1f600}'));
    assert!(dots(&l, "\u{1f600}") > 50);
}

#[test]
fn sizes_are_the_em_and_a_line_can_be_asked_for() {
    let l = Letters::screen();
    let em = l.em_for_line(40.0);
    assert!((l.line(em) - 40.0).abs() < 0.01);
    assert!(em < 40.0);
    assert!((l.width("ab", 20.0) * 2.0 - l.width("ab", 40.0)).abs() < 0.01);
}
