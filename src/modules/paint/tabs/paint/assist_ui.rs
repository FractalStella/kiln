//! Paint's drawing rulers (QA-0196): line, curve, ellipse and perspective rulers kept per canvas, their handles on
//! the canvas, and the freehand stroke made to follow them. The maths is the shared `canvas2d::assist`.
use super::*;
use crate::ui::canvas2d::assist::{self, Kind, Ruler, Track};

/// Screen points: how near a handle a press grabs it, how near a line, curve or ellipse ruler a stroke must start to
/// follow it, and how far a perspective stroke moves before it picks its way.
const GRAB: f32 = 9.0;
const REACH: f32 = 24.0;
const LOCK: f32 = 6.0;
/// Perspective lines drawn out of each vanishing point.
const FAN: usize = 24;

/// The rulers' colour on the canvas and in the menus, one for all of them.
const TINT: Color32 = crate::theme::GROUP_6;

impl Paint {
    fn assist_on(&self, doc: &Doc) -> bool {
        self.opts.assist && self.xform.is_none() && self.assist.get(&doc.id).is_some_and(|r| !r.is_empty())
    }
    /// Where a stroke starts: on the nearest ruler when it starts near one. Sets what the stroke follows.
    pub(super) fn assist_begin(&mut self, doc: &Doc, x: i32, y: i32) -> (i32, i32) {
        self.assist_track = None;
        if !self.tool.freehand() || !self.assist_on(doc) {
            return (x, y);
        }
        let at = self.fine.unwrap_or((x as f32 + 0.5, y as f32 + 0.5));
        let reach = REACH / self.zoom.max(0.01);
        let Some((track, p)) = self.assist.get(&doc.id).and_then(|r| Track::begin(r, at, reach)) else { return (x, y) };
        self.assist_track = Some(track);
        self.fine = Some(p);
        (p.0.floor() as i32, p.1.floor() as i32)
    }
    /// The pen's point during a stroke, moved onto what the stroke follows.
    pub(super) fn assist_follow(&mut self, at: (i32, i32), fine: (f32, f32)) -> ((i32, i32), (f32, f32)) {
        let lock = LOCK / self.zoom.max(0.01);
        match &mut self.assist_track {
            Some(t) => {
                let p = t.follow(fine, lock);
                ((p.0.floor() as i32, p.1.floor() as i32), p)
            }
            None => (at, fine),
        }
    }
    /// The handle drag: a press on a handle grabs it and picks its ruler (Delete then takes the ruler away; a right
    /// press only picks it). True when used.
    pub(super) fn assist_event(&mut self, e: &egui::Event, doc: &Doc) -> bool {
        match e {
            egui::Event::PointerButton { pos, button, pressed: true, .. }
                if self.canvas_rect.contains(*pos) && self.drag.is_none() && self.assist_drag.is_none() && self.assist_on(doc) =>
            {
                let reach = GRAB / self.zoom.max(0.01);
                let p = self.to_texel_f(*pos);
                let Some((r, i)) = self.assist.get(&doc.id).and_then(|rs| assist::handle_at(rs, p, reach)) else {
                    self.assist_picked = None;
                    return false;
                };
                match button {
                    egui::PointerButton::Primary => {
                        self.edit_aid(doc.id, self.rulers_aid(doc.id));
                        self.assist_drag = Some((r, i));
                    }
                    egui::PointerButton::Secondary => {}
                    _ => return false,
                }
                self.assist_picked = Some((doc.id, r));
                self.status = "Drawing ruler picked: Delete takes it away".into();
                true
            }
            egui::Event::PointerMoved(pos) if self.assist_drag.is_some() => {
                let p = self.to_texel_f(*pos);
                if let Some((r, i)) = self.assist_drag
                    && let Some(q) = self.assist.get_mut(&doc.id).and_then(|rs| rs.get_mut(r)).and_then(|r| r.pts.get_mut(i))
                {
                    *q = (p.0.round(), p.1.round());
                }
                true
            }
            egui::Event::PointerButton { pressed: false, .. } if self.assist_drag.is_some() => {
                self.assist_drag = None;
                true
            }
            _ => false,
        }
    }
    /// The rulers over the canvas: perspective fans and horizons faint, lines, curves and ellipses, then the handles.
    pub(super) fn assist_draw(&self, painter: &egui::Painter, doc: &Doc, tp: &dyn Fn(f32, f32) -> Pos2) {
        if !self.assist_on(doc) {
            return;
        }
        let Some(rulers) = self.assist.get(&doc.id) else { return };
        let mut clip = painter.clone();
        clip.set_clip_rect(self.canvas_rect);
        let far = (doc.buf.w.max(doc.buf.h) as f32 + self.canvas_rect.size().max_elem() / self.zoom.max(0.01)) * 2.0;
        let faint = EStroke::new(1.0, crate::theme::a(TINT, 70));
        let halo = EStroke::new(3.0, crate::theme::a(crate::theme::BACKGROUND, 160));
        let line = EStroke::new(1.5, TINT);
        for r in rulers {
            if r.kind == Kind::Perspective {
                for v in &r.pts {
                    for k in 0..FAN {
                        let a = std::f32::consts::TAU * k as f32 / FAN as f32;
                        clip.line_segment([tp(v.0, v.1), tp(v.0 + a.cos() * far, v.1 + a.sin() * far)], faint);
                    }
                }
                if let Some((at, dir)) = r.horizon() {
                    let l = dir.0.hypot(dir.1).max(1e-4);
                    let d = (dir.0 / l * far, dir.1 / l * far);
                    clip.line_segment([tp(at.0 - d.0, at.1 - d.1), tp(at.0 + d.0, at.1 + d.1)], line);
                }
                continue;
            }
            let pts: Vec<Pos2> = r.outline().iter().map(|p| tp(p.0, p.1)).collect();
            clip.add(egui::Shape::line(pts.clone(), halo));
            clip.add(egui::Shape::line(pts, line));
            if r.kind == Kind::Ellipse && !r.pts.is_empty() {
                let c = tp(r.pts[0].0, r.pts[0].1);
                for q in &r.pts[1..] {
                    clip.extend(egui::Shape::dashed_line(&[c, tp(q.0, q.1)], faint, 4.0, 4.0));
                }
            }
        }
        for (k, r) in rulers.iter().enumerate() {
            let picked = self.assist_picked == Some((doc.id, k));
            for q in &r.pts {
                let c = tp(q.0, q.1);
                if picked {
                    painter.circle_stroke(c, 7.5, EStroke::new(2.0, TINT));
                }
                painter.circle_filled(c, 4.5, TINT);
                painter.circle_stroke(c, 4.5, EStroke::new(1.5, crate::theme::BACKGROUND));
            }
        }
    }
    /// Takes away the drawing ruler picked on this canvas (Delete). False when none is picked.
    pub(super) fn assist_remove_picked(&mut self, doc: &Doc) -> bool {
        // Hidden rulers can't be seen to be picked.
        let Some((id, r)) = self.assist_picked.take().filter(|_| self.assist_on(doc)) else { return false };
        if id != doc.id || self.assist.get(&doc.id).is_none_or(|rs| r >= rs.len()) {
            return false;
        }
        self.edit_aid(doc.id, self.rulers_aid(doc.id));
        if let Some(rs) = self.assist.get_mut(&doc.id) {
            rs.remove(r);
        }
        self.status = "Drawing ruler taken away".into();
        true
    }
    pub(super) fn assist_add(&mut self, doc: &Doc, kind: Kind, vps: usize) {
        let r = Ruler::preset(kind, doc.buf.w as f32, doc.buf.h as f32, vps);
        self.edit_aid(doc.id, self.rulers_aid(doc.id));
        self.assist.entry(doc.id).or_default().push(r);
        self.opts.assist = true;
    }
    /// The View menu's Drawing rulers: follow them on or off, add each kind, take them all away.
    pub(super) fn assist_menu(&mut self, ui: &mut egui::Ui, d: &Doc) {
        crate::theme::sub_menu(ui, "Drawing rulers", "measure", |ui| {
            // On only while a ruler is there to follow: switched on over a canvas with none, nothing shows.
            let icon = if self.assist_on(d) { "check" } else { "measure" };
            let tip = "Freehand strokes started near a line, curve or ellipse ruler run along it; with a perspective ruler \
                       they run toward a vanishing point. Drag a handle to move it; click one and press Delete to take its ruler away";
            if crate::theme::menu_item_icon(ui, icon, TINT, &super::actions::menu_label(&super::actions::DRAW_RULERS))
                .on_hover_text(tip)
                .clicked()
            {
                self.opts.assist = !self.opts.assist;
            }
            ui.separator();
            for (kind, vps, icon, label) in [
                (Kind::Line, 1, "measure", "Line ruler"),
                (Kind::Curve, 1, "curve", "Curve ruler"),
                (Kind::Ellipse, 1, "ellipse", "Ellipse ruler"),
                (Kind::Perspective, 1, "cube", "1-point perspective"),
                (Kind::Perspective, 2, "cube", "2-point perspective"),
                (Kind::Perspective, 3, "cube", "3-point perspective"),
            ] {
                if crate::theme::menu_item_icon(ui, icon, TINT, label).on_hover_text("Add it to this canvas").clicked() {
                    self.assist_add(d, kind, vps);
                    ui.close();
                }
            }
            ui.separator();
            let has = self.assist.get(&d.id).is_some_and(|r| !r.is_empty());
            if crate::theme::enabled_group(ui, has, "There are no drawing rulers on this canvas", |ui| {
                crate::theme::menu_item_icon(ui, "delete", crate::theme::DANGER, "Clear drawing rulers")
                    .on_hover_text("Take every drawing ruler off this canvas")
            })
            .inner
            .clicked()
            {
                self.edit_aid(d.id, self.rulers_aid(d.id));
                self.assist.remove(&d.id);
                self.assist_picked = None;
                ui.close();
            }
        });
    }
}
