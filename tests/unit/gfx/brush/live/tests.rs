use super::*;
use crate::gfx::brush::settings::key;

const BLUE: [u8; 4] = [0, 25, 204, 255];
const YELLOW: [f32; 3] = [1.0, 0.9, 0.0];

#[test]
fn pigment_mixing_turns_yellow_over_blue_green() {
    let mut mixer = Mixer::default();
    let px = onto(BLUE, YELLOW, 0.5, 0, false, false, BlendSpace::Gamma, Some(&mut mixer));
    assert_eq!(px[3], 255);
    assert!(px[1] > px[0] && px[1] > px[2], "not green: {px:?}");
}

#[test]
fn digital_mixing_is_left_as_it_was() {
    let px = onto(BLUE, YELLOW, 0.5, 0, false, false, BlendSpace::Gamma, None);
    assert!(px[2] < 160 && px[0] > 100, "plain opacity blend: {px:?}");
}

#[test]
fn paint_over_nothing_goes_down_as_it_is() {
    let mut mixer = Mixer::default();
    let px = onto([0; 4], YELLOW, 0.5, 0, false, false, BlendSpace::Gamma, Some(&mut mixer));
    assert_eq!(&px[..3], &[255, 230, 0]);
    assert_eq!(px[3], 128);
}

#[test]
fn pigment_mixing_keeps_a_locked_alpha_and_other_blend_modes() {
    let mut mixer = Mixer::default();
    assert_eq!(onto([10, 20, 30, 77], YELLOW, 0.5, 0, false, true, BlendSpace::Gamma, Some(&mut mixer))[3], 77);
    let multiply = onto(BLUE, YELLOW, 1.0, 2, false, false, BlendSpace::Gamma, Some(&mut mixer));
    assert_eq!(multiply, onto(BLUE, YELLOW, 1.0, 2, false, false, BlendSpace::Gamma, None));
}

#[test]
fn only_brushes_that_ask_mix_like_pigment() {
    let mut b = Brush::default();
    assert!(!pigment_mixing(&b));
    b.vals.set(key::MIXING, 1.0);
    assert!(pigment_mixing(&b));
}

/// The built-in brushes mix digitally, as Krita's do (owner, 2026-12-21), but for the ones like Clip Studio's whose
/// counterparts mix perceptually. A smear always mixes digitally, so none of those smears.
#[test]
fn only_the_brushes_whose_counterparts_mix_like_paint_do() {
    let (pigment, digital): (Vec<&Brush>, Vec<&Brush>) = crate::gfx::brush::kiln::builtins().iter().partition(|b| pigment_mixing(b));
    assert!(pigment.iter().all(|b| b.pack == "clip-studio"), "{:?}", pigment.iter().map(|b| &b.uuid).collect::<Vec<_>>());
    for id in ["kiln-clip-studio-oil-paint", "kiln-clip-studio-pastel", "kiln-clip-studio-paint-and-apply"] {
        assert!(pigment.iter().any(|b| b.uuid == id), "{id} mixes digitally");
    }
    assert!(pigment.iter().all(|b| b.num(key::SMEAR) == 0.0), "a smear mixes digitally whatever the setting says");
    assert!(digital.iter().any(|b| b.uuid == "kiln-clip-studio-g-pen"));
}

/// Hue, Saturation, Colour and Luminosity look at the three channels together: they once painted as Normal.
#[test]
fn a_brush_paints_with_the_blend_modes_that_need_all_three_channels() {
    let paint = |mode: f32| {
        let mut b = crate::gfx::brush::kiln::default_brush();
        b.vals.set(key::BLEND, mode);
        let mut c = BenchCanvas { w: 40, h: 40, px: [200, 60, 60, 255].repeat(40 * 40) };
        let mut s = Stroke::new(&b, (20.0, 20.0), [40, 60, 220], [0; 3], false, false, &Group::new());
        s.dab(&mut c, (20.0, 20.0), 1.0, None);
        s.finish(&mut c, None);
        c.get(20, 20)
    };
    let normal = paint(0.0);
    let modes = crate::gfx::brush::settings::BLENDS;
    for name in ["Hue", "Saturation", "Colour", "Luminosity"] {
        let at = modes.iter().position(|m| *m == name).unwrap_or_else(|| panic!("no blend mode {name}"));
        assert_ne!(paint(at as f32), normal, "{name} paints as Normal");
    }
}

#[test]
fn the_pixel_grid_keeps_neighbours_apart_and_its_bounds() {
    let mut g = Grid::default();
    g.fit(130, 70);
    for (x, y) in [(0, 0), (63, 0), (64, 0), (129, 69), (5, 7)] {
        g.entry(x, y, || [x as u8, y as u8, 0, 255]).unwrap();
    }
    assert_eq!(g.get(5, 7).unwrap().base, [5, 7, 0, 255]);
    assert_eq!(g.get(64, 0).unwrap().base, [64, 0, 0, 255]);
    assert!(g.get(6, 7).is_none());
    assert!(g.entry(130, 0, || [0; 4]).is_none());
    assert_eq!(g.bounds, Some((0, 0, 129, 69)));
}

#[test]
fn a_round_tip_reaches_nothing_past_radius_plus_one() {
    let r = 20.0f32;
    for (dx, dy) in [(21.0, 0.0), (15.0, 15.0), (0.0, -21.5)] {
        assert_eq!(engine::tip_cover(dx, dy, r, 1.0, (0.0, 1.0), 0.0), 0.0);
    }
}

