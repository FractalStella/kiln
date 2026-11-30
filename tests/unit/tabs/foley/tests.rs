use super::*;
#[test]
fn trimming_fades_and_search() {
    let pcm = Pcm { data: vec![0.5; 1000], rate: 1000.0 };
    let mut f = Foley::fresh();
    f.add("Footstep gravel 01", "wav", sfx::bank::wav(&pcm)).unwrap();
    assert_eq!(f.doc.sounds[0].cat, 0);
    let mut s = f.doc.sounds[0].clone();
    s.trim = [0.1, 0.2];
    s.fade = [0.1, 0.0];
    let p = processed(&s, &f.clips[&s.id].pcm);
    assert_eq!(p.data.len(), 700);
    assert!(p.data[0].abs() < 0.01 && (p.data[600] - 0.5).abs() < 0.02);
    s.normalise = true;
    let n = processed(&s, &f.clips[&s.id].pcm);
    assert!((n.data[600] - 0.98).abs() < 0.02);
    f.doc.sounds[0].tags = vec!["gravel".into()];
    f.find = "grav".into();
    assert_eq!(f.shown().len(), 1);
    f.find = "door".into();
    assert!(f.shown().is_empty());
}
