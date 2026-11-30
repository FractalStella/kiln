use super::*;
#[test]
fn library_roundtrip_and_clean() {
    let mut poses = BTreeMap::new();
    poses.insert("wave".to_string(), vec![[1.0, 2.0, 3.0]; 17]);
    let mut clips = BTreeMap::new();
    clips.insert("c".to_string(), vec![(0.5, vec![[0.0; 3]; 17]), (0.0, vec![[1.0; 3]; 17])]);
    save_all(&poses, &clips).unwrap();
    let (p, c) = load_all();
    assert_eq!(p["wave"][3], [1.0, 2.0, 3.0]);
    assert_eq!(c["c"].len(), 2);
    let k = clean(&vec![(1.0, vec![]), (0.0, vec![]), (1.00001, vec![])]);
    assert_eq!(k.len(), 2);
    assert!(k[0].0 < k[1].0);
}