struct BenchCanvas {
    w: i32,
    h: i32,
    px: Vec<u8>,
}
impl Canvas for BenchCanvas {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    fn get(&self, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
    fn open(&mut self, _: &[Span]) -> &mut [[u8; 4]] {
        self.px.as_chunks_mut().0
    }
}

/// Times a pen stroke of every built-in brush, at its own size and at 120 px: milliseconds per pen event (a 120 Hz
/// pen sends one every 8 ms, so more than that lags). `cargo test --profile quick --lib stroke_speed -- --ignored --nocapture`
#[test]
#[ignore]
fn stroke_speed() {
    let only = std::env::var("KILN_BENCH_BRUSH").ok();
    let mut total = 0.0;
    for b in crate::gfx::brush::kiln::builtins() {
        if only.as_deref().is_some_and(|o| !b.name.contains(o)) {
            continue;
        }
        for size in [None, Some(120.0)] {
            let mut b = b.clone();
            if let Some(s) = size {
                b.vals.set(key::SIZE, s);
            }
            let mut c = BenchCanvas { w: 2048, h: 2048, px: vec![255; 2048 * 2048 * 4] };
            let t = std::time::Instant::now();
            let events = 300;
            let mut s = Stroke::new(&b, (200.0, 300.0), [200, 40, 20], [20, 40, 200], false, false, &Group::new());
            s.dab(&mut c, (200.0, 300.0), 0.6, None);
            for i in 1..=events {
                let f = i as f32;
                let at = (200.0 + f * 5.0, 300.0 + (f * 0.05).sin() * 200.0 + f * 2.0);
                s.move_to(&mut c, at, 0.4 + 0.4 * (f * 0.1).sin().abs(), None, true);
            }
            let moving = t.elapsed().as_secs_f64() * 1000.0;
            s.finish(&mut c, None);
            let all = t.elapsed().as_secs_f64() * 1000.0;
            total += all;
            println!(
                "{:>24} {:>5}px  {:>7.2} ms/event  finish {:>7.1} ms",
                b.name,
                b.vals.num(key::SIZE),
                moving / events as f64,
                all - moving
            );
        }
    }
    println!("total {total:.0} ms");
}

#[test]
fn softened_moves_a_pixel_towards_its_blur_by_the_amount() {
    let out = softened([0, 0, 0, 255], [1.0, 1.0, 1.0, 1.0], 0.5);
    assert_eq!(out, [128, 128, 128, 255]);
    assert_eq!(softened([10, 20, 30, 255], [0.0, 0.0, 0.0, 1.0], 0.0), [10, 20, 30, 255]);
}

fn builtin(id: &str) -> Brush {
    crate::gfx::brush::kiln::find(id).cloned().unwrap()
}

#[test]
fn dither_clone_and_heal_are_engine_brushes() {
    use crate::gfx::brush::kiln::{CLONE, DITHER, HEAL};
    assert_eq!(Paints::of(&builtin(DITHER)), Paints::Dither);
    assert_eq!(Paints::of(&builtin(CLONE)), Paints::Clone);
    assert_eq!(Paints::of(&builtin(HEAL)), Paints::Heal);
    assert_eq!(Paints::of(&crate::gfx::brush::kiln::default_brush()), Paints::Colour);
}

#[test]
fn dither_patterns_split_the_two_colours() {
    assert!(dither_main(0, 0.5, 0, 0) && !dither_main(0, 0.5, 1, 0));
    assert!(dither_main(2, 0.5, 5, 0) && !dither_main(2, 0.5, 5, 1));
    assert!(dither_main(3, 0.5, 0, 7) && !dither_main(3, 0.5, 1, 7));
    let share = (0..16).filter(|&i| dither_main(1, 0.25, i % 4, i / 4)).count();
    assert_eq!(share, 4);
}

#[test]
fn healing_moves_the_copy_to_the_colour_around_it() {
    let px = healed([100, 100, 100, 255], [0.6, 0.6, 0.6, 1.0], [0.4, 0.4, 0.4, 1.0]);
    assert_eq!(px, [151, 151, 151, 255]);
    assert_eq!(healed([100, 100, 100, 255], [0.6; 4], [0.0; 4]), [100, 100, 100, 255], "nothing to compare keeps the copy");
}

#[test]
fn a_clone_stroke_copies_the_picture_from_its_source() {
    let (w, h) = (64, 32);
    let mut px = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w / 2 {
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[200, 20, 20, 255]);
        }
    }
    let mut c = BenchCanvas { w, h, px };
    let mut b = builtin(crate::gfx::brush::kiln::CLONE);
    b.vals.set(key::HARDNESS, 100.0);
    let mut s = Stroke::new(&b, (48.0, 16.0), [0, 0, 255], [0, 0, 0], false, false, &Group::new());
    s.copy_from(Source { off: (-32, 0), all: None });
    s.dab(&mut c, (48.0, 16.0), 1.0, None);
    s.finish(&mut c, None);
    let got = c.get(48, 16);
    assert!(got[0] > 150 && got[1] < 120 && got[2] < 120, "the red half is copied, not the brush colour: {got:?}");
    assert_eq!(c.get(63, 0), [255; 4], "outside the tip nothing changes");
}

#[test]
fn linear_light_blends_saturated_colours_without_darkening() {
    let sum = |p: [u8; 4]| p[..3].iter().map(|&v| v as u32).sum::<u32>();
    let linear = onto(BLUE, YELLOW, 0.5, 0, false, false, BlendSpace::Linear, None);
    let gamma = onto(BLUE, YELLOW, 0.5, 0, false, false, BlendSpace::Gamma, None);
    assert!(sum(linear) > sum(gamma), "{linear:?} vs {gamma:?}");
    // Opaque paint lands as itself: 0.8 is exactly code 204 (YELLOW's 0.9 sits half way between two codes).
    assert_eq!(onto(BLUE, [1.0, 0.8, 0.0], 1.0, 0, false, false, BlendSpace::Linear, None)[..3], [255, 204, 0]);
}

/// Draws the same strokes with every built-in brush into one picture, to judge stroke quality by eye (edges, spacing,
/// curves from sparse pen events). Writes `KILN_SHEET` (a PNG path).
/// `KILN_SHEET=/tmp/sheet.png cargo test --profile quick --lib stroke_sheet -- --ignored`
#[test]
#[ignore]
fn stroke_sheet() {
    let Ok(path) = std::env::var("KILN_SHEET") else { return };
    let brushes = crate::gfx::brush::kiln::builtins();
    let (w, row) = (1500, 150);
    let h = row * brushes.len() as i32;
    let mut c = BenchCanvas { w, h, px: vec![255; (w * h * 4) as usize] };
    for (i, b) in brushes.iter().enumerate() {
        let y0 = (i as i32 * row) as f32 + row as f32 * 0.5;
        // Left: a wave sent as a mouse sends it at speed (about 30 px between events). Right: the same wave, finely.
        for (x0, step) in [(40.0f32, 30.0f32), (780.0, 2.0)] {
            let n = (660.0 / step) as i32;
            let at = |k: i32| {
                let t = k as f32 / n as f32;
                ((x0 + t * 660.0, y0 + (t * 9.0).sin() * 45.0), (t * std::f32::consts::PI).sin() * 0.9 + 0.1)
            };
            let mut s = Stroke::new(b, at(0).0, [30, 30, 40], [200, 60, 30], false, false, &Group::new());
            s.dab(&mut c, at(0).0, at(0).1, None);
            for k in 1..=n {
                let (p, pr) = at(k);
                s.move_to(&mut c, p, pr, None, k < n);
            }
            s.finish(&mut c, None);
        }
    }
    image::save_buffer(&path, &c.px, w as u32, h as u32, image::ExtendedColorType::Rgba8).unwrap();
}

