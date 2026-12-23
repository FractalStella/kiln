use super::{keyops::*, *};
use crate::{gfx::rig2d::rig::curve, theme, ui::timeline};

#[derive(Clone, Debug)]
pub enum CDrag {
    None,
    Time,
    Pan,
    Keys { last: Pos2, anchor: f32 },
    Handle { ks: KSel, out: bool },
    Marquee { from: Pos2, add: bool, base: Vec<KSel> },
}
pub struct CurveState {
    pub fit_pending: bool,
    pub t0: f32,
    pub pps: f32,
    pub vc: f32,
    pub ppv: f32,
    pub vis: [bool; 6],
    pub drag: CDrag,
}
impl Default for CurveState {
    fn default() -> Self {
        CurveState { fit_pending: true, t0: 0.0, pps: 100.0, vc: 0.0, ppv: 1.0, vis: [true; 6], drag: CDrag::None }
    }
}
fn chan_col(c: Chan) -> Color32 {
    match c {
        Chan::X => theme::DANGER,
        Chan::Y => theme::SUCCESS,
        Chan::Rot => theme::ACCENT,
        Chan::Sx => theme::ACCENT,
        Chan::Sy => theme::TEXT,
        Chan::Alpha => theme::TEXT_MUTED,
    }
}

impl Rig2d {
    fn fit_curves(&mut self, w: f32, h: f32) {
        let multi: Option<Vec<bool>> = (|| {
            let a = self.cur_anim()?;
            let tr = track_of(a, self.sel_target()?)?;
            Some(Chan::ALL.iter().map(|c| tr.chan(*c).len() >= 2).collect())
        })();
        if self.x.ksel.is_empty() {
            if let Some(m) = multi {
                if m.iter().any(|x| *x) {
                    for (i, x) in m.iter().enumerate() {
                        self.x.cv.vis[i] = *x;
                    }
                }
            }
        }
        let Some(a) = self.cur_anim() else { return };
        let Some(tr) = self.sel_target().and_then(|t| track_of(a, t)) else { return };
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        let sel: Vec<&KSel> = self.x.ksel.iter().collect();
        let only_sel = !sel.is_empty();
        for (i, c) in Chan::ALL.iter().enumerate() {
            if !self.x.cv.vis[i] {
                continue;
            }
            for k in tr.chan(*c) {
                if only_sel && !sel.iter().any(|s| s.ch == Some(*c) && s.t == tq(k.t)) {
                    continue;
                }
                lo = lo.min(k.v);
                hi = hi.max(k.v);
            }
        }
        if lo > hi {
            lo = -1.0;
            hi = 1.0;
        }
        if (hi - lo) < 1e-3 {
            lo -= 1.0;
            hi += 1.0;
        }
        let pad = (hi - lo) * 0.15;
        let len = a.length.max(0.1);
        let cv = &mut self.x.cv;
        cv.t0 = -len * 0.02;
        cv.pps = (w / (len * 1.06)).max(5.0);
        cv.vc = (lo + hi) / 2.0;
        cv.ppv = (h / (hi - lo + 2.0 * pad)).max(1e-4);
        cv.fit_pending = false;
    }
    fn curve_op(&mut self, f: impl FnOnce(&mut Anim, &[KSel])) {
        let sel = self.x.ksel.clone();
        if let Some(a) = self.anim_mut() {
            f(a, &sel);
        }
        bump_rev();
        self.commit();
        self.dirty = true;
        self.refresh_pose();
    }
    pub(super) fn curves_view(&mut self, ui: &mut egui::Ui) {
        if fx_tracks::curves_active(self) {
            fx_tracks::curves(self, ui);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (i, c) in Chan::ALL.iter().enumerate() {
                let mut on = self.x.cv.vis[i];
                if crate::theme::kit::checkbox(ui, &mut on, egui::RichText::new(c.label()).color(chan_col(*c))).changed() {
                    self.x.cv.vis[i] = on;
                }
            }
            if crate::theme::btn(ui, "Fit (H)").on_hover_text("Fit the view to the selected keys (or all visible channels)").clicked() {
                self.x.cv.fit_pending = true;
            }
            ui.separator();
            ui.label("handles:");
            let n = self.x.ksel.len();
            for (lbl, kind, tip) in [
                ("Auto", 0, "Smooth tangents computed from the neighbours"),
                ("Linear", 1, "Straight segment to the next key"),
                ("Step", 2, "Hold until the next key"),
                ("Free", 3, "Drag the handles by hand"),
            ] {
                if ui
                    .add_enabled(n > 0, crate::theme::kit::Button::new(lbl))
                    .on_disabled_hover_text("Select keys on the timeline first")
                    .on_hover_text(tip)
                    .clicked()
                {
                    self.curve_op(|a, sel| {
                        for s in sel {
                            let (Some(tr), Some(c)) = (track_mut(a, s.target), s.ch) else { continue };
                            let keys = tr.chan_mut(c);
                            if let Some(i) = keys.iter().position(|k| tq(k.t) == s.t) {
                                match kind {
                                    0 => {
                                        keys[i].e = Ease::Bezier;
                                        keys[i].ht = Hnd::Auto;
                                    }
                                    1 => keys[i].e = Ease::Linear,
                                    2 => keys[i].e = Ease::Step,
                                    _ => {
                                        let (hl, hr) = curve::handles(keys, i);
                                        keys[i].e = Ease::Bezier;
                                        keys[i].ht = Hnd::Free;
                                        keys[i].hl = hl;
                                        keys[i].hr = hr;
                                    }
                                }
                            }
                        }
                    });
                }
            }
            crate::theme::kit::menu_button(ui, "Presets", |ui| {
                for (name, c) in curve::PRESETS {
                    if ui
                        .add_enabled(n > 0, crate::theme::kit::Button::new(*name))
                        .on_disabled_hover_text("Select keys on the timeline first")
                        .clicked()
                    {
                        let c = *c;
                        self.curve_op(|a, sel| {
                            for s in sel {
                                let (Some(tr), Some(ch)) = (track_mut(a, s.target), s.ch) else { continue };
                                let keys = tr.chan_mut(ch);
                                if let Some(i) = keys.iter().position(|k| tq(k.t) == s.t) {
                                    curve::apply_cubic(keys, i, c);
                                }
                            }
                        });
                        ui.close();
                    }
                }
                for (name, bounce) in [("Bounce", true), ("Elastic", false)] {
                    if ui
                        .add_enabled(n > 0, crate::theme::kit::Button::new(name))
                        .on_disabled_hover_text("Select keys on the timeline first")
                        .on_hover_text("Replaces the segment after each selected key with extra keys")
                        .clicked()
                    {
                        self.curve_op(|a, sel| {
                            for s in sel {
                                let (Some(tr), Some(ch)) = (track_mut(a, s.target), s.ch) else { continue };
                                let keys = tr.chan_mut(ch);
                                if let Some(i) = keys.iter().position(|k| tq(k.t) == s.t) {
                                    curve::apply_motion(keys, i, bounce);
                                }
                            }
                        });
                        ui.close();
                    }
                }
            });
            if ui
                .add_enabled(n > 0, crate::theme::kit::Button::new("Copy curve"))
                .on_disabled_hover_text("Select keys on the timeline first")
                .on_hover_text("Copy the easing (type + handles) of the first selected key")
                .clicked()
            {
                if let Some(a) = self.cur_anim() {
                    if let Some(s) = self.x.ksel.first() {
                        if let (Some(tr), Some(c)) = (track_of(a, s.target), s.ch) {
                            if let Some(i) = tr.chan(c).iter().position(|k| tq(k.t) == s.t) {
                                let (hl, hr) = curve::handles(tr.chan(c), i);
                                let k = &tr.chan(c)[i];
                                self.x.ease_clip = Some((k.e, hl, hr, k.ht));
                                self.status = "curve copied".into();
                            }
                        }
                    }
                }
            }
            if ui
                .add_enabled(n > 0 && self.x.ease_clip.is_some(), crate::theme::kit::Button::new("Paste curve"))
                .on_disabled_hover_text("Copy a curve and select keys first")
                .on_hover_text("Apply the copied easing to every selected key (handle size scales with the segment)")
                .clicked()
            {
                if let Some((e, hl, hr, ht)) = self.x.ease_clip {
                    self.curve_op(|a, sel| {
                        for s in sel {
                            let (Some(tr), Some(c)) = (track_mut(a, s.target), s.ch) else { continue };
                            if let Some(k) = tr.chan_mut(c).iter_mut().find(|k| tq(k.t) == s.t) {
                                k.e = e;
                                k.ht = ht;
                                k.hl = hl;
                                k.hr = hr;
                            }
                        }
                    });
                }
            }
        });
        let Some(a) = self.cur_anim().cloned() else { return };
        let Some(tg) = self.sel_target() else {
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Select a bone or layer to edit its curves.");
            return;
        };
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        let rect = resp.rect;
        painter.rect_filled(rect, 0.0, theme::BAR);
        let lm = 48.0;
        let plot = Rect::from_min_max(rect.min + vec2(lm, timeline::RULER_H), rect.max);
        let ruler = Rect::from_min_max(pos2(plot.min.x, rect.min.y), pos2(rect.max.x, plot.min.y));
        if self.x.cv.fit_pending {
            self.fit_curves(plot.width(), plot.height());
        }
        if self.multi.tl_hover && ui.ctx().input(|i| i.key_pressed(egui::Key::H)) && !ui.ctx().text_edit_focused() {
            self.x.cv.fit_pending = true;
        }
        let (ctrl, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
        if resp.hovered() {
            let sc = ui.input(|i| i.smooth_scroll_delta.y);
            if sc != 0.0 {
                if let Some(m) = resp.hover_pos() {
                    let f = (sc * 0.0015).exp();
                    let cv = &mut self.x.cv;
                    if ctrl || shift {
                        let v = cv.vc - (m.y - plot.center().y) / cv.ppv;
                        cv.ppv = (cv.ppv * f).clamp(1e-4, 1e5);
                        cv.vc = v + (m.y - plot.center().y) / cv.ppv;
                    } else {
                        let t = cv.t0 + (m.x - plot.min.x) / cv.pps;
                        cv.pps = (cv.pps * f).clamp(2.0, 20000.0);
                        cv.t0 = t - (m.x - plot.min.x) / cv.pps;
                    }
                }
            }
        }
        let (cv_t0, cv_pps, cv_vc, cv_ppv) = (self.x.cv.t0, self.x.cv.pps, self.x.cv.vc, self.x.cv.ppv);
        let axis = timeline::Axis { left: plot.min.x, right: plot.max.x, start: cv_t0, scale: cv_pps, length: a.length, fps: a.fps };
        let t2x = |t: f32| axis.x(t);
        let x2t = |x: f32| axis.at(x);
        let v2y = |v: f32| plot.center().y - (v - cv_vc) * cv_ppv;
        let y2v = |y: f32| cv_vc - (y - plot.center().y) / cv_ppv;
        let pa = painter.with_clip_rect(plot);
        let nice = |span: f32| {
            let raw = span / 6.0;
            let p = 10f32.powf(raw.log10().floor());
            let m = raw / p;
            p * if m < 1.5 {
                1.0
            } else if m < 3.5 {
                2.0
            } else if m < 7.5 {
                5.0
            } else {
                10.0
            }
        };
        timeline::ruler(&painter, ruler, &axis, &|t| axis.frame(t).to_string());
        timeline::grid(&pa, plot, &axis);
        let vs = nice((plot.height() / cv_ppv).max(1e-6));
        let mut v = (y2v(plot.max.y) / vs).floor() * vs;
        while v <= y2v(plot.min.y) {
            let y = v2y(v);
            painter.line_segment(
                [pos2(plot.min.x, y), pos2(plot.max.x, y)],
                Stroke::new(1.0, if v.abs() < vs * 0.01 { theme::SEPARATOR } else { theme::CONTROL }),
            );
            painter.text(
                pos2(rect.min.x + 4.0, y),
                egui::Align2::LEFT_CENTER,
                format!("{v:.1}"),
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::TEXT_MUTED,
            );
            v += vs;
        }
        pa.rect_filled(Rect::from_min_max(pos2(t2x(a.length), plot.min.y), plot.max), 0.0, theme::a(theme::SHADOW, 80));
        let tr = track_of(&a, tg);
        let sel_set: std::collections::HashSet<KSel> = self.x.ksel.iter().copied().collect();
        let mut pts: Vec<(Pos2, KSel)> = vec![];
        let mut hpts: Vec<(Pos2, KSel, bool)> = vec![];
        if let Some(tr) = tr {
            for (ci, c) in Chan::ALL.iter().enumerate() {
                if !self.x.cv.vis[ci] {
                    continue;
                }
                let keys = tr.chan(*c);
                if keys.is_empty() {
                    continue;
                }
                let col = chan_col(*c);
                let mut line: Vec<Pos2> = vec![];
                let mut x = plot.min.x;
                while x <= plot.max.x + 3.0 {
                    line.push(pos2(x, v2y(sample_keys(keys, x2t(x), 0.0))));
                    x += 3.0;
                }
                pa.add(egui::Shape::line(line, Stroke::new(1.6, col)));
                for (i, k) in keys.iter().enumerate() {
                    let ks = KSel { target: tg, ch: Some(*c), t: tq(k.t) };
                    let p = pos2(t2x(k.t), v2y(k.v));
                    let on = sel_set.contains(&ks);
                    if on {
                        let (hl, hr) = curve::handles(keys, i);
                        if i > 0 && keys[i - 1].e == Ease::Bezier {
                            let h = pos2(t2x(k.t + hl[0]), v2y(k.v + hl[1]));
                            pa.line_segment([p, h], Stroke::new(1.0, col));
                            pa.circle(h, 3.5, theme::BAR, Stroke::new(1.5, col));
                            hpts.push((h, ks, false));
                        }
                        if k.e == Ease::Bezier && i + 1 < keys.len() {
                            let h = pos2(t2x(k.t + hr[0]), v2y(k.v + hr[1]));
                            pa.line_segment([p, h], Stroke::new(1.0, col));
                            pa.circle(h, 3.5, theme::BAR, Stroke::new(1.5, col));
                            hpts.push((h, ks, true));
                        }
                    }
                    pa.circle(
                        p,
                        if on { 5.0 } else { 3.5 },
                        if on { theme::ACCENT } else { col },
                        Stroke::new(1.0, if on { theme::TEXT } else { theme::BACKGROUND }),
                    );
                    pts.push((p, ks));
                }
            }
        }
        timeline::playhead_line(&pa, &axis, plot.min.y, plot.max.y, self.t);
        timeline::playhead(&painter, ruler, &axis, self.t, &axis.frame(self.t).to_string());
        let (mid, sec) = ui.input(|i| (i.pointer.middle_down(), i.pointer.secondary_down()));
        let fps = a.fps;
        let snap = |t: f32| (t * fps).round() / fps;
        let hit_pt = |p: Pos2| {
            pts.iter()
                .filter(|(k, _)| (*k - p).length() < 9.0)
                .min_by(|a, b| (a.0 - p).length().total_cmp(&(b.0 - p).length()))
                .map(|(_, s)| *s)
        };
        if resp.drag_started() {
            if let Some(p) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()) {
                if mid || sec {
                    self.x.cv.drag = CDrag::Pan;
                } else if ruler.contains(p) {
                    self.x.cv.drag = CDrag::Time;
                } else if let Some((_, ks, out)) = hpts.iter().find(|(h, _, _)| (*h - p).length() < 8.0).cloned() {
                    self.x.cv.drag = CDrag::Handle { ks, out };
                } else if let Some(ks) = hit_pt(p) {
                    if !sel_set.contains(&ks) {
                        if shift {
                            self.x.ksel.push(ks);
                        } else {
                            self.x.ksel = vec![ks];
                        }
                    }
                    self.x.cv.drag = CDrag::Keys { last: p, anchor: ks.t as f32 / 1e4 };
                } else {
                    self.x.cv.drag = CDrag::Marquee { from: p, add: shift, base: if shift { self.x.ksel.clone() } else { vec![] } };
                }
            }
        }
        if resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                match self.x.cv.drag.clone() {
                    CDrag::Time => {
                        self.t = axis.snap(axis.time(p.x));
                        self.dirty = true;
                        self.refresh_pose();
                    }
                    CDrag::Pan => {
                        let d = resp.drag_delta();
                        self.x.cv.t0 -= d.x / cv_pps;
                        self.x.cv.vc += d.y / cv_ppv;
                    }
                    CDrag::Keys { last, anchor } => {
                        let want = snap(x2t(p.x).max(0.0));
                        let dt = want - anchor;
                        let dv = -(p.y - last.y) / cv_ppv;
                        let mut applied = 0.0;
                        self.edit_keys_quiet(|a, sel| {
                            if dt.abs() > 1e-5 {
                                applied = move_keys(a, sel, dt);
                            }
                            if dv != 0.0 {
                                for s in sel.iter() {
                                    if let (Some(tr), Some(c)) = (track_mut(a, s.target), s.ch) {
                                        if let Some(k) = tr.chan_mut(c).iter_mut().find(|k| tq(k.t) == s.t) {
                                            k.v += dv;
                                        }
                                    }
                                }
                            }
                        });
                        self.x.cv.drag = CDrag::Keys { last: p, anchor: anchor + applied };
                        self.dirty = true;
                        self.refresh_pose();
                    }
                    CDrag::Handle { ks, out } => {
                        let (t, v) = (x2t(p.x), y2v(p.y));
                        let c = ks.ch.unwrap_or(Chan::X);
                        if let Some(an) = self.anim_mut() {
                            if let Some(tr) = track_mut(an, ks.target) {
                                let keys = tr.chan_mut(c);
                                if let Some(i) = keys.iter().position(|k| tq(k.t) == ks.t) {
                                    let (hl, hr) = curve::handles(keys, i);
                                    let (kt, kv) = (keys[i].t, keys[i].v);
                                    let dp = if i > 0 { kt - keys[i - 1].t } else { 0.0 };
                                    let dn = keys.get(i + 1).map_or(0.0, |n| n.t - kt);
                                    keys[i].ht = Hnd::Free;
                                    keys[i].hl = hl;
                                    keys[i].hr = hr;
                                    if out {
                                        keys[i].hr = [(t - kt).clamp(0.0, dn), v - kv];
                                        if ctrl {
                                            keys[i].hl = [-keys[i].hr[0], -keys[i].hr[1]];
                                        }
                                    } else {
                                        keys[i].hl = [(t - kt).clamp(-dp, 0.0), v - kv];
                                        if ctrl {
                                            keys[i].hr = [-keys[i].hl[0], -keys[i].hl[1]];
                                        }
                                    }
                                }
                            }
                        }
                        bump_rev();
                        self.dirty = true;
                        self.refresh_pose();
                    }
                    CDrag::Marquee { from, .. } => {
                        pa.rect(
                            Rect::from_two_pos(from, p),
                            0.0,
                            theme::a(theme::ACCENT, 28),
                            Stroke::new(1.0, theme::ACCENT),
                            egui::StrokeKind::Inside,
                        );
                    }
                    CDrag::None => {}
                }
            }
        }
        if resp.drag_stopped() {
            match std::mem::replace(&mut self.x.cv.drag, CDrag::None) {
                CDrag::Keys { .. } | CDrag::Handle { .. } => {
                    bump_rev();
                    self.commit();
                }
                CDrag::Marquee { from, add, base } => {
                    if let Some(p) = resp.interact_pointer_pos().or(ui.input(|i| i.pointer.latest_pos())) {
                        let r = Rect::from_two_pos(from, p);
                        let mut s = if add { base } else { vec![] };
                        for (k, ks) in &pts {
                            if r.contains(*k) && !s.contains(ks) {
                                s.push(*ks);
                            }
                        }
                        self.status = format!("{} keys selected", s.len());
                        self.x.ksel = s;
                    }
                }
                _ => {}
            }
        } else if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                if let Some(ks) = hit_pt(p) {
                    if shift {
                        if let Some(i) = self.x.ksel.iter().position(|s| *s == ks) {
                            self.x.ksel.remove(i);
                        } else {
                            self.x.ksel.push(ks);
                        }
                    } else {
                        self.x.ksel = vec![ks];
                    }
                    self.t = ks.t as f32 / 1e4;
                } else {
                    if !shift && !ruler.contains(p) {
                        self.x.ksel.clear();
                    }
                    if p.x >= plot.min.x {
                        self.t = snap(x2t(p.x).clamp(0.0, a.length));
                    }
                }
                self.dirty = true;
                self.refresh_pose();
            }
        }
    }
}
