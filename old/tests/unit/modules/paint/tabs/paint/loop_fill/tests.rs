use super::*;

const SIDE: i32 = 300;
const INK: [u8; 4] = [200, 40, 10, 180];

/// A loop that crosses itself, leaves the canvas and comes back.
fn wild_loop() -> Vec<(f32, f32)> {
    (0..90)
        .map(|i| {
            let t = i as f32 * 0.31;
            (150.0 + (t * 1.7).cos() * (40.0 + i as f32 * 1.4), 140.0 + (t * 0.9).sin() * (30.0 + i as f32 * 1.5))
        })
        .collect()
}

/// Half see-through paint in stripes, so that both kinds of fill show what lies under them.
fn striped() -> PixBuf {
    let px = (0..SIDE * SIDE).flat_map(|i| if i % SIDE % 7 < 3 { [10, 90, 200, 120] } else { [0; 4] }).collect();
    PixBuf::new(SIDE, SIDE, px)
}

fn whole(line: &[(f32, f32)], smooth: bool, keep_alpha: bool) -> Vec<u8> {
    let mut buf = striped();
    if let Some(s) = Shape::from_outline(line, SIDE, SIDE, smooth) {
        lasso::fill(&mut buf, s.area, Some(&s), INK, keep_alpha);
    }
    buf.px
}

#[test]
fn a_loop_filled_as_it_grows_is_the_loop_filled_at_once() {
    let line = wild_loop();
    for (smooth, keep_alpha) in [(true, false), (false, false), (true, true)] {
        let mut buf = striped();
        buf.begin();
        let mut from = 0;
        for n in [2, 3, 4, 9, 10, 31, 32, 60, line.len()] {
            let tiles = changed_tiles(&buf, &line[..n], from);
            buf.revert_tiles(&tiles);
            for s in tiles.iter().filter_map(|t| Shape::outline_in(&line[..n], *t, smooth)) {
                lasso::fill(&mut buf, s.area, Some(&s), INK, keep_alpha);
            }
            from = n;
            assert!(buf.px == whole(&line[..n], smooth, keep_alpha), "{n} points, smooth {smooth}, alpha lock {keep_alpha}");
        }
        buf.cancel();
        assert!(buf.px == striped().px, "taken out, nothing of it stays");
    }
}

#[test]
fn a_new_point_changes_only_the_tiles_its_triangle_reaches() {
    let buf = PixBuf::new(1024, 1024, vec![0; 1024 * 1024 * 4]);
    // A thin triangle from corner to corner: its box is the whole canvas.
    let line = [(0.0, 0.0), (1020.0, 1010.0), (1010.0, 1020.0)];
    let tiles = changed_tiles(&buf, &line, 2);
    assert!((16..64).contains(&tiles.len()), "{} of 256 tiles", tiles.len());
    assert!(changed_tiles(&buf, &line, 3).is_empty(), "no new point");
    assert!(changed_tiles(&buf, &line[..2], 0).is_empty(), "no loop yet");
}

#[cfg(feature = "m-engine")]
mod on_a_canvas {
    use super::*;

    /// Runs `check` on a clear 64 px canvas with a blue block from (10, 10) to (40, 40).
    fn with_canvas(check: impl FnOnce(&mut Paint, &mut Doc)) {
        let (gpu, rs) = crate::shell::dogfood::headless_rs();
        let mut shared = Shared::default();
        let mut paint = Paint::new(&gpu, &rs);
        let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
        let px =
            (0..64 * 64).flat_map(|i| if (10..40).contains(&(i % 64)) && (10..40).contains(&(i / 64)) { BLUE } else { [0; 4] }).collect();
        let id = paint.add_tex(&mut cx, "t", 64, 64, px);
        let mut doc = paint.load_doc(&cx, id).unwrap();
        paint.set_color(1, [255, 0, 0]);
        paint.opts.lasso_fill = true;
        paint.opts.smooth = false;
        // The Lasso fill takes both from the Brush tool's brush: here the loop goes just where the pointer does.
        paint.kit.brush_for_mut(Tool::Brush).vals.set(key::OPACITY, 100.0);
        paint.kit.brush_for_mut(Tool::Brush).vals.set(key::STABILIZE, 0.0);
        check(&mut paint, &mut doc);
    }
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const RED: [u8; 4] = [255, 0, 0, 255];
    const LOOP: [(i32, i32); 4] = [(20, 20), (55, 20), (55, 55), (20, 55)];

    fn draw_loop(paint: &mut Paint, doc: &mut Doc) {
        paint.tool = Tool::Lasso;
        paint.begin_draw(doc, LOOP[0].0, LOOP[0].1, 1, false, false);
        for p in &LOOP[1..] {
            paint.move_draw(doc, p.0, p.1, false);
        }
    }

