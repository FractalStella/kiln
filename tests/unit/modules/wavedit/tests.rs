use super::*;
fn ramp() -> WaveEdit {
    let mut w = WaveEdit::default();
    w.load("a", Pcm { data: (0..100).map(|i| i as f32 / 200.0).collect(), rate: 8000.0 });
    w
}
#[test]
fn audacity_style_edits_and_undo() {
    let mut w = ramp();
    w.from = 10;
    w.to = 20;
    w.run("copy");
    w.run("cut");
    assert_eq!((w.audio.len(), w.clip.len(), w.from, w.to), (90, 10, 10, 10));
    w.from = 90;
    w.to = 90;
    w.run("paste");
    assert_eq!((w.audio.len(), w.audio[90], w.from, w.to), (100, 0.05, 90, 100));
    w.run("duplicate");
    assert_eq!(w.audio.len(), 110);
    w.run("trim");
    assert_eq!(w.audio.len(), 10);
    w.run("silence");
    assert_eq!(ops::peak(&w.audio), 0.0);
    for _ in 0..3 {
        w.run("undo");
    }
    assert_eq!(w.audio.len(), 100);
    w.run("redo");
    assert_eq!(w.audio.len(), 110);
    w.run("all");
    w.run("delete");
    assert!(w.audio.is_empty());
    w.run("undo");
    assert_eq!(w.audio.len(), 110);
}
#[test]
fn effects_work_on_the_selection_or_everything() {
    let mut w = ramp();
    w.from = 0;
    w.to = 0;
    w.effect(Fx::Normalise, 0.0);
    assert!((ops::peak(&w.audio) - 1.0).abs() < 1e-4);
    w.effect(Fx::Amplify, -6.0206);
    assert!((ops::peak(&w.audio) - 0.5).abs() < 1e-3);
    w.from = 0;
    w.to = 50;
    let last = w.audio[99];
    w.effect(Fx::Reverse, 0.0);
    assert!(w.audio[0] > w.audio[49] && w.audio[99] == last);
    w.effect(Fx::FadeIn, 0.0);
    assert_eq!(w.audio[0], 0.0);
    w.from = 0;
    w.to = 0;
    w.effect(Fx::Speed, 2.0);
    assert_eq!(w.audio.len(), 50);
    let mut noisy: Vec<f32> = (0..8000).map(|i| if i < 4000 { 0.001 } else { 0.5 }).collect();
    ops::gate(&mut noisy, 8000, -30.0);
    assert!(noisy[2000].abs() < 1e-4 && (noisy[7000] - 0.5).abs() < 1e-3);
    assert_eq!(ops::quiet_edges(&[0.0, 0.0, 0.5, 0.2, 0.0], -40.0), (2, 4));
}
#[test]
fn saved_audio_comes_back() {
    let w = ramp();
    let bytes = sfx::bank::wav_f32(&Pcm { data: (*w.audio).clone(), rate: w.rate as f32 });
    let back = sfx::bank::decode(&bytes).unwrap();
    assert_eq!(back.data.len(), 100);
    assert!((back.data[99] - w.audio[99]).abs() < 1e-4);
}

#[test]
fn tracks_keep_their_order_their_sound_and_their_own_undo() {
    let mut w = WaveEdit::default();
    w.load("one", Pcm { data: vec![0.1; 100], rate: 8000.0 });
    assert!(w.add_track(Strip { name: "two".into(), ..Default::default() }, vec![0.2; 50]));
    assert!(w.add_track(Strip { name: "three".into(), ..Default::default() }, vec![0.3; 10]));
    let names = |w: &WaveEdit| w.all_strips().iter().map(|s| s.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&w), ["Track 1", "two", "three"]);
    w.switch_to(0);
    assert_eq!((w.audio.len(), w.longest(), w.undo.len()), (100, 100, 1));
    w.switch_to(1);
    assert_eq!((w.audio.len(), w.undo.len()), (50, 0));
    w.change("cut", |d, _, _| d.truncate(20));
    w.switch_to(2);
    w.switch_to(1);
    w.history(true);
    assert_eq!(w.audio.len(), 50);
    w.remove_track();
    assert_eq!(names(&w), ["Track 1", "three"]);
    assert_eq!(w.audio.len(), 10);
}

#[test]
fn a_stereo_sound_becomes_two_panned_tracks_and_exports_both_sides() {
    let mut w = WaveEdit::default();
    w.open_two("amb", vec![0.5; 8], vec![-0.5; 8], 8000.0);
    assert_eq!((w.count(), w.at, w.strip.pan), (2, 0, -1.0));
    let (sides, _) = crate::tabs::music::compile::decode_channels(&w.wav_bytes(0, w.longest())).unwrap();
    assert!(sides.len() == 2 && sides[0][0] > 0.4 && sides[1][0] < -0.4);
}