/// Draws every built-in brush in a cell of a two-column sheet, in their groups' order, to show the default set: a
/// wave whose pressure rises and falls, and a zig-zag patch for texture. Blending brushes go over two stripes of
/// colour. Writes `KILN_SET_SHEET` (a PNG path) and prints each cell's brush, row by row, for the labels.
/// `KILN_SET_ONLY` (brush names split by commas) draws only those, one per row and in that order, and
/// `KILN_SET_PRESSURE` holds the pen at one pressure, as a mouse does (to set beside another program's strokes), and
/// `KILN_SET_DIGITAL` mixes every brush's colours digitally instead of like pigment.
/// `KILN_SET_SHEET=/tmp/set.png cargo test --profile quick --lib brush_set_sheet -- --ignored --nocapture`
#[test]
#[ignore]
fn brush_set_sheet() {
    let Ok(path) = std::env::var("KILN_SET_SHEET") else { return };
    let all = crate::gfx::brush::kiln::builtins();
    let brushes: Vec<&Brush> = match std::env::var("KILN_SET_ONLY") {
        Ok(only) => only.split(',').filter_map(|n| all.iter().find(|b| b.name == n.trim())).collect(),
        Err(_) => all.iter().collect(),
    };
    let fixed: Option<f32> = std::env::var("KILN_SET_PRESSURE").ok().and_then(|p| p.parse().ok());
    // `KILN_SET_PRESSURE=ramp`: the wave goes from the lightest touch to a full press, to show pressure blending.
    let ramp = std::env::var("KILN_SET_PRESSURE").is_ok_and(|p| p == "ramp");
    let cols = if brushes.len() < all.len() { 1 } else { 2 };
    let (cw, ch) = (720i32, 130i32);
    let rows = (brushes.len() as i32 + cols - 1) / cols;
    let (w, h) = (cw * cols, ch * rows);
    // A clear layer, as Paint draws on, laid over cream paper at the end.
    let mut c = BenchCanvas { w, h, px: vec![0; (w * h * 4) as usize] };
    let hard = crate::gfx::brush::kiln::default_brush();
    let draw = |c: &mut BenchCanvas, b: &Brush, pts: &[((f32, f32), f32)], col: [u8; 3]| {
        let mut s = Stroke::new(b, pts[0].0, col, [240, 200, 60], false, false, &Group::new());
        s.dab(c, pts[0].0, pts[0].1, None);
        for (k, &(p, pr)) in pts.iter().enumerate().skip(1) {
            s.move_to(c, p, pr, None, k + 1 < pts.len());
        }
        s.finish(c, None);
    };
    for (i, b) in brushes.iter().enumerate() {
        let (x0, y0) = ((i as i32 % cols * cw) as f32, (i as i32 / cols * ch) as f32);
        println!("{} {} {}", i as i32 / cols, i as i32 % cols, b.name);
        let blends = engine::carries_no_paint(b)
            || (b.vals.on(key::WET_ON) && (b.vals.on(key::WET_ENDLESS) || b.name.contains("Mixer") || b.name == "Blending brush"));
        if blends || b.vals.num(key::PAINTS) >= 2.0 {
            let mut stripe = hard.clone();
            stripe.vals.set(key::SIZE, 34.0);
            for (dy, col) in [(48.0, [230u8, 190, 40]), (82.0, [40, 90, 170])] {
                draw(&mut c, &stripe, &[((x0 + 20.0, y0 + dy), 1.0), ((x0 + 700.0, y0 + dy), 1.0)], col);
            }
        }
        let col = match b.group.as_str() {
            "Paint" | "Wet and blend" | "Watercolour" | "Chalk and charcoal" | "Texture and effects" => [150, 60, 40],
            _ => [35, 40, 70],
        };
        let mut b = (*b).clone();
        b.vals.set(key::STABILIZE, 0.0);
        if std::env::var("KILN_SET_DIGITAL").is_ok() {
            b.vals.set(key::MIXING, 0.0);
        }
        // `KILN_SET_VALS="Smudge:smear=100,size=20;Blender:wet_blur=40"` tries settings without a rebuild.
        for part in std::env::var("KILN_SET_VALS").unwrap_or_default().split(';') {
            let Some((name, vals)) = part.split_once(':') else { continue };
            if name.trim() != b.name {
                continue;
            }
            for kv in vals.split(',') {
                if let Some((k, v)) = kv.split_once('=') {
                    let k: &'static str = Box::leak(k.trim().to_string().into_boxed_str());
                    b.vals.set(crate::gfx::brush::settings::Key(k), v.trim().parse().unwrap_or(0.0));
                }
            }
        }
        let size = b.vals.num(key::SIZE).min(46.0);
        b.vals.set(key::SIZE, size);
        // A wave over 440 px in 2 px steps, its pressure rising and falling.
        let n = 220;
        let wave: Vec<_> = (0..=n)
            .map(|k| {
                let t = k as f32 / n as f32;
                (
                    (x0 + 30.0 + t * 420.0, y0 + 65.0 + (t * 7.0).sin() * 28.0),
                    if ramp { 0.05 + 0.95 * t } else { fixed.unwrap_or((t * std::f32::consts::PI).sin() * 0.85 + 0.15) },
                )
            })
            .collect();
        draw(&mut c, &b, &wave, col);
        // A zig-zag patch at a steady, middling pressure.
        let zig: Vec<_> = (0..=120)
            .map(|k| {
                let t = k as f32 / 120.0;
                let up = (t * 12.0).fract();
                let y = if (t * 12.0) as i32 % 2 == 0 { up } else { 1.0 - up };
                ((x0 + 490.0 + t * 200.0, y0 + 30.0 + y * 70.0), fixed.unwrap_or(0.6))
            })
            .collect();
        draw(&mut c, &b, &zig, col);
    }
    for px in c.px.chunks_mut(4) {
        let a = px[3] as f32 / 255.0;
        for (k, paper) in [250.0f32, 247.0, 240.0].into_iter().enumerate() {
            px[k] = (px[k] as f32 * a + paper * (1.0 - a)).round() as u8;
        }
        px[3] = 255;
    }
    image::save_buffer(&path, &c.px, w as u32, h as u32, image::ExtendedColorType::Rgba8).unwrap();
}

fn pt(x: f32, y: f32) -> Pt {
    Pt { x, y, p: 1.0, ..Pt::default() }
}

#[test]
fn the_curve_between_pen_points_runs_through_them_and_bends_towards_the_next() {
    let (p0, p1, p2, p3) = (pt(0.0, 0.0), pt(10.0, 0.0), pt(20.0, 10.0), pt(20.0, 20.0));
    let at = |t| catmull_rom(p0, p1, p2, p3, t);
    let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
    assert!(near(at(0.0), (10.0, 0.0)) && near(at(1.0), (20.0, 10.0)));
    // Halfway it bulges past the straight line's midpoint (15, 5), towards the turn.
    let (x, y) = at(0.5);
    assert!(x - y > 10.0 - 1e-3 && x > 15.0);
    // Points on one line stay on it.
    let (_, y) = catmull_rom(pt(0.0, 0.0), pt(5.0, 0.0), pt(30.0, 0.0), pt(31.0, 0.0), 0.3);
    assert!(y.abs() < 1e-4);
}

