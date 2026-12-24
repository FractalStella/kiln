use super::*;

fn found(query: &str) -> String {
    let set =
        [("Letters A-Z a-z", "AERSaer"), ("Western European", "Éé"), ("Punctuation", ",+@"), ("Greek", "ηΩ"), ("Hearts and feelings", "❤")];
    set.iter().flat_map(|(set, chars)| chars.chars().filter(|c| finds(query, *c, &c.to_string(), set))).collect()
}

#[test]
fn a_letter_finds_itself_in_both_cases() {
    assert_eq!(found("r"), "Rr");
    assert_eq!(found(" É "), "Éé");
    assert_eq!(found("+"), "+");
    assert_eq!(found(""), "AERSaerÉé,+@ηΩ❤");
}

#[test]
fn a_name_finds_it_by_the_start_of_its_words() {
    assert_eq!(found("comma"), ",");
    assert_eq!(found("acu"), "Éé");
    assert_eq!(found("small e"), "eé");
    assert_eq!(found("capital a"), "A");
    assert_eq!(found("omega"), "Ω");
    // Emoji have no names of their own: their set finds them.
    assert_eq!(found("hearts"), "❤");
    assert_eq!(found("nothing like it"), "");
    // No words in it at all.
    assert_eq!(found("->"), "");
}

#[test]
fn a_code_finds_it_with_or_without_its_prefix() {
    for query in ["U+0052", "u+52", "0x52", "0052"] {
        assert_eq!(found(query), "R", "{query}");
    }
    assert_eq!(found("U+004"), "AE@");
    // Two hex digits alone are not taken for a code.
    assert_eq!(found("52"), "");
}

#[test]
fn a_ligature_is_found_by_its_letters() {
    assert!(finds("f", '\u{FB01}', "fi", "Ligatures"));
    assert!(finds("fi", '\u{FB01}', "fi", "Ligatures"));
    assert!(!finds("fl", '\u{FB01}', "fi", "Ligatures"));
}
