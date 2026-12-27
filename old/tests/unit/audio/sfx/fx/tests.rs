use super::*;
fn tone(f: f32, secs: f32, amp: f32, sr: f32) -> Vec<f32> {
    (0..(secs * sr) as usize).map(|i| (2.0 * PI * f * i as f32 / sr).sin() * amp).collect()
}
#[test]
fn loudness_and_norm() {
    let sr = 48000.0;
    let mut d = tone(1000.0, 3.0, 0.1, sr);
    let l0 = lufs(&d, sr);
    assert!((l0 - (-23.0)).abs() < 1.0, "{l0}");
    apply(&mut d, sr, &Fx::with(FxKind::NormLoud, &[-16.0, -1.0]));
    assert!((lufs(&d, sr) + 16.0).abs() < 0.6);
    assert!(peak(&d) <= db2a(-1.0) + 1e-4);
    let mut e = tone(200.0, 1.0, 0.3, sr);
    apply(&mut e, sr, &Fx::new(FxKind::NormPeak));
    assert!((peak(&e) - db2a(-1.0)).abs() < 1e-3);
}
#[test]
fn denoise_and_trim() {
    let sr = 48000.0;
    let mut seed = 1u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.0 - 0.5
    };
    let room: Vec<f32> = (0..24000).map(|_| noise() * 0.02).collect();
    let prof = noise_profile(&room);
    let mut d: Vec<f32> = room.clone();
    d.extend(tone(440.0, 0.5, 0.5, sr).into_iter().map(|x| x + noise() * 0.02));
    d.extend(room.iter().copied());
    let before = stats(&d[..20000], sr).rms_db;
    let mut f = Fx::new(FxKind::Denoise);
    f.profile = prof;
    let mut o = d.clone();
    apply(&mut o, sr, &f);
    assert_eq!(o.len(), d.len());
    let after = stats(&o[..20000], sr).rms_db;
    assert!(after < before - 10.0, "{before} -> {after}");
    let (ti, to) = (stats(&d[30000..44000], sr).rms_db, stats(&o[30000..44000], sr).rms_db);
    assert!((ti - to).abs() < 1.0, "voice {ti} -> {to}");
    let mut t = d.clone();
    apply(&mut t, sr, &Fx::with(FxKind::Trim, &[-30.0, 0.0]));
    assert!((t.len() as f32 / sr - 0.5).abs() < 0.03, "{}", t.len());
}
#[test]
fn limiter_holds_ceiling() {
    let mut d = tone(100.0, 0.5, 1.0, 44100.0);
    limit(&mut d, 44100.0, -6.0, 50.0);
    assert!(peak(&d) <= db2a(-6.0) + 1e-5);
}
