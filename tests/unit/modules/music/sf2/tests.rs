use super::*;
#[test]
fn parses_built_font() {
    let sf = Sf2::parse(&testing::sine_font()).expect("parse");
    assert_eq!(sf.presets.len(), 2);
    assert_eq!(sf.presets[0].name, "Sine Pad");
    assert_eq!(sf.presets[0].preset, 5);
    assert_eq!(sf.n_samples, 3);
    let z = sf.preset_zones(0);
    assert_eq!(z.len(), 1);
    assert!(z[0].looping);
    assert_eq!(z[0].root, 69);
    assert!((z[0].env.attack - 0.01).abs() < 0.001);
    assert!((z[0].env.release - 0.2).abs() < 0.01);
    let z = sf.preset_zones(1);
    assert_eq!(z.len(), 2);
    assert_eq!(z[0].key_range, (0, 59));
    assert_eq!(z[1].key_range, (60, 127));
    assert!(!z[1].looping);
    assert_eq!(z[0].end - z[0].start, 441);
}
#[test]
fn rejects_garbage() {
    assert!(Sf2::parse(b"hello world, definitely not riff").is_err());
    assert!(Sf2::parse(&[]).is_err());
}
