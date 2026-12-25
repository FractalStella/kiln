use super::{visib::*, *};
use crate::{gfx::rig2d::rig::drive::*, theme};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DDrag {
    Value(u32),
    Move(u32),
}
#[derive(Default)]
pub struct DriveUi {
    pub overlay: bool,
    pub sel: Option<u32>,
    pub only_sel: bool,
    pub wrap_sibs: bool,
    pub neutral: Option<(u32, usize, Neutral)>,
    pub xsel: Vec<XSel>,
    pub thumbs: HashMap<Id, (egui::TextureId, wgpu::TextureView)>,
    pub drag: Option<DDrag>,
}
impl DriveUi {
    pub fn on_restore(&mut self) {
        self.neutral = None;
        set_skip(None);
        self.xsel.clear();
    }
}

/// Why something that measures the layers' places is off.
pub const POSING: &str = "Finish or cancel posing the drive first (Drive panel)";

impl Rig2d {
    pub(super) fn drive_tick(&mut self) {
        self.end_outgrown_pose();
        let want = self.dr.neutral.as_ref().map(|n| n.0);
        if skipped() != want {
            set_skip(want);
            self.dirty = true;
        }
    }
    pub(super) fn drive_value(&self, id: u32) -> [f32; 2] {
        let Some(d) = self.doc.as_ref().and_then(|d| d.ext.rigx.drive(id)) else { return [0.0; 2] };
        d.value_at(if self.show_anim() { self.cur_anim() } else { None }, self.t)
    }
    pub(super) fn set_drive_axis(&mut self, id: u32, ax: usize, v: f32) {
        if self.mode == Mode::Animate {
            let Some(aid) = self.ensure_anim() else { return };
            let t = self.t;
            if let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| a.id == aid)) {
                set_key(a.params.entry(param_name(id, ax)).or_default(), t, v);
            }
        } else if let Some(d) = self.doc.as_mut().and_then(|d| d.ext.rigx.drive_mut(id)) {
            d.value[ax] = v;
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
    }
    pub(super) fn set_drive_value(&mut self, id: u32, v: [f32; 2]) {
        let two = self.doc.as_ref().and_then(|d| d.ext.rigx.drive(id)).map_or(false, |d| d.two_d);
        self.set_drive_axis(id, 0, v[0]);
        if two {
            self.set_drive_axis(id, 1, v[1]);
        }
    }
    fn drive_edit(&mut self, id: u32, f: impl FnOnce(&mut Drive)) {
        if let Some(d) = self.doc.as_mut().and_then(|d| d.ext.rigx.drive_mut(id)) {
            f(d);
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
    }
    fn new_drive(&mut self, two_d: bool) {
        let Some(doc) = self.doc.as_mut() else { return };
        let id = doc.ext.rigx.new_id();
        let n = doc.ext.rigx.drives.len() + 1;
        let mut d = if two_d {
            Drive::new(id, &format!("Handle {n}"), true, -1.0, 0.0, 1.0)
        } else {
            Drive::new(id, &format!("Slider {n}"), false, 0.0, 0.0, 1.0)
        };
        if let Sel::Node(t) = self.sel {
            d.anchor = Some(t);
        }
        doc.ext.rigx.drives.push(d);
        self.dr.sel = Some(id);
        self.panels.want = Some(docks::DRIVE);
        self.dirty = true;
        self.commit();
    }
    fn drive_preset(&mut self, kind: &str) {
        let target = if let Sel::Node(i) = self.sel { Some(i) } else { None };
        let Some(doc) = self.doc.as_mut() else { return };
        let id = preset(doc, kind, target);
        self.dr.sel = Some(id);
        self.panels.want = Some(docks::DRIVE);
        self.dr.overlay = true;
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
        self.status = format!(
            "{kind} drive added{}",
            if target.is_some() {
                " for the selected layer: edit its keyforms in the binding table"
            } else {
                " (select a layer first to get starter bindings)"
            }
        );
    }
    pub(super) fn start_posing(&mut self, id: u32) {
        if self.mode == Mode::Animate {
            self.set_mode(Mode::Setup);
        }
        let Some(d) = &self.doc else { return };
        self.dr.neutral = Some((id, d.nodes.len(), Neutral::capture(d)));
        set_skip(Some(id));
        self.dirty = true;
        self.refresh_pose();
        self.status =
            "Posing: pose layers / bones / meshes in Setup, then 'Record binding'. The drive's own effect is hidden while posing.".into();
    }
    /// Says so when a drive is being posed: the layers' places are not their own then, so they cannot be grouped by them.
    pub(super) fn refused_while_posing(&mut self) -> bool {
        let posing = self.dr.neutral.is_some();
        if posing {
            self.status = POSING.into();
        }
        posing
    }
    /// Layers added while posing end it. Called before each commit, so the posed values do not get into the new step.
    pub(super) fn end_outgrown_pose(&mut self) {
        let layers = self.doc.as_ref().map(|d| d.nodes.len());
        let Some((_, _, neutral)) = self.dr.neutral.take_if(|(_, n, _)| layers != Some(*n)) else { return };
        // The rig's own values come back, whatever else changed stays.
        if let Some(d) = self.doc.as_mut() {
            neutral.restore_pose(d);
        }
        set_skip(None);
        self.status += " · posing ended, so what was not recorded is gone";
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
    }
    pub(super) fn stop_posing(&mut self, restore: bool) {
        if let Some((_, _, n)) = self.dr.neutral.take() {
            if restore {
                if let Some(d) = self.doc.as_mut() {
                    n.restore(d);
                }
            }
        }
        set_skip(None);
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn record_binding(&mut self, id: u32, only_selected: bool) {
        let only = if only_selected {
            match self.sel {
                Sel::Node(i) => Some(Only::Node(i)),
                Sel::Bone(b) => Some(Only::Bone(b)),
                Sel::None => {
                    self.status = "Select a layer or bone to record just that one".into();
                    return;
                }
            }
        } else {
            None
        };
        let Some((_, _, neutral)) = &self.dr.neutral else {
            self.status = "Press 'Start posing' first".into();
            return;
        };
        let Some(doc) = self.doc.as_mut() else { return };
        let deltas = neutral.deltas(doc, only);
        let v = self.drive_value(id);
        let Some(doc) = self.doc.as_mut() else { return };
        let n = {
            let Some(dr) = doc.ext.rigx.drive_mut(id) else { return };
            let (i, j) = if dr.on_key(v) {
                dr.nearest_cell(v)
            } else {
                let i = dr.add_key_pos(0, v[0]);
                (i, if dr.two_d { dr.add_key_pos(1, v[1]) } else { 0 })
            };
            let sc = |p: &Prop| match only {
                None => true,
                Some(Only::Node(n)) => p.node() == Some(n) || matches!(p, Prop::Effect(s) if s.starts_with(&format!("fx{n}."))),
                Some(Only::Bone(b)) => matches!(p, Prop::Bone { id, .. } if *id == b),
            };
            dr.record(i, j, deltas, &sc)
        };
        if let Some((_, _, nb)) = &self.dr.neutral {
            if let Some(d) = self.doc.as_mut() {
                nb.restore(d);
            }
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
        self.status = if n == 0 {
            "Nothing changed since posing started: keyforms at this position were cleared".into()
        } else {
            crate::pl(format!("recorded {n} property delta(s) at the current key position"))
        };
    }

    pub(super) fn drive_panel(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = &self.doc else {
            crate::theme::empty_note(ui, "open", "Nothing open", "A rig's sliders and handles show here.");
            return;
        };
        let ids: Vec<u32> = doc.ext.rigx.drives.iter().map(|d| d.id).collect();
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "+ Slider").on_hover_text("1D drive: one value between min and max").clicked() {
                self.new_drive(false);
            }
            if crate::theme::btn(ui, "+ 2D handle").on_hover_text("2D drive: an X / Y pad").clicked() {
                self.new_drive(true);
            }
            crate::theme::kit::menu_button(ui, "Presets", |ui| {
                crate::theme::note(ui, crate::theme::Tone::Gold, "built for the selected layer / switch");
                for k in ["Blink", "Mouth open", "Head turn 2D"] {
                    if crate::ui::menu::item(ui, "", &k).clicked() {
                        self.drive_preset(k);
                        ui.close();
                    }
                }
            });
            crate::forge_ui::toggle(
                ui,
                &mut self.dr.overlay,
                "Handles on canvas",
                "Draw every drive that has 'on canvas' ticked as a draggable control over the picture",
            );
        });
        if ids.is_empty() {
            ui.separator();
            crate::theme::note(ui, crate::theme::Tone::Gold, "Add a slider, press Start posing, pose, then Record binding.");
        }
        for (n, id) in ids.iter().enumerate() {
            self.drive_row(ui, *id, n, ids.len());
        }
        if let Some(id) = self.dr.sel {
            if ids.contains(&id) {
                ui.separator();
                self.drive_detail(ui, id);
            }
        }
    }
    fn drive_row(&mut self, ui: &mut egui::Ui, id: u32, n: usize, count: usize) {
        let Some(d) = self.doc.as_ref().and_then(|d| d.ext.rigx.drive(id)).cloned() else { return };
        let selected = self.dr.sel == Some(id);
        let v = self.drive_value(id);
        crate::theme::group_frame()
            .stroke(Stroke::new(if selected { 1.5 } else { 1.0 }, if selected { theme::SELECTED_EDGE } else { theme::SEPARATOR }))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::icon_mark(ui, "drive", if selected { theme::TEXT } else { theme::TEXT_SECONDARY });
                    if crate::theme::kit::selectable_label(ui, selected, egui::RichText::new(&d.name).strong()).clicked() {
                        self.dr.sel = Some(id);
                    }
                    if self.dr.neutral.as_ref().is_some_and(|x| x.0 == id) {
                        ui.label(egui::RichText::new("Posing").small().color(theme::TEXT));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::theme::small(ui, "Del").clicked() {
                            self.delete_drive(id);
                            return;
                        }
                        if crate::theme::small(ui, "Dup").clicked() {
                            self.dup_drive(id);
                        }
                        if crate::theme::icon_btn_if(ui, n + 1 < count, "down", "").on_hover_text("Move down").clicked() {
                            self.move_drive(id, 1);
                        }
                        if crate::theme::icon_btn_if(ui, n > 0, "up", "").on_hover_text("Move up").clicked() {
                            self.move_drive(id, -1);
                        }
                    });
                });
                let keyed = self.param_key_here(&param_name(id, 0));
                if d.two_d {
                    ui.horizontal(|ui| {
                        let (nv, rel) = xy_pad(ui, &d, v, 96.0);
                        if let Some(nv) = nv {
                            self.set_drive_value(id, nv);
                            self.dr.sel = Some(id);
                        }
                        if rel {
                            self.commit();
                        }
                        ui.vertical(|ui| {
                            for ax in 0..2 {
                                let mut x = v[ax];
                                let r = ui.add(
                                    crate::theme::drag_value(&mut x)
                                        .speed(0.01)
                                        .range(d.min[ax].min(d.max[ax])..=d.min[ax].max(d.max[ax]))
                                        .prefix(if ax == 0 { "X " } else { "Y " })
                                        .max_decimals(3),
                                );
                                if r.changed() {
                                    self.set_drive_axis(id, ax, x);
                                }
                                if r.drag_stopped() || r.lost_focus() {
                                    self.commit();
                                }
                            }
                            if crate::theme::small(ui, "Centre").clicked() {
                                self.set_drive_value(id, d.def);
                                self.commit();
                            }
                            if self.mode == Mode::Animate
                                && crate::ui::timeline::key_button(ui, keyed, "Record a key for this control at the playhead").clicked()
                            {
                                self.set_drive_value(id, v);
                                self.commit();
                            }
                        });
                    });
                } else {
                    ui.horizontal(|ui| {
                        let mut x = v[0];
                        let r = ui.add(crate::theme::slider(&mut x, d.min[0].min(d.max[0])..=d.min[0].max(d.max[0])).max_decimals(3));
                        if r.changed() {
                            self.set_drive_axis(id, 0, x);
                        }
                        if r.drag_stopped() || r.lost_focus() {
                            self.commit();
                        }
                        if crate::theme::small(ui, "0").on_hover_text("Reset to default").clicked() {
                            self.set_drive_value(id, d.def);
                            self.commit();
                        }
                        if self.mode == Mode::Animate
                            && crate::ui::timeline::key_button(ui, keyed, "Record a key for this control at the playhead").clicked()
                        {
                            self.set_drive_value(id, v);
                            self.commit();
                        }
                    });
                }
            });
    }
    fn delete_drive(&mut self, id: u32) {
        if self.dr.neutral.as_ref().is_some_and(|x| x.0 == id) {
            self.stop_posing(true);
        }
        if let Some(d) = self.doc.as_mut() {
            d.ext.rigx.drives.retain(|x| x.id != id);
            for a in &mut d.anims {
                for ax in 0..2 {
                    a.params.remove(&param_name(id, ax));
                }
            }
        }
        if self.dr.sel == Some(id) {
            self.dr.sel = None;
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    fn dup_drive(&mut self, id: u32) {
        let Some(doc) = self.doc.as_mut() else { return };
        let Some(mut c) = doc.ext.rigx.drive(id).cloned() else { return };
        let nid = doc.ext.rigx.new_id();
        c.id = nid;
        c.name = format!("{} copy", c.name);
        for a in &mut doc.anims {
            for ax in 0..2 {
                if let Some(k) = a.params.get(&param_name(id, ax)).cloned() {
                    a.params.insert(param_name(nid, ax), k);
                }
            }
        }
        doc.ext.rigx.drives.push(c);
        self.dr.sel = Some(nid);
        bump_rev();
        self.dirty = true;
        self.commit();
    }
    fn move_drive(&mut self, id: u32, dir: i32) {
        if let Some(d) = self.doc.as_mut() {
            let v = &mut d.ext.rigx.drives;
            if let Some(i) = v.iter().position(|x| x.id == id) {
                let j = i as i32 + dir;
                if j >= 0 && (j as usize) < v.len() {
                    v.swap(i, j as usize);
                }
            }
        }
        self.commit();
    }

    fn handle_geom(&self, origin: Pos2, d: &Drive) -> Option<(Rect, Rect)> {
        let (doc, pose) = (self.doc.as_ref()?, self.pose.as_ref()?);
        let c = self.w2s(origin, d.handle_world(doc, pose));
        let r = d.size * self.view.zoom;
        let body = if d.two_d { Rect::from_center_size(c, vec2(r * 2.0, r * 2.0)) } else { Rect::from_center_size(c, vec2(r * 2.0, 22.0)) };
        let chip = Rect::from_min_size(body.left_top() - vec2(0.0, 18.0), vec2(body.width().max(70.0), 16.0));
        Some((body, chip))
    }
    fn knob_pos(&self, d: &Drive, body: Rect, v: [f32; 2]) -> Pos2 {
        let nx = d.norm(v[0], 0);
        if d.two_d {
            pos2(body.min.x + nx * body.width(), body.max.y - d.norm(v[1], 1) * body.height())
        } else {
            pos2(body.min.x + nx * body.width(), body.center().y)
        }
    }
    fn value_from(&self, d: &Drive, body: Rect, p: Pos2) -> [f32; 2] {
        let nx = ((p.x - body.min.x) / body.width().max(1.0)).clamp(0.0, 1.0);
        let ny = ((body.max.y - p.y) / body.height().max(1.0)).clamp(0.0, 1.0);
        let mut v = [d.denorm(nx, 0), if d.two_d { d.denorm(ny, 1) } else { d.def[1] }];
        for ax in 0..(if d.two_d { 2 } else { 1 }) {
            let keys = if ax == 0 { &d.kx } else { &d.ky };
            let span = (d.max[ax] - d.min[ax]).abs().max(1e-6);
            if let Some(k) = keys.iter().find(|k| (**k - v[ax]).abs() < span * 0.03) {
                v[ax] = *k;
            }
        }
        v
    }
    pub(super) fn drive_canvas_interact(&mut self, ui: &egui::Ui, resp: &egui::Response, origin: Pos2) -> bool {
        if !self.dr.overlay {
            self.dr.drag = None;
            return false;
        }
        let drives: Vec<Drive> =
            self.doc.as_ref().map(|d| d.ext.rigx.drives.iter().filter(|d| d.on_canvas).cloned().collect()).unwrap_or_default();
        if drives.is_empty() {
            self.dr.drag = None;
            return false;
        }
        let press = |s: &Self, p: Pos2| -> Option<DDrag> {
            for d in drives.iter().rev() {
                let Some((body, chip)) = s.handle_geom(origin, d) else { continue };
                if chip.contains(p) {
                    return Some(DDrag::Move(d.id));
                }
                if body.expand(8.0).contains(p) {
                    return Some(DDrag::Value(d.id));
                }
            }
            None
        };
        if resp.drag_started() {
            if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                self.dr.drag = press(self, p);
            }
        }
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                if let Some(DDrag::Value(id)) = press(self, p) {
                    if let Some(d) = drives.iter().find(|d| d.id == id) {
                        if let Some((body, _)) = self.handle_geom(origin, d) {
                            let v = self.value_from(d, body, p);
                            self.set_drive_value(id, v);
                            self.dr.sel = Some(id);
                            self.commit();
                            return true;
                        }
                    }
                }
            }
        }
        let Some(drag) = self.dr.drag else { return false };
        if resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                match drag {
                    DDrag::Value(id) => {
                        if let Some(d) = drives.iter().find(|d| d.id == id) {
                            if let Some((body, _)) = self.handle_geom(origin, d) {
                                let v = self.value_from(d, body, p);
                                self.set_drive_value(id, v);
                                self.dr.sel = Some(id);
                            }
                        }
                    }
                    DDrag::Move(id) => {
                        let delta = resp.drag_delta() / self.view.zoom;
                        self.drive_edit(id, |d| {
                            d.pos[0] += delta.x;
                            d.pos[1] -= delta.y;
                        });
                    }
                }
            }
        }
        if resp.drag_stopped() {
            self.dr.drag = None;
            self.commit();
        }
        true
    }
    pub(super) fn drive_canvas_overlay(&self, painter: &egui::Painter, origin: Pos2) {
        if !self.dr.overlay {
            return;
        }
        let Some(doc) = &self.doc else { return };
        for d in doc.ext.rigx.drives.iter().filter(|d| d.on_canvas) {
            let Some((body, chip)) = self.handle_geom(origin, d) else { continue };
            let v = self.drive_value(d.id);
            let sel = self.dr.sel == Some(d.id);
            let posing = self.dr.neutral.as_ref().is_some_and(|n| n.0 == d.id);
            let edge = if posing || sel { theme::ACCENT } else { theme::TEXT_MUTED };
            painter.rect_filled(chip, 0.0, theme::a(theme::BAR, 225));
            painter.rect_stroke(chip, 0.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
            painter.text(
                chip.left_center() + vec2(5.0, 0.0),
                egui::Align2::LEFT_CENTER,
                format!("{}{}", d.name, if d.two_d { format!("  {:.2}, {:.2}", v[0], v[1]) } else { format!("  {:.2}", v[0]) }),
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::TEXT,
            );
            painter.rect_filled(body, 0.0, theme::a(theme::BAR, 200));
            painter.rect_stroke(body, 0.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
            let lc = Stroke::new(1.0, theme::a(theme::TEXT_MUTED, 140));
            if d.two_d {
                for k in &d.kx {
                    let x = body.min.x + d.norm(*k, 0) * body.width();
                    painter.line_segment([pos2(x, body.min.y), pos2(x, body.max.y)], lc);
                }
                for k in &d.ky {
                    let y = body.max.y - d.norm(*k, 1) * body.height();
                    painter.line_segment([pos2(body.min.x, y), pos2(body.max.x, y)], lc);
                }
            } else {
                painter.line_segment([body.left_center(), body.right_center()], Stroke::new(2.0, theme::SEPARATOR));
                for k in &d.kx {
                    let x = body.min.x + d.norm(*k, 0) * body.width();
                    painter.line_segment([pos2(x, body.center().y - 6.0), pos2(x, body.center().y + 6.0)], lc);
                }
            }
            let kp = self.knob_pos(d, body, v);
            if d.two_d {
                painter.line_segment([pos2(kp.x, body.min.y), pos2(kp.x, body.max.y)], Stroke::new(1.0, theme::a(theme::GROUP_2, 90)));
                painter.line_segment([pos2(body.min.x, kp.y), pos2(body.max.x, kp.y)], Stroke::new(1.0, theme::a(theme::GROUP_2, 90)));
            }
            painter.circle_filled(kp, 6.0, if sel { theme::ACCENT } else { theme::TEXT });
            painter.circle_stroke(kp, 7.5, Stroke::new(1.0, theme::BACKGROUND));
        }
    }
}

fn xy_pad(ui: &mut egui::Ui, d: &Drive, v: [f32; 2], size: f32) -> (Option<[f32; 2]>, bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), egui::Sense::click_and_drag());
    let resp = crate::theme::kit::name(ui, resp, "Drive pad");
    let p = ui.painter();
    p.rect_filled(rect, 0.0, theme::BACKGROUND);
    p.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, if resp.hovered() { theme::SELECTED_EDGE } else { theme::SEPARATOR }),
        egui::StrokeKind::Inside,
    );
    let lc = Stroke::new(1.0, theme::a(theme::TEXT_MUTED, 90));
    for k in &d.kx {
        let x = rect.min.x + d.norm(*k, 0) * size;
        p.line_segment([pos2(x, rect.min.y), pos2(x, rect.max.y)], lc);
    }
    for k in &d.ky {
        let y = rect.max.y - d.norm(*k, 1) * size;
        p.line_segment([pos2(rect.min.x, y), pos2(rect.max.x, y)], lc);
    }
    let kp = pos2(rect.min.x + d.norm(v[0], 0) * size, rect.max.y - d.norm(v[1], 1) * size);
    p.circle_filled(kp, 5.0, theme::TEXT);
    p.circle_stroke(kp, 6.5, Stroke::new(1.0, theme::BACKGROUND));
    if resp.dragged() || resp.clicked() {
        if let Some(m) = resp.interact_pointer_pos() {
            let (nx, ny) = (((m.x - rect.min.x) / size).clamp(0.0, 1.0), ((rect.max.y - m.y) / size).clamp(0.0, 1.0));
            let mut nv = [d.denorm(nx, 0), d.denorm(ny, 1)];
            for ax in 0..2 {
                let keys = if ax == 0 { &d.kx } else { &d.ky };
                let span = (d.max[ax] - d.min[ax]).abs().max(1e-6);
                if let Some(k) = keys.iter().find(|k| (**k - nv[ax]).abs() < span * 0.03) {
                    nv[ax] = *k;
                }
            }
            return (Some(nv), resp.drag_stopped() || resp.clicked());
        }
    }
    (None, resp.drag_stopped())
}
