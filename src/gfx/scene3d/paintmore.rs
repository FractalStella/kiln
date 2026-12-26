use super::texfx::{self, Canvas, Stencil, Tri};
use super::vpaint::{self, Blend, Brush};
use super::*;
use egui::{Pos2, Rect, pos2};
use glam::Vec2 as V2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TexTool {
    #[default]
    Brush,
    Gradient,
    Clone,
    Stencil,
}
impl TexTool {
    pub const ALL: [(TexTool, &'static str, &'static str); 4] = [
        (TexTool::Brush, "Brush", "Paint with the colour"),
        (TexTool::Gradient, "Gradient", "Drag a line: the colour fades into the second colour along it"),
        (TexTool::Clone, "Clone", "Ctrl click a spot, then paint copies of what is there"),
        (TexTool::Stencil, "Stencil", "Paint a picture through the screen, as it appears in front of the view"),
    ];
}

struct Projected {
    tex: u32,
    tris: Vec<Tri>,
    covered: Vec<bool>,
}

#[derive(Default)]
pub struct PaintMore {
    pub brush: Brush,
    pub blend: Blend,
    pub gradient: bool,
    second: Option<[f32; 3]>,
    from: Option<Pos2>,
    last: Option<Vec3>,
    pub textures: Vec<(u32, String)>,
    pub tool: TexTool,
    source: Option<[f32; 2]>,
    offset: Option<[i32; 2]>,
    pub stencil: Option<u32>,
    stencil_size: Option<f32>,
    pub reach: Option<f32>,
    pub mask: Option<(ObjId, HashSet<usize>)>,
    live: Option<Projected>,
    snapshot: Option<Vec<u8>>,
    done: HashMap<usize, f32>,
}

impl BuildTab {
    fn second_colour(&self) -> [f32; 3] {
        self.pm.second.unwrap_or([0.1, 0.1, 0.12])
    }

    fn masked_faces(&self, id: ObjId) -> Option<HashSet<usize>> {
        self.pm.mask.as_ref().filter(|m| m.0 == id).map(|m| m.1.clone())
    }

