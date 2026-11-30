use super::*;
#[test]
fn table_ids_unique_and_sections_known() {
    let mut ids: Vec<&str> = TABLE.iter().map(|s| s.id).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
    for s in TABLE {
        assert!(SECTIONS.contains(&s.sec), "{}", s.id);
        assert!(s.apps & ALL != 0);
    }
    let v = Vals::default();
    assert_eq!(v.num("size"), 24.0);
    assert!(v.on("taper_size"));
    assert_eq!(v.dynm("size_dyn").src, PRESS);
}
