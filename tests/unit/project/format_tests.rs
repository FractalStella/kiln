use super::*;

#[test]
fn save_doc_and_load_doc_round_trip_outside_a_project() {
    let d = std::env::temp_dir().join(format!("kiln-fmt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("a.kiln");
    save_doc(&p, &[("doc.json".into(), b"{}".to_vec())]).unwrap();
    assert!(matches!(pack::peek(&p).unwrap(), pack::Ident::Binary { ref kind, .. } if kind == pack::AUTOSAVE_KIND));
    assert_eq!(load_doc(&p).unwrap()["doc.json"], b"{}".to_vec());
    let _ = std::fs::remove_dir_all(&d);
}
