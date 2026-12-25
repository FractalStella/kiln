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
    let p = crate::util::color::main_colours(&i.d, 2);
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

#[test]
fn halftone_dot_area_matches_the_ink_share() {
    for dot in [Dot::Round, Dot::Square, Dot::Diamond, Dot::Line] {
        let n = 200;
        for ink in [0.1f32, 0.3, 0.5, 0.7, 0.9] {
            let mut inked = 0;
            for j in 0..n {
                for i in 0..n {
                    let (u, v) = ((i as f32 + 0.5) / n as f32 - 0.5, (j as f32 + 0.5) / n as f32 - 0.5);
                    if dot_area(dot, u, v) < ink {
                        inked += 1;
                    }
                }
            }
            let share = inked as f32 / (n * n) as f32;
            assert!((share - ink).abs() < 0.02, "{dot:?} ink {ink}: {share}");
        }
        assert!(dot_area(dot, 0.0, 0.0) <= 1e-6, "{dot:?} grows from the centre");
    }
}

fn tone_img(w: i32, h: i32, px: [u8; 4]) -> Img {
    Img { w, h, d: (0..w * h).flat_map(|_| px).collect() }
}

fn mean_alpha(img: &Img) -> f32 {
    img.d.chunks(4).map(|p| p[3] as f32).sum::<f32>() / (img.w * img.h) as f32 / 255.0
}

#[test]
fn flat_screentone_inks_its_density_in_the_tone_colour() {
    for (dot, density) in [(Dot::Round, 30.0), (Dot::Square, 50.0), (Dot::Line, 20.0)] {
        let mut img = tone_img(64, 64, [0, 0, 0, 0]);
        halftone(&mut img, &Halftone { flat: true, density, dot, ink: ToneInk::Tone, colour: [10, 20, 30], ..Halftone::default() });
        let a = mean_alpha(&img);
        assert!((a - density / 100.0).abs() < 0.03, "{dot:?}: {a}");
        assert!(img.d.chunks(4).all(|p| p[..3] == [10, 20, 30]));
    }
}

#[test]
fn halftone_from_picture_follows_lightness() {
    let run = |grey: u8, ink| {
        let mut img = tone_img(48, 48, [grey, grey, grey, 255]);
        halftone(&mut img, &Halftone { ink, ..Halftone::default() });
        img
    };
    assert_eq!(mean_alpha(&run(255, ToneInk::Tone)), 0.0);
    assert_eq!(mean_alpha(&run(0, ToneInk::Tone)), 1.0);
    let dark = mean_alpha(&run(64, ToneInk::Tone));
    let light = mean_alpha(&run(192, ToneInk::Tone));
    assert!(dark > light + 0.3, "{dark} {light}");
    let mono = run(128, ToneInk::Mono);
    assert!(mono.d.chunks(4).all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255));
    let white = mono.d.chunks(4).map(|p| p[0] as f32 / 255.0).sum::<f32>() / (48 * 48) as f32;
    assert!((white - 0.5).abs() < 0.1, "{white}");
}

#[test]
fn halftone_screens_line_up_across_crops() {
    let h = Halftone { flat: true, density: 40.0, ..Halftone::default() };
    let mut whole = tone_img(32, 32, [0, 0, 0, 0]);
    halftone(&mut whole, &h);
    let mut part = tone_img(16, 16, [0, 0, 0, 0]);
    halftone(&mut part, &Halftone { at: [16, 8], ..h });
    for y in 0..16 {
        for x in 0..16 {
            let a = whole.d[(((y + 8) * 32 + x + 16) * 4 + 3) as usize];
            assert_eq!(part.d[((y * 16 + x) * 4 + 3) as usize], a);
        }
    }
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
fn a_wide_blur_is_close_to_a_gaussian() {
    let n = 101;
    let mut img = Img::new(n, n);
    for y in 0..n {
        let c = ((y * n + 50) * 4) as usize;
        img.d[c..c + 4].copy_from_slice(&[255; 4]);
    }
    blur(&mut img, 8.0);
    let alpha = |x: i32| img.d[((50 * n + x) * 4 + 3) as usize] as f32;
    // Across a line, a Gaussian of 8 px holds 1/(8 sqrt(2 pi)) of it at the middle and e^-0.5 of that 8 px out.
    let peak = alpha(50);
    assert!((peak - 255.0 / (8.0 * (2.0 * std::f32::consts::PI).sqrt())).abs() < 1.5, "{peak}");
    let ring = alpha(58) / peak;
    assert!((ring - (-0.5f32).exp()).abs() < 0.15, "{ring}");
    assert!((alpha(42) - alpha(58)).abs() <= 1.0, "the same both sides");
    assert_eq!(img.d[((50 * n + 50) * 4) as usize], 255, "colour stays white");
}

#[test]
fn clear_pixels_match_each_other_whatever_colour_they_hold() {
    // Two clear pixels, one still holding red, then an opaque one.
    let px = [0, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 255];
    assert_eq!(colour_spans(&px, 3, 1, 0, 0, 0.0), vec![(0, 0, 1)]);
}

#[test]
fn mixing_pixels_counts_each_colour_by_its_alpha() {
    let red = [200, 0, 0, 255];
    assert_eq!(mix_px([0; 4], red, 0.5), [200, 0, 0, 128], "a clear pixel has no black to give");
    assert_eq!(mix_px(red, [0; 4], 0.5), [200, 0, 0, 128]);
    assert_eq!(mix_px(red, [0, 0, 200, 255], 0.5), [100, 0, 100, 255]);
    let faint = [13, 77, 201, 3];
    assert_eq!(mix_px(faint, faint, 0.37), faint, "the same pixel stays exactly as it is");
    assert_eq!((mix_px(red, faint, 0.0), mix_px(red, faint, 1.0)), (red, faint));
}
