//! The UV panel: the layout of a mesh's faces on its texture, filling its dock, under one bar whose menus hold the rest.
//! What the menus and keys do to the layout is in `uv_editor.rs` and `uv_tools.rs`.
use super::docks::inset;
use super::uv_editor::{self, Corner, Grain, UvOp, bake_auto, bounds, pick_corners, point_in, shown};
use super::*;
use crate::theme::{self, kit, size};
use crate::ui::canvas2d::{Zoom, zoom_buttons};
use crate::ui::menu;
use egui::{Color32, Pos2, Rect, Sense, Stroke, pos2, vec2};

/// The space between the layout and the panel's edges.
const MARGIN: f32 = size::GAP_M;
/// How near the pointer picks a point, in points on screen.
const REACH: f32 = 8.0;
/// Between islands, as a share of the texture.
const ISLAND_GAP: f32 = 0.005;
/// One step of Scale up.
const GROW: f32 = 1.25;
/// The smallest picture of the layout.
const LEAST_PNG: u32 = 256;

const PICK_FIRST: &str = "Select faces or points in the layout first";

/// A way to lay all the faces out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lay {
    Unwrap,
    Smart,
    Grid,
    View,
    Cylinder,
    Sphere,
    Mirrored,
    Automatic,
    Pack,
    AverageScale,
}

/// A change of the selected points about their middle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Turn {
    Quarter,
    FlipAcross,
    FlipDown,
    Bigger,
    Smaller,
    Fit,
}

/// What a row of the bar's menus asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ask {
    Lay(Lay),
    Turn(Turn),
    Op(UvOp),
    SavePng,
}

/// What the panel works on.
struct On {
    id: ObjId,
    faces: Vec<usize>,
    size: (u32, u32),
}

type Row = (Ask, &'static str, &'static str);

const UNWRAP: [Row; 3] = [
    (Ask::Lay(Lay::Unwrap), "Unwrap", "Cut along the marked seams and flatten each part without stretching it (U U in edit mode)"),
    (Ask::Op(UvOp::ByAngle), "Auto by angle", "Cuts islands at sharp turns and seams, flattens and packs them"),
    (
        Ask::Lay(Lay::Smart),
        "Smart project",
        "Groups faces that point the same way and packs them, with no seams needed. Applies to the whole mesh",
    ),
];
const PROJECT: [Row; 4] = [
    (Ask::Lay(Lay::View), "From view", "Flatten as the camera sees it. Look straight at a part first"),
    (Ask::Op(UvOp::Cube), "Cube", "Project from six sides"),
    (Ask::Lay(Lay::Cylinder), "Cylinder", "Wrap the texture round the Y axis, like a label on a can"),
    (Ask::Lay(Lay::Sphere), "Sphere", "Wrap it round like a globe"),
];
const EACH_FACE: [Row; 5] = [
    (Ask::Lay(Lay::Grid), "Faces in a grid", "Every face flat in its own cell, nothing overlapping. Best for painting by hand"),
    (Ask::Op(UvOp::Follow), "Follow quads", "Unroll quads so they continue the active one in a straight grid"),
    (Ask::Op(UvOp::Reset), "Fill the texture with each face", "Each face fills the whole texture"),
    (Ask::Lay(Lay::Mirrored), "Share mirrored sides", "The -X side reuses the +X side's layout, so painting one side paints both"),
    (Ask::Lay(Lay::Automatic), "Back to automatic", "Box-projected from the geometry, as new shapes start"),
];
const ISLANDS: [Row; 3] = [
    (Ask::Lay(Lay::Pack), "Pack islands", "Moves the islands together so they fill the texture. Their shapes stay"),
    (Ask::Lay(Lay::AverageScale), "Average scale", "Gives every island the same texture detail for its size on the model"),
    (Ask::Op(UvOp::Relax), "Relax", "Reduce stretching. Pinned points and island edges stay put"),
];
const TURN: [Row; 6] = [
    (Ask::Turn(Turn::Quarter), "Rotate 90°", ""),
    (Ask::Turn(Turn::FlipAcross), "Flip horizontal", ""),
    (Ask::Turn(Turn::FlipDown), "Flip vertical", ""),
    (Ask::Turn(Turn::Bigger), "Scale up", ""),
    (Ask::Turn(Turn::Smaller), "Scale down", ""),
    (Ask::Turn(Turn::Fit), "Fit the texture", "Makes the selection as big as the texture"),
];
const POINTS: [Row; 7] = [
    (Ask::Op(UvOp::Pin), "Pin  P", "Unwrap keeps pinned points where they are"),
    (Ask::Op(UvOp::Unpin), "Unpin  Alt+P", ""),
    (Ask::Op(UvOp::Stitch), "Stitch  V", "Brings the matching edge of another island onto the selected one"),
    (Ask::Op(UvOp::Weld), "Weld  M", "Joins selected points that are the same vertex"),
    (Ask::Op(UvOp::AlignX), "Align X", "Same horizontal position"),
    (Ask::Op(UvOp::AlignY), "Align Y", "Same height"),
    (Ask::Op(UvOp::Straighten), "Straighten", "Puts the selected points on one line"),
];
const CURSOR: [Row; 2] =
    [(Ask::Op(UvOp::ToCursor), "Move the selection to it", ""), (Ask::Op(UvOp::CursorToSelected), "Move it to the selection", "")];

