use super::*;
fn found(line: &str, d: &Dictionary) -> Vec<(String, String)> {
    let c: Vec<char> = line.chars().collect();
    check_line(Pid::top(0), line, d, true)
        .iter()
        .map(|i| (c[i.from..i.to].iter().collect(), i.fixes.first().cloned().unwrap_or_default()))
        .collect()
}
#[test]
fn common_slips_are_found_with_a_fix() {
    let none = Dictionary::default();
    for (line, bad, fix) in [
        ("We saw the the ferry.", "the the", "the"),
        ("It was a apple.", "a", "an"),
        ("An dog ran.", "An", "A"),
        ("You could of said.", "could of", "could have"),
        ("Better then ever.", "Better then", "Better than"),
        ("Two  spaces.", "  ", " "),
        ("A gap , here.", " ,", ","),
        ("One,two.", ",", ", "),
        ("Done. the end.", "the", "The"),
        ("Then i left.", "i", "I"),
        ("I like it alot.", "alot", "a lot"),
    ] {
        assert!(found(line, &none).contains(&(bad.to_string(), fix.to_string())), "{line}: {:?}", found(line, &none));
    }
    for fine in [
        "A user waited an hour for a unicorn.",
        "He had had enough.",
        "See e.g. the map.",
        "Visit www.example.com or mail a@b.co today.",
        "An unimportant detail.",
        "Wait... what now?",
    ] {
        assert!(found(fine, &none).is_empty(), "{fine}: {:?}", found(fine, &none));
    }
}
#[test]
fn hunspell_affixes_are_expanded_and_misspellings_get_suggestions() {
    let aff = "SFX S Y 3\nSFX S y ies [^aeiou]y\nSFX S 0 s [aeiou]y\nSFX S 0 s [^y]\nSFX D Y 1\nSFX D 0 ed .\nPFX U Y 1\nPFX U 0 un .\n";
    let d = Dictionary::from_hunspell("5\nferry/S\nboat/SDU\nday/S\nLondon\nthe\n", aff);
    for good in ["ferries", "boats", "days", "unboat", "unboated", "Boat", "the", "The", "London", "London's", "NASA"] {
        assert!(d.knows(good), "{good}");
    }
    for bad in ["ferrys", "daies", "london", "bota"] {
        assert!(!d.knows(bad), "{bad}");
    }
    assert_eq!(d.suggest("bota").first().map(String::as_str), Some("boat"));
    assert_eq!(d.suggest("Bota").first().map(String::as_str), Some("Boat"));
    assert!(d.suggest("theboat").contains(&"the boat".to_string()));
    let issues = found("The boat saw ferrys.", &d);
    assert!(issues.iter().any(|i| i.0 == "ferrys"), "{issues:?}");
    let mut d = d;
    d.learn("saw");
    d.learn("ferrys");
    assert!(found("The boat saw ferrys.", &d).is_empty());
}
