use super::*;
fn doc() -> Doc {
    let mut d = Doc::default();
    d.media = vec![Media { path: "a.mp4".into(), dur: 4.0, video: true, audio: true, ..Media::default() }];
    d.clips = vec![Clip { media: 0, len: 4.0, ..Clip::default() }];
    d
}
#[test]
fn forge_gets_theora_for_godot_and_h264_for_unity() {
    let d = doc();
    let (a, _) = encode_args(&d, "out.ogv", "/tmp/m", "ogv").unwrap();
    assert!(
        a.iter().any(|x| x == "libtheora")
            && a.iter().any(|x| x == "libvorbis")
            && !a.iter().any(|x| x == "libx264" || x == "aac" || x == "+faststart"),
        "{a:?}"
    );
    assert_eq!(a.last().unwrap(), "out.ogv");
    let (b, _) = encode_args(&d, "out.mp4", "/tmp/m", "mp4").unwrap();
    assert!(b.iter().any(|x| x == "libx264"));
    assert_eq!((extension(false), extension(true)), ("ogv", "mp4"));
}
#[test]
fn an_empty_timeline_makes_no_game_file_and_edits_change_the_fingerprint() {
    assert!(files(&Doc::default(), "x").is_empty());
    let a = doc();
    let mut b = a.clone();
    b.clips[0].len = 2.0;
    assert_ne!(fingerprint(&a, "ogv"), fingerprint(&b, "ogv"));
    assert_ne!(fingerprint(&a, "ogv"), fingerprint(&a, "mp4"));
}