/// A menu's rows. `on` greys the ones that need a selection.
fn rows(ui: &mut egui::Ui, on: bool, rows: &[Row], ask: &mut Option<Ask>) {
    for (what, label, tip) in rows {
        let mut row = menu::item_if(ui, on, theme::action_icon(label), label).on_disabled_hover_text(PICK_FIRST);
        if !tip.is_empty() {
            row = row.on_hover_text(*tip);
        }
        if row.clicked() {
            *ask = Some(*what);
            ui.close();
        }
    }
}

/// The part of the layout's texture, in its pixels, that holds the texture and every laid out face.
fn whole_layout(m: &emesh::EMesh, faces: &[usize], size: (u32, u32)) -> Rect {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let points = faces.iter().flat_map(|f| m.faces[*f].uv.iter());
    let mut all = Rect::from_min_max(Pos2::ZERO, pos2(w, h));
    // V goes up, the view's rows go down.
    points.filter(|u| u[0].is_finite() && u[1].is_finite()).for_each(|u| all.extend_with(pos2(u[0] * w, (1.0 - u[1]) * h)));
    all
}

fn turned(u: [f32; 2], how: Turn, (a, b): ([f32; 2], [f32; 2])) -> [f32; 2] {
    let c = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let d = [u[0] - c[0], u[1] - c[1]];
    let fit = 1.0 / (b[0] - a[0]).max(b[1] - a[1]).max(1e-6);
    match how {
        Turn::Quarter => [c[0] - d[1], c[1] + d[0]],
        Turn::FlipAcross => [c[0] - d[0], u[1]],
        Turn::FlipDown => [u[0], c[1] - d[1]],
        Turn::Bigger => [c[0] + d[0] * GROW, c[1] + d[1] * GROW],
        Turn::Smaller => [c[0] + d[0] / GROW, c[1] + d[1] / GROW],
        Turn::Fit => [(u[0] - a[0]) * fit, (u[1] - a[1]) * fit],
    }
}

impl BuildTab {
    /// The status bar's words while the pointer is over the layout.
    pub(super) fn uv_hint(&self, ctx: &egui::Context) -> Option<String> {
        let over = ctx.input(|i| i.pointer.latest_pos()).is_some_and(|p| self.uv.canvas.contains(p));
        over.then(|| {
            let (w, h) = self.uv.size;
            crate::util::text::pl(format!(
                "{} face(s) on {w}x{h}. W E R move, turn, scale (X Y lock). A all, L island. Shift+right-click puts the 2D cursor",
                self.uv.faces
            ))
        })
    }

    /// Ends a move of the layout whose panel went away: a move by key is undone, a drag is kept.
    pub(super) fn uv_let_go(&mut self, scene: &mut BuildScene) {
        if let Some(modal) = self.uv.modal.take() {
            if let Some(o) = self.sel.active().and_then(|id| scene.obj_mut(id)) {
                let mesh = o.mesh_mut();
                for (c, u) in modal.start {
                    if let Some(slot) = mesh.faces.get_mut(c.0).and_then(|f| f.uv.get_mut(c.1)) {
                        *slot = u;
                    }
                }
                scene.touch();
            }
            self.key = (scene.sgen, scene.xgen);
            self.painting = false;
        }
        self.uv.boxing = None;
        if self.uv.drag.take().is_some() && std::mem::take(&mut self.uv.dragged) {
            self.painting = false;
            self.commit(scene, "move UV layout");
        }
    }

