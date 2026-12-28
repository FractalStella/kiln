use super::*;
use crate::gfx::brush::settings::key;
#[test]
fn a_hand_drawn_stroke_paints_where_it_was_drawn() {
    let look = Look { main: [0.0, 0.0, 0.0], second: [1.0, 0.0, 0.0], bg: 0 };
    let b = super::super::model::preset("Inking pen");
    let stroke: Vec<Pt> =
        (0..40).map(|i| Pt { x: 20.0 + i as f32 * 2.0, y: 20.0, p: 0.8, tilt: 0.0, az: 0.0, speed: 0.4, ..Pt::default() }).collect();
    let dabs = plan_strokes(&b, 160.0, 80.0, 0.4, &look, &[stroke]);
    assert_eq!(dabs.len(), 1);
    assert!(!dabs[0].is_empty());
    let pics = Pics::new(b.mask(0), b.mask(1), b.mask(2));
    let mut buf = Buf::new(160, 80);
    paint(&b, &pics, &mut buf, &dabs[0]);
    let px = compose(&b, std::slice::from_ref(&buf), &look, &[true], 0.4);
    let dark = |x: usize, y: usize| px[(y * 160 + x) * 4] < 150;
    assert!(dark(60, 20) && !dark(60, 60));
}
#[test]
fn every_preset_paints() {
    let look = Look { main: [0.1, 0.1, 0.3], second: [0.9, 0.3, 0.2], bg: 0 };
    for n in super::super::model::PRESETS {
        let b = super::super::model::preset(n);
        let px = render(&b, 160, 80, &look);
        assert_eq!(px.len(), 160 * 80 * 4);
        assert!(px.chunks_exact(4).any(|c| c[0] < 200), "{n} drew nothing");
    }
}

#[test]
fn a_small_kiln_tip_covers_its_true_area() {
    // QA-0008: one sample per pixel made small dabs stepped; 4 × 4 samples give the area.
    for radius in [0.6f32, 1.2, 2.0] {
        let mut sum = 0.0;
        for y in -4..=4 {
            for x in -4..=4 {
                sum += tip_cover(x as f32 + 0.3, y as f32 + 0.1, radius, 1.0, (0.0, 1.0), 1.0);
            }
        }
        let area = std::f32::consts::PI * radius * radius;
        assert!((sum - area).abs() < area * 0.15, "radius {radius}: covered {sum}, area {area}");
    }
}

#[test]
fn the_sure_parts_of_a_tip_agree_with_its_true_cover() {
    for (r, round, hard) in [
        (0.5f32, 0.4f32, 1.0f32),
        (3.0, 1.0, 1.0),
        (13.0, 0.4, 1.0),
        (30.0, 0.05, 1.0),
        (20.0, 0.6, 0.5),
        (36.0, 0.018, 0.38),
        (30.0, 0.9995, 1.0),
    ] {
        let turn = 0.7f32.sin_cos();
        let sure = SureParts::of(r, round, 0.0, hard);
        for i in 0..200 * 200 {
            let (dx, dy) = ((i % 200) as f32 * 0.37 - 37.0, (i / 200) as f32 * 0.37 - 37.0);
            let cover = tip_cover(dx, dy, r, round, turn, hard);
            assert!(cover == 0.0 || dx.abs() <= sure.half_row(dy), "{r} {round} at {dx}, {dy} is out of its row");
            match sure.at(dx, dy, turn) {
                Some(true) => assert_eq!(cover, 1.0, "{r} {round} at {dx}, {dy}"),
                Some(false) => assert_eq!(cover, 0.0, "{r} {round} at {dx}, {dy}"),
                None => {}
            }
        }
    }
}

#[test]
fn a_flat_kiln_tip_is_thin_across_its_angle() {
    assert!(tip_cover(6.0, 0.0, 8.0, 0.25, (0.0, 1.0), 1.0) > 0.9, "long along its angle");
    assert_eq!(tip_cover(0.0, 4.0, 8.0, 0.25, (0.0, 1.0), 1.0), 0.0, "thin across it");
    assert!(tip_cover(0.0, 6.0, 8.0, 0.25, (1.0, 0.0), 1.0) > 0.9);
}

#[test]
fn kiln_paint_draws_every_preset_too() {
    let look = Look { main: [0.1, 0.4, 0.9], second: [0.9, 0.3, 0.2], bg: 2 };
    let (w, h) = (160, 80);
    // Coloured stripes, not white paper: a brush that only brightens (Dodge, Lighten) shows on them too.
    let paper: Vec<u8> = (0..w * h)
        .flat_map(|i| background(look.bg, (i % w) as f32, (i / w) as f32, w as f32, h as f32))
        .map(|v| (v * 255.0) as u8)
        .collect();
    for b in super::super::kiln::builtins().iter().chain(super::super::kiln::retired()) {
        // Smudge and Blur carry no paint of their own: here they lay down only what they were given.
        if carries_no_paint(b) {
            continue;
        }
        let px = render(b, w, h, &look);
        let most = px.chunks_exact(4).zip(paper.chunks_exact(3)).flat_map(|(c, p)| [0, 1, 2].map(|k| c[k].abs_diff(p[k]))).max();
        assert!(most > Some(8), "{} drew nothing", b.name);
    }
}

