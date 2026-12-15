use super::*;

fn img(px: &[[u8; 4]]) -> Img {
    Img { w: px.len() as i32, h: 1, d: px.iter().flatten().copied().collect() }
}

#[test]
fn default_levels_and_curves_change_nothing() {
    let id: [u8; 256] = std::array::from_fn(|v| v as u8);
    assert_eq!(levels_lut(LEVELS_ID), id);
    assert_eq!(curve_lut(&[[0.0, 0.0], [255.0, 255.0]]), id);
    let a = img(&[[10, 120, 240, 255], [0, 0, 0, 0]]);
    let p = Params::default();
    for kind in [Kind::Levels, Kind::Curves, Kind::HueSat, Kind::Balance] {
        assert_eq!(run(kind, &p, a.clone(), 1).d, a.d, "{kind:?}");
    }
}

#[test]
fn levels_stretch_between_black_and_white_points() {
    let lut = levels_lut([50.0, 1.0, 150.0, 0.0, 255.0]);
    assert_eq!(lut[50], 0);
    assert_eq!(lut[150], 255);
    assert_eq!(lut[10], 0);
    assert!((126..=129).contains(&lut[100]));
}

#[test]
fn curves_pass_through_their_points_and_stay_in_range() {
    let lut = curve_lut(&[[0.0, 0.0], [128.0, 200.0], [255.0, 255.0]]);
    assert_eq!(lut[128], 200);
    assert!(lut.windows(2).all(|w| w[0] <= w[1]));
}

#[test]
fn tone_weights_add_up_to_one() {
    for l in [0.0, 0.2, 0.5, 0.8, 1.0] {
        let w = tone_weights(l);
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    }
    assert_eq!(tone_weights(0.0), [1.0, 0.0, 0.0]);
    assert_eq!(tone_weights(1.0), [0.0, 0.0, 1.0]);
}

#[test]
fn threshold_and_gradient_map_follow_lightness() {
    let mut a = img(&[[20, 20, 20, 255], [230, 230, 230, 255]]);
    threshold(&mut a, 128.0);
    assert_eq!(a.d, vec![0, 0, 0, 255, 255, 255, 255, 255]);
    gradient_map_stops(&mut a, &super::super::gradient::two([10, 0, 0], [0, 0, 200]));
    assert_eq!(&a.d[..3], &[10, 0, 0]);
    assert_eq!(&a.d[4..7], &[0, 0, 200]);
}

#[test]
fn balance_pushes_shadows_only_in_the_dark() {
    let mut a = img(&[[0, 0, 0, 255], [255, 255, 255, 255]]);
    let mut b = [[0.0; 3]; 3];
    b[0][0] = 100.0;
    balance(&mut a, &b);
    assert!(a.d[0] > 0);
    assert_eq!(&a.d[4..7], &[255, 255, 255]);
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
fn only_offset_and_seamless_work_on_the_whole_layer() {
    let whole: Vec<Kind> = ADJUSTMENTS.iter().chain(FILTERS.iter()).copied().filter(|k| k.whole()).collect();
    assert_eq!(whole, vec![Kind::Offset, Kind::Seamless]);
}
