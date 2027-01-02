use super::*;
#[test]
fn flood_fills_enclosed_area_only() {
    let (w, h) = (8, 8);
    let mut px = vec![0u8; 8 * 8 * 4];
    for i in 0..8 {
        for (x, y) in [(i, 2), (i, 5)] {
            let k = ((y * w + x) * 4) as usize;
            px[k..k + 4].copy_from_slice(&[255; 4]);
        }
    }
    let s = flood_spans(&px, w, h, 3, 3, 0.0, None);
    let n: i32 = s.iter().map(|(_, a, b)| b - a + 1).sum();
    assert_eq!(n, 16);
}
#[test]
fn flood_respects_selection() {
    let px = vec![0u8; 8 * 8 * 4];
    let s = flood_spans(&px, 8, 8, 1, 1, 0.0, Some(Rect::new(0, 0, 4, 4)));
    assert_eq!(s.iter().map(|(_, a, b)| b - a + 1).sum::<i32>(), 16);
}
#[test]
fn rot_and_flip() {
    let mut i = Img::new(2, 1);
    i.d = vec![1, 1, 1, 1, 2, 2, 2, 2];
    let r = rot90(&i);
    assert_eq!((r.w, r.h), (1, 2));
    assert_eq!(r.d[0], 1);
    let mut f = i.clone();
    flip_h(&mut f);
    assert_eq!(f.d[0], 2);
}
#[test]
fn palette_extract_snaps() {
    let mut i = Img::new(4, 1);
    i.d = vec![250, 0, 0, 255, 255, 5, 0, 255, 0, 0, 250, 255, 0, 5, 255, 255];
    let p = crate::util::color::main_colours(&i.d, 2);
    assert_eq!(p.len(), 2);
    quantize_palette(&mut i, &p);
    assert_eq!(i.d[0], i.d[4]);
}
#[test]
fn constrain_square() {
    assert_eq!(constrain_pixels(false, (0, 0), (5, 3)), (5, 5));
    assert_eq!(constrain_pixels(true, (0, 0), (10, 1)), (10, 0));
    assert_eq!(constrain(false, (10.0, 10.0), (4.0, 12.0)), (4.0, 16.0));
}
#[test]
fn colour_spans_picks_every_pixel_of_the_colour_not_only_the_touching_ones() {
    let (w, h) = (4, 2);
    let mut px = vec![0u8; (w * h * 4) as usize];
    for (x, y) in [(0, 0), (3, 1)] {
        let k = ((y * w + x) * 4) as usize;
        px[k..k + 4].copy_from_slice(&[255; 4]);
    }
    let spans = colour_spans(&px, w, h, 0, 0, 0.0);
    assert_eq!(spans, vec![(0, 0, 0), (1, 3, 3)]);
    assert!(colour_spans(&px, w, h, 9, 9, 0.0).is_empty());
}

#[test]
fn flood_follows_a_winding_path_and_each_pixel_once() {
    // Walls on every other row, each with one opening at alternating ends: one corridor snaking down the canvas.
    let (w, h) = (16, 15);
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in (1..h).step_by(2) {
        let open = if y % 4 == 1 { w - 1 } else { 0 };
        for x in (0..w).filter(|x| *x != open) {
            let k = ((y * w + x) * 4) as usize;
            px[k..k + 4].copy_from_slice(&[255; 4]);
        }
    }
    let s = flood_spans(&px, w, h, 0, 0, 0.0, None);
    let mut cover = vec![0; (w * h) as usize];
    for &(y, a, b) in &s {
        for x in a..=b {
            cover[(y * w + x) as usize] += 1;
        }
    }
    let empty = px.chunks_exact(4).filter(|p| p[3] == 0).count();
    assert_eq!(cover.iter().filter(|c| **c == 1).count(), empty, "every open pixel, through every turn");
    assert!(cover.iter().all(|c| *c <= 1), "no pixel twice");
}
#[test]
fn clear_pixels_match_each_other_whatever_colour_they_hold() {
    // Two clear pixels, one still holding red, then an opaque one.
    let px = [0, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 255];
    assert_eq!(colour_spans(&px, 3, 1, 0, 0, 0.0), vec![(0, 0, 1)]);
}