#[test]
fn a_tip_outline_follows_the_tip_shape() {
    let mut b = super::super::model::preset("Inking pen");
    b.vals.set(key::TIP_KIND, 0.0);
    b.pics[0].builtin = "Square".into();
    let far = |b: &super::super::model::Brush| b.tip_outline().iter().map(|p| (p.0 * p.0 + p.1 * p.1).sqrt()).fold(0.0_f32, f32::max);
    assert!(far(&b) > 1.2, "a square tip reaches its corners");
    b.pics[0].builtin = "Round".into();
    assert!(far(&b) < 1.1, "a round tip stays on the circle");
}
#[test]
fn paper_catch_keeps_peaks_and_drops_valleys() {
    assert_eq!(paper_catch(1.0, 1.0, 1.0), 1.0);
    assert_eq!(paper_catch(1.0, 0.0, 1.0), 0.0);
    assert_eq!(paper_catch(0.7, 0.3, 0.0), 0.7);
    assert!((paper_catch(1.0, 0.5, 0.6) - 0.7).abs() < 1e-5);
    assert_eq!(paper_catch(0.2, 0.1, 1.0), 0.0);
}
#[test]
fn paper_is_fixed_to_the_canvas_and_breaks_up_a_stroke() {
    let look = Look { main: [0.0, 0.0, 0.0], second: [1.0, 0.0, 0.0], bg: 0 };
    let b = super::super::model::preset("Inking pen");
    let stroke: Vec<Pt> =
        (0..40).map(|i| Pt { x: 20.0 + i as f32 * 2.0, y: 40.0, p: 1.0, tilt: 0.0, az: 0.0, speed: 0.4, ..Pt::default() }).collect();
    let dabs = plan_strokes(&b, 160.0, 80.0, 1.0, &look, &[stroke]);
    let pics = Pics::new(b.mask(0), b.mask(1), b.mask(2));
    let paper = Paper::builtin("Rough", 0.5, 1.0);
    let (mut plain, mut on) = (Buf::new(160, 80), Buf::new(160, 80));
    paint(&b, &pics, &mut plain, &dabs[0]);
    paint_on(&b, &pics, Some(&paper), &mut on, &dabs[0]);
    let sum = |b: &Buf| b.a.iter().sum::<f32>();
    assert!(sum(&on) < sum(&plain) * 0.95, "paper should take paint out of the valleys");
    assert!(on.a.iter().zip(&plain.a).all(|(o, p)| *o <= *p + 1e-5));
    assert_eq!(paper.height(3.5, 7.5), Paper::builtin("Rough", 0.5, 0.2).height(3.5, 7.5));
}

#[test]
fn impasto_lights_the_side_facing_the_light() {
    let mut b = Brush::default();
    assert!(Relief::new(&b).is_none(), "no impasto by default");
    b.vals.set(key::IMPASTO, 100.0);
    b.vals.set(key::IMPASTO_LIGHT, 90.0);
    let r = Relief::new(&b).expect("impasto");
    // A band of paint across rows 4 to 11 of a 16 × 16 block; the light is at the top.
    let (w, h) = (16, 16);
    let a: Vec<f32> = (0..w * h).map(|i| if (4..12).contains(&(i / w)) { 1.0 } else { 0.0 }).collect();
    let s = r.shade(&a, w, h);
    assert!(s[4 * w + 8] > 0.1, "top edge is lit: {}", s[4 * w + 8]);
    assert!(s[11 * w + 8] < -0.1, "bottom edge is in shade: {}", s[11 * w + 8]);
    assert!(s[8 * w + 8].abs() < 1e-4, "flat middle is unchanged");
    assert_eq!(s[0], 0.0, "no paint, no light");
    assert!(lit([0.5; 3], 1.0)[0] > 0.5 && lit([0.5; 3], -1.0)[0] < 0.5);
    assert_eq!(lit([0.5; 3], 0.0), [0.5; 3]);
}

#[test]
fn granulation_settles_in_the_valleys() {
    assert!(settle(0.5, 1.0, 0.0) > 0.5, "valley gets more pigment");
    assert!(settle(0.5, 1.0, 1.0) < 0.5, "peak gets less");
    assert_eq!(settle(0.5, 0.0, 1.0), 0.5, "no granulation, no change");
    let mut b = Brush::default();
    b.vals.set(key::GRANULATE, 50.0);
    assert_eq!(granulation(&b), 0.5);
}

#[test]
fn bleed_spreads_paint_with_the_colour_around_it() {
    let (w, h) = (24, 24);
    let mut a = vec![0.0f32; w * h];
    let mut c = vec![[0.0f32; 3]; w * h];
    for y in 8..16 {
        for x in 8..16 {
            a[y * w + x] = 1.0;
            c[y * w + x] = [1.0, 0.0, 0.0];
        }
    }
    let flat = vec![0.5; w * h];
    let (dry, wet) = (vec![0.0; w * h], vec![1.0; w * h]);
    let (mut a1, mut c1) = (a.clone(), c.clone());
    assert!(bleed(&mut a1, &mut c1, w, h, 3.0, &dry, &flat));
    let out = 12 * w + 17;
    assert!(a1[out] > 0.0, "ran past the edge");
    assert!(c1[out][0] / a1[out] > 0.9 && c1[out][1] / a1[out] < 0.1, "in the stroke's colour");
    assert_eq!(a1[12 * w + 12], 1.0, "the middle stays");
    let (mut a2, mut c2) = (a.clone(), c.clone());
    bleed(&mut a2, &mut c2, w, h, 3.0, &wet, &flat);
    let far = 12 * w + 21;
    assert!(a2[far] > a1[far], "wet paper lets it run further");
    let (mut a3, mut c3) = (a.clone(), c.clone());
    assert!(!bleed(&mut a3, &mut c3, w, h, 0.0, &dry, &flat), "no reach, no bleed");
    assert_eq!(a3, a);
}

