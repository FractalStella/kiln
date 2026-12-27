use super::*;
use crate::gfx::brush::kiln;
use crate::gfx::brush::live::{Canvas, Group, Stroke};
use crate::gfx::brush::settings::key;

struct Pic {
    w: i32,
    h: i32,
    px: Vec<[u8; 4]>,
}
impl Pic {
    /// Black on the left half, white on the right.
    fn halves() -> Pic {
        let px = (0..32 * 32).map(|i| if i % 32 < 16 { [0, 0, 0, 255] } else { [255, 255, 255, 255] }).collect();
        Pic { w: 32, h: 32, px }
    }
}
impl Canvas for Pic {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    fn get(&self, x: i32, y: i32) -> [u8; 4] {
        self.px[(y * self.w + x) as usize]
    }
    fn put(&mut self, x: i32, y: i32, px: [u8; 4]) {
        self.px[(y * self.w + x) as usize] = px;
    }
}

fn built_in(id: &str) -> Brush {
    kiln::builtins().iter().find(|b| b.uuid == id).cloned().expect("built-in brush")
}

fn stroke(pic: &mut Pic, brush: &Brush, from: (f32, f32), to: (f32, f32)) -> Stroke {
    let mut s = Stroke::new(brush, from, [255, 0, 0], [255, 0, 0], false, false, &Group::new());
    s.dab(pic, from, 1.0, None);
    s.move_to(pic, to, 1.0, None, false);
    s
}

#[test]
fn only_wet_brushes_have_a_wet_model() {
    let mut b = Brush::default();
    assert!(Wet::of(&b).is_none());
    b.vals.set(key::WET_ON, 1.0);
    assert!(Wet::of(&b).is_some());
}

#[test]
fn smudge_drags_black_into_the_white_side() {
    let mut pic = Pic::halves();
    let mut brush = built_in(kiln::SMUDGE);
    brush.vals.set(key::SIZE, 8.0);
    brush.vals.set(key::OPACITY, 100.0);
    brush.vals.set(key::FLOW, 100.0);
    stroke(&mut pic, &brush, (10.0, 16.0), (26.0, 16.0)).finish(&mut pic, None);
    assert!(pic.get(22, 16)[0] < 255, "black was carried across: {:?}", pic.get(22, 16));
    assert_eq!(pic.get(30, 2), [255, 255, 255, 255], "far away is untouched");
}

#[test]
fn blur_softens_an_edge() {
    let mut pic = Pic::halves();
    let mut brush = built_in(kiln::BLUR);
    brush.vals.set(key::SIZE, 10.0);
    brush.vals.set(key::OPACITY, 100.0);
    brush.vals.set(key::FLOW, 100.0);
    stroke(&mut pic, &brush, (16.0, 10.0), (16.0, 22.0)).finish(&mut pic, None);
    let (l, r) = (pic.get(15, 16)[0], pic.get(16, 16)[0]);
    assert!(l > 0 && r < 255, "the edge went grey: {l} {r}");
}

#[test]
fn a_wet_brush_paints_its_colour_and_pulls_in_the_picture() {
    let mut pic = Pic::halves();
    let mut brush = built_in("kiln-builtin-wet-round");
    brush.vals.set(key::SIZE, 8.0);
    brush.vals.set(key::OPACITY, 100.0);
    brush.vals.set(key::FLOW, 100.0);
    stroke(&mut pic, &brush, (4.0, 16.0), (28.0, 16.0));
    let start = pic.get(5, 16);
    assert!(start[0] > 150 && start[1] < 100, "starts as the brush colour: {start:?}");
}

#[test]
fn paint_runs_out_with_distance() {
    let mut b = Brush::default();
    b.vals.set(key::WET_ON, 1.0);
    b.vals.set(key::WET_LOAD, 100.0);
    b.vals.set(key::WET_DRAG, 90.0);
    let mut w = Wet::of(&b).unwrap();
    let under = |_: f32, _: f32| [1.0, 1.0, 1.0, 1.0];
    let first = w.step([1.0, 0.0, 0.0], &under, (0.0, 0.0), 5.0, 0.0);
    let mut last = first;
    for i in 1..200 {
        last = w.step([1.0, 0.0, 0.0], &under, (i as f32 * 2.0, 0.0), 5.0, i as f32 * 2.0);
    }
    assert!(w.carried().unwrap().load < 0.5, "reservoir emptied");
    assert!(last.colour[1] > first.colour[1], "more of the paper's white mixed in: {:?} {:?}", first.colour, last.colour);
}

