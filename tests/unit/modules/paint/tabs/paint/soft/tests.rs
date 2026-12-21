use super::*;
use crate::gfx::brush::model::Brush;
use crate::gfx::brush::settings::key;
fn buf() -> PixBuf {
    PixBuf::new(64, 64, vec![0; 64 * 64 * 4])
}
fn alphas(b: &PixBuf) -> Vec<u8> {
    b.px.chunks(4).map(|p| p[3]).collect()
}
fn kiln(s: Soft) -> Brush {
    s.brush("test")
}
fn stroke(brush: &Brush, at: (f32, f32), colour: [u8; 3], erase: bool, keep_alpha: bool) -> Stroke {
    Stroke::new(brush, at, colour, colour, erase, keep_alpha, &Group::new())
}
#[test]
fn smooth_strokes_have_soft_edges_no_gaps_and_stay_under_their_opacity() {
    let brush = kiln(Soft { size: 9.0, hardness: 0.9, opacity: 0.5, steady: 0.0, pressure_size: false, ..Soft::default() });
    let mut b = buf();
    b.begin();
    let mut s = stroke(&brush, (8.0, 32.0), [255, 0, 0], false, false);
    s.dab(&mut b, (8.0, 32.0), 1.0, None);
    for x in [24.0, 56.0, 8.0, 56.0] {
        s.move_to(&mut b, (x, 32.0), 1.0, None, true);
    }
    for x in 10..54 {
        assert!(b.get(x, 31)[3] >= 120, "gap at {x}: {}", b.get(x, 31)[3]);
    }
    let a = alphas(&b);
    assert!(a.iter().all(|v| *v <= 128), "going back and forth in one stroke must not pass the opacity");
    assert!(a.iter().any(|v| *v > 8 && *v < 100), "edges are anti-aliased");
    assert!(b.end() && b.undo());
    assert!(alphas(&b).iter().all(|v| *v == 0));
}
#[test]
fn easing_off_the_pen_thins_the_line_smoothly_with_no_blob_at_the_end() {
    let brush = kiln(Soft { size: 20.0, hardness: 1.0, steady: 0.0, ..Soft::default() });
    let mut b = buf();
    b.begin();
    let mut s = stroke(&brush, (6.0, 32.0), [255, 0, 0], false, false);
    s.dab(&mut b, (6.0, 32.0), 1.0, None);
    s.move_to(&mut b, (30.0, 32.0), 1.0, None, true);
    s.move_to(&mut b, (54.0, 32.0), 0.1, None, true);
    s.move_to(&mut b, (54.0, 32.0), 0.1, None, true);
    let thick = |x: i32| (0..64).filter(|y| b.get(x, *y)[3] > 128).count() as i32;
    let widths: Vec<i32> = (36..=54).map(thick).collect();
    assert!(widths.windows(2).all(|w| w[1] <= w[0] && w[0] - w[1] <= 3), "steps or a blob: {widths:?}");
    assert!(widths[widths.len() - 1] < widths[0], "{widths:?}");
}
#[test]
fn flow_builds_up_pressure_thins_and_erasing_and_alpha_lock_work() {
    let soft = kiln(Soft { size: 20.0, hardness: 0.0, flow: 0.1, steady: 0.0, pressure_size: false, ..Soft::default() });
    let mut b = buf();
    let mut s = stroke(&soft, (32.0, 32.0), [0, 0, 0], false, false);
    s.dab(&mut b, (32.0, 32.0), 1.0, None);
    let once = b.get(32, 32)[3];
    for _ in 0..10 {
        s.dab(&mut b, (32.0, 32.0), 1.0, None);
    }
    assert!(b.get(32, 32)[3] > once + 80);
    let pen = kiln(Soft { size: 20.0, steady: 0.0, ..Soft::default() });
    let width = |p: f32| {
        let mut b = buf();
        stroke(&pen, (32.0, 32.0), [0; 3], false, false).dab(&mut b, (32.0, 32.0), p, None);
        (0..64).filter(|x| b.get(*x, 32)[3] > 0).count()
    };
    assert!(width(0.1) * 2 < width(1.0));
    let mut b = PixBuf::new(16, 16, [10u8, 20, 30, 255].repeat(256));
    stroke(&kiln(Soft { size: 6.0, ..Soft::default() }), (8.0, 8.0), [0; 3], true, false).dab(&mut b, (8.0, 8.0), 1.0, None);
    assert_eq!(b.get(8, 8), [0; 4]);
    assert_eq!(b.get(0, 0), [10, 20, 30, 255]);
    let mut half = buf();
    half.put(5, 5, [0, 0, 0, 100]);
    stroke(&kiln(Soft { size: 8.0, ..Soft::default() }), (5.5, 5.5), [255, 255, 255], false, true).dab(&mut half, (5.5, 5.5), 1.0, None);
    assert_eq!(half.get(5, 5), [255, 255, 255, 100]);
    assert_eq!(half.get(6, 6)[3], 0);
}
#[test]
fn smooth_shapes_are_filled_or_outlined_with_antialiasing() {
    for what in [Outline::Line, Outline::Rect, Outline::Ellipse] {
        let mut b = buf();
        smooth_shape(
            &mut b,
            what,
            (10.3, 12.7),
            (50.1, 44.9),
            3.0,
            false,
            true,
            Some([1, 2, 3]),
            None,
            crate::util::color::BlendSpace::Gamma,
        );
        let a = alphas(&b);
        assert!(a.iter().any(|v| *v == 255), "{what:?}");
        assert!(a.iter().any(|v| *v > 10 && *v < 245), "{what:?} has smooth edges");
        if what != Outline::Line {
            assert_eq!(b.get(30, 28)[3], 0, "{what:?} outline is hollow");
            let mut f = buf();
            smooth_shape(
                &mut f,
                what,
                (10.0, 12.0),
                (50.0, 44.0),
                3.0,
                true,
                true,
                Some([1, 2, 3]),
                None,
                crate::util::color::BlendSpace::Gamma,
            );
            assert_eq!(f.get(30, 28)[3], 255);
        }
    }
}

