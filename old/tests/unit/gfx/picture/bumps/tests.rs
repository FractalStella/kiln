use super::*;

/// The normal map of a slope up to the right, 0.1 for each pixel.
fn slope(base: Option<&[u8]>, area: Rect, out: &mut [u8]) {
    normals(|x, _| x as f32 * 0.1, 1.0, base, out, 8, area);
}

#[test]
fn a_part_is_made_as_the_whole() {
    let whole = Rect::new(0, 0, 8, 8);
    let mut all = vec![0; 8 * 8 * 4];
    slope(None, whole, &mut all);
    let mut parts = vec![0; 8 * 8 * 4];
    for part in [Rect::new(0, 0, 3, 8), Rect::new(3, 0, 5, 2), Rect::new(3, 2, 5, 6)] {
        slope(None, part, &mut parts);
    }
    assert_eq!(all, parts);
    assert!(all.chunks(4).all(|p| p[0] < 127 && (127..=128).contains(&p[1]) && p[2] > 200 && p[3] == 255), "{:?}", &all[..4]);
}

#[test]
fn bumps_lie_on_the_normal_map_that_was_there() {
    let whole = Rect::new(0, 0, 8, 8);
    let leaning = [180u8, 128, 240, 255].repeat(64);
    let (mut flat, mut both) = (vec![0; 256], vec![0; 256]);
    normals(|_, _| 0.5, 1.0, Some(&leaning), &mut flat, 8, whole);
    // Nothing painted leaves it as it was, but for making it exactly one long.
    assert!(flat[0].abs_diff(180) <= 3 && flat[1].abs_diff(128) <= 1, "{:?}", &flat[..4]);
    slope(Some(&leaning), whole, &mut both);
    assert!(both[0] < flat[0] && both[0] > 128, "{:?}", &both[..4]);
}