#[test]
fn a_dry_brush_breaks_up_as_paint_runs_low() {
    let mut b = Brush::default();
    b.vals.set(key::WET_ON, 1.0);
    b.vals.set(key::WET_LOAD, 30.0);
    b.vals.set(key::WET_DRY, 1.0);
    let mut w = Wet::of(&b).unwrap();
    let under = |_: f32, _: f32| [1.0, 1.0, 1.0, 1.0];
    let fresh = w.step([0.0; 3], &under, (0.0, 0.0), 5.0, 0.0);
    let mut late = fresh;
    for i in 1..300 {
        late = w.step([0.0; 3], &under, (i as f32 * 2.0, 0.0), 5.0, i as f32 * 2.0);
    }
    assert!(late.dry > fresh.dry && late.cover < fresh.cover, "{fresh:?} {late:?}");
}

#[test]
fn a_brush_that_is_not_cleaned_resumes_the_old_paint() {
    let mut b = Brush::default();
    b.vals.set(key::WET_ON, 1.0);
    let mut w = Wet::of(&b).unwrap();
    let old = Carry { colour: [0.0, 1.0, 0.0], cover: 1.0, load: 0.4 };
    w.resume(old);
    let under = |_: f32, _: f32| [1.0, 1.0, 1.0, 1.0];
    let out = w.step([1.0, 0.0, 0.0], &under, (0.0, 0.0), 5.0, 0.0);
    assert_eq!(out.colour, old.colour, "the first stamp is the old paint, not the new colour");
}

#[test]
fn a_brush_over_bare_canvas_has_nothing_to_carry() {
    let mut b = Brush::default();
    b.vals.set(key::WET_ON, 1.0);
    b.vals.set(key::WET_LOAD, 0.0);
    let mut w = Wet::of(&b).unwrap();
    let bare = |_: f32, _: f32| [1.0, 1.0, 1.0, 0.0];
    assert_eq!(w.step([1.0, 0.0, 0.0], &bare, (0.0, 0.0), 5.0, 0.0).cover, 0.0);
}

#[test]
fn a_loaded_brush_keeps_covering_bare_canvas() {
    let mut b = Brush::default();
    b.vals.set(key::WET_ON, 1.0);
    b.vals.set(key::WET_LOAD, 100.0);
    let mut w = Wet::of(&b).unwrap();
    let bare = |_: f32, _: f32| [1.0, 1.0, 1.0, 0.0];
    let mut out = w.step([1.0, 0.0, 0.0], &bare, (0.0, 0.0), 5.0, 0.0);
    for i in 1..100 {
        out = w.step([1.0, 0.0, 0.0], &bare, (i as f32 * 2.0, 0.0), 5.0, i as f32 * 2.0);
    }
    assert!(out.cover > 0.6, "still paints after several brush widths on bare canvas: {out:?}");
}

#[test]
fn an_empty_brush_over_bare_canvas_still_fades() {
    let mut b = Brush::default();
    b.vals.set(key::WET_ON, 1.0);
    b.vals.set(key::WET_LOAD, 0.0);
    let mut w = Wet::of(&b).unwrap();
    let paper = |_: f32, _: f32| [1.0, 1.0, 1.0, 1.0];
    let bare = |_: f32, _: f32| [1.0, 1.0, 1.0, 0.0];
    w.step([1.0, 0.0, 0.0], &paper, (0.0, 0.0), 5.0, 0.0);
    let mut out = w.step([1.0, 0.0, 0.0], &bare, (2.0, 0.0), 5.0, 2.0);
    for i in 2..100 {
        out = w.step([1.0, 0.0, 0.0], &bare, (i as f32 * 2.0, 0.0), 5.0, i as f32 * 2.0);
    }
    assert!(out.cover < 0.2, "{out:?}");
}

#[test]
fn damp_paper_dries_over_its_time() {
    let mut d = Damp::default();
    d.add(10, 10, 8, 8, &[1.0; 64], 0.0, 10.0);
    assert!((d.wet(12, 12, 0.0) - 1.0).abs() < 1e-4);
    assert!((d.wet(12, 12, 5.0) - 0.5).abs() < 1e-4, "half dry after half its time");
    assert_eq!(d.wet(12, 12, 10.0), 0.0, "dry once its time is up");
    assert_eq!(d.wet(40, 40, 0.0), 0.0, "dry outside the stroke");
    d.clear();
    assert_eq!(d.wet(12, 12, 0.0), 0.0);
}

