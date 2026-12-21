use crate::audio::decode::decode_audio;
#[test]
fn decodes_ogg_mp3_flac() {
    for (f, rate) in [("tone.ogg", 22050.0), ("tone.flac", 22050.0), ("tone.mp3", 22050.0)] {
        let b = std::fs::read(format!("{}/tests/data/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let (pcm, r) = decode_audio(&b).unwrap_or_else(|e| panic!("{f}: {e}"));
        assert_eq!(r, rate, "{f}");
        assert!((pcm.len() as i64 - 11025).abs() < 2500, "{f} len {}", pcm.len());
        let rms = (pcm.iter().map(|x| x * x).sum::<f32>() / pcm.len() as f32).sqrt();
        assert!(rms > 0.03, "{f} rms {rms}");
    }
    assert!(decode_audio(b"not audio at all, just some text").is_err());
}
use super::*;
fn rt(insts: &[Instrument]) -> Vec<Arc<InstRt>> {
    let mut l = Library::default();
    l.runtimes(insts, &[], 44100)
}
#[test]
fn tracker_compile_timing_and_loop() {
    let insts = starter_instruments();
    let s = demo_tracker(&insts);
    let raw = raw_song(&s, &insts);
    let row = 60.0 / 140.0 / 4.0;
    assert!((raw.length - 256.0 * row).abs() < 1e-6, "{}", raw.length);
    assert!(raw.loop_.is_some() == false || raw.loop_.unwrap().0 == 0.0);
    assert!(raw.events.len() > 200);
    assert!(raw.events.iter().all(|e| e.dur.is_finite() && e.dur > 0.0));
    assert_eq!(raw.rows.len(), 256);
    let c = compile_song(&s, &insts, &rt(&insts));
    assert_eq!(c.events.len(), raw.events.len());
}
#[test]
fn tracker_effects() {
    let insts = starter_instruments();
    let mut s = new_tracker_song("fx", 4);
    let t = s.tr.as_mut().unwrap();
    t.patterns[0].ch[0][0] = Cell { n: Some(60), i: Some(0), v: Some(64), ..Default::default() };
    t.patterns[0].ch[0][1] = Cell { fx: Some('0'), fp: 0x47, ..Default::default() };
    t.patterns[0].ch[0][8] = Cell { n: Some(-1), ..Default::default() };
    t.patterns[0].ch[1][0] = Cell { n: Some(64), i: Some(0), fx: Some('S'), fp: 3, ..Default::default() };
    t.patterns[0].ch[2][0] = Cell { n: Some(67), i: Some(0), fx: Some('Q'), fp: 3, ..Default::default() };
    t.patterns[0].ch[3][16] = Cell { fx: Some('B'), fp: 0, ..Default::default() };
    let raw = raw_song(&s, &insts);
    let rd = 60.0 / 125.0 / 4.0;
    let a = raw.events.iter().find(|e| e.track == 0).unwrap();
    assert!((a.dur - 8.0 * rd).abs() < 1e-9);
    assert!(a.segs.iter().any(|g| matches!(g, Seg::Arp { steps, .. } if steps[1] == 4.0 && steps[2] == 7.0)));
    let b = raw.events.iter().find(|e| e.track == 1).unwrap();
    assert!((b.dur - 3.0 * rd / 6.0).abs() < 1e-9);
    let c = raw.events.iter().find(|e| e.track == 2).unwrap();
    assert!((c.t - 3.0 * rd / 6.0).abs() < 1e-9);
    assert!(raw.tracker_loops, "Bxx 0 must loop");
}
#[test]
fn roll_tracker_roundtrip() {
    let insts = starter_instruments();
    let s = demo_roll(&insts);
    let tr = roll_to_tracker(&s, &insts, 4);
    let mut s2 = s.clone();
    s2.mode = Mode::Tracker;
    s2.tr = Some(tr);
    let raw = raw_song(&s2, &insts);
    let orig = raw_song(&s, &insts);
    assert_eq!(raw.events.len(), orig.events.len());
    let spb = 60.0 / 120.0;
    let _ = spb;
    let back = tracker_to_roll(&s2, &insts);
    assert!(!back.tracks.is_empty());
}
#[test]
fn wav_roundtrip_decode() {
    let pcm: Vec<f32> = (0..1000).map(|i| (i as f32 * 0.1).sin() * 0.5).collect();
    let w = crate::modules::audio::tabs::music::export::encode_wav(&[pcm.clone()], 22050, None, 16);
    let (d, r) = decode_audio(&w).unwrap();
    assert_eq!(r, 22050.0);
    assert_eq!(d.len(), 1000);
    assert!(d.iter().zip(&pcm).all(|(a, b)| (a - b).abs() < 1e-3));
}
