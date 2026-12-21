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

#[test]
fn a_clip_blends_between_keys_and_travels_with_the_character() {
    let keys: Keys = vec![(0.0, vec![[0.0, 0.0, 0.0]]), (2.0, vec![[90.0, 0.0, 0.0]])];
    let half = pose_at(&keys, 1.0).unwrap();
    assert!((half[0][0] - 45.0).abs() < 0.01 && half[0][1].abs() < 0.01, "{half:?}");
    assert_eq!(pose_at(&keys, 9.0).unwrap(), keys[1].1);
    assert!(pose_at(&Keys::new(), 0.0).is_none());
    let mut mine = ClipState::default();
    mine.clips.insert("wave".into(), keys.clone());
    mine.poses.insert("sit".into(), keys[1].1.clone());
    let file = with_character(serde_json::json!({"kiln": "pose/character", "format": 1}), Some(&mine));
    let mut other = ClipState::default();
    assert_eq!(take_from_character(&file, &mut other), 2);
    assert_eq!((other.clips["wave"].len(), other.poses.len()), (2, 1));
}

#[test]
fn baked_samples_cover_the_clip_at_the_frame_rate() {
    let keys: Keys = vec![(0.0, vec![[0.0, 0.0, 0.0]]), (1.0, vec![[90.0, 0.0, 0.0]])];
    let baked = sample(&keys, 10, false);
    assert_eq!(baked.len(), 11);
    assert!((baked[5].1[0][0] - 45.0).abs() < 0.5);
    let smooth = sample(&keys, 10, true);
    assert!(smooth[2].1[0][0] < baked[2].1[0][0]);
    assert!((smooth[5].1[0][0] - 45.0).abs() < 0.5);
}