#[test]
fn a_stroke_that_does_not_stay_wet_leaves_the_paper_dry() {
    let mut d = Damp::default();
    d.add(0, 0, 4, 4, &[1.0; 16], 0.0, 0.0);
    assert_eq!(d.wet(1, 1, 0.0), 0.0);
}

/// A clear 64 × 32 canvas.
fn clear_pic() -> Pic {
    Pic { w: 64, h: 32, px: vec![[0; 4]; 64 * 32] }
}

fn bleeding_brush(bleed: f32) -> Brush {
    let mut b = Brush::default();
    b.vals.set(key::SIZE, 8.0);
    b.vals.set(key::OPACITY, 100.0);
    b.vals.set(key::FLOW, 100.0);
    b.vals.set(key::BLEED, bleed);
    b
}

/// How far below the stroke (along y = 16, x = 32) paint reaches, in pixels.
fn reach_below(pic: &Pic) -> i32 {
    (16..32).take_while(|&y| pic.get(32, y)[3] > 0).count() as i32
}

#[test]
fn a_bleeding_stroke_runs_past_its_edge_when_the_pen_lifts() {
    let mut plain = clear_pic();
    let mut s = stroke(&mut plain, &bleeding_brush(0.0), (8.0, 16.0), (56.0, 16.0));
    s.finish(&mut plain, None);
    let mut bled = clear_pic();
    let mut s = stroke(&mut bled, &bleeding_brush(100.0), (8.0, 16.0), (56.0, 16.0));
    s.finish(&mut bled, None);
    assert!(reach_below(&bled) > reach_below(&plain), "{} vs {}", reach_below(&bled), reach_below(&plain));
}

#[test]
fn a_bleed_runs_further_into_wet_paper() {
    let brush = bleeding_brush(60.0);
    let mut dry = clear_pic();
    let mut s = stroke(&mut dry, &brush, (8.0, 16.0), (56.0, 16.0));
    s.finish_on(&mut dry, None, &mut Damp::default(), 0.0);
    let mut wet = Damp::default();
    wet.add(0, 0, 64, 32, &[1.0; 64 * 32], 0.0, 30.0);
    let mut soaked = clear_pic();
    let mut s = stroke(&mut soaked, &brush, (8.0, 16.0), (56.0, 16.0));
    s.finish_on(&mut soaked, None, &mut wet, 1.0);
    assert!(reach_below(&soaked) > reach_below(&dry), "{} vs {}", reach_below(&soaked), reach_below(&dry));
}

#[test]
fn a_bleeding_stroke_wets_the_paper_for_its_time() {
    let mut brush = bleeding_brush(50.0);
    brush.vals.set(key::WET_TIME, 4.0);
    let mut pic = clear_pic();
    let mut damp = Damp::default();
    let mut s = stroke(&mut pic, &brush, (8.0, 16.0), (56.0, 16.0));
    s.finish_on(&mut pic, None, &mut damp, 100.0);
    assert!(damp.wet(32, 16, 100.0) > 0.9);
    assert_eq!(damp.wet(32, 16, 104.0), 0.0);
}

/// Two copies of a tap share their paint: the one that finishes last bleeds as far as the first.
#[test]
fn every_copy_of_a_bleeding_stroke_bleeds() {
    let brush = bleeding_brush(100.0);
    let mut pic = clear_pic();
    let group = Group::new();
    let mut copies: Vec<Stroke> = [16.0, 48.0]
        .map(|x| {
            let mut s = Stroke::new(&brush, (x, 16.0), [255, 0, 0], [255, 0, 0], false, false, &group);
            s.dab(&mut pic, (x, 16.0), 1.0, None);
            s
        })
        .into();
    Stroke::finish_together(&mut copies.iter_mut().collect::<Vec<_>>(), &mut pic, None, &mut Damp::default(), 0.0);
    let reach = |x: i32| (16..32).take_while(|&y| pic.get(x, y)[3] > 0).count() as i32;
    let mut dry = clear_pic();
    let mut s = Stroke::new(&bleeding_brush(0.0), (16.0, 16.0), [255, 0, 0], [255, 0, 0], false, false, &Group::new());
    s.dab(&mut dry, (16.0, 16.0), 1.0, None);
    s.finish(&mut dry, None);
    let plain = (16..32).take_while(|&y| dry.get(16, y)[3] > 0).count() as i32;
    assert!(reach(16) > plain && reach(48) > plain, "{} and {} vs {plain} without bleed", reach(16), reach(48));
}

