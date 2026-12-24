use super::*;

#[test]
fn characters_have_plain_names() {
    for (c, name) in [
        ('R', "Latin capital R"),
        ('é', "Latin small e with acute"),
        ('ß', "Latin small sharp s"),
        ('7', "Number seven"),
        ('Ω', "Greek capital omega"),
        ('ж', "Cyrillic small ж"),
        ('&', "Ampersand, and"),
        ('ˇ', "Accent mark, caron"),
        ('×', "Times, multiply"),
    ] {
        assert_eq!(of(c).as_deref(), Some(name));
    }
    assert_eq!(of('\u{E000}'), None);
}

/// The sets people read as text; symbols and emoji go by their set.
#[test]
fn every_letter_number_and_ascii_sign_has_a_name() {
    let text = ["latin", "digits", "west", "central", "latin2", "viet", "greek", "cyrillic", "cyr2", "punct", "typo", "marks"];
    for set in chars::SETS.iter().filter(|s| text.contains(&s.id)) {
        let nameless: String = set.chars.chars().filter(|c| of(*c).is_none()).collect();
        assert!(nameless.is_empty(), "{}: {nameless}", set.id);
    }
}
