use super::*;

/// A picture where every pixel is another.
fn picture(w: u32, h: u32, seed: u32) -> Vec<u8> {
    (0..w * h * 4).map(|i| (i.wrapping_mul(2654435761).wrapping_add(seed * 7919) >> 13) as u8).collect()
}

#[test]
fn a_part_that_changed_makes_the_copies_of_the_whole_picture() {
    for (w, h) in [(16, 16), (13, 7), (1, 9), (32, 3)] {
        let (old, new) = (picture(w, h, 1), picture(w, h, 2));
        for area in [[0, 0, 1, 1], [w - 1, h - 1, 1, 1], [w / 3, h / 3, w / 2, h / 2], [0, 0, w, h]] {
            let [x, y, wide, high] = area;
            if wide == 0 || high == 0 {
                continue;
            }
            let mut px = old.clone();
            for row in y..y + high {
                let at = ((row * w + x) * 4) as usize..((row * w + x + wide) * 4) as usize;
                px[at.clone()].copy_from_slice(&new[at]);
            }
            let mut mips = Mips::new(w, h, &old);
            let changed = mips.patch((w, h), &px, area);
            assert_eq!(mips.0, Mips::new(w, h, &px).0, "{w} x {h}, {area:?}");
            assert_eq!(changed.len(), mips.0.len());
            assert!(changed.iter().zip(&mips.0).all(|(a, (w, h, _))| a[2] > 0 && a[3] > 0 && a[0] + a[2] <= *w && a[1] + a[3] <= *h));
        }
    }
}

#[test]
fn a_copy_is_the_middle_of_four_pixels_and_the_last_is_one_pixel() {
    let px: Vec<u8> = [0u8, 100, 200, 100].iter().flat_map(|v| [*v; 4]).collect();
    assert_eq!(Mips::new(2, 2, &px).0, [(1, 1, vec![100; 4])]);
    assert!(Mips::new(1, 1, &[9; 4]).0.is_empty());
    assert_eq!(Mips::new(8, 2, &[9; 64]).0.iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(), [(4, 1), (2, 1), (1, 1)]);
}