#[test]
fn blurring_spreads_a_bright_pixel_into_its_neighbours() {
    let mut px = vec![[0u8, 0, 0, 255]; 9 * 9];
    px[4 * 9 + 4] = [255, 255, 255, 255];
    let b = blur_pixels(&px, 9, 9, 1);
    assert!(b[4 * 9 + 4][0] < 1.0 && b[4 * 9 + 4][0] > 0.0);
    assert!(b[4 * 9 + 3][0] > 0.0, "the neighbour gets some of it");
    let total: f32 = b.iter().map(|p| p[0]).sum();
    assert!((total - 1.0).abs() < 0.01, "blurring keeps the light: {total}");
}

/// QA-0267: the tip turns with the hand's speed: a fast stroke's stamps lie at a different angle from a slow one's.
#[test]
fn speed_turns_the_tip() {
    let look = Look { main: [0.0; 3], second: [1.0, 0.0, 0.0], bg: 0 };
    let mut b = super::super::model::Brush::default();
    b.vals.set(key::ROUNDNESS, 30.0);
    b.vals.d.insert(key::ANGLE_DYN.0.into(), Dyn { src: SPEED, ..Dyn::default() });
    let angle = |speed: f32| {
        let stroke: Vec<Pt> =
            (0..20).map(|i| Pt { x: 10.0 + i as f32 * 3.0, y: 20.0, p: 1.0, tilt: 0.0, az: 0.0, speed, ..Pt::default() }).collect();
        plan_strokes(&b, 120.0, 40.0, 1.0, &look, &[stroke])[0][5].angle
    };
    let (slow, fast) = (angle(0.0), angle(1.0));
    assert!((fast - slow - std::f32::consts::PI).abs() < 1e-3, "a full-speed stroke turns the tip half a turn: {slow} {fast}");
}

/// QA-0267: Reverse turns a dynamic round, so a light touch gives the most and a hard press the least.
#[test]
fn a_reversed_dynamic_runs_the_other_way() {
    let d = Dyn { src: PRESS, min: 0.2, ..Dyn::default() };
    let r = Dyn { reverse: true, ..d };
    assert!((pressure_size_factor(d, 1.0) - 1.0).abs() < 1e-6 && (pressure_size_factor(d, 0.0) - 0.2).abs() < 1e-6);
    assert!((pressure_size_factor(r, 1.0) - 0.2).abs() < 1e-6 && (pressure_size_factor(r, 0.0) - 1.0).abs() < 1e-6);
}

/// A round brush for the tip tests below, with `set` on top.
fn kiln_round(set: &[(super::super::settings::Key, f32)]) -> Brush {
    let mut b = super::super::kiln::Soft { size: 40.0, hardness: 1.0, flow: 1.0, ..Default::default() }.brush("t");
    for &(k, v) in set {
        b.vals.set(k, v);
    }
    b
}

/// One stamp of `b` at the middle of a 64 × 64 buffer, as its coverage per pixel.
fn one_stamp(b: &Brush, hard: f32, seed: u32) -> Vec<f32> {
    let mut buf = stamp_on(b, &Pics::new(b.mask(0), b.mask(1), b.mask(2)), hard, seed, 0.0);
    (0..64 * 64).map(|i| buf.get(i % 64, i / 64).map_or(0.0, |p| p.a)).collect()
}

/// One black stamp of `b` (second colour white) on `pics`, with the texture `depth`, in a 64 × 64 buffer.
fn stamp_on(b: &Brush, pics: &Pics, hard: f32, seed: u32, depth: f32) -> Buf {
    let dab = Dab {
        x: 32.0,
        y: 32.0,
        r: 20.0,
        alpha: 1.0,
        cap: 1.0,
        angle: 0.0,
        round: 1.0,
        fx: false,
        fy: false,
        col: [0.0; 3],
        col2: [1.0; 3],
        g: (0.0, 0.0),
        turn: 0.0,
        depth,
        stroke: 0,
        dual: false,
        hard,
        seed,
        back: (0.0, 0.0),
        sharp: b.num(key::SHARPNESS) / 100.0,
        soft: 0.0,
        frame: 0,
    };
    let mut buf = Buf::new(64, 64);
    paint(b, pics, &mut buf, &[dab]);
    buf
}

#[test]
fn a_rough_edge_breaks_the_circle_differently_on_each_stamp() {
    // Coverage on the circle of the tip's radius, all the way round.
    let ring = |c: &[f32]| -> Vec<f32> {
        (0..48)
            .map(|k| {
                let a = k as f32 / 48.0 * std::f32::consts::TAU;
                let (x, y) = ((32.0 + a.cos() * 19.5) as usize, (32.0 + a.sin() * 19.5) as usize);
                c[y * 64 + x]
            })
            .collect()
    };
    let smooth = ring(&one_stamp(&kiln_round(&[]), 1.0, 1));
    assert!(smooth.iter().all(|&v| v > 0.4), "a plain tip covers its whole edge");
    let rough = kiln_round(&[(key::EDGE_ROUGH, 100.0)]);
    let (a, b) = (ring(&one_stamp(&rough, 1.0, 1)), ring(&one_stamp(&rough, 1.0, 2)));
    assert!(a.iter().any(|&v| v < 0.1) && a.iter().any(|&v| v > 0.9), "the rough edge pulls in and pushes out");
    assert_ne!(a, b, "another stamp breaks differently");
}

