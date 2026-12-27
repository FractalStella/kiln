use super::*;
#[test]
fn json_roundtrip() {
    let insts = starter_instruments();
    let d = MusicData { songs: vec![demo_tracker(&insts), demo_roll(&insts)], instruments: insts, sfx: starter_sfx(), assets: vec![] };
    let j = serde_json::to_vec(&d).unwrap();
    let back: MusicData = serde_json::from_slice(&j).unwrap();
    assert_eq!(d, back);
}
#[test]
fn names() {
    assert_eq!(note_name(60), "C-4");
    assert_eq!(note_name(69), "A-4");
    assert_eq!(note_name(61), "C#4");
    assert_eq!(note_name(-1), "===");
    assert!((mtof(69.0) - 440.0).abs() < 1e-3);
}
