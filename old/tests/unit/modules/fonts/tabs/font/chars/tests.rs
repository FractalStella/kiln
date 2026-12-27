use super::*;
#[test]
fn accent_tables_line_up() {
    for (_, _, bases, made) in ACCENTS {
        assert_eq!(bases.chars().count(), made.chars().count(), "{bases} / {made}");
    }
    assert_eq!(decompose('é'), Some(('e', '´', Place::Above)));
    assert_eq!(decompose('Ç'), Some(('C', '¸', Place::Below)));
    assert_eq!(decompose('ď'), Some(('d', 'ˇ', Place::Right)));
    assert_eq!(decompose('Ď'), Some(('D', 'ˇ', Place::Above)));
    assert_eq!(decompose('x'), None);
}
#[test]
fn sets_have_no_duplicates() {
    for s in SETS {
        let mut v: Vec<char> = s.chars.chars().collect();
        let n = v.len();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), n, "{}", s.id);
        assert!(!v.iter().any(|c| matches!(*c, '\u{fe0f}' | '\u{200d}')), "{}", s.id);
    }
    let mut ids: Vec<&str> = SETS.iter().map(|s| s.id).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
}