#[test]
fn speckle_leaves_empty_specks_inside_the_stamp() {
    let inside = |c: &[f32]| (24..40).flat_map(|y| (24..40).map(move |x| (x, y))).filter(|&(x, y)| c[y * 64 + x] == 0.0).count();
    assert_eq!(inside(&one_stamp(&kiln_round(&[]), 1.0, 1)), 0);
    let specks = inside(&one_stamp(&kiln_round(&[(key::SPECKLE, 50.0)]), 1.0, 1));
    assert!((40..200).contains(&specks), "about 42 % of 256 pixels left empty, got {specks}");
}

#[test]
fn a_stamp_softens_with_its_own_hardness() {
    let b = kiln_round(&[]);
    let (crisp, soft) = (one_stamp(&b, 1.0, 1), one_stamp(&b, 0.0, 1));
    // 4 px in from the edge.
    assert!(crisp[32 * 64 + 48] > 0.99 && soft[32 * 64 + 48] < 0.5);
}

#[test]
fn the_hardness_dynamic_softens_a_light_touch() {
    use super::super::settings::{Dyn, PRESS};
    let mut b = kiln_round(&[]);
    b.vals.d.insert(key::HARDNESS_DYN.0.into(), Dyn { src: PRESS, min: 0.0, ..Dyn::default() });
    let look = Look { main: [0.0; 3], second: [0.0; 3], bg: 0 };
    let hard_at = |p: f32| {
        let pt = Pt { x: 30.0, y: 30.0, p, tilt: 0.0, az: 0.0, speed: 0.0, ..Pt::default() };
        let mut out = vec![];
        Planner::new(&b, 1.0, 1, None, 100).walk(&b, &look, pt, pt, &|_, _| [1.0; 4], &mut out);
        out[0].hard
    };
    assert!(hard_at(1.0) > 0.99 && hard_at(0.2) < 0.3);
}

/// A straight 300 px stroke of `b`, coverage across it at x (pixels from y 10 to 70).
fn across_stroke(b: &Brush, x: usize) -> Vec<f32> {
    let look = Look { main: [0.0; 3], second: [0.0; 3], bg: 0 };
    let stroke: Vec<Pt> =
        (0..=60).map(|i| Pt { x: 20.0 + i as f32 * 5.0, y: 40.0, p: 1.0, tilt: 0.0, az: 0.0, speed: 0.0, ..Pt::default() }).collect();
    let dabs = plan_strokes(b, 340.0, 80.0, 1.0, &look, &[stroke]);
    let pics = Pics::new(b.mask(0), b.mask(1), b.mask(2));
    let mut buf = Buf::new(340, 80);
    paint(b, &pics, &mut buf, &dabs[0]);
    (10..70).map(|y| buf.get(x, y).map_or(0.0, |p| p.a)).collect()
}

#[test]
fn bristles_leave_separate_streaks_and_can_run_dry() {
    let hairs = [(key::BRISTLES_ON, 1.0), (key::BRISTLE_COUNT, 12.0), (key::BRISTLE_SIZE, 4.0), (key::BRISTLE_JIT, 0.0)];
    // Light-dark-light runs across the stroke: a plain round brush is one solid band.
    let runs = |c: &[f32]| c.windows(2).filter(|w| (w[0] > 0.5) != (w[1] > 0.5)).count();
    assert_eq!(runs(&across_stroke(&kiln_round(&[]), 150)), 2);
    let streaks = across_stroke(&kiln_round(&hairs), 150);
    assert!(runs(&streaks) >= 6, "separate hairs: {streaks:?}");
    let mut dry = hairs.to_vec();
    dry.push((key::BRISTLE_DRY, 100.0));
    let dry = kiln_round(&dry);
    let paint = |x| across_stroke(&dry, x).iter().sum::<f32>();
    assert!(paint(300) < paint(30) * 0.2, "the hairs run out of paint along the stroke");
}

/// How many stamps a straight 200 px line of `b` gets.
fn stamps(b: &Brush, pts: &[Pt]) -> Vec<Dab> {
    let look = Look { main: [0.0; 3], second: [1.0; 3], bg: 0 };
    plan_strokes(b, 300.0, 100.0, 1.0, &look, &[pts.to_vec()]).remove(0)
}
fn line(n: usize, p: f32) -> Vec<Pt> {
    (0..n).map(|i| Pt { x: 20.0 + i as f32 * 4.0, y: 50.0, p, ..Pt::default() }).collect()
}

#[test]
fn the_spacing_sensor_spaces_a_light_touch_closer() {
    let mut b = kiln_round(&[(key::SPACING, 50.0), (key::SIZE, 20.0)]);
    let plain = stamps(&b, &line(50, 0.3)).len();
    b.vals.d.insert(key::SPACING_DYN.0.into(), Dyn { src: PRESS, min: 0.25, ..Dyn::default() });
    assert!(stamps(&b, &line(50, 0.3)).len() > plain, "a light press is spaced at a share of the gap");
}

#[test]
fn auto_spacing_is_denser_on_small_brushes() {
    let small = kiln_round(&[(key::SPACING, 50.0), (key::SIZE, 6.0)]);
    let mut auto = small.clone();
    auto.vals.set(key::SPACING_AUTO, 1.0);
    assert!(stamps(&auto, &line(50, 1.0)).len() > stamps(&small, &line(50, 1.0)).len());
}