    pub(super) fn uv_panel_body(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        self.uv.shown = true;
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh() && !o.mesh.faces.is_empty())) else {
            inset(ui, |ui| theme::empty_note(ui, "uv", "No mesh selected", "Select one to lay its faces out on the texture."));
            return;
        };
        let Some(o) = scene.obj(id) else { return };
        let faces = shown(o, &self.sel, self.uv.sync);
        let tex = faces
            .first()
            .and_then(|f| o.mesh.faces.get(*f)?.m)
            .and_then(|m| scene.mat(m)?.tex)
            .and_then(|t| cx.shared.texture(t))
            .map(|t| (t.id, t.rev, t.w, t.h, t.rgba.clone()));
        if self.uv.sync {
            self.uv_follow_view(scene, id);
        }
        let size = tex.as_ref().map_or((64, 64), |t| (t.2.max(1), t.3.max(1)));
        self.uv.faces = faces.len();
        self.uv.size = size;
        let on = On { id, faces, size };
        if let Some(ask) = self.uv_bar(ui) {
            match ask {
                Ask::Op(op) => self.uv_do(scene, id, &on.faces, size, op),
                Ask::Turn(turn) => self.uv_turn(scene, &on, turn),
                Ask::Lay(lay) => self.uv_lay(scene, &on, lay),
                Ask::SavePng => save_png(scene, &on),
            }
            // A new layout is shown whole, unless the user has set the view.
            if matches!(ask, Ask::Lay(_) | Ask::Op(_)) && self.uv.fitted.is_some() {
                self.uv.view.request_fit();
            }
        }
        self.uv_canvas(ui, scene, &on, tex);
    }

    fn uv_bar(&mut self, ui: &mut egui::Ui) -> Option<Ask> {
        let mut ask = None;
        let some = !self.uv.sel.is_empty();
        let zoom = self.uv.view.zoom;
        let mut pressed = None;
        theme::tool_strip(ui, "uv_bar", |ui| {
            let left = |ui: &mut egui::Ui| {
                let parts = [
                    (Grain::Point, "vertex", "", "Pick points"),
                    (Grain::Edge, "edge", "", "Pick edges"),
                    (Grain::Face, "face", "", "Pick faces"),
                    (Grain::Island, "linked", "", "Pick whole islands"),
                ];
                theme::segmented_icons(ui, &mut self.uv.grain, &parts);
                theme::icon_toggle(ui, &mut self.uv.sync, "sync", "Show every face, and share the selection with the 3D view");
                theme::icon_toggle(ui, &mut self.uv.pixel_snap, "snap", "Points land on texel corners, for crisp pixel art");
                ui.separator();
                menu::pick(ui, "", "Unwrap", false, "Ways to lay the faces out", |ui| {
                    rows(ui, true, &UNWRAP, &mut ask);
                    menu::check(ui, &mut self.uv.live, "Live unwrap")
                        .on_hover_text("After you move a pinned point the island unwraps again");
                    theme::section(ui, "Project");
                    rows(ui, true, &PROJECT, &mut ask);
                    theme::section(ui, "Face by face");
                    rows(ui, true, &EACH_FACE, &mut ask);
                    ui.separator();
                    rows(ui, true, &[(Ask::SavePng, "Save layout PNG…", "A picture of the layout to paint over")], &mut ask);
                });
                menu::pick(ui, "", "Islands", false, "Places and evens out the parts of the layout", |ui| {
                    rows(ui, true, &ISLANDS, &mut ask);
                });
                menu::pick(ui, "", "Selection", false, "Changes what is selected in the layout", |ui| {
                    rows(ui, some, &TURN, &mut ask);
                    ui.separator();
                    rows(ui, some, &POINTS, &mut ask);
                });
                menu::pick(ui, "", "2D cursor", false, "The point turning and scaling can go around", |ui| {
                    ui.set_min_width(size::CARD_W);
                    for (axis, name) in ["Across", "Up"].into_iter().enumerate() {
                        kit::prop_row(ui, name, "", |ui| {
                            ui.add(theme::drag_value(&mut self.uv.cursor[axis]).speed(0.005).max_decimals(3));
                        });
                    }
                    menu::check(ui, &mut self.uv.at_cursor, "Turn and scale about it")
                        .on_hover_text("E and R use the 2D cursor as their centre");
                    rows(ui, some, &CURSOR, &mut ask);
                });
                menu::pick(ui, "", "Show", false, "What shows how the texture stretches", |ui| {
                    menu::check(ui, &mut self.uv.stretch, "Stretch").on_hover_text("Blue keeps its shape, red is badly stretched");
                    menu::check(ui, &mut self.view.checker, "Checker on the model")
                        .on_hover_text("Draws a numbered checker on the model so stretching shows");
                });
            };
            let right = |ui: &mut egui::Ui| {
                pressed = zoom_buttons(ui, zoom, true, ["Zoom in", "Zoom out", "One texture pixel to one screen pixel", "Fit the layout"]);
            };
            theme::bar(ui, "uv_bar", size::BAR, theme::Slots { left: Some(Box::new(left)), centre: None, right: Some(Box::new(right)) });
        });
        if let Some(zoom) = pressed {
            self.uv.view.press(zoom);
            if zoom != Zoom::Fit {
                self.uv.fitted = None;
            }
        }
        ask
    }

    fn uv_lay(&mut self, scene: &mut BuildScene, on: &On, lay: Lay) {
        self.uv.sel.clear();
        let (faces, size) = (&on.faces[..], on.size);
        let right = self.cam.forward().cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let up = right.cross(self.cam.forward());
        let (texel, world) = (scene.texel, scene.world_of(on.id));
        let inv = world.inverse();
        let Some(o) = scene.obj_mut(on.id) else { return };
        let scl = o.scl;
        let m = o.mesh_mut();
        let mut note = None;
        match lay {
            Lay::Smart => {
                atlas::unwrap_atlas(&mut [(m, scl)], size.0.max(16), 1.0);
            }
            Lay::Unwrap => {
                if let Err(e) = super::unwrap::unwrap(m, faces, ISLAND_GAP) {
                    note = Some(e.to_string());
                }
            }
            Lay::Pack => {
                bake_auto(m, scl, Some(&world), faces, size, texel);
                super::unwrap::pack_islands(m, faces, ISLAND_GAP);
            }
            Lay::AverageScale => {
                bake_auto(m, scl, Some(&world), faces, size, texel);
                super::unwrap::average_island_scale(m, faces);
            }
            Lay::Grid => uv_editor::unwrap_grid(m, faces, 1.0 / size.0 as f32),
            Lay::View => uv_editor::project_view(
                m,
                faces,
                inv.transform_vector3(right).normalize_or_zero(),
                inv.transform_vector3(up).normalize_or_zero(),
            ),
            Lay::Cylinder => uv_editor::project_round(m, faces, 0),
            Lay::Sphere => uv_editor::project_round(m, faces, 1),
            Lay::Mirrored => {
                bake_auto(m, scl, Some(&world), faces, size, texel);
                let n = uv_editor::share_mirrored(m, faces);
                note = Some(crate::util::text::pl(format!("{n} face(s) now share their mirror's layout")));
            }
            Lay::Automatic => {
                for &i in faces {
                    m.faces[i].tx = emesh::Tx::default();
                }
            }
        }
        scene.touch();
        self.commit(scene, "unwrap");
        self.picker.invalidate();
        if let Some(n) = note {
            crate::modules::notify_brief(n);
        }
    }

    fn uv_turn(&mut self, scene: &mut BuildScene, on: &On, how: Turn) {
        let (texel, world) = (scene.texel, scene.world_of(on.id));
        let Some(o) = scene.obj_mut(on.id) else { return };
        let scl = o.scl;
        let m = o.mesh_mut();
        bake_auto(m, scl, Some(&world), &on.faces, on.size, texel);
        let valid: Vec<Corner> = self.uv.sel.iter().copied().filter(|c| m.faces.get(c.0).is_some_and(|f| c.1 < f.uv.len())).collect();
        let around = bounds(valid.iter().map(|c| m.faces[c.0].uv[c.1]));
        for (f, k) in valid {
            m.faces[f].uv[k] = turned(m.faces[f].uv[k], how, around);
        }
        scene.touch();
        self.commit(scene, "transform UV layout");
    }

    /// Fits the layout when it opens and when its panel, texture or object changes, until the user moves the view.
    fn uv_fit(&mut self, rect: Rect, on: &On, m: &emesh::EMesh) {
        let now = (rect.size(), on.size, on.id);
        if self.uv.fitted.is_some_and(|was| was != now) {
            self.uv.view.request_fit();
        }
        if self.uv.view.fit_pending {
            let content = vec2(on.size.0 as f32, on.size.1 as f32);
            self.uv.view.fit_part(rect, content, whole_layout(m, &on.faces, on.size), MARGIN);
            self.uv.fitted = Some(now);
        }
    }

    fn uv_canvas(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, on: &On, tex: Option<(u32, u32, u32, u32, Arc<Vec<u8>>)>) {
        let (id, faces, size) = (on.id, &on.faces, on.size);
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.uv.canvas = rect;
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::BACKGROUND);
        let wmx = scene.world_of(id);
        let Some((scl, m)) = scene.obj(id).map(|o| {
            let mut c = (*o.mesh).clone();
            bake_auto(&mut c, o.scl, Some(&wmx), faces, size, scene.texel);
            (o.scl, c)
        }) else {
            return;
        };
        let was = (self.uv.view.zoom, self.uv.view.pan);
        let panning = self.uv.view.input(ui, &resp, rect);
        if was != (self.uv.view.zoom, self.uv.view.pan) {
            self.uv.fitted = None;
        }
        self.uv_fit(rect, on, &m);
        let area = self.uv.view.content_rect(rect, vec2(size.0 as f32, size.1 as f32));
        let to = |u: [f32; 2]| pos2(area.min.x + u[0] * area.width(), area.max.y - u[1] * area.height());
        let from = |p: Pos2| [(p.x - area.min.x) / area.width(), (area.max.y - p.y) / area.height()];
        if let Some((tid, rev, w, h, px)) = &tex {
            if self.uv.tex.as_ref().is_none_or(|t| t.0 != *tid || t.1 != *rev) {
                let img = egui::ColorImage::from_rgba_unmultiplied([*w as usize, *h as usize], px);
                self.uv.tex = Some((*tid, *rev, ui.ctx().load_texture("uv_editor", img, egui::TextureOptions::NEAREST)));
            }
            if let Some(t) = &self.uv.tex {
                painter.image(t.2.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
            }
        } else {
            painter.rect_filled(area, 0.0, theme::BAR);
        }
        painter.rect_stroke(area, 0.0, Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Outside);
        let polys: Vec<Vec<Pos2>> = faces.iter().map(|i| m.faces[*i].uv.iter().map(|u| to(*u)).collect()).collect();
        let ptr = ui.input(|i| i.pointer.latest_pos()).filter(|p| rect.contains(*p));
        let (pressed, down, released, shift) =
            ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released(), i.modifiers.shift));
        let near = ptr.and_then(|p| {
            faces
                .iter()
                .enumerate()
                .flat_map(|(n, i)| polys[n].iter().enumerate().map(move |(k, q)| ((*i, k), *q)))
                .map(|(c, q)| (c, q.distance(p)))
                .filter(|x| x.1 < REACH)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|x| x.0)
        });
        let over = ptr
            .filter(|_| near.is_none())
            .and_then(|p| faces.iter().enumerate().rev().find(|(n, _)| point_in(p, &polys[*n])).map(|x| *x.1));
        let busy = self.uv_keys(ui, scene, id, &m, faces, size, ptr, near, over, &to, &from);
        if let Some(p) = ptr.filter(|_| ui.input(|i| i.pointer.secondary_pressed() && i.modifiers.shift)) {
            let mut at = from(p);
            if self.uv.pixel_snap {
                at = [(at[0] * size.0 as f32).round() / size.0 as f32, (at[1] * size.1 as f32).round() / size.1 as f32];
            }
            self.uv.cursor = at;
        }
        if !busy && !panning && pressed && resp.hovered() {
            if let Some(p) = ptr {
                let hit: Vec<Corner> = pick_corners(&m, faces, self.uv.grain, p, near, over, &polys);
                if let Some(f) = over.or(near.map(|c| c.0)) {
                    self.uv.active = Some(f);
                }
                if hit.is_empty() {
                    self.uv.boxing = Some(p);
                    if !shift {
                        self.uv.sel.clear();
                    }
                } else {
                    if !hit.iter().all(|c| self.uv.sel.contains(c)) {
                        if !shift {
                            self.uv.sel.clear();
                        }
                        self.uv.sel.extend(hit);
                    }
                    let start = self
                        .uv
                        .sel
                        .iter()
                        .filter(|c| c.0 < m.faces.len() && c.1 < m.faces[c.0].uv.len())
                        .map(|c| (*c, m.faces[c.0].uv[c.1]))
                        .collect();
                    self.uv.drag = Some((p, start));
                }
            }
        }
        if let (Some(p), true, Some((s, start))) = (ptr, down, &self.uv.drag) {
            let d = {
                let (a, b) = (from(*s), from(p));
                [b[0] - a[0], b[1] - a[1]]
            };
            if d[0] != 0.0 || d[1] != 0.0 {
                let snap = self.uv.pixel_snap;
                let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
                let texel_now = scene.texel;
                let o = scene.obj_mut(id).unwrap();
                let mm = o.mesh_mut();
                bake_auto(mm, scl, Some(&wmx), faces, size, texel_now);
                for (c, u0) in start {
                    let mut u = [u0[0] + d[0], u0[1] + d[1]];
                    if snap {
                        u = [(u[0] * w).round() / w, (u[1] * h).round() / h];
                    }
                    mm.faces[c.0].uv[c.1] = u;
                }
                self.uv.dragged = true;
                scene.touch();
                self.painting = true;
            }
        }
        if released {
            if self.uv.drag.take().is_some() && self.uv.dragged {
                self.uv.dragged = false;
                self.painting = false;
                self.commit(scene, "move UV layout");
                if self.uv.live {
                    self.live_unwrap(scene, id, faces);
                }
            }
            if let (Some(s), Some(p)) = (self.uv.boxing.take(), ptr) {
                let r = Rect::from_two_pos(s, p);
                for (n, i) in faces.iter().enumerate() {
                    for (k, q) in polys[n].iter().enumerate() {
                        if r.contains(*q) {
                            self.uv.sel.insert((*i, k));
                        }
                    }
                }
            }
        }
        for (n, i) in faces.iter().enumerate() {
            let selected = (0..polys[n].len()).all(|k| self.uv.sel.contains(&(*i, k)));
            let p = &polys[n];
            if over == Some(*i) || selected {
                painter.add(egui::Shape::convex_polygon(p.clone(), theme::a(theme::ACCENT, if selected { 56 } else { 28 }), Stroke::NONE));
            }
            if self.uv.stretch {
                let [r, g, b] = uv_tools::heat(uv_tools::stretch(&m, *i));
                painter.add(egui::Shape::convex_polygon(p.clone(), Color32::from_rgba_unmultiplied(r, g, b, 150), Stroke::NONE));
            }
            for k in 0..p.len() {
                painter.line_segment(
                    [p[k], p[(k + 1) % p.len()]],
                    Stroke::new(1.0, if selected { theme::ACCENT } else { theme::a(theme::TEXT, 170) }),
                );
            }
        }
        for (n, i) in faces.iter().enumerate() {
            for (k, q) in polys[n].iter().enumerate() {
                if uv_tools::pinned(&m, (*i, k)) {
                    painter.rect_filled(Rect::from_center_size(*q, vec2(7.0, 7.0)), 1.0, theme::GROUP_1);
                }
            }
        }
        {
            let c = to(self.uv.cursor);
            painter.circle_stroke(c, 6.0, Stroke::new(1.0, theme::GROUP_1));
            for d in [vec2(10.0, 0.0), vec2(0.0, 10.0)] {
                painter.line_segment([c - d, c + d], Stroke::new(1.0, theme::TEXT));
            }
        }
        if self.uv.sync && pressed && resp.hovered() {
            self.uv_push_view(scene, id);
        }
        if self.uv.sync && released {
            self.uv_push_view(scene, id);
        }
        for c in &self.uv.sel {
            if let Some(q) = faces.iter().position(|f| *f == c.0).and_then(|n| polys[n].get(c.1)) {
                painter.circle_filled(*q, 3.0, theme::ACCENT);
            }
        }
        if let Some(c) = near {
            if let Some(q) = faces.iter().position(|f| *f == c.0).and_then(|n| polys[n].get(c.1)) {
                painter.circle_stroke(*q, 5.0, Stroke::new(1.0, theme::TEXT));
            }
        }
        if let (Some(s), Some(p)) = (self.uv.boxing, ptr) {
            painter.rect_stroke(Rect::from_two_pos(s, p), 0.0, Stroke::new(1.0, theme::TEXT_SECONDARY), egui::StrokeKind::Outside);
        }
    }
}

fn save_png(scene: &BuildScene, on: &On) {
    let Some(o) = scene.obj(on.id) else { return };
    let mut m = (*o.mesh).clone();
    bake_auto(&mut m, o.scl, Some(&scene.world_of(on.id)), &on.faces, on.size, scene.texel);
    let png = uv_editor::layout_png(&m, &on.faces, on.size.0.max(LEAST_PNG), on.size.1.max(LEAST_PNG));
    crate::ui::files::save_bytes(|| crate::ui::files::Dialog::new().add_filter("PNG", &["png"]).set_file_name("uv_layout.png"), png);
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/uv_panel/tests.rs"]
mod tests;