#[test]
fn a_big_hard_brush_keeps_a_crisp_edge() {
    // QA-0008: 85 % hardness on a 130 px brush used to fade over about 10 px.
    let brush = kiln(Soft { size: 130.0, hardness: 0.85, steady: 0.0, pressure_size: false, ..Soft::default() });
    let mut b = PixBuf::new(160, 160, vec![0; 160 * 160 * 4]);
    b.begin();
    let mut s = stroke(&brush, (80.0, 80.0), [255, 255, 255], false, false);
    s.dab(&mut b, (80.0, 80.0), 1.0, None);
    let partial = (0..160).filter(|x| (10..245).contains(&b.get(*x, 80)[3])).count();
    assert!(partial <= 6, "{partial} half-covered pixels across the dab: the edge is blurred");
}

#[test]
fn a_textured_library_brush_paints_in_paint() {
    // F21: every brush in the library draws in Paint, here with a picture tip, grain and the Clip Studio rules.
    for app in 0..4 {
        let mut brush = crate::gfx::brush::model::preset("Pencil");
        brush.vals.set(key::PAINT_APP, app as f32);
        brush.vals.set(key::STABILIZE, 0.0);
        let mut b = buf();
        let mut s = stroke(&brush, (8.0, 32.0), [0, 0, 0], false, false);
        s.dab(&mut b, (8.0, 32.0), 1.0, None);
        s.move_to(&mut b, (56.0, 32.0), 1.0, None, false);
        s.finish(&mut b, None);
        assert!(alphas(&b).iter().any(|a| *a > 0), "app {app} drew nothing");
    }
}

