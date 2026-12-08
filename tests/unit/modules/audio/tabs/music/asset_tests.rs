use super::*;
#[test]
fn library_assets_render_lazily() {
    let mut m = Music::new();
    m.load_demos();
    let list = Tab::assets(&m);
    assert!(list.len() >= 2 + m.d.sfx.len());
    assert!(list.iter().any(|a| a.detail.contains("WAV + MIDI")) && list.iter().any(|a| a.detail.contains("sound effect")));
    let sfx = list.iter().find(|a| a.detail.contains("sound effect")).unwrap();
    let f = (sfx.files)();
    assert!(f[0].0.ends_with(".wav") && &f[0].1[0..4] == b"RIFF");
    let song = list.iter().find(|a| a.detail.contains("WAV + MIDI")).unwrap();
    let f = (song.files)();
    assert_eq!(f.len(), 2);
    assert!(f[0].0.ends_with(".wav") && f[0].1.len() > 100_000);
    assert_eq!(&f[1].1[0..4], b"MThd");
}
#[test]
fn song_file_export_is_web_shaped_and_reimports() {
    let mut m = Music::new();
    m.load_demos();
    let s = m.d.songs[0].clone();
    let bytes = m.song_file_bytes(&s);
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["kilnMusic"], 1);
    assert!(v["song"]["tr"]["patterns"][0]["ch"][0].is_object());
    let n = m.d.songs.len();
    m.import_song_file(&bytes);
    assert_eq!(m.d.songs.len(), n + 1);
    assert_eq!(m.d.songs[n].tr, s.tr);
}
