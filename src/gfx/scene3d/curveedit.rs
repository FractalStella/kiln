use super::curves::{self, Curve, Handle, Part};
use super::*;
use egui::{Pos2, Rect};

pub type Spot = (usize, usize, Part);

#[derive(Default)]
pub struct CurveState {
    pub chosen: Vec<Spot>,
    drag: Option<Moving>,
    owner: Option<ObjId>,
}

impl CurveState {
    /// Points are being moved.
    pub(super) fn moving(&self) -> bool {
        self.drag.is_some()
    }
}

struct Moving {
    anchor: Vec3,
    start: Vec<(Spot, Vec3)>,
    from: Pos2,
    held: bool,
    moved: bool,
    label: &'static str,
    before: Curve,
}

pub(super) fn refresh(o: &mut Object) {
    let Some(c) = &o.curve else { return };
    let material = o.mesh.faces.first().and_then(|f| f.m);
    let made = curves::build(c, material);
    o.mesh = Arc::new(made);
    o.morphs.clear();
    o.skin = None;
    o.rev = model::next_gen();
}

impl BuildTab {
    pub(super) fn curve_target(&self, scene: &BuildScene) -> Option<ObjId> {
        self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.curve.is_some()))
    }

    pub(super) fn add_curve(&mut self, scene: &mut BuildScene, key: &str) {
        if self.sel.mode != Mode::Object {
            self.set_mode(scene, Mode::Object);
        }
        let label = curves::PRESETS.iter().find(|p| p.0 == key).map_or("Curve", |p| p.1);
        let name = scene.unique_name(label, None);
        let id = scene.add_mesh_object(&name, emesh::EMesh::default());
        if let Some(o) = scene.obj_mut(id) {
            o.curve = Some(curves::preset(key));
            o.pos = self.mk.cursor.to_array();
            refresh(o);
        }
        scene.touch();
        self.sel.set_objs(vec![id], scene);
        self.commit(scene, "add curve");
        self.set_tool(Tool::Curve);
        self.curve_ui = Default::default();
        crate::modules::notify_brief("Drag points and handles. Shift+E extrudes, Ctrl click adds a point, Tab leaves");
    }

    pub(super) fn curve_from_wires(&mut self, scene: &mut BuildScene) {
        let Some(id) = self.sel.active() else { return };
        let Some(o) = scene.obj(id).filter(|o| o.is_mesh() && o.curve.is_none()) else {
            crate::modules::notify_brief("Select a mesh made of loose edges");
            return;
        };
        if !o.mesh.faces.is_empty() {
            crate::modules::notify_brief("Only a mesh with no faces can become a curve");
            return;
        }
        let Some(c) = curves::from_wires(&o.mesh) else {
            crate::modules::notify_brief("There are no edges to make a curve from");
            return;
        };
        if self.sel.mode != Mode::Object {
            self.set_mode(scene, Mode::Object);
        }
        if let Some(o) = scene.obj_mut(id) {
            o.curve = Some(c);
            refresh(o);
        }
        scene.touch();
        self.sel.touch();
        self.commit(scene, "convert to curve");
        self.set_tool(Tool::Curve);
        self.curve_ui = Default::default();
    }

    pub(super) fn convert_to_mesh(&mut self, scene: &mut BuildScene) {
        let ids: Vec<ObjId> = self
            .sel
            .objs
            .iter()
            .copied()
            .filter(|i| scene.obj(*i).is_some_and(|o| o.curve.is_some() || o.text.is_some() || (o.is_mesh() && !o.mods.is_empty())))
            .collect();
        if ids.is_empty() {
            crate::modules::notify_brief("Select a curve, a text or a mesh with modifiers");
            return;
        }
        // Asked before anything changes: applying a modifier would change the objects that share the shape too.
        let modified: Vec<ObjId> = ids.iter().copied().filter(|i| scene.obj(*i).is_some_and(|o| !o.mods.is_empty())).collect();
        if let Err(e) = super::model_keys::single_user(scene, &modified) {
            crate::modules::notify_brief(format!("{e:#}"));
            return;
        }
        for id in &ids {
            let Some(o) = scene.obj_mut(*id) else { continue };
            o.curve = None;
            o.text = None;
        }
        self.set_tool(Tool::Select);
        self.apply_modifiers(scene, &modified, None, "convert to mesh");
    }

    fn curve_change(&mut self, scene: &mut BuildScene, id: ObjId, label: &'static str, change: impl FnOnce(&mut Curve, &mut Vec<Spot>)) {
        if let Some(o) = scene.obj_mut(id) {
            if let Some(c) = &mut o.curve {
                change(c, &mut self.curve_ui.chosen);
                curves::settle(c);
            }
            refresh(o);
        }
        scene.touch();
        self.picker.invalidate();
        self.commit(scene, label);
    }

    pub(super) fn curve_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
        mods: egui::Modifiers,
    ) {
        let Some(id) = self.curve_target(scene) else {
            self.hud = "Select a curve to edit it, or add one from Add > Curve".into();
            if pressed && hovered {
                if let Some(p) = ptr {
                    let ray = self.ray(rect, p);
                    if let Some(h) = self.pick_obj(scene, ray) {
                        self.sel.set_objs(vec![h.id], scene);
                    }
                }
            }
            return;
        };
        if self.curve_ui.owner != Some(id) {
            self.curve_ui = CurveState { owner: Some(id), ..Default::default() };
        }
        let world = scene.world_of(id);
        let back = world.inverse();
        let size = glam::Vec2::new(rect.width(), rect.height());
        let Some(c) = scene.obj(id).and_then(|o| o.curve.clone()) else { return };
        self.curve_ui.chosen.retain(|s| c.splines.get(s.0).is_some_and(|sp| s.1 < sp.knots.len()));
        let camera = self.cam.clone();
        let screen = |p: Vec3| {
            let (s, _, ok) = camera.project(world.transform_point3(p), size);
            ok.then(|| egui::pos2(s.x + rect.min.x, s.y + rect.min.y))
        };
        let near = ptr.and_then(|at| {
            let mut best: Option<(f32, Spot)> = None;
            for (si, s) in c.splines.iter().enumerate() {
                for (ki, k) in s.knots.iter().enumerate() {
                    let parts: &[Part] = if self.curve_ui.chosen.iter().any(|x| x.0 == si && x.1 == ki) {
                        &[Part::Knot, Part::Left, Part::Right]
                    } else {
                        &[Part::Knot]
                    };
                    for &part in parts {
                        if let Some(q) = screen(k.point(part)) {
                            let d = q.distance(at) - if part == Part::Knot { 1.0 } else { 0.0 };
                            if d < 10.0 && best.is_none_or(|b| d < b.0) {
                                best = Some((d, (si, ki, part)));
                            }
                        }
                    }
                }
            }
            best.map(|b| b.1)
        });
        let plane = |this: &BuildTab, at: Pos2, through: Vec3| {
            let (o, d) = this.ray(rect, at);
            let ahead = this.cam.forward();
            let slope = d.dot(ahead);
            (slope.abs() > 1e-5).then(|| o + d * ((through - o).dot(ahead) / slope))
        };

        if let Some(mut moving) = self.curve_ui.drag.take() {
            let ending = if moving.held { released || !down } else { pressed || std::mem::take(&mut self.modal_confirm) };
            if let Some(at) = ptr {
                if let Some(to) = plane(self, at, moving.anchor) {
                    let mut by = to - plane(self, moving.from, moving.anchor).unwrap_or(to);
                    if mods.ctrl || mods.command {
                        let g = scene.grid.max(0.001);
                        by = (by / g).round() * g;
                    }
                    let local = back.transform_vector3(by);
                    if by.length() > 1e-5 {
                        moving.moved = true;
                    }
                    if let Some(o) = scene.obj_mut(id) {
                        if let Some(curve) = &mut o.curve {
                            *curve = moving.before.clone();
                            for &((s, k, part), from) in &moving.start {
                                curves::move_part(curve, s, k, part, from + local);
                            }
                            curves::settle(curve);
                        }
                        refresh(o);
                    }
                    scene.touch();
                }
            }
            if ending {
                self.painting = false;
                if moving.moved {
                    self.picker.invalidate();
                    self.commit(scene, moving.label);
                }
            } else {
                self.curve_ui.drag = Some(moving);
            }
        } else if pressed && hovered {
            match (near, ptr) {
                (Some(spot), Some(at)) => {
                    if mods.shift {
                        if let Some(i) = self.curve_ui.chosen.iter().position(|s| *s == spot) {
                            self.curve_ui.chosen.remove(i);
                        } else {
                            self.curve_ui.chosen.push(spot);
                        }
                    } else if !self.curve_ui.chosen.contains(&spot) {
                        self.curve_ui.chosen = vec![spot];
                    }
                    self.start_curve_drag(&c, world, at, true, "move curve points", c.clone());
                }
                (None, Some(at)) if mods.ctrl || mods.command => {
                    let from = self
                        .curve_ui
                        .chosen
                        .last()
                        .copied()
                        .or_else(|| c.splines.first().map(|s| (0, s.knots.len().saturating_sub(1), Part::Knot)));
                    let anchor = from
                        .and_then(|f| c.splines.get(f.0).and_then(|s| s.knots.get(f.1)))
                        .map_or(self.mk.cursor, |k| world.transform_point3(k.point(Part::Knot)));
                    if let Some(to) = plane(self, at, anchor) {
                        let (s, k) = from.map_or((usize::MAX, 0), |f| (f.0, f.1));
                        self.curve_change(scene, id, "add curve point", |curve, chosen| {
                            let (s, k) = curves::extrude_end(curve, s, k, back.transform_point3(to));
                            *chosen = vec![(s, k, Part::Knot)];
                        });
                    }
                }
                (None, Some(at)) => {
                    let ray = self.ray(rect, at);
                    if let Some(h) = self.pick_obj(scene, ray) {
                        if h.id != id {
                            self.sel.set_objs(vec![h.id], scene);
                            return;
                        }
                    }
                    self.curve_ui.chosen.clear();
                }
                _ => {}
            }
        }
        let Some(c) = scene.obj(id).and_then(|o| o.curve.clone()) else { return };
        let dot = |this: &mut BuildTab, at: Vec3, colour: [f32; 4], pixels: f32| {
            let r = this.cam.pixel_scale(at, rect.height()) * pixels;
            let (right, up) = (this.cam.right() * r, this.cam.up() * r);
            let ring = [at - right - up, at + right - up, at + right + up, at - right + up];
            for k in 0..4 {
                helpers::line(&mut this.transient.lines_top, ring[k], ring[(k + 1) % 4], colour);
            }
        };
        for (si, s) in c.splines.iter().enumerate() {
            let points = curves::sample(s, c.resolution);
            let n = points.len();
            for i in 0..if s.closed { n } else { n.saturating_sub(1) } {
                helpers::line(
                    &mut self.transient.lines_top,
                    world.transform_point3(points[i].at),
                    world.transform_point3(points[(i + 1) % n].at),
                    [1.0, 0.62, 0.2, 1.0],
                );
            }
            for (ki, k) in s.knots.iter().enumerate() {
                let here = world.transform_point3(k.point(Part::Knot));
                let on = self.curve_ui.chosen.iter().any(|x| x.0 == si && x.1 == ki);
                dot(self, here, if on { [1.0, 0.95, 0.8, 1.0] } else { [0.75, 0.7, 0.6, 1.0] }, 4.0);
                if on {
                    for part in [Part::Left, Part::Right] {
                        let end = world.transform_point3(k.point(part));
                        helpers::line(&mut self.transient.lines_top, here, end, [0.45, 0.75, 0.95, 1.0]);
                        dot(
                            self,
                            end,
                            if self.curve_ui.chosen.contains(&(si, ki, part)) { [1.0, 0.95, 0.8, 1.0] } else { [0.45, 0.75, 0.95, 1.0] },
                            3.0,
                        );
                    }
                }
            }
        }
        self.hud = format!(
            "Curve: {} point(s) selected   Shift+E extrude, X delete, V handle type, C close, I add a point between, [ ] thickness, Tab leaves",
            self.curve_ui.chosen.len()
        );
    }

    fn start_curve_drag(&mut self, c: &Curve, world: Mat4, at: Pos2, held: bool, label: &'static str, before: Curve) {
        let knots: HashSet<(usize, usize)> = self.curve_ui.chosen.iter().filter(|s| s.2 == Part::Knot).map(|s| (s.0, s.1)).collect();
        let start: Vec<(Spot, Vec3)> = self
            .curve_ui
            .chosen
            .iter()
            .filter(|s| s.2 == Part::Knot || !knots.contains(&(s.0, s.1)))
            .filter_map(|&s| c.splines.get(s.0).and_then(|sp| sp.knots.get(s.1)).map(|k| (s, k.point(s.2))))
            .collect();
        let Some(first) = start.last() else { return };
        self.curve_ui.drag = Some(Moving { anchor: world.transform_point3(first.1), start, from: at, held, moved: false, label, before });
        self.painting = true;
    }

    pub(super) fn curve_key(&mut self, k: egui::Key, m: egui::Modifiers, scene: &mut BuildScene, ctx: &egui::Context) -> bool {
        use egui::Key as K;
        if self.tool != Tool::Curve {
            return false;
        }
        let Some(id) = self.curve_target(scene) else { return false };
        if k == K::Tab {
            self.curve_ui = Default::default();
            self.set_tool(Tool::Select);
            return true;
        }
        if m.ctrl || m.command {
            return false;
        }
        if self.curve_ui.drag.is_some() {
            match k {
                K::Escape => {
                    if let Some(moving) = self.curve_ui.drag.take() {
                        if let Some(o) = scene.obj_mut(id) {
                            o.curve = Some(moving.before);
                            refresh(o);
                        }
                        scene.touch();
                        self.painting = false;
                        if moving.label == "extrude curve" {
                            self.curve_ui.chosen.clear();
                        }
                    }
                }
                K::Enter => self.modal_confirm = true,
                _ => {}
            }
            return true;
        }
        let chosen: Vec<(usize, usize)> = {
            let mut v: Vec<(usize, usize)> = self.curve_ui.chosen.iter().map(|s| (s.0, s.1)).collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        let need = chosen.is_empty();
        match k {
            K::A => {
                if let Some(c) = scene.obj(id).and_then(|o| o.curve.as_ref()) {
                    let all: Vec<Spot> =
                        c.splines.iter().enumerate().flat_map(|(s, sp)| (0..sp.knots.len()).map(move |k| (s, k, Part::Knot))).collect();
                    self.curve_ui.chosen = if m.alt || self.curve_ui.chosen.len() == all.len() { vec![] } else { all };
                }
            }
            K::E if m.shift && !need => {
                let Some(before) = scene.obj(id).and_then(|o| o.curve.clone()) else { return true };
                let (s, knot) = *chosen.last().unwrap_or(&(0, 0));
                let mut next = before.clone();
                let Some(from) = next.splines.get(s).and_then(|sp| sp.knots.get(knot)).map(|k| k.point(Part::Knot)) else { return true };
                let (s, knot) = curves::extrude_end(&mut next, s, knot, from);
                if let Some(o) = scene.obj_mut(id) {
                    o.curve = Some(next.clone());
                    refresh(o);
                }
                scene.touch();
                self.curve_ui.chosen = vec![(s, knot, Part::Knot)];
                let at = ctx.input(|i| i.pointer.latest_pos()).unwrap_or(self.vp_rect.center());
                let world = scene.world_of(id);
                self.start_curve_drag(&next, world, at, false, "extrude curve", before);
                if let Some(moving) = &mut self.curve_ui.drag {
                    moving.moved = true;
                }
            }
            // Points have no gizmo to pick, so W moves them at once, like G.
            K::G | K::W if !need && !m.alt => {
                let Some(c) = scene.obj(id).and_then(|o| o.curve.clone()) else { return true };
                let at = ctx.input(|i| i.pointer.latest_pos()).unwrap_or(self.vp_rect.center());
                let world = scene.world_of(id);
                self.start_curve_drag(&c, world, at, false, "move curve points", c.clone());
            }
            K::X | K::Delete | K::Backspace if !need => self.curve_change(scene, id, "delete curve points", |c, sel| {
                curves::delete_knots(c, &chosen);
                sel.clear();
            }),
            K::V if !need => {
                let mut said = "";
                self.curve_change(scene, id, "curve handle type", |c, _| {
                    let now =
                        chosen.first().and_then(|&(s, k)| c.splines.get(s).and_then(|sp| sp.knots.get(k))).map_or(Handle::Auto, |k| k.kind);
                    let at = Handle::ALL.iter().position(|h| h.0 == now).unwrap_or(0);
                    let next = Handle::ALL[(at + 1) % 4];
                    said = next.1;
                    for &(s, k) in &chosen {
                        if let Some(knot) = c.splines.get_mut(s).and_then(|sp| sp.knots.get_mut(k)) {
                            knot.kind = next.0;
                        }
                    }
                });
                crate::modules::notify_brief(format!("Handles: {said}"));
            }
            K::C if !need => {
                let which: HashSet<usize> = chosen.iter().map(|x| x.0).collect();
                self.curve_change(scene, id, "open or close curve", |c, _| {
                    for s in which {
                        if let Some(sp) = c.splines.get_mut(s) {
                            sp.closed = !sp.closed && sp.knots.len() > 2;
                        }
                    }
                });
            }
            K::I if !need => {
                let pairs: Vec<(usize, usize)> = scene
                    .obj(id)
                    .and_then(|o| o.curve.as_ref())
                    .map(|c| {
                        chosen
                            .iter()
                            .filter(|&&(s, k)| {
                                let n = c.splines[s].knots.len();
                                let next = (k + 1) % n;
                                (k + 1 < n || c.splines[s].closed) && chosen.contains(&(s, next))
                            })
                            .copied()
                            .collect()
                    })
                    .unwrap_or_default();
                if pairs.is_empty() {
                    crate::modules::notify_brief("Select two neighbouring points first");
                } else {
                    self.curve_change(scene, id, "subdivide curve", |c, sel| {
                        let mut ordered = pairs;
                        ordered.sort_unstable();
                        for &(s, k) in ordered.iter().rev() {
                            curves::subdivide(c, s, k);
                        }
                        sel.clear();
                    });
                }
            }
            K::OpenBracket | K::CloseBracket if !need => {
                let by = if k == K::CloseBracket { 1.15 } else { 1.0 / 1.15 };
                self.curve_change(scene, id, "curve thickness", |c, _| {
                    for &(s, k) in &chosen {
                        if let Some(knot) = c.splines.get_mut(s).and_then(|sp| sp.knots.get_mut(k)) {
                            knot.radius = (knot.radius * by).clamp(0.01, 100.0);
                        }
                    }
                });
            }
            K::Escape => self.curve_ui.chosen.clear(),
            _ => return false,
        }
        true
    }

    pub(super) fn curve_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(id) = self.curve_target(scene) else { return };
        let Some(mut c) = scene.obj(id).and_then(|o| o.curve.clone()) else { return };
        crate::theme::section(ui, "Curve");
        let before = c.clone();
        let row = |ui: &mut egui::Ui, label: &str, widget: crate::theme::kit::DragValue<'_>, tip: &str| {
            crate::theme::kit::prop_row(ui, label, "", |ui| {
                ui.add(widget).on_hover_text(tip);
            });
        };
        row(
            ui,
            "Thickness",
            crate::theme::kit::DragValue::new(&mut c.depth).range(0.0..=100.0).speed(0.002).suffix(" m").max_decimals(3),
            "0 leaves a plain line. Anything more makes a tube",
        );
        if c.depth > 0.0 {
            row(ui, "Sides", crate::theme::kit::DragValue::new(&mut c.sides).range(3..=64).speed(0.1), "Corners round the tube");
        }
        row(
            ui,
            "Extrude",
            crate::theme::kit::DragValue::new(&mut c.extrude).range(0.0..=100.0).speed(0.002).suffix(" m").max_decimals(3),
            "Widens it into a ribbon, or flattens the tube taller",
        );
        row(ui, "Smoothness", crate::theme::kit::DragValue::new(&mut c.resolution).range(1..=64).speed(0.1), "Steps between two points");
        row(ui, "Start size", crate::theme::kit::DragValue::new(&mut c.start_scale).range(0.0..=100.0).speed(0.01), "0 makes a sharp tip");
        row(ui, "End size", crate::theme::kit::DragValue::new(&mut c.end_scale).range(0.0..=100.0).speed(0.01), "0 makes a sharp tip");
        if c.depth > 0.0 {
            crate::theme::kit::checkbox(ui, &mut c.caps, "Close the ends");
        }
        let chosen: Vec<(usize, usize)> = self.curve_ui.chosen.iter().map(|s| (s.0, s.1)).collect();
        if let Some(&(s, k)) = chosen.last() {
            if let Some(knot) = c.splines.get(s).and_then(|sp| sp.knots.get(k)).copied() {
                ui.separator();
                let mut kind = knot.kind;
                let mut radius = knot.radius;
                let mut tilt = knot.tilt;
                ui.horizontal_wrapped(|ui| {
                    for (h, l) in Handle::ALL {
                        crate::theme::kit::selectable_value(ui, &mut kind, h, l);
                    }
                });
                row(
                    ui,
                    "Point size",
                    crate::theme::kit::DragValue::new(&mut radius).range(0.01..=100.0).speed(0.01),
                    "[ and ] change it too",
                );
                row(ui, "Tilt", crate::theme::kit::DragValue::new(&mut tilt).speed(0.5).suffix("°"), "Twists the profile at this point");
                if kind != knot.kind || radius != knot.radius || tilt != knot.tilt {
                    for &(s, k) in &chosen {
                        if let Some(p) = c.splines.get_mut(s).and_then(|sp| sp.knots.get_mut(k)) {
                            if kind != knot.kind {
                                p.kind = kind;
                            }
                            if radius != knot.radius {
                                p.radius = radius;
                            }
                            if tilt != knot.tilt {
                                p.tilt = tilt;
                            }
                        }
                    }
                }
            }
        }
        if c != before {
            curves::settle(&mut c);
            if let Some(o) = scene.obj_mut(id) {
                o.curve = Some(c);
                refresh(o);
            }
            scene.touch();
            self.picker.invalidate();
        }
        let saved = self.undo.get(self.undo_idx).and_then(|p| p.scene.obj(id)).and_then(|o| o.curve.clone());
        let now = scene.obj(id).and_then(|o| o.curve.clone());
        if saved.is_some()
            && saved != now
            && self.curve_ui.drag.is_none()
            && !ui.ctx().input(|i| i.pointer.any_down())
            && !ui.ctx().text_edit_focused()
        {
            self.commit(scene, "change curve settings");
        }
        ui.horizontal(|ui| {
            if self.tool != Tool::Curve {
                if crate::theme::btn(ui, "Edit points").on_hover_text("Tab").clicked() {
                    self.set_tool(Tool::Curve);
                }
            } else if crate::theme::btn(ui, "Done").clicked() {
                self.set_tool(Tool::Select);
            }
            if crate::theme::btn(ui, "Convert to mesh")
                .on_hover_text("Keeps the shape as an ordinary mesh you can edit face by face")
                .clicked()
            {
                self.convert_to_mesh(scene);
            }
        });
    }
}