#[test]
fn a_thin_tip_drawn_across_its_width_is_spaced_closer_unless_isotropic() {
    let mut b = kiln_round(&[(key::SPACING, 50.0), (key::SIZE, 20.0), (key::ROUNDNESS, 20.0), (key::ANGLE, 90.0)]);
    b.vals.set(key::SPACING_ISO, 0.0);
    let thin = stamps(&b, &line(50, 1.0)).len();
    b.vals.set(key::SPACING_ISO, 1.0);
    assert!(thin > stamps(&b, &line(50, 1.0)).len());
}

#[test]
fn the_new_sensors_read_the_stroke() {
    let k = |x: f32| Dyn { src: x as u32, min: 0.0, ..Dyn::default() };
    let at = |pin: f32, dist: f32, time: f32| Pt { p: 0.1, pin, dist, time, fuzz: 0.5, ..Pt::default() };
    let f = |src: u32, pt: &Pt| dynf(k(src as f32), pt, 0.5, 0, 10.0);
    use crate::gfx::brush::settings::{DIST, FUZZ_STROKE, PRESS_IN, TIME};
    assert!(f(PRESS_IN, &at(0.9, 0.0, 0.0)) > f(PRESS_IN, &at(0.2, 0.0, 0.0)));
    assert!(f(DIST, &at(0.0, 0.1, 0.0)) > f(DIST, &at(0.0, 0.9, 0.0)));
    assert!(f(TIME, &at(0.0, 0.0, 0.2)) > f(TIME, &at(0.0, 0.0, 2.5)));
    assert!((f(FUZZ_STROKE, &at(0.0, 0.0, 0.0)) - 0.75).abs() < 1e-5);
}

#[test]
fn pressure_in_keeps_the_most_pressure_of_the_stroke() {
    let mut b = kiln_round(&[(key::SPACING, 100.0), (key::SIZE, 20.0)]);
    b.vals.d.insert(key::SIZE_DYN.0.into(), Dyn { src: crate::gfx::brush::settings::PRESS_IN, min: 0.0, ..Dyn::default() });
    let mut pts = line(30, 1.0);
    for p in &mut pts[10..] {
        p.p = 0.1;
    }
    let dabs = stamps(&b, &pts);
    let last = dabs.last().map_or(0.0, |d| d.r);
    assert!(last > 8.0, "lightening the pen leaves the size at the firmest press, got {last}");
}

#[test]
fn the_dual_brush_counts_scatters_and_flips_in_kiln_paint() {
    let mut b = kiln_round(&[(key::DUAL_ON, 1.0), (key::DUAL_SPACING, 100.0), (key::DUAL_SIZE, 10.0)]);
    let one = stamps(&b, &line(30, 1.0)).iter().filter(|d| d.dual).count();
    b.vals.set(key::DUAL_COUNT, 3.0);
    b.vals.set(key::DUAL_SCATTER, 200.0);
    b.vals.set(key::DUAL_FLIP, 1.0);
    let many = stamps(&b, &line(30, 1.0));
    let duals: Vec<&Dab> = many.iter().filter(|d| d.dual).collect();
    assert_eq!(duals.len(), one * 3);
    assert!(duals.iter().any(|d| d.fx) && duals.iter().any(|d| !d.fx));
    assert!(duals.iter().any(|d| (d.y - 50.0).abs() > 1.0), "scatter moves stamps off the line");
}

#[test]
fn sharpness_cuts_the_soft_edge_of_a_stamp() {
    let soft = kiln_round(&[(key::HARDNESS, 0.0)]);
    let before = one_stamp(&soft, 0.0, 1);
    let mut sharp = soft.clone();
    sharp.vals.set(key::SHARPNESS, 50.0);
    let after = one_stamp(&sharp, 0.0, 1);
    let partial = |v: &[f32]| v.iter().filter(|a| **a > 0.05 && **a < 0.95).count();
    assert!(partial(&after) < partial(&before) / 2, "{} against {}", partial(&after), partial(&before));
}

#[test]
fn darken_takes_the_colour_towards_black() {
    let mut b = kiln_round(&[]);
    let look = Look { main: [0.8, 0.6, 0.4], second: [1.0; 3], bg: 0 };
    let pts = line(5, 1.0);
    let first = |b: &Brush| plan_strokes(b, 300.0, 100.0, 1.0, &look, &[pts.clone()])[0][0].col;
    let plain = first(&b);
    b.vals.set(key::DARKEN, 100.0);
    let dark = first(&b);
    assert!(plain[0] > 0.7 && dark.iter().all(|v| *v < 0.01), "{plain:?} {dark:?}");
}

#[test]
fn build_up_lets_a_stroke_cover_more_than_its_opacity() {
    let mut b = kiln_round(&[(key::OPACITY, 40.0), (key::FLOW, 100.0)]);
    let cap = |b: &Brush| stamps(b, &line(5, 1.0))[0].cap;
    assert!((cap(&b) - 0.4).abs() < 1e-5);
    b.vals.set(key::PAINT_MODE, 1.0);
    let d = stamps(&b, &line(5, 1.0))[0];
    assert_eq!(d.cap, 1.0);
    assert!((d.alpha - 0.4).abs() < 1e-5, "opacity moves into each stamp: {}", d.alpha);
}

#[test]
fn the_photoshop_height_modes_are_in_the_list_after_the_old_ones() {
    use crate::gfx::brush::settings::TEX_BLENDS;
    assert_eq!(TEX_BLENDS[12], "Hard mix softer");
    assert_eq!(&TEX_BLENDS[13..15], ["Height (strong)", "Linear height (strong)"]);
    assert_eq!(&TEX_BLENDS[15..], ["Lightness map", "Gradient map"]);
}