/// Every frame the paint reaches the pointer, though the stabilizer holds the line back and its last piece waits for the
/// next point. That is a guess and leaves nothing behind: the finished stroke is the one drawn without ever showing it,
/// with mirrored copies that cross too.
#[test]
fn the_paint_reaches_the_pointer_and_the_guess_leaves_nothing_behind() {
    let untouched = patchwork(260, 150);
    for b in crate::gfx::brush::kiln::builtins() {
        let mut b = b.clone();
        b.vals.set(key::SIZE, 30.0);
        b.vals.set(key::STABILIZE, 50.0);
        let draw = |guess: bool| {
            let group = Group::new();
            group.with(|g| g.seed = 7);
            let mut c = patchwork(260, 150);
            // The second copy is the first one mirrored top to bottom.
            let at = |k: usize, (x, y): (f32, f32)| if k == 0 { (x, y) } else { (x, 150.0 - y) };
            let start = (30.0, 40.0);
            let mut copies = [0, 1].map(|k| Stroke::new(&b, at(k, start), [200, 40, 20], [20, 40, 200], false, false, &group));
            for (k, s) in copies.iter_mut().enumerate() {
                s.dab(&mut c, at(k, start), 0.8, None);
            }
            let pen = [(70.0, 50.0), (110.0, 90.0), (160.0, 60.0), (220.0, 100.0)];
            for p in pen {
                copies.iter_mut().enumerate().for_each(|(k, s)| s.follow(&mut c, at(k, p), 0.8, None, true));
                if guess {
                    Stroke::show_together(&mut copies.iter_mut().collect::<Vec<_>>(), &mut c, None);
                } else {
                    copies[0].show_laid(&mut c);
                }
            }
            let near = (212..229).flat_map(|x| (92..109).map(move |y| (x, y)));
            let there = near.filter(|&(x, y)| c.get(x, y) != untouched.get(x, y)).count();
            copies.iter_mut().enumerate().for_each(|(k, s)| s.follow(&mut c, at(k, pen[3]), 0.8, None, false));
            Stroke::finish_together(&mut copies.iter_mut().collect::<Vec<_>>(), &mut c, None, &mut Damp::default(), 0.0);
            (there, c.px)
        };
        let ((shown, with), (waiting, without)) = (draw(true), draw(false));
        if b.uuid == crate::gfx::brush::kiln::DEFAULT {
            assert!(shown > 150 && waiting == 0, "{shown} and {waiting} pixels painted at the pointer");
        }
        // The box blur's running sums round differently from another start, so a colour step of one is the same.
        let worst = with.iter().zip(&without).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(worst <= Some(1), "{}: {worst:?} steps apart", b.name);
    }
}

/// A brush of hairs lays the same paint whether the pen's points come one a frame or all in one, also with hairs that
/// pick up paint or run dry and with several tips at once.
#[test]
fn hairs_do_not_depend_on_the_frames_the_points_came_in() {
    let picks_up = crate::gfx::brush::kiln::find("kiln-builtin-streaky-bristles").unwrap().clone();
    let mut runs_dry = crate::gfx::brush::kiln::builtins().iter().find(|b| b.num(key::BRISTLE_DRY) > 0.0).unwrap().clone();
    runs_dry.vals.set(key::BRISTLE_DRY, 95.0);
    runs_dry.vals.set(key::COUNT, 3.0);
    for mut b in [picks_up, runs_dry] {
        b.vals.set(key::SIZE, 24.0);
        let draw = |a_frame: usize| {
            let group = Group::new();
            group.with(|g| g.seed = 7);
            let mut c = patchwork(260, 150);
            let mut s = Stroke::new(&b, (30.0, 40.0), [200, 40, 20], [20, 40, 200], false, false, &group);
            s.dab(&mut c, (30.0, 40.0), 0.8, None);
            for i in 1..=24 {
                let t = i as f32;
                s.follow(&mut c, (30.0 + t * 8.0, 75.0 + (t * 0.4).sin() * 35.0), 0.8, None, false);
                if i % a_frame == 0 {
                    s.show_frame(&mut c, None);
                }
            }
            s.finish(&mut c, None);
            c.px
        };
        assert!(draw(1) == draw(24), "{}", b.name);
    }
}

/// A copy that starts while another's tail stands keeps its first stamp, though both lie in one tile.
#[test]
fn a_copy_started_beside_a_tail_keeps_its_first_stamp() {
    let mut b = builtin("kiln-builtin-hard-round");
    b.vals.set(key::SIZE, 10.0);
    b.vals.set(key::SPACING, 400.0);
    let group = Group::new();
    let mut c = BenchCanvas { w: 200, h: 60, px: vec![255; 200 * 60 * 4] };
    let mut copies = [15.0, 45.0].map(|y| {
        let mut s = Stroke::new(&b, (20.0, y), [0; 3], [0; 3], false, false, &group);
        s.dab(&mut c, (20.0, y), 1.0, None);
        s.move_to(&mut c, (150.0, y), 1.0, None, false);
        s
    });
    Stroke::finish_together(&mut copies.iter_mut().collect::<Vec<_>>(), &mut c, None, &mut Damp::default(), 0.0);
    assert_ne!(c.get(20, 15), [255; 4]);
    assert_ne!(c.get(20, 45), [255; 4]);
}

/// The memory kept for the next frame's tail is no more than the last tail's, however long the stroke.
#[test]
fn a_long_stroke_does_not_hoard_tiles() {
    let mut b = builtin("kiln-builtin-hard-round");
    b.vals.set(key::SIZE, 60.0);
    let mut c = BenchCanvas { w: 2000, h: 200, px: vec![255; 2000 * 200 * 4] };
    let mut s = Stroke::new(&b, (50.0, 100.0), [0; 3], [0; 3], false, false, &Group::new());
    s.dab(&mut c, (50.0, 100.0), 1.0, None);
    for x in 6..190 {
        s.move_to(&mut c, (x as f32 * 10.0, 100.0), 1.0, None, false);
        let kept = s.group.with(|g| g.spare.len());
        assert!(kept <= 12, "{kept} tiles at {x}");
    }
}

/// An airbrush that rests keeps its paint at the pointer, though the stabilizer holds the line back.
#[test]
fn a_resting_airbrush_still_reaches_the_pointer() {
    let mut b = builtin("kiln-builtin-hard-round");
    b.vals.set(key::SIZE, 10.0);
    b.vals.set(key::STABILIZE, 80.0);
    b.vals.set(key::BUILD_UP, 1.0);
    let mut c = BenchCanvas { w: 200, h: 60, px: vec![255; 200 * 60 * 4] };
    let mut s = Stroke::new(&b, (20.0, 30.0), [0; 3], [0; 3], false, false, &Group::new());
    s.dab(&mut c, (20.0, 30.0), 1.0, None);
    s.move_to(&mut c, (150.0, 30.0), 1.0, None, true);
    assert_ne!(c.get(150, 30), [255; 4]);
    s.dab(&mut c, s.pen, 1.0, None);
    s.show_frame(&mut c, None);
    assert_ne!(c.get(150, 30), [255; 4]);
}

