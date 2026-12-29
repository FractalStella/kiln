use super::*;

#[test]
fn a_search_keeps_the_headings_of_what_it_finds() {
    let entry = |name: &str, from| Entry { id: name.into(), name: name.into(), from };
    let all = || {
        vec![
            entry("My hand", Source::Made),
            entry("Inter", Source::Kiln),
            entry("Inter Medium", Source::Kiln),
            entry("Arial", Source::Computer),
        ]
    };
    assert_eq!(found(all(), "").iter().filter(|r| r.is_err()).count(), 3);
    let some = found(all(), "med INTER");
    assert_eq!(some.len(), 2);
    assert_eq!(some[1].as_ref().map(|e| e.name.as_str()), Ok("Inter Medium"));
    assert!(found(all(), "zzz").is_empty());
}
