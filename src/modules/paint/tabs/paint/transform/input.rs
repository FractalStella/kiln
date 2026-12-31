//! The transform box under the pointer: its cursor, its events, how it is drawn, and its values and switches in the tool bar.
use super::super::cursor;
use super::*;

impl Paint {
    /// The pointer the box asks for at screen point `pos`: what a drag there would do, or what the held drag does.
    pub(in super::super) fn xform_cursor(&self, pos: Pos2) -> Option<cursor::Look> {
        let x = self.pick.xform.as_ref()?;
        let grab = match &x.held {
            Some(h) => h.grab,
            None => x.grab_at(self.to_texel_f(pos), self.view.zoom)?,
        };
        let centre = self.to_screen(x.c.0, x.c.1);
        Some(match grab {
            Grab::Move | Grab::Mesh(_) => cursor::Look::Move,
            Grab::Liquify => cursor::Look::Tool { tool: x.tool, cross: true, icon: false, badge: cursor::Badge::None },
            Grab::Turn => cursor::Look::Rotate,
            Grab::Corner(i) => {
                let h = x.corners()[i];
                cursor::Look::Resize((self.to_screen(h.0, h.1) - centre).angle())
            }
            Grab::Edge(e) => {
                let h = x.side_middle(e);
                cursor::Look::Resize((self.to_screen(h.0, h.1) - centre).angle())
            }
            Grab::Scale(kx, ky) => {
                let h = x.handle((kx, ky));
                cursor::Look::Resize((self.to_screen(h.0, h.1) - centre).angle())
            }
        })
    }

    /// One pointer event while the box is up. True when the box used it.
    pub(in super::super) fn xform_event(
        &mut self,
        e: &egui::Event,
        doc: &mut Doc,
        inside: bool,
        space: bool,
        mods: egui::Modifiers,
    ) -> bool {
        let Some(held) = self.pick.xform.as_ref().map(|x| x.held.is_some()) else { return false };
        match e {
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if inside && !space => {
                let at = self.to_texel_f(*pos);
                let Some(x) = self.pick.xform.as_ref() else { return false };
                let grab = x.grab_at(at, self.view.zoom);
                let (kind, size, strength) = (self.opts.liq_kind, self.opts.liq_size, self.opts.liq_strength);
                match grab {
                    Some(grab) => {
                        let x = self.pick.xform.as_mut().unwrap();
                        x.held = Some(Held { grab, c: x.c, scale: x.scale, deg: x.deg, quad: x.quad, mesh: x.mesh, at });
                        if matches!(grab, Grab::Liquify) {
                            (x.liq_last, x.liq_rev) = (at, mods.alt);
                            if kind != Liq::Push {
                                x.liq_dab(at, at, kind, size, strength * LIQ_DAB, mods.alt);
                            }
                        }
                    }
                    None => self.xform_commit(doc),
                }
                true
            }
            egui::Event::PointerMoved(pos) if held => {
                let p = self.to_texel_f(*pos);
                let (alt, shift) = (mods.alt, mods.shift);
                let (kind, size, strength) = (self.opts.liq_kind, self.opts.liq_size, self.opts.liq_strength);
                let x = self.pick.xform.as_mut().unwrap();
                let h = x.held.take().unwrap();
                if matches!(h.grab, Grab::Liquify) {
                    let step = (size * 0.15).max(1.0);
                    let mut from = x.liq_last;
                    loop {
                        let d = ((p.0 - from.0).powi(2) + (p.1 - from.1).powi(2)).sqrt();
                        if d < step {
                            break;
                        }
                        let to = (from.0 + (p.0 - from.0) * step / d, from.1 + (p.1 - from.1) * step / d);
                        let s = if kind == Liq::Push { strength } else { strength * LIQ_DAB };
                        x.liq_dab(from, to, kind, size, s, alt);
                        from = to;
                    }
                    (x.liq_last, x.liq_rev) = (from, alt);
                } else {
                    x.drag(&h, p, alt, shift);
                }
                x.held = Some(h);
                true
            }
            egui::Event::PointerButton { pressed: false, .. } if held => {
                let x = self.pick.xform.as_mut().unwrap();
                x.let_go();
                true
            }
            _ => false,
        }
    }

