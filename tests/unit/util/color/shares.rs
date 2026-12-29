use super::*;

/// White paper with a red and a small blue shape: three colours, by how much of the picture they cover.
#[test]
fn main_colours_come_with_their_share() {
    let mut px = vec![];
    for i in 0..100 * 100 {
        px.extend(match i % 100 {
            // Paper is never quite one white.
            0..70 => [250 + (i % 5) as u8, 252, 250, 255],
            70..95 => [200, 30, 30, 255],
            _ => [30, 40, 200, 255],
        });
    }
    let got = main_colours_by_share(&px, 6);
    let shares: Vec<i32> = got.iter().map(|(_, s)| (s * 100.0).round() as i32).collect();
    assert_eq!(shares, [70, 25, 5], "{got:?}");
    assert!(apart(got[1].0, [200, 30, 30]) < 0.02 && apart(got[2].0, [30, 40, 200]) < 0.02);
    assert_eq!(main_colours_by_share(&px, 1).len(), 1);
    assert!(main_colours_by_share(&[0; 64], 4).is_empty(), "a clear picture has none");
}

#[test]
fn colours_apart() {
    assert_eq!(apart([9, 9, 9], [9, 9, 9]), 0.0);
    assert!((apart([0; 3], [255; 3]) - 1.0).abs() < 0.01);
    assert!(apart([200, 30, 30], [205, 32, 30]) < apart([200, 30, 30], [120, 30, 30]));
}
