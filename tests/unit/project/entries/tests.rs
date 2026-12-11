use super::*;

#[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
struct Doc {
    name: String,
}

#[test]
fn entries_round_trip() {
    let mut e = Entries::new();
    e.json("doc.json", &Doc { name: "hero".into() }).png("c/0.png", 1, 1, &[255, 0, 0, 255]).bytes("raw", vec![7]);
    let all: HashMap<String, Vec<u8>> = e.into_vec().into_iter().collect();
    let l = Loaded(&all);
    assert_eq!(l.json::<Doc>("doc.json"), Some(Doc { name: "hero".into() }));
    assert_eq!(l.picture("c/0.png"), Some((1, 1, vec![255, 0, 0, 255])));
    assert_eq!(l.bytes("raw"), Some(&[7u8][..]));
    assert!(l.json::<Doc>("missing.json").is_none() && !l.has("missing.json"));
}

#[test]
fn damaged_entry_is_reported() {
    let _ = crate::project::take_damage();
    let all: HashMap<String, Vec<u8>> = [("doc.json".to_string(), b"{not json".to_vec())].into_iter().collect();
    assert!(Loaded(&all).json::<Doc>("doc.json").is_none());
    assert!(crate::project::take_damage().iter().any(|d| d == "doc.json"));
}
