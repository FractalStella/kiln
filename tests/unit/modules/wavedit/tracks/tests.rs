use super::*;

#[test]
fn tracks_mix_with_their_volume_pan_and_mute() {
    let a = Strip { pan: -1.0, ..Default::default() };
    let b = Strip { pan: 1.0, gain_db: -6.0206, ..Default::default() };
    let c = Strip { mute: true, ..Default::default() };
    let (one, two, three) = (vec![0.5f32; 4], vec![0.8f32; 2], vec![1.0f32; 4]);
    let (left, right) = mix(&[(&a, &one), (&b, &two), (&c, &three)], 0, 4);
    assert_eq!(left, vec![0.5; 4]);
    assert!((right[0] - 0.4).abs() < 0.001 && right[3] == 0.0, "{right:?}");
    assert!(is_stereo([&a, &c]) && !is_stereo([&Strip::default(), &c]));
}

#[test]
fn a_stereo_wav_reads_back_with_both_sides() {
    let bytes = wav_two(&[0.5, -0.5], &[0.25, 0.0], 44_100);
    let (sides, rate) = crate::tabs::music::compile::decode_channels(&bytes).unwrap();
    assert_eq!((sides.len(), rate), (2, 44_100.0));
    assert!((sides[0][1] + 0.5).abs() < 0.001 && (sides[1][0] - 0.25).abs() < 0.001);
    let (mono, _) = crate::tabs::music::compile::decode_audio(&bytes).unwrap();
    assert!((mono[0] - 0.375).abs() < 0.001);
}