    pub(super) fn vpaint_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
        mods: egui::Modifiers,
        painter: &egui::Painter,
    ) {
        let inr = ptr.filter(|p| rect.contains(*p));
        let colour = render::lin3(self.paint_color);
        if mods.shift && !down {
            if let Some(p) = inr.filter(|_| painter.ctx().input(|i| i.key_pressed(egui::Key::X))) {
                let ray = self.ray(rect, p);
                if let Some(hit) = self.pick_obj(scene, ray) {
                    if let Some(o) = scene.obj(hit.id) {
                        if let Some(c) = vpaint::sample(&o.mesh, scene.world_of(hit.id).inverse().transform_point3(hit.point)) {
                            self.paint_color = c.map(render::srgb_of);
                            crate::modules::notify_brief("Colour picked from the vertex");
                        }
                    }
                }
            }
        }
        if self.pm.gradient {
            if pressed && hovered {
                self.pm.from = inr;
                self.painting = true;
            }
            if let (Some(a), Some(b)) = (self.pm.from, ptr) {
                painter.line_segment([a, b], egui::Stroke::new(2.0, crate::theme::DECORATION));
                painter.circle_filled(a, 4.0, crate::theme::TEXT);
            }
            if released || self.pm.from.is_some() && !down {
                self.painting = false;
                if let (Some(a), Some(b), Some(id)) = (self.pm.from.take(), ptr, self.sel.active()) {
                    if a.distance(b) > 4.0 && scene.obj(id).is_some_and(|o| o.is_mesh()) {
                        let w = scene.world_of(id);
                        let camera = self.cam.clone();
                        let size = glam::Vec2::new(rect.width(), rect.height());
                        let only = self.masked_faces(id);
                        let ends = (colour, render::lin3(self.second_colour()));
                        let (blend, strength) = (self.pm.blend, self.paint_strength.max(0.05));
                        if let Some(o) = scene.obj_mut(id) {
                            let places: Vec<f32> = o
                                .mesh
                                .verts
                                .iter()
                                .map(|p| {
                                    let (s, _, _) = camera.project(w.transform_point3(Vec3::from(*p)), size);
                                    vpaint::along_line([s.x + rect.min.x, s.y + rect.min.y], [a.x, a.y], [b.x, b.y])
                                })
                                .collect();
                            vpaint::gradient(o.mesh_mut(), blend, ends, strength, |v| places[v as usize], only.as_ref());
                        }
                        scene.touch();
                        self.commit(scene, "vertex gradient");
                    }
                }
            }
            self.hud = "Vertex gradient: select a mesh, then drag a line across it".into();
            return;
        }
        if (pressed && hovered) || (self.painting && down) {
            if let Some(p) = inr {
                if pressed {
                    self.painting = true;
                    self.pm.last = None;
                }
                let ray = self.ray(rect, p);
                if let Some(hit) = self.pick_obj(scene, ray) {
                    if scene.obj(hit.id).is_some_and(|o| o.is_mesh()) {
                        let w = scene.world_of(hit.id);
                        let back = w.inverse();
                        let local = back.transform_point3(hit.point);
                        let only = self.masked_faces(hit.id);
                        let travel = self.pm.last.map_or(Vec3::ZERO, |l| local - l);
                        let brush = if mods.shift { Brush::Blur } else { self.pm.brush };
                        let scale = scene.obj(hit.id).map_or(1.0, |o| (o.scl[0] * o.scl[1] * o.scl[2]).abs().cbrt().max(1e-3));
                        let dab = vpaint::Dab {
                            centre: local,
                            radius: self.paint_radius / scale,
                            strength: (self.paint_strength * 0.5).clamp(0.01, 1.0),
                            colour: if mods.alt { [1.0; 3] } else { colour },
                            travel,
                        };
                        let blend = if mods.alt { Blend::Mix } else { self.pm.blend };
                        if let Some(o) = scene.obj_mut(hit.id) {
                            vpaint::dab(o.mesh_mut(), brush, blend, &dab, only.as_ref());
                        }
                        if self.pm.last.is_none_or(|l| l.distance(local) > dab.radius * 0.08) {
                            self.pm.last = Some(local);
                        }
                        scene.touch();
                    }
                }
            }
        }
        if released && self.painting {
            self.painting = false;
            self.pm.last = None;
            self.commit(scene, "vertex paint");
        }
    }

    pub(super) fn vpaint_options(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.horizontal_wrapped(|ui| {
            for (b, l, tip) in Brush::ALL {
                if crate::theme::kit::selectable_label(ui, !self.pm.gradient && self.pm.brush == b, l).on_hover_text(tip).clicked() {
                    self.pm.brush = b;
                    self.pm.gradient = false;
                }
            }
            if crate::theme::kit::selectable_label(ui, self.pm.gradient, "Gradient")
                .on_hover_text("Drag a line across the selected mesh")
                .clicked()
            {
                self.pm.gradient = !self.pm.gradient;
            }
            ui.separator();
            crate::theme::kit::ComboBox::from_id_salt("vp_blend").selected_text(self.pm.blend.label()).width(86.0).show_ui(ui, |ui| {
                for (b, l) in Blend::ALL {
                    crate::theme::kit::selectable_value(ui, &mut self.pm.blend, b, l);
                }
            });
            crate::ui::colour::button(ui, &mut self.paint_color);
            if self.pm.gradient {
                ui.label("to");
                let mut second = self.second_colour();
                if crate::ui::colour::button(ui, &mut second).changed() {
                    self.pm.second = Some(second);
                }
            }
            ui.label("Size");
            ui.add(crate::theme::drag_value(&mut self.paint_radius).speed(0.01).range(0.02..=50.0).suffix(" m"));
            ui.label("Strength");
            ui.add(crate::theme::slider(&mut self.paint_strength, 0.05..=1.0).show_value(false));
            let target = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh()));
            if ui
                .add_enabled(target.is_some(), crate::theme::kit::Button::new("Fill"))
                .on_hover_text("The whole mesh, or only the masked faces")
                .on_disabled_hover_text("Select a mesh first")
                .clicked()
            {
                if let Some(id) = target {
                    let only = self.masked_faces(id);
                    let (blend, colour, strength) = (self.pm.blend, render::lin3(self.paint_color), self.paint_strength.max(0.05));
                    if let Some(o) = scene.obj_mut(id) {
                        vpaint::fill(o.mesh_mut(), blend, colour, strength, only.as_ref());
                    }
                    scene.touch();
                    self.commit(scene, "vertex fill");
                }
            }
            self.mask_buttons(ui);
            ui.small("Shift blurs, Alt paints white, Shift X picks a colour");
        });
    }

    pub(super) fn mask_buttons(&mut self, ui: &mut egui::Ui) {
        if let Some((_, faces)) = &self.pm.mask {
            let n = faces.len();
            if crate::theme::btn_any(ui, crate::util::text::pl(format!("Unmask ({n} face(s) only)")))
                .on_hover_text("Paint everywhere again")
                .clicked()
            {
                self.pm.mask = None;
            }
        } else {
            ui.small("To paint only some faces, select them in edit mode first");
        }
    }

    pub(super) fn keep_face_mask(&mut self) {
        if self.sel.mode == Mode::Face && !self.sel.faces.is_empty() {
            if let Some(id) = self.sel.active() {
                self.pm.mask = Some((id, self.sel.faces.clone()));
            }
        }
    }

    fn project_for(&mut self, scene: &BuildScene, shared: &Shared, tex: u32) -> Option<Projected> {
        let t = shared.texture(tex)?;
        let (w, h) = (t.w, t.h);
        let world = scene.world_matrices();
        let shown = self.in_view(scene);
        let mut tris = vec![];
        let mut covered = vec![false; (w * h) as usize];
        let mut scratch = vec![0u8; (w * h * 4) as usize];
        for (i, o) in scene.objects.iter().enumerate() {
            if !shown[i] || !o.is_mesh() {
                continue;
            }
            for (fi, f) in o.mesh.faces.iter().enumerate() {
                if f.hidden || f.m.and_then(|m| scene.mat(m)).and_then(|m| m.tex) != Some(tex) {
                    continue;
                }
                let uv = modelpaint::face_uvs(o, fi, Some((w, h)), scene.texel);
                let allowed = self.masked_faces(o.id).is_none_or(|m| m.contains(&fi));
                for k in 1..f.v.len().saturating_sub(1) {
                    let ids = [0, k, k + 1];
                    let tri = Tri {
                        uv: ids.map(|c| V2::from(uv[c])),
                        at: ids.map(|c| world[i].transform_point3(Vec3::from(o.mesh.verts[f.v[c] as usize]))),
                    };
                    Canvas { w, h, px: &mut scratch }.texels(&tri, |at, _| covered[at / 4] = true);
                    if allowed {
                        tris.push(tri);
                    }
                }
            }
        }
        (!tris.is_empty()).then_some(Projected { tex, tris, covered })
    }

    pub(super) fn texture_tool_input(
        &mut self,
        scene: &mut BuildScene,
        cx: &mut TabCtx,
        rect: Rect,
        ptr: Option<Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
        mods: egui::Modifiers,
        painter: &egui::Painter,
    ) {
        let inr = ptr.filter(|p| rect.contains(*p));
        let tool = self.pm.tool;
        self.hud = match tool {
            TexTool::Gradient => "Gradient: drag a line across the model",
            TexTool::Clone => {
                if self.pm.source.is_some() {
                    "Clone: paint. Ctrl click picks a new source"
                } else {
                    "Clone: Ctrl click the spot to copy from"
                }
            }
            _ => "Stencil: paint where the picture in front of the view lies",
        }
        .into();
        let reach = self.pm.reach.unwrap_or(0.25);
        let screen_stencil = {
            let side = self.pm.stencil_size.unwrap_or(0.5) * rect.height();
            Rect::from_center_size(rect.center(), egui::vec2(side, side))
        };
        if tool == TexTool::Stencil {
            if let Some(t) = self.pm.stencil.and_then(|s| cx.shared.texture(s)).map(|t| t.id) {
                if let Some(handle) = self.thumb(painter.ctx(), cx.shared, t) {
                    painter.image(
                        handle,
                        screen_stencil,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        crate::theme::a(crate::theme::NO_TINT, 70),
                    );
                }
            }
            painter.rect_stroke(
                screen_stencil,
                0.0,
                egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 120)),
                egui::StrokeKind::Outside,
            );
        }
        if pressed && hovered {
            let Some(p) = inr else { return };
            let ray = self.ray(rect, p);
            let Some(hit) = self.pick_obj(scene, ray) else { return };
            let Some(spot) = modelpaint::uv_at(scene, cx.shared, &hit) else {
                crate::modules::notify_brief("That part has no texture: use Make paintable in the Material tab");
                return;
            };
            if tool == TexTool::Clone && (mods.ctrl || mods.command) {
                self.pm.source = Some([spot.x, spot.y]);
                self.pm.offset = None;
                crate::modules::notify_brief("Clone source set");
                return;
            }
            if tool == TexTool::Clone && self.pm.source.is_none() {
                crate::modules::notify_brief("Ctrl click the spot to copy from first");
                return;
            }
            if tool == TexTool::Stencil && self.pm.stencil.is_none() {
                crate::modules::notify_brief("Choose a stencil picture first");
                return;
            }
            let Some(live) = self.project_for(scene, cx.shared, spot.tex) else { return };
            let Some(t) = cx.shared.texture(live.tex) else { return };
            self.pm.snapshot = Some((*t.rgba).clone());
            self.pm.live = Some(live);
            self.pm.done.clear();
            self.pm.from = Some(p);
            self.painting = true;
            if tool == TexTool::Clone {
                if let Some(from) = self.pm.source {
                    self.pm.offset = Some([(spot.x - from[0]).round() as i32, (spot.y - from[1]).round() as i32]);
                }
            }
        }
        if self.pm.live.is_none() {
            return;
        }
        if tool == TexTool::Gradient {
            if let (Some(a), Some(b)) = (self.pm.from, ptr) {
                painter.line_segment([a, b], egui::Stroke::new(2.0, crate::theme::DECORATION));
            }
        }
        let finishing = released || !down;
        let Some(live) = self.pm.live.take() else { return };
        let Some(t) = cx.shared.texture(live.tex).cloned() else { return };
        let mut pixels = (*t.rgba).clone();
        let mut changed = false;
        let camera = self.cam.clone();
        let size = glam::Vec2::new(rect.width(), rect.height());
        let on_screen = |at: Vec3| {
            let (s, _, ok) = camera.project(at, size);
            ok.then(|| pos2(s.x + rect.min.x, s.y + rect.min.y))
        };
        let (blend, strength) = (self.pm.blend, self.mp.strength);
        let mut canvas = Canvas { w: t.w, h: t.h, px: &mut pixels };
        if tool == TexTool::Gradient {
            if finishing {
                if let (Some(a), Some(b)) = (self.pm.from, ptr) {
                    if a.distance(b) > 4.0 {
                        texfx::gradient(&mut canvas, &live.tris, blend, (self.paint_color, self.second_colour()), strength, |at| {
                            on_screen(at).map_or(0.0, |s| vpaint::along_line([s.x, s.y], [a.x, a.y], [b.x, b.y]))
                        });
                        changed = true;
                    }
                }
            }
        } else if down {
            if let Some(p) = inr {
                let ray = self.ray(rect, p);
                if let Some(hit) =
                    self.picker
                        .pick(scene, &scene.world_matrices(), &scene.visible_except(self.iso.as_ref()), ray.0, ray.1, &|o| o.is_mesh())
                {
                    let facing: Vec<Tri> = live
                        .tris
                        .iter()
                        .copied()
                        .filter(|tri| (tri.at[1] - tri.at[0]).cross(tri.at[2] - tri.at[0]).dot(ray.1) < 0.0)
                        .collect();
                    let before = self.pm.snapshot.as_deref().unwrap_or(&[]);
                    let offset = self.pm.offset.unwrap_or([0, 0]);
                    let stencil = self.pm.stencil.and_then(|s| cx.shared.texture(s));
                    let (w, h) = (t.w as i32, t.h as i32);
                    let colour_at = |at: Vec3, i: usize| -> Option<([f32; 3], f32)> {
                        match tool {
                            TexTool::Clone => {
                                let (x, y) = ((i as i32 / 4) % w, (i as i32 / 4) / w);
                                let (sx, sy) = (x - offset[0], y - offset[1]);
                                if sx < 0 || sy < 0 || sx >= w || sy >= h {
                                    return None;
                                }
                                let j = ((sy * w + sx) * 4) as usize;
                                let c = before.get(j..j + 4)?;
                                Some(([c[0], c[1], c[2]].map(|v| f32::from(v) / 255.0), f32::from(c[3]) / 255.0))
                            }
                            TexTool::Stencil => {
                                let s = stencil?;
                                let q = on_screen(at)?;
                                let c = Stencil { w: s.w, h: s.h, px: &s.rgba }.at(
                                    (q.x - screen_stencil.min.x) / screen_stencil.width(),
                                    (q.y - screen_stencil.min.y) / screen_stencil.height(),
                                )?;
                                Some(([c[0], c[1], c[2]], c[3]))
                            }
                            _ => None,
                        }
                    };
                    changed = texfx::brush(&mut canvas, &facing, hit.point, reach, strength, colour_at, blend, &mut self.pm.done) > 0;
                }
            }
        }
        if finishing && !self.pm.done.is_empty() {
            texfx::bleed(&mut canvas, &self.pm.done, &live.covered);
            changed = true;
        }
        if changed {
            cx.shared.update_texture(t.id, t.w, t.h, pixels);
        }
        if finishing {
            self.painting = false;
            self.pm.from = None;
            self.pm.done.clear();
            if let Some(before) = self.pm.snapshot.take() {
                if cx.shared.texture(t.id).is_some_and(|now| *now.rgba != before) {
                    self.mp.undo.push(vec![(t.id, Arc::new(before))]);
                    if self.mp.undo.len() > 40 {
                        self.mp.undo.remove(0);
                    }
                    self.mp.strokes += 1;
                }
            }
        } else {
            self.pm.live = Some(live);
        }
    }

    pub(super) fn texture_tool_options(&mut self, ui: &mut egui::Ui) {
        let cx_textures = self.pm.textures.clone();
        ui.horizontal_wrapped(|ui| {
            for (t, l, tip) in TexTool::ALL {
                if crate::theme::kit::selectable_label(ui, self.pm.tool == t, l).on_hover_text(tip).clicked() {
                    self.pm.tool = t;
                    self.pm.live = None;
                }
            }
            ui.separator();
            crate::theme::kit::ComboBox::from_id_salt("tp_blend").selected_text(self.pm.blend.label()).width(86.0).show_ui(ui, |ui| {
                for (b, l) in Blend::ALL {
                    crate::theme::kit::selectable_value(ui, &mut self.pm.blend, b, l);
                }
            });
            if self.pm.tool != TexTool::Clone && self.pm.tool != TexTool::Stencil {
                crate::ui::colour::button(ui, &mut self.paint_color);
            }
            if self.pm.tool == TexTool::Gradient {
                ui.label("to");
                let mut second = self.second_colour();
                if crate::ui::colour::button(ui, &mut second).changed() {
                    self.pm.second = Some(second);
                }
            }
            if self.pm.tool == TexTool::Brush {
                ui.label("Size");
                ui.add(crate::theme::drag_value(&mut self.mp.size).range(1.0..=256.0).speed(0.2).suffix(" px"));
            }
            if matches!(self.pm.tool, TexTool::Clone | TexTool::Stencil) {
                let mut reach = self.pm.reach.unwrap_or(0.25);
                ui.label("Size");
                ui.add(crate::theme::drag_value(&mut reach).range(0.01..=50.0).speed(0.005).suffix(" m"));
                self.pm.reach = Some(reach);
            }
            if self.pm.tool == TexTool::Stencil {
                let now = self.pm.stencil.and_then(|s| cx_textures.iter().find(|t| t.0 == s)).map_or("Choose a picture", |t| t.1.as_str());
                crate::theme::kit::ComboBox::from_id_salt("tp_stencil").selected_text(now).width(130.0).show_ui(ui, |ui| {
                    for (id, n) in &cx_textures {
                        if crate::theme::kit::selectable_label(ui, self.pm.stencil == Some(*id), n).clicked() {
                            self.pm.stencil = Some(*id);
                        }
                    }
                });
                let mut side = self.pm.stencil_size.unwrap_or(0.5);
                ui.label("On screen");
                ui.add(crate::theme::slider(&mut side, 0.1..=1.0).show_value(false));
                self.pm.stencil_size = Some(side);
            }
            ui.label("Strength");
            ui.add(crate::theme::slider(&mut self.mp.strength, 0.05..=1.0).show_value(false));
            self.mask_buttons(ui);
        });
    }
}