/// The colour (straight, 0 to 1) of pixel (x, y) of a stamp, or None where it laid nothing.
fn colour_at(buf: &mut Buf, x: usize, y: usize) -> Option<[f32; 3]> {
    buf.get(x, y).filter(|p| p.a > 0.01).map(|p| p.c.map(|v| v / p.a))
}
fn partial(v: &[f32]) -> usize {
    v.iter().filter(|a| **a > 0.05 && **a < 0.95).count()
}
fn pics_of(b: &Brush) -> Pics {
    Pics::of(b)
}

#[test]
fn spikes_cut_notches_into_the_round_tip() {
    let ring = |c: &[f32]| -> Vec<f32> {
        (0..48)
            .map(|k| {
                let a = k as f32 / 48.0 * std::f32::consts::TAU;
                c[((32.0 + a.sin() * 19.0) as usize) * 64 + (32.0 + a.cos() * 19.0) as usize]
            })
            .collect()
    };
    let plain = ring(&one_stamp(&kiln_round(&[]), 1.0, 1));
    assert!(plain.iter().all(|&v| v > 0.4));
    let star = ring(&one_stamp(&kiln_round(&[(key::TIP_SPIKES, 5.0)]), 1.0, 1));
    assert!(star.iter().any(|&v| v < 0.1) && star.iter().any(|&v| v > 0.9), "points and notches: {star:?}");
}

#[test]
fn density_leaves_pixels_of_the_round_tip_empty() {
    let full: f32 = one_stamp(&kiln_round(&[]), 1.0, 1).iter().sum();
    let thin: f32 = one_stamp(&kiln_round(&[(key::TIP_DENSITY, 30.0)]), 1.0, 1).iter().sum();
    assert!(thin < full * 0.5 && thin > full * 0.1, "{thin} of {full}");
}

#[test]
fn a_gaussian_fade_is_solid_in_the_middle_and_gone_at_the_rim() {
    let linear = one_stamp(&kiln_round(&[]), 0.0, 1);
    let gauss = one_stamp(&kiln_round(&[(key::TIP_GAUSS, 1.0)]), 0.0, 1);
    assert!(gauss[32 * 64 + 32] > 0.95 && gauss[32 * 64 + 51] < 0.1);
    assert_ne!(linear, gauss);
}

#[test]
fn a_gradient_map_tip_runs_from_the_brush_colour_to_the_second_colour() {
    let b = kiln_round(&[(key::TIP_MODE, 3.0)]);
    let mut buf = stamp_on(&b, &pics_of(&b), 0.0, 1, 0.0);
    let middle = colour_at(&mut buf, 32, 32).expect("the middle is painted");
    let rim = colour_at(&mut buf, 32 + 15, 32).expect("the rim is painted");
    assert!(middle[0] > 0.9, "full coverage reads the second colour: {middle:?}");
    assert!(rim[0] < middle[0] - 0.2, "a thinner edge is nearer the brush colour: {rim:?}");
}

#[test]
fn a_lightness_map_tip_lightens_where_it_is_solid_and_strength_scales_it() {
    let b = kiln_round(&[(key::TIP_MODE, 2.0)]);
    let mut buf = stamp_on(&b, &pics_of(&b), 0.0, 1, 0.0);
    let middle = colour_at(&mut buf, 32, 32).expect("painted");
    assert!(middle[0] > 0.9, "a black brush goes white where the tip is full: {middle:?}");
    let weak = kiln_round(&[(key::TIP_MODE, 2.0), (key::TIP_LIGHTNESS, 0.0)]);
    let mut buf = stamp_on(&weak, &pics_of(&weak), 0.0, 1, 0.0);
    assert!(colour_at(&mut buf, 32, 32).expect("painted")[0] < 0.01, "no strength leaves the colour");
}

#[test]
fn a_colour_image_tip_paints_the_pictures_own_colours() {
    // Left half red, right half green, fully opaque.
    let px = [255, 0, 0, 255, 0, 255, 0, 255, 255, 0, 0, 255, 0, 255, 0, 255];
    let png = crate::imgfmt::png(2, 2, &px, image::ExtendedColorType::Rgba8).expect("png");
    let mut b = kiln_round(&[(key::TIP_KIND, 0.0), (key::TIP_MODE, 1.0)]);
    b.pics[0].png = png;
    let pics = pics_of(&b);
    assert!(pics.tint.is_some());
    let mut buf = stamp_on(&b, &pics, 1.0, 1, 0.0);
    let left = colour_at(&mut buf, 24, 32).expect("painted");
    let right = colour_at(&mut buf, 40, 32).expect("painted");
    assert!(left[0] > left[1] && right[1] > right[0], "{left:?} {right:?}");
    // Without a coloured mode the tip keeps no colours.
    b.vals.set(key::TIP_MODE, 0.0);
    assert!(pics_of(&b).tint.is_none());
}