#[test]
fn lifting_the_pen_draws_the_last_piece_once() {
    let b = crate::gfx::brush::kiln::find("kiln-builtin-airbrush").cloned().unwrap();
    let draw = |finishes: usize| {
        let mut c = BenchCanvas { w: 200, h: 60, px: vec![255; 200 * 60 * 4] };
        let mut s = Stroke::new(&b, (20.0, 30.0), [0, 0, 0], [0, 0, 0], false, false, &Group::new());
        s.dab(&mut c, (20.0, 30.0), 1.0, None);
        s.move_to(&mut c, (90.0, 30.0), 1.0, None, false);
        s.move_to(&mut c, (180.0, 30.0), 1.0, None, false);
        for _ in 0..finishes {
            s.finish(&mut c, None);
        }
        c.px
    };
    let once = draw(1);
    assert_ne!(&once[(30 * 200 + 175) * 4..][..4], &[255, 255, 255, 255]);
    assert!(draw(2) == once, "a second finish draws nothing more");
}

/// A smearing brush pushes the picture along the stroke: red dragged into blue lands well past the line between.
#[test]
fn smudge_pushes_the_picture_along_the_stroke() {
    let b = builtin(crate::gfx::brush::kiln::SMUDGE);
    assert!(b.vals.num(key::SMEAR) > 0.0);
    let (w, h) = (96, 40);
    let mut c = BenchCanvas { w, h, px: (0..w * h).flat_map(|i| if i % w < 40 { [200, 0, 0, 255] } else { [0, 0, 200, 255] }).collect() };
    let mut s = Stroke::new(&b, (12.0, 20.0), [0, 0, 0], [0, 0, 0], false, false, &Group::new());
    s.dab(&mut c, (12.0, 20.0), 1.0, None);
    for x in (14..=70).step_by(2) {
        s.move_to(&mut c, (x as f32, 20.0), 1.0, None, x < 70);
    }
    s.finish(&mut c, None);
    let px = c.get(55, 20);
    assert!(px[0] > px[2], "red pushed 15 px into the blue: {px:?}");
    assert_eq!(c.get(55, 2), [0, 0, 200, 255], "outside the brush nothing moves");
}

/// A tap leaves a whole stamp with a tapered brush and with a tip that follows the line, once.
#[test]
fn a_tap_leaves_one_whole_stamp() {
    for id in ["kiln-builtin-ink-pen", "kiln-builtin-ribbon-pen", "kiln-builtin-flat-brush", "kiln-builtin-mixer-brush"] {
        let mut b = builtin(id);
        b.vals.set(key::SIZE, 20.0);
        // A clear layer: on white paint a wet brush starts tinted by it, and this counts paint, not its colour.
        let mut c = BenchCanvas { w: 60, h: 60, px: vec![0; 60 * 60 * 4] };
        let mut s = Stroke::new(&b, (30.0, 30.0), [0, 0, 0], [0, 0, 0], false, false, &Group::new());
        s.dab(&mut c, (30.0, 30.0), 0.3, None);
        // A hand never lifts exactly where it landed.
        s.move_to(&mut c, (30.4, 30.3), 1.0, None, false);
        s.finish(&mut c, None);
        let solid = c.px.chunks(4).filter(|p| p[3] > 128).count();
        assert!(solid > 25, "{id}: a tap painted {solid} pixels");
        let once = c.px.clone();
        s.finish(&mut c, None);
        assert!(c.px == once, "{id}: a second finish draws nothing more");
    }
}

/// The first stamp of a tip that follows the line faces the way the stroke goes, not always right.
#[test]
fn a_flat_tip_starts_in_the_direction_of_the_stroke() {
    let mut b = builtin("kiln-builtin-ribbon-pen");
    b.vals.set(key::SIZE, 24.0);
    b.vals.set(key::STABILIZE, 0.0);
    let mut c = BenchCanvas { w: 60, h: 90, px: vec![255; 60 * 90 * 4] };
    let mut s = Stroke::new(&b, (30.0, 20.0), [0, 0, 0], [0, 0, 0], false, false, &Group::new());
    s.dab(&mut c, (30.0, 20.0), 1.0, None);
    // The hand shakes sideways before it sets off.
    s.move_to(&mut c, (30.3, 20.0), 1.0, None, false);
    s.move_to(&mut c, (30.0, 70.0), 1.0, None, false);
    s.finish(&mut c, None);
    assert_eq!(c.get(30, 12), [255, 255, 255, 255], "no spur behind a stroke drawn straight down");
    assert!(c.get(22, 45)[0] < 128, "the ribbon is as wide as the tip");
}

/// A tap with a second tip and a first tip that follows the line lays both: the second alone or neither shows nothing.
#[test]
fn a_tap_with_a_dual_brush_paints() {
    let mut b = builtin("kiln-builtin-ribbon-pen");
    b.vals.set(key::SIZE, 24.0);
    b.vals.set(key::DUAL_ON, 1.0);
    b.vals.set(key::DUAL_SIZE, 40.0);
    b.vals.set(key::DUAL_SCATTER, 0.0);
    b.pics[2].builtin = "Round".into();
    let mut c = BenchCanvas { w: 60, h: 60, px: vec![255; 60 * 60 * 4] };
    let mut s = Stroke::new(&b, (30.0, 30.0), [0, 0, 0], [0, 0, 0], false, false, &Group::new());
    s.dab(&mut c, (30.0, 30.0), 1.0, None);
    s.finish(&mut c, None);
    assert!(c.px.chunks(4).any(|p| p[0] < 128), "the tap painted nothing");
}

/// A picture with many colours and see-through parts, so a pixel read from the wrong place shows.
fn patchwork(w: i32, h: i32) -> BenchCanvas {
    let px = (0..w * h)
        .flat_map(|i| {
            let k = ((i % w / 9 + i / w / 7 * 31) as u32).wrapping_mul(2_654_435_761);
            [(k >> 8) as u8, (k >> 16) as u8, (k >> 24) as u8, if k & 3 == 0 { 90 } else { 255 }]
        })
        .collect();
    BenchCanvas { w, h, px }
}

