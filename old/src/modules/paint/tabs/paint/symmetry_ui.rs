//! The symmetry guide on the canvas and its two handles (QA-0187): drag the centre dot to move the axis, drag the
//! ring on the first ray to turn it, only while its ruler layer is the current one. The bar's Mirror button arms one drag that draws the axis anywhere. The maths is in `symmetry.rs`.
//! The setup lives in a ruler layer (card 229); this frame's copy is `Paint::sym`.

use super::symmetry::{Kind, Sym, Symmetry};
use super::*;

const GRAB: f32 = 11.0;
const HANDLE: f32 = 46.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grab {
    Centre,
    Turn,
    Line,
}

impl Paint {
    /// Reads the target ruler layer's symmetry into `sym` (none there: a fresh one, off) as the frame starts.
    pub(super) fn sym_load(&mut self, doc: Option<&Doc>) {
        let Some(d) = doc else {
            self.rules.sym_was = None;
            return;
        };
        let now = d.stack.ruler_target().and_then(|k| d.stack.list[k].rulers.as_ref()).map_or_else(Symmetry::default, |r| r.sym);
        self.rules.sym = now;
        self.rules.sym_held = d.stack.held_rulers().is_some();
        self.rules.sym_was = Some((d.id, now));
    }
    /// Writes `sym` back to its ruler layer when this frame changed it (adding the layer when there is none). The
    /// change is a layer change: `Stack::track` makes it an undo step, a drag one step when it is let go.
    pub(super) fn sym_store(&mut self, d: &mut Doc) {
        if self.rules.sym_was.is_some_and(|(id, was)| id == d.id && was != self.rules.sym) {
            let sym = self.rules.sym;
            d.stack.edit_rulers(&d.buf, |r| r.sym = sym);
            self.rules.sym_was = Some((d.id, sym));
        }
    }
    fn sym_now(&self, doc: &Doc) -> Sym {
        Sym::of(&self.rules.sym, doc.buf.w as f32, doc.buf.h as f32)
    }
    fn sym_turn_at(&self, s: &Sym) -> (f32, f32) {
        let a = s.handle_dir();
        let r = HANDLE / self.view.zoom.max(0.01);
        (s.c.0 + a.cos() * r, s.c.1 + a.sin() * r)
    }
    /// Where a press grabs a handle: the symmetry is showing, the tool draws and its ruler layer is current.
    fn sym_grab(&self, doc: &Doc, pos: Pos2) -> Option<Grab> {
        if !self.sym_shown(doc) || doc.stack.held_rulers().is_none() {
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
    /// The axis shows while the symmetry is on, its ruler layer shows and the tool takes it.
    fn sym_shown(&self, doc: &Doc) -> bool {
        let layer_shows = doc.stack.ruler_target().is_none_or(|k| doc.stack.list[k].shown && !doc.stack.hidden_by_folder(k));
        self.rules.sym.active() && layer_shows && self.pick.xform.is_none() && self.takes_symmetry()
    }
    /// The handle drag. True when the event was used.
    pub(super) fn sym_event(&mut self, e: &egui::Event, doc: &Doc) -> bool {
        match e {
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. }
                if self.view.canvas_rect.contains(*pos) && self.drag.is_none() && self.rules.sym_drag.is_none() =>
            {
                if self.rules.sym_arm && self.takes_symmetry() {
                    let p = self.to_texel_f(*pos);
                    let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
                    self.rules.sym_arm = false;
                    self.rules.sym_drag = Some(Grab::Line);
                    self.rules.sym.kind = Kind::Mirror;
                    self.rules.sym.x = true;
                    self.rules.sym.y = false;
                    self.rules.sym.at = (round_to((p.0 / w).clamp(0.0, 1.0), w), round_to((p.1 / h).clamp(0.0, 1.0), h));
                    return true;
                }
                self.rules.sym_drag = self.sym_grab(doc, *pos);
                self.rules.sym_drag.is_some()
            }
            egui::Event::PointerMoved(pos) if self.rules.sym_drag.is_some() => {
                let p = self.to_texel_f(*pos);
                let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
                match self.rules.sym_drag {
                    Some(Grab::Centre) => {
                        let at = ((p.0 / w).clamp(0.0, 1.0), (p.1 / h).clamp(0.0, 1.0));
                        self.rules.sym.at = (round_to(at.0, w), round_to(at.1, h));
                    }
                    Some(Grab::Line) => {
                        let s = self.sym_now(doc);
                        if (p.0 - s.c.0).hypot(p.1 - s.c.1) * self.view.zoom > 4.0 {
                            self.rules.sym.angle = s.angle_toward(p).round();
                        }
                    }
                    Some(Grab::Turn) => {
                        let a = self.sym_now(doc).angle_toward(p);
                        self.rules.sym.angle = a.round();
                    }
                    None => {}
                }
                true
            }
            egui::Event::PointerButton { pressed: false, .. } if self.rules.sym_drag.is_some() => {
                self.rules.sym_drag = None;
                true
            }
            _ => false,
        }
    }
    /// The dashed rays over the canvas, with the centre dot and the turn ring while they can be dragged; `tp` maps a
    /// canvas point to the screen.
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
        if doc.stack.held_rulers().is_none() {
            return;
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
            let on = self.rules.sym.kind == kind;
            let label = if labels { name } else { "" };
            if crate::theme::icon_text_button(ui, icon, label, on, &format!("{name}: {tip}")).clicked() {
                if on && kind != Kind::Mirror {
                    self.rules.sym.kind = Kind::Mirror;
                } else {
                    self.rules.sym.kind = kind;
                }
            }
        }
    }
    fn sym_switches(&mut self, ui: &mut egui::Ui, labels: bool) {
        if self.rules.sym.kind != Kind::Mirror {
            return;
        }
        for (on, icon, name, tip) in [
            (&mut self.rules.sym.x, "mirror", "Mirror X", "Draw the same on the other side of the upright axis"),
            (&mut self.rules.sym.y, "mirror_h", "Mirror Y", "Draw the same on the other side of the cross axis"),
        ] {
            if crate::theme::icon_text_button(ui, icon, if labels { name } else { "" }, *on, tip).clicked() {
                *on = !*on;
            }
        }
    }
    /// The symmetry drop-down (tool bar chevron beside Mirror): kind, X and Y, turns, angle and centre, with reset.
    pub(super) fn symmetry_rows(&mut self, ui: &mut egui::Ui) {
        let set = |s: &Symmetry| (s.kind, s.x, s.y);
        let before = set(&self.rules.sym);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            self.sym_kind_buttons(ui, true);
            self.sym_switches(ui, true);
        });
        // The mirror line still to be drawn would undo what was just picked.
        self.rules.sym_arm &= set(&self.rules.sym) == before;
        let o = &mut self.rules.sym;
        let on = o.active();
        if o.kind != Kind::Mirror {
            let mut n = o.n.clamp(super::symmetry::MIN_N, super::symmetry::MAX_N) as f32;
            ui.add(
                crate::theme::BarSlider::new(&mut n, super::symmetry::MIN_N as f32..=super::symmetry::MAX_N as f32, "Turns")
                    .icon("rotate", crate::theme::GROUP_5),
            );
            o.n = n.round() as u32;
        }
        if on {
            // These move the line, so like its handles they need the ruler layer current.
            crate::theme::enabled_group(ui, self.rules.sym_held, "Select the ruler layer to move the mirror", |ui| {
                if o.kind != Kind::Radial {
                    ui.add(
                        crate::theme::BarSlider::new(&mut o.angle, -180.0..=180.0, "Axis angle")
                            .icon("rotate", crate::theme::GROUP_5)
                            .suffix(" deg"),
                    );
                }
                let mut at = (o.at.0 * 100.0, o.at.1 * 100.0);
                ui.add(crate::theme::BarSlider::new(&mut at.0, 0.0..=100.0, "Centre X").icon("move", crate::theme::GROUP_5).suffix(" %"));
                ui.add(crate::theme::BarSlider::new(&mut at.1, 0.0..=100.0, "Centre Y").icon("move", crate::theme::GROUP_5).suffix(" %"));
                o.at = (at.0 / 100.0, at.1 / 100.0);
                let tip = "Centre the axis on the canvas and stand it upright";
                if crate::theme::icon_text_button(ui, "center", "Centre", false, tip).clicked() {
                    o.at = (0.5, 0.5);
                    o.angle = 0.0;
                }
            });
        }
    }
    /// The tool bar's symmetry: one Mirror button. Off to on arms a drag that draws the mirror line anywhere on the
    /// canvas; on to off clears it.
    pub(super) fn symmetry_bar(&mut self, ui: &mut egui::Ui) {
        let o = &mut self.rules.sym;
        let on = o.active();
        let tip = if self.rules.sym_arm {
            "Mirror: drag across the canvas to draw the mirror line"
        } else if on && self.rules.sym_held {
            "Mirror is on: drag its dot or ring to move or turn the line. Click to turn it off"
        } else if on {
            "Mirror is on: select its ruler layer to move or turn the line. Click to turn it off"
        } else {
            "Mirror: click, then drag across the canvas to draw a line the stroke is mirrored over"
        };
        if crate::theme::icon_text_button(ui, "mirror", "", on, tip).clicked() {
            if on {
                o.off();
                self.rules.sym_arm = false;
            } else {
                (o.kind, o.x, o.y) = (Kind::Mirror, true, false);
                self.rules.sym_arm = true;
            }
        }
    }
}