#[test]
fn a_light_touch_picks_up_less_of_the_picture() {
    let mut b = Brush::default();
    b.vals.set(key::WET_ON, 1.0);
    b.vals.set(key::WET_LOAD, 0.0);
    b.vals.set(key::WET_DRAG, 50.0);
    let red = |_: f32, _: f32| [1.0, 0.0, 0.0, 1.0];
    let blue = |_: f32, _: f32| [0.0, 0.0, 1.0, 1.0];
    let run = |pickup: f32| {
        let mut w = Wet::of(&b).unwrap();
        w.set_pickup(pickup);
        w.step([0.0; 3], &red, (0.0, 0.0), 5.0, 0.0);
        w.step([0.0; 3], &blue, (10.0, 0.0), 5.0, 10.0).colour
    };
    let (full, none) = (run(1.0), run(0.0));
    assert!(full[2] > 0.3, "a full touch takes up the blue it passes: {full:?}");
    assert!(none[0] > 0.99 && none[2] < 0.01, "no pickup keeps the red it started with: {none:?}");
}

/// QA-0267: with Paint dynamics a stamp that takes no fresh paint only blends the canvas colour; one that takes it
/// all lays the brush colour.
#[test]
fn a_stamp_without_fresh_paint_only_blends() {
    let mut b = Brush::default();
    b.vals.set(key::WET_ON, 1.0);
    b.vals.set(key::WET_LOAD, 100.0);
    b.vals.set(key::WET_DRAG, 50.0);
    let red = |_: f32, _: f32| [1.0, 0.0, 0.0, 1.0];
    let run = |feed: f32| {
        let mut w = Wet::of(&b).unwrap();
        w.set_feed(feed);
        let mut out = w.step([0.0, 0.0, 1.0], &red, (0.0, 0.0), 5.0, 0.0);
        for i in 1..20 {
            out = w.step([0.0, 0.0, 1.0], &red, (i as f32 * 2.0, 0.0), 5.0, i as f32 * 2.0);
        }
        out.colour
    };
    let (none, all) = (run(0.0), run(1.0));
    assert!(none[0] > 0.95 && none[2] < 0.05, "no fresh paint keeps the canvas red: {none:?}");
    assert!(all[2] > 0.6, "all fresh paint lays the blue: {all:?}");
}

#[test]
fn a_brush_that_never_runs_out_keeps_its_load() {
    let mut b = Brush::default();
    b.vals.set(key::WET_ON, 1.0);
    b.vals.set(key::WET_LOAD, 100.0);
    b.vals.set(key::WET_ENDLESS, 1.0);
    let mut w = Wet::of(&b).unwrap();
    let under = |_: f32, _: f32| [1.0, 1.0, 1.0, 1.0];
    for i in 0..200 {
        w.step([1.0, 0.0, 0.0], &under, (i as f32 * 2.0, 0.0), 5.0, i as f32 * 2.0);
    }
    assert!(w.carried().unwrap().load > 0.99, "still full: {:?}", w.carried());
}

/// QA-0267: the Blending brush lays solid colour under a hard press and blends the canvas under a light one.
#[test]
fn the_blending_brush_covers_when_pressed_and_blends_when_light() {
    let mut brush = kiln::builtins().iter().find(|b| b.name == "Blending brush").cloned().expect("Blending brush");
    brush.vals.set(key::SIZE, 10.0);
    brush.vals.set(key::STABILIZE, 0.0);
    let across = |pressure: f32| {
        let mut pic = Pic { w: 64, h: 32, px: vec![[255, 0, 0, 255]; 64 * 32] };
        let mut s = Stroke::new(&brush, (4.0, 16.0), [0, 0, 255], [0, 0, 255], false, false, &Group::new());
        s.dab(&mut pic, (4.0, 16.0), pressure, None);
        s.move_to(&mut pic, (60.0, 16.0), pressure, None, false);
        s.finish(&mut pic, None);
        pic.get(40, 16)
    };
    let (hard, light) = (across(1.0), across(0.1));
    // Even a hard press blends in a little of the canvas, as Krita's Wet Paint does (owner, 2026-12-21).
    assert!(hard[2] > 200 && hard[0] < 90, "a hard press lays mostly the blue: {hard:?}");
    assert!(light[0] > 150, "a light touch keeps mostly the red under it: {light:?}");
}