    /// QA-0272: the open loop is in the layer already, and letting go changes nothing.
    #[test]
    fn an_open_loop_is_filled_in_its_layer() {
        with_canvas(|paint, doc| {
            let clean = doc.buf.px.clone();
            draw_loop(paint, doc);
            assert_eq!((doc.buf.get(30, 30), doc.buf.get(50, 50), doc.buf.get(12, 12)), (RED, RED, BLUE));
            let open = doc.buf.px.clone();
            paint.end_draw(doc);
            assert!(doc.buf.px == open, "the finished loop is what was shown");
            paint.undo(doc);
            assert!(doc.buf.px == clean, "one undo step");
        });
    }

    /// QA-0271: a Lasso fill lands only where the alpha-locked layer has paint. QA-0274: the eraser works there.
    #[test]
    fn alpha_lock_holds_for_lasso_fill_and_not_for_the_eraser() {
        with_canvas(|paint, doc| {
            doc.stack.list[doc.stack.active].keep_alpha = true;
            draw_loop(paint, doc);
            assert_eq!((doc.buf.get(30, 30), doc.buf.get(50, 50)[3]), (RED, 0), "while it is open");
            paint.end_draw(doc);
            assert_eq!((doc.buf.get(30, 30), doc.buf.get(50, 50)[3]), (RED, 0), "and when it is done");
            for tool in [Tool::Brush, Tool::Eraser] {
                paint.tool = tool;
                paint.kit.tip_mut(tool).size = 8;
                paint.begin_draw(doc, 15, 15, 1, false, false);
                paint.move_draw(doc, 25, 15, false);
                paint.end_draw(doc);
                assert_eq!(doc.buf.get(20, 15)[3] < 255, tool == Tool::Eraser, "{tool:?}");
            }
        });
    }

    /// Enter finishes a loop that is still being drawn as letting go does: half see-through paint lands once.
    #[test]
    fn enter_and_escape_end_an_open_loop_cleanly() {
        with_canvas(|paint, doc| {
            let clean = doc.buf.px.clone();
            paint.kit.brush_for_mut(Tool::Brush).vals.set(key::OPACITY, 50.0);
            draw_loop(paint, doc);
            paint.end_draw(doc);
            let released = doc.buf.px.clone();
            paint.undo(doc);
            draw_loop(paint, doc);
            press(paint, doc, egui::Key::Enter);
            assert!(doc.buf.px == released && paint.drag.is_none());
            paint.undo(doc);
            draw_loop(paint, doc);
            press(paint, doc, egui::Key::Escape);
            paint.end_draw(doc);
            assert!(doc.buf.px == clean);
        });
    }

    fn press(paint: &mut Paint, doc: &mut Doc, key: egui::Key) {
        let event = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let input = egui::RawInput { events: vec![event], ..Default::default() };
        let _ = egui::Context::default().run_ui(input, |ui| paint.handle_keys(ui, doc));
    }

    /// The polygon is on show, and no reader of the layer or of the whole picture ever sees it.
    #[test]
    fn an_open_polygon_is_shown_and_changes_nothing() {
        with_canvas(|paint, doc| {
            doc.stack.add(&mut doc.buf, None, None);
            let clean = doc.buf.px.clone();
            paint.show_canvas(doc);
            let flat = doc.flat();
            let version = doc.buf.version;
            paint.tool = Tool::Lasso;
            paint.opts.lasso_poly = true;
            for p in LOOP {
                paint.begin_draw(doc, p.0, p.1, 1, false, false);
                paint.end_draw(doc);
            }
            let mut painted = 0;
            for on_gpu in [false, false, true, true] {
                doc.show_peek(&paint.gpu, on_gpu, 1, |doc| {
                    painted += 1;
                    paint.fill_open_loop(doc, 0, false);
                    assert_eq!(doc.buf.get(50, 50), RED);
                });
                assert!(doc.buf.px == clean && doc.buf.version == version && !doc.buf.can_undo());
                assert_eq!(doc.seen(50, 50), [0; 4]);
            }
            assert_eq!(painted, 2, "the same polygon is painted once for each way to draw");
            assert!(doc.flat() == flat, "exports and saves do not have it");
            paint.show_canvas(doc);
            paint.poly_close(doc);
            assert_eq!(doc.buf.get(50, 50), RED);
        });
    }

    /// QA-0270: the Move tool puts the layer down once a frame, where the pointer is then, and one undo takes it back.
    #[test]
    fn a_moved_layer_follows_the_pointer_and_undoes_in_one_step() {
        with_canvas(|paint, doc| {
            let clean = doc.buf.px.clone();
            paint.tool = Tool::Move;
            paint.begin_draw(doc, 20, 20, 1, false, false);
            for (x, y) in [(25, 20), (5, 5), (30, 34)] {
                paint.move_draw(doc, x, y, false);
            }
            // A move and the release in the same frame: the last place still counts.
            paint.follow_draw(doc, 30, 30, false);
            paint.end_draw(doc);
            for (x, y) in [(19, 19), (20, 20), (49, 49), (50, 50), (30, 53)] {
                let inside = (20..50).contains(&x) && (20..50).contains(&y);
                assert_eq!(doc.buf.get(x, y), if inside { BLUE } else { [0; 4] }, "{x}, {y}");
            }
            paint.undo(doc);
            assert!(doc.buf.px == clean);
        });
    }
}