/// QA-0037: Square tip and Round tip change how a rectangle's corners and a line's ends look.
#[test]
fn the_tip_setting_squares_or_rounds_rectangle_corners_and_line_ends() {
    let corner = |round: bool| {
        let mut b = buf();
        smooth_shape(
            &mut b,
            Outline::Rect,
            (10.0, 10.0),
            (40.0, 30.0),
            8.0,
            false,
            round,
            Some([1, 2, 3]),
            None,
            crate::util::color::BlendSpace::Gamma,
        );
        b
    };
    // The outer corner of the stroke is at (6, 6): a square tip covers it, a round tip leaves it bare.
    assert_eq!(corner(false).get(6, 6)[3], 255, "square corner");
    assert!(corner(true).get(6, 6)[3] < 40, "round corner");
    assert_eq!(corner(false).get(25, 10)[3], 255, "the edge itself is the same either way");
    let end = |round: bool| {
        let mut b = buf();
        smooth_shape(
            &mut b,
            Outline::Line,
            (10.5, 20.5),
            (40.5, 20.5),
            9.0,
            false,
            round,
            Some([1, 2, 3]),
            None,
            crate::util::color::BlendSpace::Gamma,
        );
        b
    };
    // Past the end point by a little under half the width, at the edge of the stroke.
    assert_eq!(end(false).get(44, 17)[3], 255, "a square end reaches the corner");
    assert!(end(true).get(44, 17)[3] < 40, "a round end does not");
}
#[test]
fn a_transparent_shape_erases_what_is_under_it() {
    let mut b = PixBuf::new(64, 64, [9u8, 8, 7, 255].repeat(64 * 64));
    smooth_shape(&mut b, Outline::Rect, (10.0, 10.0), (40.0, 30.0), 3.0, true, false, None, None, crate::util::color::BlendSpace::Gamma);
    assert_eq!(b.get(25, 20)[3], 0, "inside is cleared");
    assert_eq!(b.get(2, 2), [9, 8, 7, 255], "outside is kept");
}

/// QA-0086: the Paint brush at 100 % opacity covers what is under it at an everyday pen pressure, and light pressure
/// still mixes with it (pressure thins each stamp's paint, not the most a stroke can cover).
#[test]
fn the_paint_brush_covers_at_full_opacity_and_mixes_at_light_pressure() {
    let mut brush = crate::gfx::brush::kiln::builtins().iter().find(|b| b.name == "Paint brush").cloned().expect("Paint brush");
    brush.vals.set(key::STABILIZE, 0.0);
    // This is about opacity and pressure, not tooth: the brush's texture would leave gaps in a single pixel.
    brush.vals.set(key::TIP_KIND, 1.0);
    brush.vals.set(key::GRAIN_ON, 0.0);
    let across = |pressure: f32| {
        let mut b = PixBuf::new(96, 64, [255u8, 0, 0, 255].repeat(96 * 64));
        let mut s = stroke(&brush, (10.0, 32.0), [0, 0, 255], false, false);
        s.dab(&mut b, (10.0, 32.0), pressure, None);
        s.move_to(&mut b, (86.0, 32.0), pressure, None, false);
        s.finish(&mut b, None);
        b.get(48, 32)
    };
    for p in [0.4, 0.6, 1.0] {
        let px = across(p);
        assert!(px[0] <= 3 && px[2] >= 252, "pressure {p}: the red shows through {px:?}");
    }
    let light = across(0.05);
    assert!(light[0] > 20 && light[2] > 20, "light pressure mixes: {light:?}");
}