/// Big stamps are shared out by tiles, small ones by a few rows of a tile; a smooth small one also takes the way of a
/// bristle's hairs (`SmallTip`).
#[test]
fn stamps_laid_on_every_core_match_stamps_laid_in_one_go() {
    for (radius, rough, round) in [(55.0, 60.0, 1.0), (3.0, 60.0, 1.0), (1.4, 0.0, 1.0), (4.0, 0.0, 0.4)] {
        shared_out_matches_in_one_go(radius, rough, round);
    }
}
fn shared_out_matches_in_one_go(radius: f32, rough: f32, round: f32) {
    let mut b = crate::gfx::brush::kiln::find("kiln-builtin-hard-round").unwrap().clone();
    b.vals.set(key::EDGE_ROUGH, rough);
    b.vals.set(key::SPECKLE, 30.0);
    let c = patchwork(300, 200);
    let mut s = Stroke::new(&b, (60.0, 60.0), [200, 40, 20], [20, 40, 200], false, false, &Group::new());
    let mut dabs = vec![];
    for i in 0..12 {
        s.planner.stamp_at(&s.brush, &s.look, pt(20.0 + i as f32 * 23.0, 30.0 + i as f32 * 13.0), &|_, _| [0.0; 4], &mut dabs);
    }
    dabs.iter_mut().for_each(|d| (d.r, d.round, d.angle) = (radius, round, 0.7));
    let clip = Some([10, 5, 270, 190]);
    let (mut one, mut many) = (Grid::default(), Grid::default());
    one.fit(300, 200);
    many.fit(300, 200);
    let touched = engine::paint_on(&s.brush, &s.pics, None, &mut Cells { cells: &mut one, canvas: &c, clip }, &dabs);
    let shared = s.lay_tiles(&mut many, &c, &dabs, clip);
    // Every pixel that got paint is reported, and nothing outside the stamps' boxes.
    let (x0, y0, x1, y1) = touched.expect("some paint");
    let boxes = (x0 as i32, y0 as i32, x1 as i32, y1 as i32);
    assert!(shared.iter().all(|r| overlap(*r, boxes) == Some(*r)), "{shared:?} in {boxes:?}");
    let reported = |x: i32, y: i32| shared.iter().any(|r| overlap(*r, (x, y, x, y)).is_some());
    assert!(s.lay_tiles(&mut many, &c, &[], clip).is_empty());
    assert_eq!(one.bounds, many.bounds);
    for (x, y) in (0..200).flat_map(|y| (0..300).map(move |x| (x, y))) {
        let px = |g: &Grid| g.get(x, y).map(|c| (c.base, c.px));
        assert_eq!(px(&one), px(&many), "at {x}, {y}");
        assert!(px(&one).is_none_or(|(_, px)| px.a == 0.0) || reported(x, y), "{x}, {y} is not reported");
    }
}

/// Paint shows a stroke once a frame, whatever number of points the pen sent in it.
#[test]
fn a_stroke_shown_once_a_frame_is_the_stroke_shown_at_every_point() {
    for b in crate::gfx::brush::kiln::builtins() {
        let mut b = b.clone();
        b.vals.set(key::SIZE, 40.0);
        let draw = |every: usize| {
            let group = Group::new();
            group.with(|g| g.seed = 7);
            let mut c = patchwork(260, 150);
            let mut s = Stroke::new(&b, (40.0, 60.0), [200, 40, 20], [20, 40, 200], false, false, &group);
            if Paints::of(&b).copies() {
                s.copy_from(Source { off: (20, 10), all: None });
            }
            s.dab(&mut c, (40.0, 60.0), 0.6, None);
            for i in 1..=12 {
                s.follow(&mut c, (40.0 + i as f32 * 14.0, 60.0 + (i as f32 * 0.7).sin() * 30.0), 0.7, None, true);
                if i % every == 0 {
                    s.show_frame(&mut c, None);
                }
            }
            s.finish(&mut c, None);
            c.px
        };
        // The box blur's running sums round differently from another start, so a colour step of one is the same.
        let worst = draw(1).iter().zip(draw(4)).map(|(a, b)| a.abs_diff(b)).max();
        assert!(worst <= Some(1), "{}: {worst:?} steps apart", b.name);
    }
}

/// A second opaque stamp on the first changes only its soft rim, so its middle is not shown again: that is most of a
/// big brush's stroke.
#[test]
fn a_big_stamp_on_the_same_paint_does_not_show_its_middle_again() {
    let mut b = builtin("kiln-builtin-hard-round");
    b.vals.set(key::SIZE, 200.0);
    let mut c = BenchCanvas { w: 300, h: 300, px: vec![255; 300 * 300 * 4] };
    let mut s = Stroke::new(&b, (150.0, 150.0), [0; 3], [0; 3], false, false, &Group::new());
    let mut dabs = vec![];
    s.planner.walk(&s.brush, &s.look, pt(150.0, 150.0), pt(150.0, 150.0), &|_, _| [1.0; 4], &mut dabs);
    s.lay(&mut c, &dabs, None);
    let first = s.group.with(|g| std::mem::take(&mut g.laid));
    s.lay(&mut c, &dabs, None);
    let again = s.group.with(|g| std::mem::take(&mut g.laid));
    let shows = |spans: &[Span]| spans.iter().any(|r| overlap(*r, (140, 140, 160, 160)).is_some());
    assert!(shows(&first) && !shows(&again), "{first:?}, then {again:?}");
}

#[test]
fn boxes_far_apart_are_shown_apart_and_near_ones_together() {
    let (a, b, c) = ((0, 0, 10, 10), (14, 0, 20, 10), (100, 100, 110, 110));
    assert_eq!(clusters(&[a, c, b], 2), [(100, 100, 110, 110), (0, 0, 20, 10)]);
    // The two ends touch nothing until the middle one joins them.
    assert_eq!(clusters(&[(0, 0, 4, 4), (20, 0, 24, 4), (6, 0, 18, 4)], 1), [(0, 0, 24, 4)]);
}

/// Mirrored copies paint into one group and are shown together.
#[test]
fn mirrored_copies_shown_once_a_frame_match_copies_shown_at_every_point() {
    for name in ["hard-round", "oil-brush", "palette-knife", "smudge"].map(|n| format!("kiln-builtin-{n}")) {
        let b = crate::gfx::brush::kiln::find(&name).unwrap();
        let draw = |every: usize| {
            let group = Group::new();
            group.with(|g| g.seed = 7);
            let mut c = patchwork(400, 150);
            let at = |i: usize, side: usize| {
                let x = 60.0 + i as f32 * 9.0;
                (if side == 0 { x } else { 400.0 - x }, 50.0 + i as f32 * 4.0)
            };
            let clip = Some([20, 10, 360, 130]);
            let mut copies: Vec<Stroke> =
                (0..2).map(|side| Stroke::new(b, at(0, side), [200, 40, 20], [20, 40, 200], false, false, &group)).collect();
            for i in 0..=12 {
                for (side, s) in copies.iter_mut().enumerate() {
                    s.follow(&mut c, at(i, side), 0.7, clip, true);
                }
                if i % every == 0 {
                    Stroke::show_together(&mut copies.iter_mut().collect::<Vec<_>>(), &mut c, clip);
                }
            }
            Stroke::finish_together(&mut copies.iter_mut().collect::<Vec<_>>(), &mut c, clip, &mut Damp::default(), 0.0);
            c.px
        };
        let worst = draw(1).iter().zip(draw(4)).map(|(a, b)| a.abs_diff(b)).max();
        assert!(worst <= Some(1), "{name}: {worst:?} steps apart");
    }
}

