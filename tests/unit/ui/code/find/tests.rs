use super::*;

fn q(text: &str, with: &str) -> Query {
    Query { text: text.into(), with: with.into(), ..Query::default() }
}

#[test]
fn places_count_letters_not_bytes() {
    assert_eq!(find_all("éa é a", &q("a", "")), [(1, 2), (5, 6)]);
    // The same search on another text is not answered from the last one.
    assert_eq!(find_all("a", &q("a", "")), [(0, 1)]);
}

#[test]
fn a_whole_word_holds_for_every_choice_of_a_pattern() {
    let q = Query { regex: true, word: true, case: true, ..q("foo|bar", "x") };
    assert_eq!(find_all("foo food rebar bar", &q), [(0, 3), (15, 18)]);
    assert_eq!(replace_all("foo food rebar bar", &q), ("x food rebar x".to_string(), 2));
}

#[test]
fn a_pattern_that_can_match_nothing_replaces_only_what_it_found() {
    let q = Query { regex: true, case: true, ..q("(x*)", "<$1>") };
    assert_eq!(replace_all("axxb", &q), ("a<xx>b".to_string(), 1));
    assert_eq!(replace_all("a$b", &Query { regex: false, ..self::q("b", "$1") }), ("a$$1".to_string(), 1));
}
