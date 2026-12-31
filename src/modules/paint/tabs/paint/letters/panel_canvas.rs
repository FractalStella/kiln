//! Comic panels on the canvas: a line drawn through a panel cuts it, an edge or a corner is dragged with its neighbours, a
//! drag beside the panels draws a new one. Nothing is drawn on the layer until the drag ends, so it never waits.
use super::super::cursor::Look as Pointer;
use super::super::lasso;
use super::canvas::{SLOP, dot};
use super::*;
use crate::gfx::lettering::Lettering;
use crate::gfx::lettering::panels::{LAYOUTS, Panel, Part, snapped};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Shape, Stroke};

/// How close to an edge or a corner, on screen, a press takes it.
const GRAB: f32 = 8.0;

/// What a drag does.
pub(super) enum Hold {
    Corner {
        n: usize,
        k: usize,
        was: Box<Sheet>,
    },
    Edge {
        n: usize,
        e: usize,
        was: Box<Sheet>,
    },
    /// Draws the line that cuts; let go where it began, it picks panel `n`.
    Cut {
        from: Pt,
        to: Pt,
        n: usize,
    },
    /// Draws a new panel.
    Draw {
        from: Pt,
        to: Pt,
    },
}

fn far(a: Pt, b: Pt) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Paint {
    fn panel_size(d: &Doc) -> (f32, f32) {
        (d.buf.w as f32, d.buf.h as f32)
    }

    /// Every frame: keeps the panels here and on their layer in step.
    pub(super) fn panel_tick(&mut self, ctx: &egui::Context, d: &mut Doc) {
        if self.tool != Tool::Panel {
            let t = &mut self.text;
            (t.sheet_of, t.sheet_seen, t.panel, t.hold) = (None, None, None, None);
            return;
        }
        if self.text.hold.is_some() && !ctx.input(|i| i.pointer.any_down()) {
            // The release never came: the pointer was let go outside the window.
            self.panel_release(d);
        }
        self.panel_sync(d);
    }

    /// The Panels tool's part of Paint's fixed keys. True when used.
    pub(super) fn panel_key(&mut self, d: &mut Doc, key: Key) -> bool {
        if self.text.panel.is_none() {
            return false;
        }
        match key {
            // With a selection the key erases inside it.
            Key::Backspace if self.pick.sel.is_some() => return false,
            Key::Escape => self.text.panel = None,
            Key::Backspace => self.panel_want(d, Want::DeletePanel),
            _ => return false,
        }
        true
    }

    /// Reads the current layer's panels when they changed there, writes them when they changed here.
    fn panel_sync(&mut self, d: &mut Doc) {
        let t = &mut self.text;
        let layer = &d.stack.list[d.stack.active];
        let Some(now) = layer.text.as_ref().and_then(|t| t.sheet.as_ref()) else {
            if t.sheet_of.take().is_some() {
                (t.sheet_seen, t.panel, t.hold) = (None, None, None);
                t.sheet.panels.clear();
            }
            // The next page's measures suit the canvas, until they are set by hand.
            if t.sheet_size != (d.buf.w, d.buf.h) {
                t.sheet_size = (d.buf.w, d.buf.h);
                t.sheet = Sheet::sized(d.buf.w as f32, d.buf.h as f32);
            }
            return;
        };
        if t.sheet_of != Some(layer.uid) || t.sheet_seen.as_ref() != Some(now) {
            (t.sheet, t.sheet_seen, t.sheet_of) = (now.clone(), Some(now.clone()), Some(layer.uid));
            t.panel = t.panel.filter(|n| *n < now.panels.len());
            t.hold = None;
            return;
        }
        if t.hold.is_some() || t.sheet == *now {
            return;
        }
        if layer.lock_pixels {
            t.sheet = now.clone();
            self.status = "This layer's pixels are locked: unlock it in the Layers panel to change its panels".into();
            return;
        }
        let Some(mut all) = layer.text.clone() else { return };
        t.sheet.number(d.stack.last_panel_id());
        let old: Vec<u32> = now.panels.iter().map(|p| p.id).collect();
        let new: Vec<u32> = t.sheet.panels.iter().map(|p| p.id).filter(|id| !old.contains(id)).collect();
        all.sheet = Some(t.sheet.clone());
        t.sheet_seen = Some(t.sheet.clone());
        d.stack.retext(&mut d.buf, all, std::mem::take(&mut t.fresh));
        if !new.is_empty() {
            d.stack.add_panel_folders(&mut d.buf, &new);
            d.stack.join_step();
        }
        Self::mark_changed(d);
    }

    /// Puts the panels on a new layer when the current one has none.
    fn panel_layer(&mut self, d: &mut Doc) {
        if self.text.sheet_of.is_some() {
            return self.panel_sync(d);
        }
        self.text.sheet.number(d.stack.last_panel_id());
        let sheet = self.text.sheet.clone();
        let ids: Vec<u32> = sheet.panels.iter().map(|p| p.id).collect();
        d.stack.add_text(&mut d.buf, Lettering { sheet: Some(sheet.clone()), ..Lettering::default() });
        (self.text.sheet_of, self.text.sheet_seen) = (Some(d.stack.list[d.stack.active].uid), Some(sheet));
        d.stack.add_panel_folders(&mut d.buf, &ids);
        Self::mark_changed(d);
    }

    pub(super) fn panel_want(&mut self, d: &mut Doc, want: Want) {
        let (w, h) = Self::panel_size(d);
        self.text.fresh = true;
        match want {
            Want::Layout(n) => {
                self.text.sheet.arrange(&LAYOUTS[n % LAYOUTS.len()], w, h);
                self.text.panel = None;
                self.panel_layer(d);
            }
            Want::DeletePanel => {
                let Some(n) = self.text.panel.take().filter(|n| *n < self.text.sheet.panels.len()) else { return };
                self.text.sheet.panels.remove(n);
                let only = d.stack.list[d.stack.active].text.as_ref().is_some_and(|t| t.blocks.is_empty());
                // A page with no panel left would be a blank sheet over the picture.
                if self.text.sheet.panels.is_empty() && only && self.text.sheet_of.is_some() {
                    d.stack.remove(&mut d.buf);
                    Self::mark_changed(d);
                }
                self.panel_sync(d);
            }
            Want::SelectPanel => self.panel_select(d),
            Want::DrawInPanel => {
                let Some(n) = self.text.panel else { return };
                // A change still waiting reaches the layer first.
                self.panel_sync(d);
                let Some(id) = self.text.sheet.panels.get(n).map(|p| p.id).filter(|id| *id != 0) else { return };
                d.stack.add_panel_folders(&mut d.buf, &[id]);
                let Some(folder) = d.stack.panel_folder(id) else { return };
                self.panel_select(d);
                d.stack.switch(&mut d.buf, folder);
                d.stack.list[folder].open = true;
                d.stack.add(&mut d.buf, None, None);
                self.tool = Tool::Brush;
                Self::mark_changed(d);
            }
        }
    }

    /// Selects the inside of the picked panel.
    fn panel_select(&mut self, d: &Doc) {
        let Some(p) = self.text.panel.and_then(|n| self.text.sheet.panels.get(n)) else { return };
        let pts: Vec<(f32, f32)> = p.pts.iter().map(|p| (p[0], p[1])).collect();
        self.sel_edit();
        let shape = lasso::Shape::from_outline(&pts, d.buf.w, d.buf.h, true);
        self.pick.sel = shape.as_ref().map(|s| s.area);
        self.pick.shape = shape;
    }

    /// The Panels tool's part of a canvas event. True when used.
    pub(in super::super) fn panel_event(&mut self, e: &Event, d: &mut Doc, inside: bool, mods: Modifiers) -> bool {
        if self.tool != Tool::Panel || self.pick.xform.is_some() || self.live.is_some() || self.drag.is_some() {
            return false;
        }
        match e {
            Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, .. } if inside => self.panel_press(d, *pos, mods),
            Event::PointerButton { button: PointerButton::Secondary, pressed: true, .. } if self.text.hold.is_some() => {
                // The other button gives the drag up.
                self.text.hold = None;
                if let Some(s) = self.text.sheet_seen.clone() {
                    self.text.sheet = s;
                }
                true
            }
            Event::PointerButton { button: PointerButton::Secondary, .. } => inside,
            Event::PointerMoved(pos) if self.text.hold.is_some() => {
                self.panel_drag(d, *pos, mods);
                true
            }
            Event::PointerButton { button: PointerButton::Primary, pressed: false, .. } if self.text.hold.is_some() => {
                self.panel_release(d);
                true
            }
            _ => false,
        }
    }

    /// False when the press is not the tool's: Alt picks a colour away from the borders.
    fn panel_press(&mut self, d: &mut Doc, pos: Pos2, mods: Modifiers) -> bool {
        self.panel_sync(d);
        let (_, p) = self.snapped(d, self.to_texel(pos), self.to_texel_f(pos), None);
        let (p, near) = (Pt::from(p), GRAB / self.view.zoom);
        let mut picked = self.text.panel;
        let mut hit = self.text.sheet_of.and_then(|_| self.text.sheet.hit(p, near, picked));
        if mods.alt && !matches!(hit, Some((_, Part::Corner(_) | Part::Edge(_)))) {
            return false;
        }
        if hit.is_none()
            && let Some((k, h)) = topmost(d, |t| t.sheet.as_ref()?.hit(p, near, None))
        {
            d.stack.switch(&mut d.buf, k);
            // The panel picked was another page's.
            (self.text.panel, picked) = (None, None);
            self.panel_sync(d);
            hit = Some(h);
        }
        let t = &mut self.text;
        t.fresh = true;
        let was = || Box::new(t.sheet.clone());
        t.hold = Some(match hit {
            Some((n, Part::Corner(k))) => Hold::Corner { n, k, was: was() },
            Some((n, Part::Edge(e))) => Hold::Edge { n, e, was: was() },
            Some((n, Part::Inside)) => match picked.filter(|a| mods.shift && *a != n) {
                Some(a) => {
                    // Shift+click joins the panel to the picked one.
                    t.sheet.merge(a, n);
                    t.panel = Some(if n < a { a - 1 } else { a });
                    self.panel_sync(d);
                    return true;
                }
                None => Hold::Cut { from: p, to: p, n },
            },
            None => Hold::Draw { from: p, to: p },
        });
        true
    }

    fn panel_drag(&mut self, d: &Doc, pos: Pos2, mods: Modifiers) {
        let (_, p) = self.snapped(d, self.to_texel(pos), self.to_texel_f(pos), None);
        let (p, near) = (Pt::from(p), GRAB / self.view.zoom);
        let (w, h) = Self::panel_size(d);
        let t = &mut self.text;
        match &mut t.hold {
            Some(Hold::Corner { n, k, was }) => {
                t.sheet = (**was).clone();
                t.sheet.move_corner(*n, *k, p);
            }
            Some(Hold::Edge { n, e, was }) => {
                t.sheet = (**was).clone();
                let to = if mods.command { p } else { was.snap_edge(*n, *e, p, [w, h], near) };
                t.sheet.move_edge(*n, *e, to, mods.alt);
            }
            Some(Hold::Cut { from, to, .. }) => {
                let ways = t.sheet.ways(*from);
                *to = if mods.command { p } else { snapped(*from, p, &ways, mods.shift) };
            }
            Some(Hold::Draw { to, .. }) => *to = p,
            None => {}
        }
    }

    fn panel_release(&mut self, d: &mut Doc) {
        let slop = SLOP / self.view.zoom;
        let t = &mut self.text;
        match t.hold.take() {
            Some(Hold::Cut { from, to, n }) => {
                if far(from, to) <= slop {
                    t.panel = Some(n);
                } else if t.sheet.cut(from, to) {
                    t.panel = None;
                }
            }
            Some(Hold::Draw { from, to }) => {
                let (min, max) = ([from[0].min(to[0]), from[1].min(to[1])], [from[0].max(to[0]), from[1].max(to[1])]);
                if (max[0] - min[0]).min(max[1] - min[1]) > slop {
                    t.sheet.panels.push(Panel::rect(min.map(f32::round), max.map(f32::round)));
                    t.panel = Some(t.sheet.panels.len() - 1);
                    return self.panel_layer(d);
                }
                t.panel = None;
            }
            Some(Hold::Corner { n, .. } | Hold::Edge { n, .. }) => t.panel = Some(n),
            None => {}
        }
        self.panel_sync(d);
    }

    /// The picked panel, and what a drag will do.
    pub(in super::super) fn panel_draw(&self, painter: &egui::Painter) {
        if self.tool != Tool::Panel {
            return;
        }
        let t = &self.text;
        let line = |p: &[Pt], closed: bool| {
            let p: Vec<Pos2> = p.iter().map(|p| self.letter_screen(*p)).collect();
            for (w, c) in [(3.0, crate::theme::BACKGROUND), (1.5, crate::theme::ACCENT)] {
                let s = Stroke::new(w, c);
                painter.add(if closed { Shape::closed_line(p.clone(), s) } else { Shape::line(p.clone(), s) });
            }
        };
        match &t.hold {
            Some(Hold::Corner { .. } | Hold::Edge { .. }) => t.sheet.panels.iter().for_each(|p| line(&p.pts, true)),
            Some(Hold::Cut { from, to, .. }) => {
                let mut after = t.sheet.clone();
                if far(*from, *to) > SLOP / self.view.zoom && after.cut(*from, *to) {
                    after.panels.iter().filter(|p| !t.sheet.panels.contains(p)).for_each(|p| line(&p.pts, true));
                }
                line(&[*from, *to], false);
            }
            Some(Hold::Draw { from, to }) => line(&[*from, [to[0], from[1]], *to, [from[0], to[1]]], true),
            None => {
                if let Some(p) = t.panel.and_then(|n| t.sheet.panels.get(n)) {
                    line(&p.pts, true);
                    p.pts.iter().for_each(|p| dot(painter, self.letter_screen(*p), 5.0));
                }
            }
        }
    }

    /// The pointer over a panel: an arrow across an edge, the move cross on a corner.
    pub(in super::super) fn panel_cursor(&self, at: Pos2) -> Option<Pointer> {
        if self.tool != Tool::Panel || self.text.sheet_of.is_none() || !matches!(self.text.hold, None | Some(Hold::Edge { .. })) {
            return None;
        }
        let s = &self.text.sheet;
        match s.hit(self.to_texel_f(at).into(), GRAB / self.view.zoom, self.text.panel)? {
            (n, Part::Edge(e)) => {
                let (a, b) = s.panels[n].edge(e);
                let along = self.letter_screen(b) - self.letter_screen(a);
                Some(Pointer::Resize(along.angle() + std::f32::consts::FRAC_PI_2))
            }
            (_, Part::Corner(_)) => Some(Pointer::Move),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/letters/panel_canvas/tests.rs"]
mod tests;
