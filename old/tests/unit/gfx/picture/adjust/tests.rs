use super::*;

fn img(px: &[[u8; 4]]) -> Img {
    Img { w: px.len() as i32, h: 1, d: px.iter().flatten().copied().collect() }
}

fn adjusted(kind: Kind, p: Params, px: &[[u8; 4]]) -> Vec<u8> {
    run(kind, &p, img(px), 0, [0, 0]).d
}

#[test]
fn histogram_skips_empty_pixels() {
    let a = img(&[[255, 0, 0, 255], [255, 0, 0, 0]]);
    let h = histogram(&a, 1);
    assert_eq!(h[255], 1);
    assert_eq!(h.iter().sum::<u32>(), 1);
}

#[test]
fn masked_keeps_the_old_pixels_outside_the_selection() {
    let before = img(&[[0, 0, 0, 255], [0, 0, 0, 255]]);
    let after = img(&[[200, 200, 200, 255], [200, 200, 200, 255]]);
    let out = masked(&before, after, |i| if i == 0 { 255 } else { 0 });
    assert_eq!(out.d, vec![200, 200, 200, 255, 0, 0, 0, 255]);
}

#[test]
fn reset_puts_one_adjustment_back() {
    let mut p = Params::default();
    p.hsbc = [10.0; 4];
    p.threshold = 3.0;
    p.reset(Kind::HueSat);
    assert_eq!(p.hsbc, [0.0; 4]);
    assert_eq!(p.threshold, 3.0);
}

#[test]
fn only_the_layer_wide_effects_work_on_the_whole_layer() {
    let whole: Vec<Kind> = ADJUSTMENTS.iter().chain(FILTERS.iter()).copied().filter(|k| k.whole()).collect();
    assert_eq!(whole, [Kind::Radial, Kind::Rays, Kind::Vignette, Kind::Chromatic, Kind::Bend, Kind::Offset, Kind::Seamless]);
}

#[test]
fn patterns_line_up_with_the_canvas_whatever_part_is_filtered() {
    let px: Vec<[u8; 4]> = (0..64).map(|i| [(i * 4) as u8, 100, (255 - i * 3) as u8, 255]).collect();
    let whole = Img { w: 8, h: 8, d: px.iter().flatten().copied().collect() };
    let p = Params { steps: 3, noise_amt: 40.0, ..Params::default() };
    for kind in [Kind::Dither, Kind::Noise, Kind::Halftone] {
        let all = run(kind, &p, whole.clone(), 5, [0, 0]);
        let piece = run(kind, &p, part(&whole, 3, 2, 4, 5), 5, [3, 2]);
        assert_eq!(piece.d, part(&all, 3, 2, 4, 5).d, "{kind:?}");
    }
}

#[test]
fn a_blur_reads_past_its_area_and_part_and_put_round_trip() {
    let p = Params::default();
    assert!(reach(Kind::Blur, &p) >= (p.blur_px * 3.0) as i32);
    assert_eq!(reach(Kind::Levels, &p), 0);
    let mut a = Img::new(4, 4);
    let b = Img { w: 2, h: 2, d: vec![9; 16] };
    put(&mut a, 1, 2, &b);
    assert_eq!(part(&a, 1, 2, 2, 2).d, b.d);
    assert_eq!(a.d[0], 0);
}

#[test]
fn auto_levels_finds_where_the_tones_start_and_end() {
    let mut hist = [0u32; 256];
    hist[40] = 500;
    hist[90] = 400;
    hist[200] = 100;
    assert_eq!(auto_levels(&hist, 0.001), Some((40.0, 200.0)));
    assert_eq!(auto_levels(&[0; 256], 0.001), None);
    let mut flat = [0u32; 256];
    flat[255] = 10;
    let (lo, hi) = auto_levels(&flat, 0.001).unwrap();
    assert!(lo < hi && hi <= 255.0);
}

#[test]
fn colorize_gives_every_pixel_one_hue_and_keeps_lightness() {
    let a = img(&[[200, 30, 30, 255], [30, 200, 30, 255], [128, 128, 128, 255]]);
    let p = Params { colorize: true, hsbc: [240.0, 0.0, 0.0, 0.0], ..Params::default() };
    let out = run(Kind::HueSat, &p, a, 1, [0, 0]);
    for px in out.d.chunks(4) {
        assert!(px[2] >= px[0] && px[2] >= px[1], "blue leads: {px:?}");
        assert_eq!(px[0], px[1], "pure blue hue: {px:?}");
    }
    assert_eq!(out.d[3], 255);
}

#[test]
fn every_filter_is_in_one_submenu_and_none_is_empty() {
    for (i, (_, name)) in GROUPS.iter().enumerate() {
        assert!(FILTERS.iter().any(|k| k.group() == i), "{name} is empty");
    }
    assert!(FILTERS.iter().all(|k| k.group() < GROUPS.len()));
}

#[test]
fn masked_does_not_darken_a_soft_edge_over_nothing() {
    let out = masked(&img(&[[0; 4]]), img(&[[200, 100, 50, 255]]), |_| 128);
    assert_eq!(out.d, vec![200, 100, 50, 128]);
}