#[test]
fn the_lightness_map_texture_mode_tints_pixels_without_cutting_the_stroke() {
    let plain = kiln_round(&[(key::GRAIN_ON, 1.0), (key::GRAIN_BLEND, 15.0), (key::GRAIN_SCALE, 30.0)]);
    let mut buf = stamp_on(&plain, &pics_of(&plain), 1.0, 1, 1.0);
    let covered = (0..64 * 64).filter(|i| buf.get(i % 64, i / 64).is_some_and(|p| p.a > 0.99)).count();
    let flat = one_stamp(&kiln_round(&[]), 1.0, 1).iter().filter(|a| **a > 0.99).count();
    assert_eq!(covered, flat, "the shape stays whole");
    let shades: Vec<f32> = (24..40).filter_map(|x| colour_at(&mut buf, x, 32)).map(|c| c[0]).collect();
    let (lo, hi) = shades.iter().fold((1.0f32, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
    assert!(hi - lo > 0.1, "the texture's light and dark change the colour: {lo} {hi}");
}

#[test]
fn the_gradient_map_texture_mode_stays_between_the_two_colours() {
    let b = kiln_round(&[(key::GRAIN_ON, 1.0), (key::GRAIN_BLEND, 16.0), (key::GRAIN_SCALE, 30.0)]);
    let mut buf = stamp_on(&b, &pics_of(&b), 1.0, 1, 1.0);
    let shades: Vec<f32> = (24..40).filter_map(|x| colour_at(&mut buf, x, 32)).map(|c| c[0]).collect();
    assert!(shades.iter().all(|v| (0.0..=1.0).contains(v)));
    assert!(shades.iter().any(|v| *v > 0.5) && shades.iter().any(|v| *v < 0.5), "{shades:?}");
}

#[test]
fn a_pattern_colour_source_follows_the_texture_picture() {
    let b = kiln_round(&[(key::COLOR_SRC, 2.0), (key::GRAIN_SCALE, 30.0)]);
    let mut buf = stamp_on(&b, &pics_of(&b), 1.0, 1, 0.0);
    let shades: Vec<f32> = (24..40).filter_map(|x| colour_at(&mut buf, x, 32)).map(|c| c[0]).collect();
    assert!(shades.windows(2).any(|w| (w[0] - w[1]).abs() > 0.02), "{shades:?}");
}

#[test]
fn a_gradient_colour_source_moves_to_the_second_colour_along_the_stroke() {
    let plain = kiln_round(&[]);
    let first = |b: &Brush| stamps(b, &line(60, 1.0))[0].col[0];
    let last = |b: &Brush| stamps(b, &line(60, 1.0)).last().map_or(0.0, |d| d.col[0]);
    assert_eq!(first(&plain), last(&plain));
    let run = kiln_round(&[(key::COLOR_SRC, 1.0)]);
    assert!(last(&run) > first(&run) + 0.05, "{} {}", first(&run), last(&run));
}

#[test]
fn neutral_point_shifts_the_texture_and_cutoff_hardens_it() {
    let depth = |b: &Brush| -> Vec<f32> {
        let mut buf = stamp_on(b, &pics_of(b), 1.0, 1, 1.0);
        (0..64 * 64).map(|i| buf.get(i % 64, i / 64).map_or(0.0, |p| p.a)).collect()
    };
    let base = kiln_round(&[(key::GRAIN_ON, 1.0), (key::GRAIN_SCALE, 30.0)]);
    let dark = {
        let mut b = base.clone();
        b.vals.set(key::GRAIN_NEUTRAL, 90.0);
        b
    };
    assert!(depth(&dark).iter().sum::<f32>() < depth(&base).iter().sum::<f32>(), "a higher neutral point darkens the texture");
    let mut cut = base.clone();
    cut.vals.set(key::GRAIN_CUTOFF, 1.0);
    cut.vals.set(key::GRAIN_CUT_LO, 45.0);
    cut.vals.set(key::GRAIN_CUT_HI, 55.0);
    assert!(partial(&depth(&cut)) < partial(&depth(&base)), "the cutoff leaves fewer in-between pixels");
    cut.vals.set(key::GRAIN_CUTOFF, 2.0);
    assert!(partial(&depth(&cut)) < partial(&depth(&base)), "the brush cutoff does too");
}

#[test]
fn soft_texturing_smooths_the_texture() {
    let rough = |b: &Brush| -> f32 {
        let mut buf = stamp_on(b, &pics_of(b), 1.0, 1, 1.0);
        let row: Vec<f32> = (20..44).map(|x| buf.get(x, 32).map_or(0.0, |p| p.a)).collect();
        row.windows(2).map(|w| (w[0] - w[1]).abs()).sum()
    };
    let base = kiln_round(&[(key::GRAIN_ON, 1.0), (key::GRAIN_SCALE, 20.0)]);
    let mut soft = base.clone();
    soft.vals.set(key::GRAIN_SOFT, 1.0);
    assert!(rough(&soft) < rough(&base), "{} against {}", rough(&soft), rough(&base));
}

#[test]
fn the_tilt_sensors_split_the_lean() {
    use crate::gfx::brush::settings::{ELEV, TILT_DIR, TILT_X, TILT_Y};
    let f = |src: u32, pt: &Pt| dynf(Dyn { src, min: 0.0, ..Dyn::default() }, pt, 0.5, 0, 10.0);
    let lean = |tilt: f32, az: f32| Pt { tilt, az, ..Pt::default() };
    // Leaning right (az 0) is high on X and middling on Y; leaning towards the user (az a quarter turn) is the reverse.
    assert!(f(TILT_X, &lean(0.8, 0.0)) > f(TILT_X, &lean(0.8, std::f32::consts::PI)));
    assert!((f(TILT_Y, &lean(0.8, 0.0)) - 0.5).abs() < 1e-4);
    assert!(f(TILT_Y, &lean(0.8, std::f32::consts::FRAC_PI_2)) > f(TILT_Y, &lean(0.8, -std::f32::consts::FRAC_PI_2)));
    assert!(f(ELEV, &lean(0.1, 0.0)) > f(ELEV, &lean(0.9, 0.0)));
    assert!(f(TILT_DIR, &lean(0.5, 3.0)) > f(TILT_DIR, &lean(0.5, 1.0)));
}

#[test]
fn the_pen_wheel_and_rotation_are_full_without_a_reading() {
    use crate::gfx::brush::settings::{PERSP, ROT, TANG};
    let f = |src: u32, pt: &Pt| dynf(Dyn { src, min: 0.0, ..Dyn::default() }, pt, 0.5, 0, 10.0);
    assert!((f(TANG, &Pt::default()) - 1.0).abs() < 1e-6);
    assert!((f(PERSP, &Pt::default()) - 1.0).abs() < 1e-6);
    assert!(f(TANG, &Pt { tang: 0.2, ..Pt::default() }) < 0.3);
    assert!(f(ROT, &Pt { rot: 0.9, ..Pt::default() }) > f(ROT, &Pt { rot: 0.1, ..Pt::default() }));
}

#[test]
fn inputs_combine_by_the_dynamics_mode_and_each_has_its_own_curve() {
    use crate::gfx::brush::settings::{PRESS, SPEED};
    let pt = Pt { p: 0.5, speed: 0.5, ..Pt::default() };
    let with = |mix: u8| Dyn { src: PRESS | SPEED, min: 0.0, mix, ..Dyn::default() };
    let one = Dyn { src: PRESS, min: 0.0, ..Dyn::default() };
    let at = |d: Dyn| dynf(d, &pt, 0.5, 0, 10.0);
    assert!((at(with(0)) - 0.25).abs() < 1e-5, "multiply");
    assert!((at(with(1)) - 1.0).abs() < 1e-5, "add, held at 1");
    assert!((at(with(2)) - 0.5).abs() < 1e-5, "highest");
    assert!((at(with(3)) - 0.5).abs() < 1e-5, "lowest");
    assert!(at(with(4)).abs() < 1e-5, "difference of equal inputs");
    // A curve of the pressure's own leaves speed alone.
    let mut own = with(0);
    own.own[PRESS.trailing_zeros() as usize] = 2.0;
    assert!((at(own) - 0.125).abs() < 1e-5);
    assert!((at(one) - 0.5).abs() < 1e-5);
}

#[test]
fn lock_and_fan_steer_the_direction_the_tip_follows() {
    let mut b = kiln_round(&[(key::SPACING, 100.0), (key::SIZE, 12.0), (key::ROUNDNESS, 30.0)]);
    b.vals.d.insert(key::ANGLE_DYN.0.into(), Dyn { src: crate::gfx::brush::settings::DIR, ..Dyn::default() });
    // A stroke that goes right, then turns to go down.
    let mut pts: Vec<Pt> = (0..30).map(|i| Pt { x: 10.0 + i as f32 * 4.0, y: 20.0, p: 1.0, ..Pt::default() }).collect();
    pts.extend((1..30).map(|i| Pt { x: 126.0, y: 20.0 + i as f32 * 4.0, p: 1.0, ..Pt::default() }));
    let last_angle = |b: &Brush| stamps(b, &pts).last().map_or(0.0, |d| d.angle);
    let free = last_angle(&b);
    b.vals.set(key::ANGLE_LOCK, 1.0);
    let locked = last_angle(&b);
    assert!((free - locked).abs() > 0.5, "a locked tip keeps the first direction, got {free} and {locked}");
    b.vals.set(key::ANGLE_LOCK, 0.0);
    b.vals.set(key::ANGLE_FAN, 95.0);
    let fanned = last_angle(&b);
    assert!((free - fanned).abs() > 0.05, "a fanned tip trails the line, got {free} and {fanned}");
}

/// A small hard tip covers the share of a pixel's points that lie inside it, and `pixels` leaves none of them out.
#[test]
fn a_small_tip_counts_the_points_inside() {
    for (radius, round, angle) in [(0.4f32, 1.0f32, 0.0f32), (1.7, 1.0, 0.5), (2.2, 0.3, 0.9), (6.0, 0.2, 2.5)] {
        let (sin, cos) = angle.sin_cos();
        let tip = SmallTip::of(radius, round, (sin, cos), 1.0).expect("small and hard");
        let (cx, cy) = (8.37, 8.81);
        for y in 0..17 {
            let inside = tip.row(cx, y as f32 + 0.5 - cy);
            for x in 0..17 {
                let points = (0..SAMPLES * SAMPLES).filter(|i| {
                    let at = |n: usize, k: i32, c: f32| k as f32 + (n as f32 + 0.5) / SAMPLES as f32 - c;
                    let (dx, dy) = (at(i % SAMPLES, x, cx), at(i / SAMPLES, y, cy));
                    (dx * cos + dy * sin).powi(2) + ((dy * cos - dx * sin) / round).powi(2) < radius * radius
                });
                let share = points.count() as f32 / (SAMPLES * SAMPLES) as f32;
                assert_eq!(inside.share(x), share, "{radius} {round} at {x}, {y}");
                assert!(share == 0.0 || inside.pixels().contains(&x), "{radius} {round} at {x}, {y}");
            }
        }
    }
}

#[test]
fn a_row_of_a_round_tip_is_its_pixels() {
    for (round, hard) in [(1.0, 0.2), (0.5, 1.0), (0.5, 0.0)] {
        let turn = 0.6f32.sin_cos();
        let mut row = [9.0; 80];
        tip_cover_row((-40.3, 7.2), 30.0, round, turn, hard, &mut row);
        for (i, got) in row.iter().enumerate() {
            let want = tip_cover(-40.3 + i as f32, 7.2, 30.0, round, turn, hard);
            assert!((got - want).abs() < 1e-5, "{round} {hard} {i}: {got} for {want}");
        }
    }
}