/// Times what one frame of painting costs in Paint, short of drawing: the stroke on the layer (with its undo
/// tiles), the selection guard, and composing the changed area over the other layers, on a 2048 x 2048 canvas with
/// two pen events per frame. `cargo test --profile quick --lib paint_frame_speed -- --ignored --nocapture`
#[test]
#[ignore]
fn paint_frame_speed() {
    use super::super::layers::Stack;
    let n = 2048;
    for (brush, size) in [("Hard round", 12.0), ("Soft round", 120.0), ("Paint brush", 300.0)] {
        for case in ["one layer", "8 layers", "8 layers, shadow", "lasso"] {
            let mut b = crate::gfx::brush::kiln::builtins().iter().find(|x| x.name == brush).unwrap().clone();
            b.vals.set(key::SIZE, size);
            let mut buf = PixBuf::new(n, n, vec![255; (n * n * 4) as usize]);
            let mut stack = Stack::default();
            if case != "one layer" && case != "lasso" {
                for _ in 0..7 {
                    stack.add(&mut buf, Some([30u8, 60, 90, 128].repeat((n * n) as usize)), None);
                }
            }
            if case.ends_with("shadow") {
                let k = stack.active;
                stack.list[k].effects.shadow.on = true;
            }
            if case == "lasso" {
                let ring: Vec<(f32, f32)> = (0..64)
                    .map(|i| i as f32 / 64.0 * std::f32::consts::TAU)
                    .map(|a| (1024.0 + a.cos() * 1000.0, 1024.0 + a.sin() * 1000.0))
                    .collect();
                buf.guard = super::super::lasso::Shape::from_outline(&ring, n, n);
            }
            let mut view = vec![0u8; buf.px.len()];
            let (mut stroke_ms, mut compose_ms, mut worst) = (0.0, 0.0, 0.0f64);
            buf.begin();
            let mut s = Stroke::new(&b, (300.0, 400.0), [200, 40, 20], [20, 40, 200], false, false, &live::Group::new());
            s.dab(&mut buf, (300.0, 400.0), 0.6, None);
            let frames = 150;
            for fr in 0..frames {
                let t = std::time::Instant::now();
                for e in 0..2 {
                    let f = (fr * 2 + e) as f32;
                    let at = (300.0 + f * 4.0, 400.0 + (f * 0.03).sin() * 300.0 + f * 1.5);
                    s.move_to(&mut buf, at, 0.7, None, true);
                    buf.keep_inside_guard();
                }
                let a = t.elapsed().as_secs_f64() * 1000.0;
                if !stack.simple()
                    && let Some(area) = buf.dirty.take()
                {
                    stack.compose_into(&buf, &mut view, stack.fx_area(area));
                }
                let all = t.elapsed().as_secs_f64() * 1000.0;
                stroke_ms += a;
                compose_ms += all - a;
                worst = worst.max(all);
            }
            let t = std::time::Instant::now();
            s.finish(&mut buf, None);
            buf.end();
            println!(
                "{brush:>12} {size:>4}px {case:>18}: stroke {:>6.2} ms/frame, compose {:>6.2} ms/frame, worst frame {worst:>6.1} ms, pen-up {:>5.1} ms",
                stroke_ms / frames as f64,
                compose_ms / frames as f64,
                t.elapsed().as_secs_f64() * 1000.0
            );
        }
    }
    whole_canvas_change_speed();
}

/// The frame after a whole-canvas change (a layer's opacity, an undone filter on the current layer) with 8 layers
/// at 2048 x 2048: GPU drawing off (compose every pixel on the CPU, upload the picture) against on (copy what changed
/// to the GPU stack and compose there, waiting for the GPU to finish). Part of `paint_frame_speed`.
fn whole_canvas_change_speed() {
    use super::super::gpu_stack::GpuStack;
    use super::super::layers::Stack;
    let n = 2048;
    let mut buf = PixBuf::new(n, n, vec![255; (n * n * 4) as usize]);
    let mut stack = Stack::default();
    for _ in 0..7 {
        stack.add(&mut buf, Some([30u8, 60, 90, 128].repeat((n * n) as usize)), None);
    }
    let g = crate::gfx::gpu::blend_test::test_gpu();
    let mut view = vec![0u8; buf.px.len()];
    let tex = g.as_ref().map(|g| crate::gfx::gpu::GpuTex::rgba8(g, n as u32, n as u32, &view));
    let mut gs = g.as_ref().map(GpuStack::new);
    if let Some(gs) = gs.as_mut() {
        gs.sync(&mut stack, &mut buf);
    }
    let changes: [(&str, fn(&mut Stack, &mut PixBuf)); 2] = [
        ("opacity change", |s, b| {
            s.list[2].opacity = if s.list[2].opacity > 0.5 { 0.4 } else { 0.9 };
            b.dirty = Some(b.full());
        }),
        ("undo of a filter", |_, b| b.mark(b.full())),
    ];
    for (name, change) in changes {
        let rounds = 5;
        let (mut cpu_ms, mut gpu_ms) = (0.0, 0.0);
        for _ in 0..rounds {
            change(&mut stack, &mut buf);
            let t = std::time::Instant::now();
            stack.compose_into(&buf, &mut view, buf.full());
            if let (Some(g), Some(tex)) = (&g, &tex) {
                tex.write_rgba8(g, &view);
                let _ = g.device.poll(eframe::wgpu::PollType::wait_indefinitely());
            }
            cpu_ms += t.elapsed().as_secs_f64() * 1000.0;
            change(&mut stack, &mut buf);
            if let (Some(g), Some(gs)) = (&g, gs.as_mut()) {
                let t = std::time::Instant::now();
                assert!(gs.sync(&mut stack, &mut buf));
                let _ = g.device.poll(eframe::wgpu::PollType::wait_indefinitely());
                gpu_ms += t.elapsed().as_secs_f64() * 1000.0;
            }
        }
        let gpu = if g.is_some() { format!("{:>7.1} ms", gpu_ms / rounds as f64) } else { "no GPU".into() };
        println!("whole-canvas {name:>16}, 8 layers 2048px: GPU drawing off {:>7.1} ms, on {gpu}", cpu_ms / rounds as f64);
    }
}