#[test]
fn digital_mixing_is_a_plain_average_of_the_srgb_numbers() {
    let mut b = built_in("kiln-builtin-blender");
    b.vals.set(key::MIXING, 0.0);
    let w = Wet::of(&b).unwrap();
    let (yellow, blue) = ([230.0 / 255.0, 190.0 / 255.0, 40.0 / 255.0], [40.0 / 255.0, 90.0 / 255.0, 170.0 / 255.0]);
    let m = w.mix(yellow, blue, 0.5).map(|v| (v * 255.0).round() as i32);
    assert_eq!(m, [135, 140, 105], "yellow meeting blue is a dull green, as in Krita");
}

/// A 48 × 32 picture: `left` up to x = 24, `right` after it.
fn two_sides(left: [u8; 4], right: [u8; 4]) -> Pic {
    Pic { w: 48, h: 32, px: (0..48 * 32).map(|i| if i % 48 < 24 { left } else { right }).collect() }
}

fn smudge() -> Brush {
    let mut b = built_in(kiln::SMUDGE);
    b.vals.set(key::SIZE, 10.0);
    b.vals.set(key::STABILIZE, 0.0);
    b
}

#[test]
fn smudging_an_even_see_through_wash_leaves_it_alone() {
    let wash = [200, 40, 40, 128];
    let mut pic = two_sides(wash, wash);
    stroke(&mut pic, &smudge(), (10.0, 16.0), (38.0, 16.0)).finish(&mut pic, None);
    let got = pic.get(24, 16);
    assert!((0..4).all(|k| got[k].abs_diff(wash[k]) <= 3), "neither thicker nor thinner: {got:?}");
}

#[test]
fn bare_canvas_smudged_over_paint_thins_it_but_keeps_its_colour() {
    let paint = [200, 40, 40, 255];
    let mut pic = two_sides([0; 4], paint);
    stroke(&mut pic, &smudge(), (14.0, 16.0), (30.0, 16.0)).finish(&mut pic, None);
    let got = pic.get(27, 16);
    assert!(got[3] < 255 && got[3] > 60, "some of the paint goes, not all: {got:?}");
    assert!((0..3).all(|k| got[k].abs_diff(paint[k]) <= 6), "what is left keeps its colour: {got:?}");
}

#[test]
fn an_empty_brush_that_picked_up_paint_lays_nothing_on_bare_canvas() {
    let mut b = Brush::default();
    b.vals.set(key::WET_ON, 1.0);
    b.vals.set(key::WET_LOAD, 0.0);
    b.vals.set(key::WET_DRAG, 95.0);
    let mut w = Wet::of(&b).unwrap();
    let under = |x: f32, _: f32| if x < 10.0 { [1.0, 0.0, 0.0, 1.0] } else { [1.0, 1.0, 1.0, 0.0] };
    assert!(w.step([0.0; 3], &under, (0.0, 0.0), 5.0, 0.0).cover > 0.9, "it blends over paint");
    let out = w.step([0.0; 3], &under, (12.0, 0.0), 5.0, 12.0);
    assert!(w.carried().unwrap().cover > 0.0, "it still carries paint");
    assert_eq!(out.cover, 0.0, "but lays none on bare canvas");
}

#[test]
fn a_part_loaded_brush_starts_tinted_by_the_canvas() {
    let first = |load: f32, cover: f32| {
        let mut b = Brush::default();
        b.vals.set(key::WET_ON, 1.0);
        b.vals.set(key::WET_LOAD, load);
        b.vals.set(key::MIXING, 0.0);
        let under = move |_: f32, _: f32| [1.0 - cover, 1.0 - cover, 1.0, cover];
        Wet::of(&b).unwrap().step([1.0, 0.0, 0.0], &under, (0.0, 0.0), 5.0, 0.0).colour
    };
    assert_eq!(first(100.0, 1.0), [1.0, 0.0, 0.0], "a full load is the brush colour");
    let part = first(60.0, 1.0);
    assert!((part[0] - 0.6).abs() < 0.01 && (part[2] - 0.4).abs() < 0.01, "a part load is tinted blue: {part:?}");
    assert_eq!(first(60.0, 0.0), [1.0, 0.0, 0.0], "bare canvas has no colour to give");
}
