//! Paint's scripted scenario and benchmark used by the test harness.
use super::*;
use crate::gfx::brush::settings::key;

impl Paint {
    pub(super) fn scenario(&mut self, cx: &mut TabCtx) {
        if let Some(d) = self.sync(cx) {
            self.canvases.docs.insert(d.id, d);
        }
        if let Some(layers) = crate::dev_env("KILN_PAINT_SPEED").ok().and_then(|n| n.parse().ok()) {
            let canvases = crate::dev_env("KILN_PAINT_CANVASES").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
            for _ in 0..canvases {
                self.speed_canvas(cx, layers);
                if canvases > 1 {
                    self.busy_canvas(cx);
                }
            }
            return;
        }
        let id = self.add_tex(cx, "scenario_stone", 64, 64, {
            let mut px = Vec::with_capacity(64 * 64 * 4);
            for y in 0..64 {
                for x in 0..64 {
                    let n = ((x * 7 + y * 13) % 5) as u8 * 6;
                    px.extend_from_slice(&[0x5a + n, 0x52 + n, 0x48 + n, 255]);
                }
            }
            px
        });
        let mut doc = self.load_doc(cx, id).unwrap();
        let d = &mut doc;
        let stroke = |s: &mut Self, d: &mut Doc, tool: Tool, pts: &[(i32, i32)], btn: u8| {
            s.tool = tool;
            s.begin_draw(d, pts[0].0, pts[0].1, btn, false, false);
            for p in &pts[1..] {
                s.move_draw(d, p.0, p.1, false);
            }
            s.end_draw(d);
        };
        self.set_color(1, [0xe8, 0xb8, 0x6a]);
        self.set_color(2, [0x2e, 0x4a, 0x1e]);
        self.kit.tip_mut(Tool::Pencil).size = 2;
        stroke(self, d, Tool::Pencil, &[(4, 4), (40, 9), (58, 30)], 1);
        d.stack.edit_rulers(&d.buf, |r| r.sym.x = true);
        self.kit.tip_mut(Tool::Pencil).size = 1;
        stroke(self, d, Tool::Pencil, &[(6, 40), (14, 52), (20, 44)], 1);
        d.stack.edit_rulers(&d.buf, |r| r.sym.x = false);
        self.opts.fill_shape = true;
        self.set_color(1, [0xc4, 0x2e, 0x2e]);
        stroke(self, d, Tool::Shape, &[(8, 12), (22, 24)], 1);
        self.set_color(1, [0x4a, 0x6a, 0xc4]);
        self.opts.ellipse = true;
        stroke(self, d, Tool::Shape, &[(30, 36), (52, 58)], 1);
        self.opts.ellipse = false;
        self.opts.fill_shape = false;
        *self.kit.tip_mut(Tool::Line) = super::tool_kit::Tip { size: 1, round: true };
        self.set_color(1, [0xff, 0xff, 0xff]);
        stroke(self, d, Tool::Line, &[(2, 60), (60, 56)], 1);
        self.pick_pinned(crate::gfx::brush::kiln::DITHER);
        self.tool_brush_mut().vals.set(key::DITHER_PAT, 1.0);
        self.tool_brush_mut().vals.set(key::SIZE, 3.0);
        stroke(self, d, Tool::Brush, &[(26, 6), (50, 16)], 1);
        self.select_tool(Tool::Brush);
        self.set_color(1, [0x5a, 0x8a, 0x2e]);
        stroke(self, d, Tool::Fill, &[(60, 2)], 1);
        stroke(self, d, Tool::Select, &[(26, 36), (52, 58)], 1);
        self.pick.sel = Some(Rect::new(8, 12, 15, 13));
        self.tool = Tool::Select;
        self.begin_draw(d, 12, 16, 1, false, true);
        self.move_draw(d, 40, 22, false);
        self.end_draw(d);
        self.pick.sel = None;
        self.opts.tile = true;
        d.stack.edit_rulers(&d.buf, |r| r.sym.x = true);
        self.canvases.anims.insert(id, QuickAnim { kind: Kind::Water, strength: 0.8, ..Default::default() });
        if crate::dev_env("KILN_PAINT_VARIANT").is_ok() {
            self.opts.tile = false;
            d.stack.edit_rulers(&d.buf, |r| r.sym.x = false);
            self.pick.sel = Some(Rect::new(10, 10, 30, 24));
            self.canvases.anims.insert(id, QuickAnim { kind: Kind::Flipbook, cols: 8, rows: 8, fps: 2.0, ..Default::default() });
        }
        if crate::dev_env("KILN_PAINT_ADJ").is_ok() {
            self.adjust_open(d, super::adjust::Kind::HueSat);
            self.adjust.hsbc = [30.0, 20.0, 0.0, 10.0];
        }
        if crate::dev_env("KILN_PAINT_LAYERS").is_ok() {
            // A see-through Multiply layer of squares over the drawing, so the shot shows the GPU layer stack.
            let px = (0..64 * 64).flat_map(|i| [40, 120, 220, if (i % 64 / 8 + i / 64 / 8) % 2 == 0 { 160 } else { 0 }]).collect();
            d.stack.add(&mut d.buf, Some(px), None);
            let k = d.stack.active;
            d.stack.list[k].mode = 1;
        }
        if crate::dev_env("KILN_PAINT_CPU").is_ok() {
            self.opts.gpu_drawing = false;
        }
        let (undos, _) = (d.buf.can_undo(), 0);
        self.note(format!("scenario ok (undo available: {undos})"));
        Self::mark_changed(d);
        Self::publish(d, cx);
        self.canvases.docs.insert(id, doc);
        if crate::dev_env("KILN_PAINT_BENCH").is_ok() {
            self.bench(cx);
        }
        self.canvases.cur = Some(id);
        self.view.fit_pending = true;
    }
    /// A 2048 px canvas with `layers` see-through layers over its white one, fitted: what the `paint_app_frame_speed` benchmark
    /// draws on.
    fn speed_canvas(&mut self, cx: &mut TabCtx, layers: usize) {
        let n = 2048;
        let id = self.add_tex(cx, "speed_2048", n, n, vec![255; (n * n * 4) as usize]);
        let Some(mut doc) = self.load_doc(cx, id) else { return };
        // With grain: flat colour packs much faster than a drawing does.
        let grain = |i: u32| (i.wrapping_mul(2_654_435_761) >> 28) as u8;
        for _ in 1..layers {
            let px = (0..(n * n) as u32).flat_map(|i| [30 + grain(i), 60 + grain(i + 1), 90, 60 + grain(i / 7)]).collect();
            doc.stack.add(&mut doc.buf, Some(px), None);
        }
        self.select_tool(Tool::Brush);
        Self::publish(&mut doc, cx);
        self.canvases.docs.insert(id, doc);
        self.canvases.cur = Some(id);
        self.view.fit_pending = true;
    }
    /// The current canvas as it is after an hour's work: on the board beside the others, recording a timelapse, with 50
    /// big strokes to undo.
    fn busy_canvas(&mut self, cx: &mut TabCtx) {
        let Some(id) = self.canvases.cur else { return };
        let Some(d) = self.canvases.docs.get_mut(&id) else { return };
        d.stack.track(true);
        for n in 0..50 {
            d.buf.begin();
            d.buf.touch(Rect::new(n * 2, n * 25, 1800, 500));
            d.buf.put(n, n, [200, 40, 40, 255]);
            if d.buf.end() {
                d.stack.wrote();
            }
        }
        Self::publish(d, cx);
        if !self.canvases.open.contains(&id) {
            self.canvases.open.push(id);
        }
        self.board.board_on = true;
        self.lapse.timelapse.entry(id).or_default().on = true;
    }
    pub(super) fn bench(&mut self, cx: &mut TabCtx) {
        let t0 = Instant::now();
        let n = 4096;
        let id = self.add_tex(cx, "bench_4096", n, n, vec![40; (n * n * 4) as usize]);
        let mut d = self.load_doc(cx, id).unwrap();
        d.gpu.sync(&self.gpu.device, &self.gpu.queue, &mut d.buf);
        eprintln!("bench: create+upload 4096^2 {:.1} ms", t0.elapsed().as_secs_f64() * 1e3);
        self.kit.tip_mut(Tool::Pencil).size = 4;
        self.tool = Tool::Pencil;
        self.set_color(1, [255, 200, 40]);
        let t1 = Instant::now();
        let mut frames = 0;
        let up0 = d.gpu.uploaded_bytes;
        self.begin_draw(&mut d, 100, 100, 1, false, false);
        for i in 0..2000 {
            let a = i as f32 * 0.05;
            self.move_draw(
                &mut d,
                (2048.0 + a.cos() * (200.0 + i as f32)) as i32,
                (2048.0 + a.sin() * (200.0 + i as f32 * 0.5)) as i32,
                false,
            );
            if i % 8 == 0 {
                d.gpu.sync(&self.gpu.device, &self.gpu.queue, &mut d.buf);
                frames += 1;
            }
        }
        self.end_draw(&mut d);
        d.gpu.sync(&self.gpu.device, &self.gpu.queue, &mut d.buf);
        eprintln!(
            "bench: 2000 stroke segments, {} frame-syncs: {:.1} ms total, {:.2} ms/segment, uploaded {:.1} MB (full texture = 64 MB per frame)",
            frames,
            t1.elapsed().as_secs_f64() * 1e3,
            t1.elapsed().as_secs_f64() * 1e3 / 2000.0,
            (d.gpu.uploaded_bytes - up0) as f64 / 1e6
        );
        let t2 = Instant::now();
        self.tool = Tool::Fill;
        self.opts.tol = 0.0;
        self.begin_draw(&mut d, 5, 5, 1, false, false);
        eprintln!("bench: flood fill 4096^2 {:.1} ms", t2.elapsed().as_secs_f64() * 1e3);
        let t3 = Instant::now();
        self.filter(&mut d, false, |mut i| {
            ops::blur(&mut i, 2.0);
            i
        });
        eprintln!("bench: blur 4096^2 (rayon) {:.1} ms", t3.elapsed().as_secs_f64() * 1e3);
        let t4 = Instant::now();
        self.undo(&mut d);
        eprintln!("bench: undo blur {:.1} ms", t4.elapsed().as_secs_f64() * 1e3);
        let t5 = Instant::now();
        Self::publish(&mut d, cx);
        eprintln!("bench: publish to shared (clone 64 MB) {:.1} ms", t5.elapsed().as_secs_f64() * 1e3);
        cx.shared.textures.retain(|t| t.id != id);
    }
}