/// What smearing stamps moved goes back into the stroke tile by tile on every core: the same paint as pixel by pixel, a
/// selection cutting it, and pixels no stamp moved stay as they were.
#[test]
fn a_smeared_picture_goes_back_where_it_was() {
    let clip = Some([30, 25, 190, 200]);
    let canvas = patchwork(300, 260);
    let mut grid = Grid::default();
    grid.fit(300, 260);
    let mut cells = Cells { cells: &mut grid, canvas: &canvas, clip };
    let before: Vec<_> = (0..260).map(|y| (0..300).map(|x| cells.shown(x, y)).collect::<Vec<_>>()).collect();
    let mut lifted = Lifted::of(&cells, (5.0, 4.0), (290.0, 255.0));
    let odd = |x: usize, y: usize| (x + y) % 2 == 1;
    // A small stamp and one big enough for every core.
    for area in [(12, 14, 40, 60), (10, 12, 280, 240)] {
        lifted.move_rows(area, &|y, _, line, moved| {
            for (i, (p, moved)) in line.iter_mut().zip(moved).enumerate().filter(|(i, _)| odd(area.0 + i, y)) {
                if p[3] >= 0.0 {
                    (*p, *moved) = ([0.001 * (area.0 + i) as f32, 0.001 * y as f32, 0.0, 1.0], true);
                }
            }
        });
    }
    cells.put_back(&lifted);
    for (x, y) in (0..260).flat_map(|y| (0..300).map(move |x| (x, y))) {
        let stamped = (10..=280).contains(&x) && (12..=240).contains(&y) && odd(x, y) && before[y][x].is_some();
        let there = if stamped { Some([0.001 * x as f32, 0.001 * y as f32, 0.0, 1.0]) } else { before[y][x] };
        assert_eq!(cells.shown(x, y), there, "{x} {y}");
        assert_eq!(cells.cells.get(x as i32, y as i32).is_some(), stamped, "{x} {y}");
    }
}

/// A line of small smearing stamps is lifted in several parts, not as the box around all of it, and every stamp's reach
/// lies in its part.
#[test]
fn a_long_smear_is_lifted_in_parts() {
    let b = builtin("kiln-builtin-smudge");
    let mut planner = Planner::new(&b, 1.0, 1, None, 100_000);
    let mut dabs = vec![];
    let pt = |x: f32, y: f32| Pt { x, y, p: 1.0, ..Pt::default() };
    let look = Look { main: [0.0; 3], second: [1.0; 3], bg: 0 };
    planner.walk(&b, &look, pt(20.0, 20.0), pt(1800.0, 1500.0), &|_, _| [1.0; 4], &mut dabs);
    let runs = super::super::engines::lifted::runs(dabs.iter(), |_| 20.0);
    assert!(runs.len() > 1);
    let mut left = dabs.iter();
    for (n, from, to) in runs {
        assert!((to.0 - from.0) * (to.1 - from.1) < 1780.0 * 1480.0 / 4.0);
        for d in left.by_ref().take(n) {
            assert!(d.x - 20.0 >= from.0 && d.y - 20.0 >= from.1 && d.x + 20.0 <= to.0 && d.y + 20.0 <= to.1);
        }
    }
    assert!(left.next().is_none());
}

/// Smearing and deforming stamps laid in one go, lifted together, do what they do one at a time, each lifted by itself:
/// none reads past the part lifted for it. Flat, rough, turned stamps with second-tip ones between them, over every edge
/// of the canvas and cut by a selection.
#[test]
fn stamps_lifted_together_do_what_each_does_alone() {
    let smudge = builtin("kiln-builtin-smudge");
    let dulling = [(key::SMEAR_MODE, 1.0), (key::SMEAR_RADIUS, 100.0)];
    let mut kinds: Vec<(String, Brush)> = vec![("smudge".into(), smudge.clone()), ("blur".into(), builtin("kiln-builtin-blur"))];
    for (name, set) in [("dulling", &dulling[..]), ("wide", &dulling[1..]), ("dulling its middle", &dulling[..1])] {
        let mut b = smudge.clone();
        set.iter().for_each(|(key, v)| b.vals.set(*key, *v));
        kinds.push((name.into(), b));
    }
    for (mode, name) in super::super::engines::DEFORMS.iter().enumerate().skip(1) {
        let mut b = builtin("kiln-builtin-hard-round");
        b.vals.set(key::DEFORM, mode as f32);
        b.vals.set(key::DEFORM_AMOUNT, 100.0);
        kinds.push((name.to_string(), b));
    }
    let c = patchwork(300, 200);
    let clip = Some([10, 5, 270, 190]);
    for (name, mut b) in kinds {
        b.vals.set(key::EDGE_ROUGH, 60.0);
        b.vals.set(key::SIZE, 90.0);
        b.vals.set(key::DUAL_ON, 1.0);
        let mut s = Stroke::new(&b, (0.0, 0.0), [200, 40, 20], [20, 40, 200], false, false, &Group::new());
        let mut dabs = vec![];
        for i in 0..14 {
            let at = Pt { x: i as f32 * 25.0 - 12.0, y: i as f32 * 17.0 - 10.0, p: 1.0, ..Pt::default() };
            s.planner.stamp_at(&s.brush, &s.look, at, &|_, _| [0.0; 4], &mut dabs);
        }
        for (i, d) in dabs.iter_mut().enumerate() {
            (d.r, d.round, d.angle, d.back) = (45.0, 0.4, 0.7, (-31.0, 22.0));
            d.dual = i % 3 == 2;
        }
        let lay = |dabs: &[engine::Dab], at_once: usize| {
            let mut grid = Grid::default();
            grid.fit(300, 200);
            for dabs in dabs.chunks(at_once) {
                engine::paint_on(&s.brush, &s.pics, None, &mut Cells { cells: &mut grid, canvas: &c, clip }, dabs);
            }
            let cells = Cells { cells: &mut grid, canvas: &c, clip };
            (0..200).flat_map(|y| (0..300).map(move |x| (x, y))).map(|(x, y)| cells.shown(x, y)).collect::<Vec<_>>()
        };
        let (together, alone) = (lay(&dabs, dabs.len()), lay(&dabs, 1));
        assert!(together != lay(&[], 1), "{name} moves something");
        for (i, (a, b)) in together.iter().zip(&alone).enumerate() {
            let same = match (a, b) {
                (Some(a), Some(b)) => (0..4).all(|k| (a[k] - b[k]).abs() < 2e-3),
                (a, b) => a.is_none() == b.is_none(),
            };
            assert!(same, "{name} at {}, {}: {a:?}, alone {b:?}", i % 300, i / 300);
        }
    }
}