    /// The box and its handles over the canvas.
    pub(in super::super) fn xform_draw(&self, painter: &egui::Painter) {
        let Some(x) = &self.pick.xform else { return };
        let warped = x.has_mesh() || x.mode == Mode::Warp;
        let (grid, side) = if warped { x.mesh_grid(warp::FINE) } else { (Vec::new(), 0) };
        let mut pts: Vec<Pos2> = if warped {
            let s = side - 1;
            let ring = (0..s)
                .map(|i| (i, 0))
                .chain((0..s).map(|j| (s, j)))
                .chain((1..=s).rev().map(|i| (i, s)))
                .chain((1..=s).rev().map(|j| (0, j)));
            ring.map(|(i, j)| grid[j * side + i]).map(|p| self.to_screen(p.0, p.1)).collect()
        } else {
            x.corners().iter().map(|p| self.to_screen(p.0, p.1)).collect()
        };
        pts.push(pts[0]);
        painter.add(egui::Shape::line(pts.clone(), egui::Stroke::new(4.0, crate::theme::BACKGROUND)));
        painter.add(egui::Shape::line(pts, egui::Stroke::new(2.0, crate::theme::ACCENT)));
        if x.mode == Mode::Warp {
            let n = x.mesh_n.clamp(2, warp::MESH_MAX);
            let line = egui::Stroke::new(1.0, crate::theme::a(crate::theme::ACCENT, 170));
            for k in 1..n - 1 {
                let along = k * warp::FINE;
                let row: Vec<Pos2> = (0..side).map(|i| grid[along * side + i]).map(|p| self.to_screen(p.0, p.1)).collect();
                let col: Vec<Pos2> = (0..side).map(|j| grid[j * side + along]).map(|p| self.to_screen(p.0, p.1)).collect();
                painter.add(egui::Shape::line(row, line));
                painter.add(egui::Shape::line(col, line));
            }
        }
        if x.mode == Mode::Liquify {
            // The circle is always on in Liquify, so it follows the shared pointer sample, which keeps the position while a button or pen is down.
            let ctx = painter.ctx().clone();
            if let Some(at) = crate::ui::pointer::Pointer::of(&ctx).pos {
                let r = self.opts.liq_size / 2.0 * self.view.zoom;
                painter.circle_stroke(at, r, egui::Stroke::new(3.0, crate::theme::BACKGROUND));
                painter.circle_stroke(at, r, egui::Stroke::new(1.5, crate::theme::TEXT));
            }
            return;
        }
        let spots: Vec<(f32, f32)> = match x.mode {
            Mode::Warp => x.mesh_grid(1).0,
            Mode::Liquify => Vec::new(),
            Mode::Free => HANDLES.iter().map(|k| x.handle(*k)).collect(),
            Mode::Skew => (0..4).map(|e| x.side_middle(e)).collect(),
            Mode::Distort => x.corners().into_iter().chain((0..4).map(|e| x.side_middle(e))).collect(),
            Mode::Perspective => x.corners().to_vec(),
        };
        for spot in spots {
            let c = self.to_screen(spot.0, spot.1);
            crate::ui::canvas2d::handle_box(painter, c);
        }
        for k in CORNERS {
            let t = x.turn_handle(k, TURN_OUT / self.view.zoom);
            let c = self.to_screen(t.0, t.1);
            painter.circle_filled(c, TURN_HANDLE_R + 1.0, crate::theme::BACKGROUND);
            painter.circle_filled(c, TURN_HANDLE_R, crate::theme::TEXT);
            cursor::turn_arrow(painter, c, TURN_HANDLE_R * 0.55, crate::theme::BACKGROUND);
        }
    }

    /// The tool bar's values while the box is up: where it is, its size in percent and its turn.
    pub(in super::super) fn xform_values(&mut self, ui: &mut egui::Ui) {
        let Some(x) = self.pick.xform.as_mut() else { return };
        let (w, h) = (x.src.w as f32 * x.scale.0.abs(), x.src.h as f32 * x.scale.1.abs());
        let (mut left, mut top) = (x.c.0 - w / 2.0, x.c.1 - h / 2.0);
        let (mut sw, mut sh) = (x.scale.0 * 100.0, x.scale.1 * 100.0);
        let mut deg = x.deg;
        let mut changed = false;
        let mut num = |ui: &mut egui::Ui, v: &mut f32, pre: &str, suf: &str, tip: &str| {
            changed |= ui
                .add_sized(
                    [crate::theme::size::NUMBER_W, crate::theme::size::CONTROL],
                    crate::theme::drag_value(v).prefix(pre).suffix(suf).max_decimals(0).speed(1.0),
                )
                .on_hover_text(tip)
                .changed();
        };
        num(ui, &mut left, "X ", "", "Left edge of the box, in canvas pixels");
        num(ui, &mut top, "Y ", "", "Top edge of the box, in canvas pixels");
        num(ui, &mut sw, "W ", " %", "Width of the piece, in percent of its own size");
        num(ui, &mut sh, "H ", " %", "Height of the piece, in percent of its own size");
        num(ui, &mut deg, "Turn ", "°", "Turn, in degrees (drag a round handle outside a corner)");
        if changed {
            x.rescale((sw / 100.0, sh / 100.0), x.scale, x.quad);
            let (w, h) = (x.src.w as f32 * x.scale.0.abs(), x.src.h as f32 * x.scale.1.abs());
            x.c = (left + w / 2.0, top + h / 2.0);
            x.deg = (deg + 180.0).rem_euclid(360.0) - 180.0;
            x.dirty = true;
        }
    }

