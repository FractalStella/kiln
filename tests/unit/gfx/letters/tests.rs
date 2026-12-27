use super::*;
use eframe::egui::epaint::text::FontInsert;

fn petch() -> FontData {
    FontData::from_static(include_bytes!("../../../../assets/fonts/ChakraPetch-Regular.ttf"))
}

fn dots(l: &Letters, text: &str) -> usize {
    let mut n = 0;
    l.draw(text, (0.0, 40.0), 32.0, |_, _, v| n += usize::from(v > 0.5));
    n
}

#[test]
fn a_letter_the_first_font_lacks_comes_from_another() {
    assert!(!Face::new(petch()).unwrap().has('\u{1f600}'), "choose another sign for this test");
    let l = Letters::with(petch()).unwrap();
    assert!(l.has('\u{1f600}'));
    assert!(dots(&l, "\u{1f600}") > 50);
}

#[test]
fn a_letter_kiln_lacks_is_asked_of_the_computer_once() {
    let asked = Arc::new(Mutex::new(String::new()));
    let log = asked.clone();
    let emoji = crate::theme::fonts(true).font_data["NotoEmoji-Regular"].clone();
    let others = Others::new(move |r: &FallbackRequest<'_>| {
        log.lock().unwrap().push_str(r.cluster);
        r.cluster.starts_with('\u{1f600}').then(|| FontInsert { name: "other".into(), data: (*emoji).clone(), families: vec![] })
    });
    let l = Letters { faces: vec![Face::new(petch()).unwrap()], others: Arc::new(others) };
    assert!(l.has('\u{1f600}') && !l.has('\u{65e5}'));
    assert!(dots(&l, "a\u{1f600}") > dots(&l, "a") + 50);
    assert!(dots(&l, "\u{65e5}") > 0, "the box of a letter no font has");
    assert_eq!(*asked.lock().unwrap(), "\u{1f600}\u{65e5}");
}

#[test]
fn right_to_left_words_stand_in_their_order() {
    let parts = |t: &str| directions(t).into_iter().map(|(p, rtl)| (t[p].to_string(), rtl)).collect::<Vec<_>>();
    assert_eq!(parts("ab"), [("ab".to_string(), false)]);
    assert_eq!(parts("ab \u{5d0}\u{5d1} cd"), [("ab ".into(), false), ("\u{5d0}\u{5d1}".into(), true), (" cd".into(), false)]);
    assert_eq!(parts("\u{5d0}\u{5d1} cd"), [("cd".into(), false), ("\u{5d0}\u{5d1} ".into(), true)]);
    assert!(parts("").is_empty());
}

#[test]
fn parts_drawn_one_by_one_stand_in_the_order_of_the_line() {
    assert_eq!(in_order(&["ab ", "cd"]), [(0, "ab "), (1, "cd")]);
    assert_eq!(in_order(&["\u{5d0} ", "\u{5d1}"]), [(1, "\u{5d1}"), (0, "\u{5d0} ")]);
    assert_eq!(in_order(&["ab ", "\u{5d0} ", "\u{5d1}", " cd"]), [(0, "ab "), (2, "\u{5d1}"), (1, "\u{5d0} "), (3, " cd")]);
    assert_eq!(in_order(&["\u{5d0} 12"]), [(0, "12"), (0, "\u{5d0} ")]);
}

#[test]
fn arabic_letters_join_and_japanese_is_drawn() {
    let l = Letters::screen();
    let drawn = |c| l.has(c) || cfg!(windows) && panic!("Windows comes with a font for {c}");
    if drawn('\u{628}') {
        let (one, three) = (l.width("\u{628}", 32.0), l.width("\u{628}\u{628}\u{628}", 32.0));
        assert!((three - one * 3.0).abs() > 0.5, "the letters stand apart: {one} and {three}");
    }
    if drawn('\u{65e5}') {
        assert!(dots(&l, "\u{65e5}\u{672c}") > 100);
    }
}

#[test]
fn sizes_are_the_em_and_a_line_can_be_asked_for() {
    let l = Letters::screen();
    let em = l.em_for_line(40.0);
    assert!((l.line(em) - 40.0).abs() < 0.01);
    assert!(em < 40.0);
    assert!((l.width("ab", 20.0) * 2.0 - l.width("ab", 40.0)).abs() < 0.01);
}