/// A stamp's copy of the picture, made row by row, holds what each pixel shows, with gaps past the selection's edge.
/// Its average is the nine points round each pixel, fewer at a gap.
#[test]
fn a_copied_picture_is_what_each_pixel_shows() {
    use super::super::engines::Copied;
    let canvas = patchwork(130, 90);
    for clip in [None, Some([20, 15, 70, 60])] {
        let mut grid = Grid::default();
        grid.fit(130, 90);
        let mut cells = Cells { cells: &mut grid, canvas: &canvas, clip };
        let mut lifted = Lifted::of(&cells, (0.0, 0.0), (129.0, 89.0));
        lifted.move_rows((25, 20, 60, 50), &|_, _, line, moved| {
            line.fill([0.1, 0.2, 0.3, 0.4]);
            moved.fill(true);
        });
        cells.put_back(&lifted);
        let under = Copied::of(&cells, (0.0, 0.0), (129.0, 89.0));
        let shown = |x: i32, y: i32| cells.shown(x.clamp(0, 129) as usize, y.clamp(0, 89) as usize);
        let averaged = under.averaged(5.0, (0.0, 0.0), (129.0, 89.0));
        for (x, y) in (0..90).flat_map(|y| (0..130).map(move |x| (x, y))) {
            assert_eq!(under.shown(x as usize, y as usize), shown(x, y), "{clip:?} {x} {y}");
            let ring = [(0, 0), (5, 0), (4, 4), (0, 5), (-4, 4), (-5, 0), (-4, -4), (0, -5), (4, -4)];
            let there: Vec<_> = ring.iter().filter_map(|(dx, dy)| shown(x + dx, y + dy)).collect();
            let mean = |k: usize| there.iter().map(|p| p[k]).sum::<f32>() / there.len() as f32;
            match averaged.shown(x as usize, y as usize) {
                Some(p) => assert!((0..4).all(|k| (p[k] - mean(k)).abs() < 1e-4), "{clip:?} {x} {y}"),
                None => assert!(there.is_empty(), "{clip:?} {x} {y}"),
            }
        }
        // Only a part of it is the same there.
        let part = under.averaged(5.0, (11.0, 3.0), (88.0, 80.0));
        for (x, y) in (3..81).flat_map(|y| (11..89).map(move |x| (x, y))) {
            assert_eq!(part.shown(x, y), averaged.shown(x, y), "{clip:?} {x} {y}");
        }
    }
}

/// Lifting the pen at the pointer changes nothing (owner, 2026-12-27): what is seen while drawing is the stroke.
#[test]
fn lifting_the_pen_leaves_the_stroke_as_it_was() {
    // A checker lays whole pixels, so its last stamp shows one or two more.
    let apart = ["Pixel art dithering"];
    let builtins = crate::gfx::brush::kiln::builtins();
    // The part shown again round new paint must be as wide as a wet edge and its light reach (`engine::edge_reach`).
    let mut wide_edge = crate::gfx::brush::kiln::default_brush();
    wide_edge.name = "Wide wet edge".into();
    for (key, v) in [(key::WC_ON, 1.0), (key::WC_DARK, 80.0), (key::WC_RANGE, 9.0), (key::WC_BLUR, 5.0), (key::IMPASTO, 60.0)] {
        wide_edge.vals.set(key, v);
    }
    for b in builtins.iter().chain([&wide_edge]).filter(|b| !apart.contains(&b.name.as_str())) {
        let mut b = b.clone();
        b.vals.set(key::SIZE, 24.0);
        let mut c = patchwork(320, 160);
        let mut s = Stroke::new(&b, (40.0, 80.0), [200, 40, 20], [20, 40, 200], false, false, &Group::new());
        s.dab(&mut c, (40.0, 80.0), 0.6, None);
        let at = |i: i32| (40.0 + i as f32 * 12.0, 80.0 + (i as f32 * 0.5).sin() * 30.0);
        for i in 1..=20 {
            s.follow(&mut c, at(i), 0.6, None, true);
            s.show_frame(&mut c, None);
        }
        let seen = c.px.clone();
        // As Paint does when the pen lifts.
        s.follow(&mut c, at(20), 0.6, None, false);
        s.finish(&mut c, None);
        let most = seen.iter().zip(&c.px).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(most <= 2, "{} changed by {most} when the pen lifted", b.name);
    }
}

/// Temporary measurement (QA-0292): the ring against what the eraser really takes, with the real stroke engine.
#[test]
fn ring_against_erased_width() {
    use crate::gfx::brush::engine::pressure_size_factor;
    use crate::gfx::brush::kiln;
    use crate::gfx::brush::seen::ring;
    let mut table = String::from("\nring and erased widths in px, at quarter/half erased\n");
    let brushes = kiln::builtins().iter().filter(|b| b.group == "Airbrush" || b.uuid == kiln::DEFAULT);
    for b in brushes {
        for size in [30.0, 80.0, 200.0] {
            for p in [0.15, 0.4, 1.0] {
                let mut b = b.clone();
                b.vals.set(key::SIZE, size);
                let (w, h) = (500_i32, 260_i32);
                let mut c = BenchCanvas { w, h, px: [0, 0, 0, 255].repeat((w * h) as usize) };
                let mut s = Stroke::new(&b, (110.0, 130.0), [0; 3], [0; 3], true, false, &Group::new());
                s.dab(&mut c, (110.0, 130.0), p, None);
                for x in 1..=70 {
                    s.move_to(&mut c, (110.0 + x as f32 * 4.0, 130.0), p, None, false);
                }
                s.finish(&mut c, None);
                let wide = |left: u8| (0..h).filter(|&y| c.get(250, y)[3] <= left).count();
                let most = 255 - (0..h).map(|y| c.get(250, y)[3]).min().unwrap_or(255);
                let outline = ring(&b);
                let mean = outline.iter().map(|(x, y)| (x * x + y * y).sqrt()).sum::<f32>() / outline.len() as f32;
                let full = size * pressure_size_factor(b.vals.dynm(key::SIZE_DYN), p);
                table += &format!(
                    "{} size {size} press {p}: ring {:.0} old {:.0} erased {}/{} peak {most}\n",
                    b.uuid,
                    full * mean,
                    full * b.tip_outline().iter().map(|(x, y)| (x * x + y * y).sqrt()).sum::<f32>() / 48.0,
                    wide(191),
                    wide(127),
                );
            }
        }
    }
    panic!("{table}");
}