    /// The tool bar's switches while the box is up: flip the piece either way.
    pub(in super::super) fn xform_switches(&mut self, ui: &mut egui::Ui) {
        let Some(x) = self.pick.xform.as_mut() else { return };
        if crate::theme::segmented_icons(
            ui,
            &mut x.smooth,
            &[
                (true, "blend", "Smooth", "Smooth resampling, for painted pictures"),
                (false, "paint", "Pixel", "Hard pixels, for pixel art"),
            ],
        ) {
            x.liq_img = None;
            x.dirty = true;
        }
        let mut mode = x.mode;
        let modes = [
            (Mode::Free, "scale", "", "Free: resize, move and turn the box"),
            (Mode::Skew, "edge", "", "Skew: slide a side along itself to slant the piece"),
            (Mode::Distort, "vertex", "", "Distort: drag a corner or a side anywhere"),
            (Mode::Perspective, "camview", "", "Perspective: drag a corner and its neighbours move the other way"),
            (Mode::Warp, "grid", "", "Warp: bend the piece by dragging the points of a grid"),
            (Mode::Liquify, "liquid", "", "Liquify: push, twirl, pinch or bloat the pixels with a brush"),
        ];
        // The last two bend the piece, which a linked layer has no way to keep.
        let fit = if x.whole { &modes[..4] } else { &modes[..] };
        if crate::theme::segmented_icons(ui, &mut mode, fit) {
            x.mode = mode;
        }
        if x.mode == Mode::Warp {
            for (n, label, tip) in
                [(4, "3×3", "A grid of 3 by 3 cells"), (5, "4×4", "A grid of 4 by 4 cells"), (6, "5×5", "A grid of 5 by 5 cells")]
            {
                if crate::theme::icon_text_button(ui, "grid", label, x.mesh_n == n, tip).clicked() && x.mesh_n != n {
                    let old = x.mesh_n.clamp(2, warp::MESH_MAX);
                    x.mesh = warp::regrid(&x.mesh[..old * old], old, n);
                    x.mesh_n = n;
                    self.opts.warp_grid = n;
                    x.dirty = true;
                }
            }
            if x.has_mesh() && crate::theme::btn_icon(ui, "reset", "Reset warp").on_hover_text("Flatten the grid again").clicked() {
                x.mesh = [(0.0, 0.0); MESH_LEN];
                x.dirty = true;
            }
        }
        if x.mode == Mode::Liquify {
            for (kind, icon, tip) in [
                (Liq::Push, "move", "Push: drag the pixels along the stroke"),
                (Liq::Twirl, "rotate", "Twirl: turn the pixels clockwise while held (Alt: the other way)"),
                (Liq::Pinch, "merge", "Pinch: pull the pixels towards the middle of the brush (Alt: bloat)"),
                (Liq::Bloat, "grow", "Bloat: push pixels out from the brush middle (Alt: pinch)"),
                (Liq::Restore, "undo", "Restore: paint the piece back as it was"),
            ] {
                if crate::theme::icon_text_button(ui, icon, "", self.opts.liq_kind == kind, tip).clicked() {
                    self.opts.liq_kind = kind;
                }
            }
            ui.add_sized(
                [crate::theme::size::NUMBER_W, crate::theme::size::CONTROL],
                crate::theme::drag_value(&mut self.opts.liq_size).range(2.0..=1000.0).prefix("⌀ ").suffix(" px").max_decimals(0),
            )
            .on_hover_text("Brush width, in canvas pixels");
            let mut pct = self.opts.liq_strength * 100.0;
            if ui
                .add_sized(
                    [crate::theme::size::NUMBER_W, crate::theme::size::CONTROL],
                    crate::theme::drag_value(&mut pct).range(1.0..=100.0).suffix(" %").max_decimals(0),
                )
                .on_hover_text("Strength of the brush")
                .changed()
            {
                self.opts.liq_strength = pct / 100.0;
            }
            if x.liq.is_some()
                && crate::theme::btn_icon(ui, "reset", "Reset liquify")
                    .on_hover_text("Bring back the piece as it was before Liquify")
                    .clicked()
            {
                x.liq = None;
                x.liq_img = None;
                x.liq_ver = 0;
                x.dirty = true;
            }
        }
        if !x.is_plain() && crate::theme::btn_icon(ui, "reset", "Reset shape").on_hover_text("Straighten the box again").clicked() {
            x.quad = NO_QUAD;
            x.dirty = true;
        }
        if crate::theme::btn_icon(ui, "mirror", "Flip horizontally").on_hover_text("Mirror the piece left to right").clicked() {
            x.flip(true);
        }
        if crate::theme::btn_icon(ui, "mirror_h", "Flip vertically").on_hover_text("Mirror the piece top to bottom").clicked() {
            x.flip(false);
        }
    }
}
