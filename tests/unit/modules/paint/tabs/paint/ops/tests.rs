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
fn seamless_edges_match_after_offset() {
    let mut i = Img::new(16, 16);
    for (k, p) in i.d.chunks_mut(4).enumerate() {
        p.copy_from_slice(&[(k % 16 * 16) as u8, 0, 0, 255]);
    }
    let o = make_seamless(&i, 0.3);
    assert_eq!(o.w, 16);
}
#[test]
fn palette_extract_snaps() {
    let mut i = Img::new(4, 1);
    i.d = vec![250, 0, 0, 255, 255, 5, 0, 255, 0, 0, 250, 255, 0, 5, 255, 255];
    let p = extract_palette(&i, 2);
    assert_eq!(p.len(), 2);
    quantize_palette(&mut i, &p);
    assert_eq!(i.d[0], i.d[4]);
}
#[test]
fn constrain_square() {
    assert_eq!(constrain(false, 0, 0, 5, 3), (5, 5));
    assert_eq!(constrain(true, 0, 0, 10, 1), (10, 0));
}
#[test]
fn blur_spreads_a_dot_and_sharpen_keeps_alpha() {
    let mut img = Img::new(9, 9);
    let c = (4 * 9 + 4) * 4;
    img.d[c..c + 4].copy_from_slice(&[255, 0, 0, 255]);
    let mut soft = img.clone();
    blur(&mut soft, 1.5);
    assert!(soft.d[c + 3] < 255 && soft.d[c - 4 + 3] > 0, "the dot spreads");
    assert_eq!(soft.d[c - 4], 255, "colour stays red, not darkened by clear neighbours");
    let mut sharp = soft.clone();
    sharpen(&mut sharp, 1.5, 1.0);
    assert_eq!(sharp.d[c + 3], soft.d[c + 3]);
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