/// Lines and hollow boxes only work out the pixels near their outline: every point on the line is still covered,
/// nothing far from it is, and a box drawn either way round (or a narrow one) comes out whole.
#[test]
fn lines_and_hollow_boxes_cover_their_outline_wherever_they_point() {
    for (from, to) in [
        ((5.0, 5.0), (58.0, 40.0)),
        ((58.0, 40.0), (5.0, 5.0)),
        ((5.0, 50.0), (60.0, 8.0)),
        ((10.5, 30.0), (10.5, 60.0)),
        ((4.0, 20.0), (60.0, 20.0)),
    ] {
        for round in [true, false] {
            let mut b = buf();
            smooth_shape(&mut b, Outline::Line, from, to, 4.0, false, round, Some([9, 9, 9]), None, crate::util::color::BlendSpace::Gamma);
            for i in 1..20 {
                let t = i as f32 / 20.0;
                let (x, y) = ((from.0 + (to.0 - from.0) * t) as i32, (from.1 + (to.1 - from.1) * t) as i32);
                assert_eq!(b.get(x, y)[3], 255, "{from:?} to {to:?} round {round} at {x},{y}");
            }
        }
    }
    let mut b = buf();
    smooth_shape(
        &mut b,
        Outline::Line,
        (5.0, 5.0),
        (58.0, 40.0),
        4.0,
        false,
        true,
        Some([9, 9, 9]),
        None,
        crate::util::color::BlendSpace::Gamma,
    );
    assert_eq!(b.get(55, 8)[3], 0);
    assert_eq!(b.get(8, 50)[3], 0);
    let mut r = buf();
    smooth_shape(
        &mut r,
        Outline::Rect,
        (50.0, 52.0),
        (10.0, 8.0),
        4.0,
        false,
        false,
        Some([9, 9, 9]),
        None,
        crate::util::color::BlendSpace::Gamma,
    );
    assert_eq!(r.get(10, 30)[3], 255);
    assert_eq!(r.get(50, 30)[3], 255);
    assert_eq!(r.get(30, 8)[3], 255);
    assert_eq!(r.get(30, 30)[3], 0);
}

/// The row spans give exactly what scanning the whole bounding box gives, for wide flat and round lines and boxes.
#[test]
fn row_spans_match_a_full_scan() {
    let cases = [
        (Outline::Line, (6.0, 9.0), (57.0, 30.0), 16.0, false, false),
        (Outline::Line, (6.0, 9.0), (57.0, 30.0), 16.0, false, true),
        (Outline::Line, (20.0, 5.0), (20.0, 58.0), 14.0, false, false),
        (Outline::Line, (58.0, 50.0), (9.0, 12.0), 9.0, false, false),
        (Outline::Rect, (8.0, 6.0), (56.0, 58.0), 4.0, false, false),
        (Outline::Rect, (8.0, 6.0), (56.0, 58.0), 6.0, false, true),
        (Outline::Rect, (30.0, 6.0), (38.0, 58.0), 4.0, false, true),
    ];
    for (what, from, to, width, filled, round) in cases {
        let mut fast = buf();
        smooth_shape(&mut fast, what, from, to, width, filled, round, Some([9, 9, 9]), None, crate::util::color::BlendSpace::Gamma);
        let mut slow = buf();
        smooth_shape_with(
            &mut slow,
            what,
            from,
            to,
            width,
            filled,
            round,
            Some([9, 9, 9]),
            None,
            false,
            crate::util::color::BlendSpace::Gamma,
        );
        assert_eq!(fast.px, slow.px, "{what:?} {from:?} {to:?} {width} round {round}");
    }
}
