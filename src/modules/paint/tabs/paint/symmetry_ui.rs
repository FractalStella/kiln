//! The symmetry guide on the canvas and its two handles (QA-0187): drag the centre dot to move the axis, drag the
//! ring on the first ray to turn it. The bar's Mirror button arms one drag that draws the axis anywhere. The maths is in `symmetry.rs`.

use super::symmetry::{Kind, Sym};
use super::*;

const GRAB: f32 = 11.0;
const HANDLE: f32 = 46.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grab {
    Centre,
    Turn,
    Line,
}

/// The tools that paint, and so copy through the symmetry.
pub fn draws(t: Tool) -> bool {
    !matches!(
        t,
        Tool::Pick
            | Tool::Rotate
            | Tool::Move
            | Tool::Select
            | Tool::Lasso
            | Tool::Wand
            | Tool::Text
            | Tool::Fill
            | Tool::Gradient
            | Tool::Smudge
            | Tool::Blur
            | Tool::Clone
            | Tool::Heal
    )
}

impl Paint {
    fn sym_now(&self, doc: &Doc) -> Sym {
        Sym::of(&self.opts, doc.buf.w as f32, doc.buf.h as f32)
    }
    fn sym_turn_at(&self, s: &Sym) -> (f32, f32) {
        let a = s.handle_dir();
        let r = HANDLE / self.zoom.max(0.01);
        (s.c.0 + a.cos() * r, s.c.1 + a.sin() * r)
    }
    /// Where a press grabs a handle, when the symmetry is showing and the tool draws.
    fn sym_grab(&self, doc: &Doc, pos: Pos2) -> Option<Grab> {
        if !self.sym_shown(doc) {
            return None;
        }
        let s = self.sym_now(doc);
        let turn = self.sym_turn_at(&s);
        if self.to_screen(s.c.0, s.c.1).distance(pos) <= GRAB {
            Some(Grab::Centre)
        } else if s.kind != Kind::Radial && self.to_screen(turn.0, turn.1).distance(pos) <= GRAB {
            Some(Grab::Turn)
        } else {
            None
        }
    }
    fn sym_shown(&self, doc: &Doc) -> bool {
        self.sym_now(doc).active() && self.xform.is_none() && draws(self.tool)
    }
    /// The handle drag. True when the event was used.
    pub(super) fn sym_event(&mut self, e: &egui::Event, doc: &Doc) -> bool {
        match e {
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. }
                if self.canvas_rect.contains(*pos) && self.drag.is_none() && self.sym_drag.is_none() =>
            {
                if self.sym_arm && draws(self.tool) {
                    let p = self.to_texel_f(*pos);
                    let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
                    self.sym_arm = false;
                    self.sym_drag = Some(Grab::Line);
                    self.opts.sym_kind = Kind::Mirror;
                    self.opts.sym_x = true;
                    self.opts.sym_y = false;
                    self.opts.sym_at = (round_to((p.0 / w).clamp(0.0, 1.0), w), round_to((p.1 / h).clamp(0.0, 1.0), h));
                    return true;
                }
                self.sym_drag = self.sym_grab(doc, *pos);
                self.sym_drag.is_some()
            }
            egui::Event::PointerMoved(pos) if self.sym_drag.is_some() => {
                let p = self.to_texel_f(*pos);
                let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
                match self.sym_drag {
                    Some(Grab::Centre) => {
                        let at = ((p.0 / w).clamp(0.0, 1.0), (p.1 / h).clamp(0.0, 1.0));
                        self.opts.sym_at = (round_to(at.0, w), round_to(at.1, h));
                    }
                    Some(Grab::Line) => {
                        let s = self.sym_now(doc);
                        if (p.0 - s.c.0).hypot(p.1 - s.c.1) * self.zoom > 4.0 {
                            self.opts.sym_angle = s.angle_toward(p).round();
                        }
                    }
                    Some(Grab::Turn) => {
                        let a = self.sym_now(doc).angle_toward(p);
                        self.opts.sym_angle = a.round();
                    }
                    None => {}
                }
                true
            }
            egui::Event::PointerButton { pressed: false, .. } if self.sym_drag.is_some() => {
                self.sym_drag = None;
                true
            }
            _ => false,
        }
    }
    /// The dashed rays, the centre dot and the turn ring over the canvas; `tp` maps a canvas point to the screen.
    pub(super) fn sym_draw(&self, painter: &egui::Painter, doc: &Doc, tp: &dyn Fn(f32, f32) -> Pos2) {
        if !self.sym_shown(doc) {
            return;
        }
        let s = self.sym_now(doc);
        let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
        let reach = (w * w + h * h).sqrt();
        let st = EStroke::new(1.0, crate::theme::INFO);
        let c = tp(s.c.0, s.c.1);
        for a in s.rays() {
            let end = tp(s.c.0 + a.cos() * reach, s.c.1 + a.sin() * reach);
            painter.extend(egui::Shape::dashed_line(&[c, end], st, 4.0, 4.0));
        }
        painter.circle_filled(c, 4.5, crate::theme::INFO);
        painter.circle_stroke(c, 4.5, EStroke::new(1.5, crate::theme::BACKGROUND));
        if s.kind != Kind::Radial {
            let t = self.sym_turn_at(&s);
            let t = tp(t.0, t.1);
            painter.circle_stroke(t, 5.0, EStroke::new(2.0, crate::theme::BACKGROUND));
            painter.circle_stroke(t, 5.0, EStroke::new(1.0, crate::theme::ACCENT));
        }
    }
}

