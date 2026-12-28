use super::*;
use crate::gfx::brush::kiln;

/// A brush list's sample size and largest brush.
const SIZE: [usize; 2] = [96, 24];
const MAX: f32 = 16.0;

#[test]
fn every_built_in_brush_draws_a_preview_and_sits_in_a_group() {
    for b in kiln::builtins().iter().chain(kiln::retired()) {
        assert!(kiln::GROUPS.contains(&b.group.as_str()), "{} has an unknown group", b.name);
        let px = stroke(b, [255, 255, 255], SIZE, MAX);
        assert!(px.px.chunks(4).any(|c| c[3] > 0), "{} drew nothing", b.name);
    }
}

#[test]
fn smudge_and_blur_previews_show_the_smear_over_stripes() {
    for name in [kiln::SMUDGE, kiln::BLUR] {
        let b = kiln::find(name).unwrap();
        let px = stroke(b, [255, 255, 255], SIZE, MAX);
        let plain = |x: usize, y: usize| px.get(x as i32, y as i32);
        let stripes = (0..SIZE[1]).map(|y| plain(2, y)).collect::<std::collections::HashSet<_>>();
        assert!(stripes.len() >= 2, "{name}: two stripe colours at the edge");
        assert!((0..SIZE[0]).any(|x| (0..SIZE[1]).any(|y| !stripes.contains(&plain(x, y)))), "{name}: the stroke changed the stripes");
    }
}

#[test]
fn brush_samples_are_capped_keeping_the_recently_shown() {
    let ctx = egui::Context::default();
    let tex = |n: usize| ctx.load_texture(format!("t{n}"), egui::ColorImage::filled([1, 1], egui::Color32::WHITE), Default::default());
    let mut p = Previews::default();
    p.put("first".into(), tex(0));
    for n in 1..PREVIEWS_KEPT * 2 {
        p.put(format!("k{n}"), tex(n));
        // Shown every frame: it stays.
        assert!(p.get("first").is_some());
    }
    assert!(p.len() <= PREVIEWS_KEPT);
    assert!(p.get("k1").is_none(), "an old sample not shown since is let go");
}

#[test]
fn a_tip_stamp_shows_the_shape_of_the_tip() {
    let mut b = kiln::default_brush();
    b.vals.set(key::TIP_KIND, 1.0);
    b.vals.set(key::ROUNDNESS, 30.0);
    b.vals.set(key::ANGLE, 0.0);
    let m = tip_stamp(&b, 64);
    let across = (0..64).filter(|x| m.a[32 * 64 + x] > 127).count();
    let down = (0..64).filter(|y| m.a[y * 64 + 32] > 127).count();
    assert!(across > down * 2, "a flat tip is wider than it is tall: {across} by {down}");
}

#[test]
fn every_built_in_brush_has_a_tip_stamp() {
    for b in kiln::builtins() {
        assert!(tip_stamp(b, 64).a.iter().any(|&a| a > 0), "{}", b.name);
    }
}

#[test]
fn a_long_list_makes_its_samples_a_few_at_a_time() {
    let ctx = egui::Context::default();
    let mut p = Previews::default();
    let mut budget = 1;
    let brushes = kiln::builtins();
    assert!(p.budgeted(&ctx, &brushes[0], SIZE, MAX, &mut budget).is_some());
    assert!(p.budgeted(&ctx, &brushes[1], SIZE, MAX, &mut budget).is_none());
    assert!(p.budgeted(&ctx, &brushes[0], SIZE, MAX, &mut budget).is_some(), "a made one costs nothing");
}