/// A part of the canvas rounded to a whole pixel, so the axis sits on pixel edges.
fn round_to(part: f32, size: f32) -> f32 {
    if size <= 0.0 { part } else { (part * size).round() / size }
}

impl Paint {
    fn sym_kind_buttons(&mut self, ui: &mut egui::Ui, labels: bool) {
        for (kind, icon, name, tip) in [
            (Kind::Mirror, "mirror", "Mirror", "Mirror across the axis: X up and down, Y across"),
            (Kind::Radial, "radial", "Radial", "Copy the stroke around the centre, turn by turn"),
            (Kind::Kaleido, "kaleido", "Kaleidoscope", "Copy the stroke around the centre and mirror every copy"),
        ] {
            let on = self.opts.sym_kind == kind;
            let label = if labels { name } else { "" };
            if crate::theme::icon_text_button(ui, icon, label, on, &format!("{name}: {tip}")).clicked() {
                if on && kind != Kind::Mirror {
                    self.opts.sym_kind = Kind::Mirror;
                } else {
                    self.opts.sym_kind = kind;
                }
            }
        }
    }
    fn sym_switches(&mut self, ui: &mut egui::Ui, labels: bool) {
        if self.opts.sym_kind != Kind::Mirror {
            return;
        }
        for (on, icon, name, tip) in [
            (&mut self.opts.sym_x, "mirror", "Mirror X", "Draw the same on the other side of the upright axis"),
            (&mut self.opts.sym_y, "mirror_h", "Mirror Y", "Draw the same on the other side of the cross axis"),
        ] {
            if crate::theme::icon_text_button(ui, icon, if labels { name } else { "" }, *on, tip).clicked() {
                *on = !*on;
            }
        }
    }
    /// The symmetry drop-down (tool bar chevron beside Mirror): kind, X and Y, turns, angle and centre, with reset.
    pub(super) fn symmetry_rows(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            self.sym_kind_buttons(ui, true);
            self.sym_switches(ui, true);
        });
        let o = &mut self.opts;
        let on = o.sym_kind != Kind::Mirror || o.sym_x || o.sym_y;
        if o.sym_kind != Kind::Mirror {
            let mut n = o.sym_n.clamp(super::symmetry::MIN_N, super::symmetry::MAX_N) as f32;
            ui.add(
                crate::theme::BarSlider::new(&mut n, super::symmetry::MIN_N as f32..=super::symmetry::MAX_N as f32, "Turns")
                    .icon("rotate", crate::theme::GROUP_5),
            );
            o.sym_n = n.round() as u32;
        }
        if on && o.sym_kind != Kind::Radial {
            ui.add(
                crate::theme::BarSlider::new(&mut o.sym_angle, -180.0..=180.0, "Axis angle")
                    .icon("rotate", crate::theme::GROUP_5)
                    .suffix(" deg"),
            );
        }
        if on {
            let mut at = (o.sym_at.0 * 100.0, o.sym_at.1 * 100.0);
            ui.add(crate::theme::BarSlider::new(&mut at.0, 0.0..=100.0, "Centre X").icon("move", crate::theme::GROUP_5).suffix(" %"));
            ui.add(crate::theme::BarSlider::new(&mut at.1, 0.0..=100.0, "Centre Y").icon("move", crate::theme::GROUP_5).suffix(" %"));
            o.sym_at = (at.0 / 100.0, at.1 / 100.0);
            if crate::theme::icon_text_button(ui, "fit", "Centre", false, "Centre the axis on the canvas and stand it upright").clicked() {
                o.sym_at = (0.5, 0.5);
                o.sym_angle = 0.0;
            }
        }
    }
    /// The tool bar's symmetry: one Mirror button. Off to on arms a drag that draws the mirror line anywhere on the
    /// canvas; on to off clears it.
    pub(super) fn symmetry_bar(&mut self, ui: &mut egui::Ui) {
        let o = &mut self.opts;
        let on = o.sym_kind != Kind::Mirror || o.sym_x || o.sym_y;
        let tip = if self.sym_arm {
            "Mirror: drag across the canvas to draw the mirror line"
        } else if on {
            "Mirror is on: drag its dot or ring to move or turn the line. Click to turn it off"
        } else {
            "Mirror: click, then drag across the canvas to draw a line the stroke is mirrored over"
        };
        if crate::theme::icon_text_button(ui, "mirror", "", on, tip).clicked() {
            if on {
                o.sym_kind = Kind::Mirror;
                o.sym_x = false;
                o.sym_y = false;
                self.sym_arm = false;
            } else {
                o.sym_kind = Kind::Mirror;
                o.sym_x = true;
                o.sym_y = false;
                self.sym_arm = true;
            }
        }
    }
}
