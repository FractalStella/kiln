use crate::gfx::gfx3d::humanoid::clips;
use crate::{
    modules::{
        Level, Tab, TabCtx,
        model::tabs::rooms::{self, Cam, Mesh},
        notify,
    },
    theme,
};
use eframe::egui::{self, Color32, PointerButton, Rect, pos2, vec2};
use glam::{EulerRot, Mat3, Mat4, Quat, Vec2, Vec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};
pub(crate) mod glbfig;
mod look;
mod retarget;
use look::Look;
mod scene;
#[allow(unused_imports)]
use scene::*;
mod figures;
pub use figures::Rig;
#[allow(unused_imports)]
use figures::*;
mod draw;
#[allow(unused_imports)]
use draw::*;
mod actions;
#[allow(unused_imports)]
use actions::*;
mod panels;
#[allow(unused_imports)]
use panels::*;
const LIB_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "pose", name: "Poses", colour: theme::GROUP_7 }];
const PROPS_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "obj", name: "Properties", colour: theme::GROUP_6 }];

#[derive(Clone, Copy, PartialEq)]
enum Pad {
    Plane(usize),
    Free,
    View,
    Uniform,
}
fn snap(v: f32, step: f32) -> f32 {
    (v / step).round() * step
}
fn plane_hit(eye: Vec3, ray: Vec3, at: Vec3, normal: Vec3) -> Option<Vec3> {
    let d = ray.dot(normal);
    if d.abs() < 0.05 {
        return None;
    }
    let t = (at - eye).dot(normal) / d;
    (t > 0.0).then(|| eye + ray * t)
}
fn scale_by(centre: egui::Pos2, from: egui::Pos2, to: egui::Pos2) -> f32 {
    (1.0 + (to.distance(centre) - from.distance(centre)) / 90.0).clamp(0.05, 20.0)
}
fn inside_quad(q: egui::Pos2, pts: &[egui::Pos2]) -> bool {
    let side = |i: usize| {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)
    };
    (0..pts.len()).all(|i| side(i) >= 0.0) || (0..pts.len()).all(|i| side(i) <= 0.0)
}
#[derive(Clone, Copy, PartialEq)]
enum Carry {
    Prop(u8),
    Mesh(usize),
    Figure(u8),
    Custom(usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Drag {
    GMove(usize, Vec3),
    GTurn(usize, Option<usize>, Vec3, f32),
    Move(usize, Vec2),
    Lift(usize),
    Turn(usize),
    Joint(usize, usize),
    Twist(usize, usize),
    Reach(usize, usize, Vec3),
    Orbit(Vec3),
    Pan,
    GPlane(usize, Vec3),
    GScale(usize, Option<usize>),
}
#[derive(Clone, Copy, Default)]
struct Grabbed {
    pos: [f32; 3],
    size: [f32; 3],
    height: f32,
    turned: f32,
    applied: f32,
    centre: Vec3,
}
pub struct Pose {
    grabbed: Grabbed,
    gizmo: u8,
    figures: Vec<(u64, Arc<Rig>)>,
    pending: Option<std::sync::mpsc::Receiver<anyhow::Result<(Rig, u64)>>>,
    doc: Doc,
    seen: Doc,
    hist: crate::ui::history::History<Doc>,
    rev: u64,
    meshes: Vec<Arc<Mesh>>,
    sel: Option<usize>,
    joint: Option<usize>,
    drag: Option<Drag>,
    flying: bool,
    speed: f32,
    carry: Option<Carry>,
    from_model: bool,
    tex: Option<(egui::TextureHandle, (u64, usize, Option<usize>, Option<usize>))>,
    ids: Vec<u32>,
    todo: Vec<&'static str>,
    last_body: (Body, f32, Option<usize>),
    insp: u8,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Pose::fresh())
}
fn still(d: &Doc) -> Doc {
    let mut d = d.clone();
    for s in &mut d.scenes {
        s.view = View::default();
    }
    d
}
impl Tab for Pose {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.todo.push(if redo { "redo" } else { "undo" });
        true
    }
    fn id(&self) -> &'static str {
        "pose"
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        clips::forget_if_moved();
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "pose_name");
        }
        if let Some((old, rig)) = figures::take_refit() {
            match figures::register(&rig) {
                Some(key) => {
                    if !self.figures.iter().any(|f| f.0 == key) {
                        self.figures.push((key, Arc::new(rig)));
                    }
                    for prop in &mut self.sc_mut().props {
                        if prop.figure == 9 && prop.custom == old {
                            prop.custom = key;
                        }
                    }
                }
                None => notify(Level::Warn, "The skeleton could not be built from those markers"),
            }
        }
        if let Some(p) = crate::ui::files::take("pose_fig")
            && (!figure_needs_blender(&p) || crate::platform::blender::ui::require("Opening this figure"))
        {
            let (tx, rx) = std::sync::mpsc::channel();
            self.pending = Some(rx);
            let ctx2 = ui.ctx().clone();
            std::thread::spawn(move || {
                let r = import_figure(&p);
                let _ = tx.send(r);
                ctx2.request_repaint();
            });
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok((m, key))) => {
                    self.pending = None;
                    notify(
                        Level::Success,
                        if m.rigged {
                            format!("{}: posed with its own skeleton", m.name)
                        } else {
                            format!("{}: no skeleton in the file, so Kiln fitted one", m.name)
                        },
                    );
                    if !self.figures.iter().any(|f| f.0 == key) {
                        self.figures.push((key, Arc::new(m)));
                    }
                    let k = self.figures.iter().position(|f| f.0 == key).unwrap_or(0);
                    let at = self.spot();
                    self.add(Carry::Custom(k), at);
                    self.rev += 1;
                }
                Ok(Err(e)) => {
                    self.pending = None;
                    notify(Level::Error, format!("{e:#}"));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.pending = None,
                Err(_) => {}
            }
        }
        if let Some(path) = crate::ui::files::take("pose_skin")
            && let Some(k) = self.sel
            && let Some(prop) = self.sc_mut().props.get_mut(k)
        {
            prop.look.skin_image = path.display().to_string();
        }
        if let Some(path) = crate::ui::files::take("pose_retarget") {
            let figure = self.sel.and_then(|k| self.sc().props.get(k)).and_then(body_of);
            let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let readable =
                if crate::import::convert::engine_reads(&ext) { crate::import::convert::to_glb(&path) } else { Ok(path.clone()) };
            let found = readable.and_then(|file| std::fs::read(file).map_err(anyhow::Error::from)).and_then(|bytes| match figure {
                Some(h) => retarget::clips_from_glb(&bytes, h),
                None => Err(anyhow::anyhow!("Pick a figure first")),
            });
            if let Ok(mut held) = clips::STATE.lock() {
                let state = held.get_or_insert_with(Default::default);
                if !state.loaded {
                    (state.poses, state.clips) = clips::load_all();
                    state.loaded = true;
                    state.from = clips::library_folder();
                }
                state.msg = match found {
                    Ok(all) => {
                        let count = all.len();
                        for (name, keys) in all {
                            state.keys = keys.clone();
                            state.clip_name = name.clone();
                            state.clips.insert(name, keys);
                        }
                        match clips::save_all(&state.poses, &state.clips) {
                            Ok(()) => format!("Took {count} clip(s) from the file"),
                            Err(why) => format!("{why:#}"),
                        }
                    }
                    Err(why) => format!("{why:#}"),
                };
            }
        }
        if let Some(path) = crate::ui::files::take("pose_char").or_else(look::library::take_picked) {
            match std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
                Some(c) if c["kiln"] == look::library::KIND => {
                    if let Some(k) = self.sel {
                        if let Some(p) = self.sc_mut().props.get_mut(k) {
                            let f = c["figure"].as_u64().unwrap_or(1) as u8;
                            if f > 0 && f < 5 {
                                p.figure = f;
                            }
                            if let Some(v) = c["height"].as_f64() {
                                p.height = v as f32;
                            }
                            if let Some(v) = c["build"].as_f64() {
                                p.build = v as f32;
                            }
                            if let Ok(v) = serde_json::from_value(c["color"].clone()) {
                                p.color = v;
                            }
                            if let Ok(v) = serde_json::from_value(c["body"].clone()) {
                                p.body = v;
                            }
                            if let Ok(v) = serde_json::from_value(c["look"].clone()) {
                                p.look = v;
                            }
                            if let Ok(v) = serde_json::from_value(c["morphs"].clone()) {
                                p.morphs = v;
                            }
                            if let Ok(v) = serde_json::from_value(c["pose"].clone()) {
                                p.pose = v;
                            }
                            if let Ok(mut held) = clips::STATE.lock() {
                                let state = held.get_or_insert_with(Default::default);
                                if !state.loaded {
                                    (state.poses, state.clips) = clips::load_all();
                                    state.loaded = true;
                                    state.from = clips::library_folder();
                                }
                                if clips::take_from_character(&c, state) > 0 {
                                    let _ = clips::save_all(&state.poses, &state.clips);
                                }
                            }
                        }
                    } else {
                        notify(Level::Warn, "Pick a figure in the scene first");
                    }
                }
                _ => notify(Level::Error, "That is not a Kiln character file"),
            }
        }
        if let Some(p) = crate::ui::files::take("pose_mesh") {
            match rooms::mesh_from_file(&p) {
                Ok(m) => self.add_mesh(m),
                Err(e) => notify(Level::Error, format!("Couldn't read {}: {e}", p.display())),
            }
        }
        let ctx = ui.ctx().clone();
        if self.doc.scenes.is_empty() {
            self.doc.scenes.push(Scene::new(0));
        }
        self.fix_sel();
        let names: Vec<String> = self.doc.scenes.iter().map(|s| s.name.clone()).collect();
        let cur = self.cur();
        let nsc = names.len();
        let (mut gizmo, mut style, mut guides, mut size, mut guides_file, mut speed) =
            (self.gizmo, self.sc().style, self.sc().guides, self.doc.size, self.sc().guides_file, self.speed);
        let mut todo: Vec<&'static str> = vec![];
        let mut todo_l: Vec<&'static str> = vec![];
        let mut go = None;
        let guides_on = guides;
        theme::top_bar(
            ui,
            "pose",
            |ui| {
                let r = theme::quiet_button(
                    ui,
                    &format!("{}  ▾", names[cur]),
                    "Scenes in this file: each keeps its own set, figures, props and camera",
                );
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.set_min_width(220.0);
                    theme::section(ui, "Scenes");
                    for (i, n) in names.iter().enumerate() {
                        if ui.selectable_label(i == cur, n).clicked() {
                            go = Some(i);
                            ui.close();
                        }
                    }
                    ui.separator();
                    theme::section(ui, "New scene");
                    for (k, s) in SETS.iter().enumerate() {
                        if crate::theme::btn_any(ui, *s).clicked() {
                            todo_l.push(["new0", "new1", "new2", "new3"][k]);
                            ui.close();
                        }
                    }
                    ui.separator();
                    if crate::theme::btn(ui, "Duplicate this scene").clicked() {
                        todo_l.push("dupscene");
                        ui.close();
                    }
                    if theme::btn_if(ui, nsc > 1, "Delete this scene").on_disabled_hover_text("The last scene has to stay").clicked() {
                        todo_l.push("delscene");
                        ui.close();
                    }
                });
                ui.separator();
                theme::segmented(
                    ui,
                    &mut gizmo,
                    &[
                        (0u8, "Move", "Arrows to slide along an axis (W)"),
                        (1, "Turn", "Rings to turn round an axis; with a joint picked they turn the joint (E)"),
                        (3, "Size", "Squares to stretch along an axis, the middle one for all of it (S)"),
                        (2, "No gizmo", "Hide the arrows and rings"),
                    ],
                );
                ui.separator();
                theme::segmented(
                    ui,
                    &mut style,
                    &[(0u8, "Shaded", "Light and shadow"), (1, "Line art", "White with black outlines, ready to colour")],
                );
                ui.toggle_value(&mut guides, "Guides")
                    .on_hover_text("Perspective lines through the vanishing points, to line up a drawing");
            },
            |ui| {
                let r = theme::primary_button(ui, "export", "Export", "Save this scene as a PNG: pick the size here");
                crate::theme::export_window(&r, |ui| {
                    theme::section(ui, "Render this scene");
                    for (i, (s, l)) in SIZES.iter().zip(["wide", "wide", "wide", "portrait", "phone"]).enumerate() {
                        ui.selectable_value(&mut size, i as u8, format!("{} x {}   ({l})", s.0, s.1));
                    }
                    ui.label(egui::RichText::new("The frame in the view follows the size").small().color(theme::TEXT_MUTED));
                    ui.add_space(4.0);
                    ui.add_enabled(guides_on, egui::Checkbox::new(&mut guides_file, "Also save the perspective guides"))
                        .on_disabled_hover_text("Turn Guides on first")
                        .on_hover_text("Writes NAME_guides.png next to it, a see-through layer (turn Guides on first)");
                    ui.add_space(8.0);
                    if theme::primary_button(ui, "export", "Save PNG…", "Choose where to save it").clicked() {
                        todo.push("render");
                        ui.close();
                    }
                });
                theme::more_menu(ui, "More", |ui| {
                    if crate::theme::btn(ui, "Frame the picked thing   F").clicked() {
                        todo.push("frame");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Reset the camera   Home").clicked() {
                        todo.push("home");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Mirror the pose   M").clicked() {
                        todo.push("mirror");
                        ui.close();
                    }
                    ui.separator();
                    ui.label(egui::RichText::new("Fly speed (hold the right button, WASD)").small().color(theme::TEXT_MUTED));
                    ui.add(theme::slider(&mut speed, 0.3..=12.0).show_value(false));
                });
            },
        );
        self.gizmo = gizmo;
        self.doc.size = size;
        self.speed = speed;
        {
            let s = self.sc_mut();
            s.style = style;
            s.guides = guides;
            s.guides_file = guides_file;
        }
        self.todo.extend(todo);
        self.todo.extend(todo_l);
        if let Some(i) = go {
            self.doc.cur = i;
            self.sel = None;
            self.joint = None;
        }
        let w = ui.available_width();
        egui::Panel::left("pose_lib")
            .default_size((w * 0.16).clamp(190.0, 240.0))
            .size_range(160.0..=300.0)
            .frame(theme::flush_dock())
            .show(ui, |ui| {
                let spec = crate::ui::dock::PanelSpec {
                    id: "pose_lib_dock",
                    tabs: LIB_TAB,
                    active: 0,
                    menu: false,
                    fold: false,
                    control_rows: 0,
                    footer: false,
                };
                crate::ui::dock::show(ui, &spec, Default::default(), |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        egui::Frame::NONE.inner_margin(egui::Margin::same(theme::size::INSET as i8)).show(ui, |ui| self.library(ui, cx))
                    });
                });
            });
        egui::Panel::right("pose_props")
            .default_size((w * 0.21).clamp(250.0, 320.0))
            .size_range(230.0..=380.0)
            .frame(theme::flush_dock())
            .show(ui, |ui| {
                let spec = crate::ui::dock::PanelSpec {
                    id: "pose_props_dock",
                    tabs: PROPS_TAB,
                    active: 0,
                    menu: false,
                    fold: false,
                    control_rows: 0,
                    footer: false,
                };
                crate::ui::dock::show(ui, &spec, Default::default(), |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        egui::Frame::NONE.inner_margin(egui::Margin::same(theme::size::INSET as i8)).show(ui, |ui| self.props_panel(ui))
                    });
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(12))).show(
            ui,
            |ui| {
                let area = ui.max_rect();
                let area = Rect::from_min_max(area.min, pos2(area.max.x, area.max.y - 18.0));
                let (sw, sh) = SIZES[self.doc.size as usize % SIZES.len()];
                let aspect = sw as f32 / sh as f32;
                let vw = area.width().min(area.height() * aspect);
                let rect = Rect::from_center_size(area.center(), vec2(vw, vw / aspect));
                let busy = self.drag.is_some() || self.flying || ctx.input(|i| i.pointer.any_down());
                let ppp = ctx.pixels_per_point();
                let pw = (((vw * ppp) as usize) / if busy { 2 } else { 1 }).clamp(64, 1400);
                let ph = ((pw as f32 / aspect) as usize).max(16);
                let key = (self.rev, pw, self.sel, self.joint);
                if self.tex.as_ref().is_none_or(|t| t.1 != key) {
                    let sel_id = match (self.sel, self.joint) {
                        (Some(p), Some(j)) => ((p as u32 + 1) << 5) | (j as u32 + 1),
                        _ => 0,
                    };
                    let (px, ids) = render(self.sc(), &self.meshes, pw, ph, self.sel, sel_id);
                    self.ids = ids;
                    let img = egui::ColorImage::from_rgba_unmultiplied([pw, ph], &px);
                    match &mut self.tex {
                        Some(t) => {
                            t.0.set(img, egui::TextureOptions::LINEAR);
                            t.1 = key;
                        }
                        None => self.tex = Some((ctx.load_texture("pose_view", img, egui::TextureOptions::LINEAR), key)),
                    }
                }
                crate::wallpaper::exclude(rect);
                if let Some(t) = &self.tex {
                    ui.painter().image(t.0.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                }
                let cam = cam_of(&self.sc().view);
                let painter = ui.painter_at(rect);
                if self.sc().guides {
                    for (a, b, c) in rooms::guides_cam(&cam, rect.width(), rect.height()) {
                        painter.line_segment(
                            [rect.min + vec2(a[0], a[1]), rect.min + vec2(b[0], b[1])],
                            egui::Stroke::new(1.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])),
                        );
                    }
                }
                let to_screen = |p: Vec3| -> Option<egui::Pos2> {
                    let v = cam.view(p);
                    (v.z > 0.05).then(|| {
                        pos2(
                            rect.left() + (v.x / v.z * cam.f / aspect * 0.5 + 0.5) * rect.width(),
                            rect.top() + (0.5 - v.y / v.z * cam.f * 0.5) * rect.height(),
                        )
                    })
                };
                let mut dots: Vec<(usize, egui::Pos2)> = vec![];
                if let Some(p) = self.sel.and_then(|k| self.sc().props.get(k)).filter(|p| is_mann(p)) {
                    let w = fk(p);
                    for j in 0..17 {
                        let at = if j == 4 { w[4].transform_point3(Vec3::new(0.0, 0.1, 0.0)) } else { joint_pos(&w, j) };
                        if let Some(q) = to_screen(at) {
                            dots.push((j, q));
                        }
                    }
                    for (j, q) in &dots {
                        let on = self.joint == Some(*j);
                        painter.circle(
                            *q,
                            if on {
                                6.0
                            } else if ENDS.contains(j) {
                                5.0
                            } else {
                                4.0
                            },
                            if on {
                                theme::ACCENT
                            } else if ENDS.contains(j) {
                                crate::theme::GROUP_6
                            } else {
                                theme::TEXT
                            },
                            egui::Stroke::new(1.5, theme::BACKGROUND),
                        );
                    }
                }
                let gframe = |s: &Pose| -> Option<(usize, Option<usize>, Vec3, [Vec3; 3])> {
                    let si = s.sel?;
                    let p = s.sc().props.get(si)?;
                    if s.gizmo == 2 {
                        return None;
                    }
                    if s.gizmo == 1 && is_mann(p) {
                        if let Some(j) = s.joint.filter(|j| *j > 0) {
                            let w = fk(p);
                            let r = w[j].to_scale_rotation_translation().1;
                            return Some((si, Some(j), joint_pos(&w, j), [r * Vec3::X, r * Vec3::Y, r * Vec3::Z]));
                        }
                    }
                    Some((si, None, Vec3::from(p.pos) + Vec3::Y * 0.02, [Vec3::X, Vec3::Y, Vec3::Z]))
                };
                let gf = gframe(self);
                let hover_q = ctx.input(|i| i.pointer.hover_pos());
                let mut handles: Vec<(Vec3, Vec<egui::Pos2>)> = vec![];
                if let Some((_, _, o, axes)) = gf {
                    let len = (o - cam.eye).length() * 0.16;
                    for a in axes {
                        let pts: Vec<egui::Pos2> = if self.gizmo == 0 {
                            [o, o + a * len].iter().filter_map(|q| to_screen(*q)).collect()
                        } else {
                            let u = nz(a.cross(if a.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }), Vec3::X);
                            let v = a.cross(u);
                            (0..=48)
                                .filter_map(|k| {
                                    let t = k as f32 / 48.0 * std::f32::consts::TAU;
                                    to_screen(o + (u * t.cos() + v * t.sin()) * len * 0.85)
                                })
                                .collect()
                        };
                        if pts.len() >= 2 {
                            handles.push((a, pts));
                        }
                    }
                }
                let mut pads: Vec<(Pad, Vec<egui::Pos2>)> = vec![];
                if let Some((_, _, o, axes)) = gf {
                    let len = (o - cam.eye).length() * 0.16;
                    match self.gizmo {
                        0 => {
                            for k in 0..3 {
                                let (a, b) = (axes[(k + 1) % 3], axes[(k + 2) % 3]);
                                let q: Vec<egui::Pos2> = [(0.28, 0.28), (0.52, 0.28), (0.52, 0.52), (0.28, 0.52)]
                                    .iter()
                                    .filter_map(|(u, v)| to_screen(o + (a * *u + b * *v) * len))
                                    .collect();
                                if q.len() == 4 {
                                    pads.push((Pad::Plane(k), q));
                                }
                            }
                            if let Some(c) = to_screen(o) {
                                pads.push((Pad::Free, vec![c]));
                            }
                        }
                        1 => {
                            let face = (cam.eye - o).normalize_or_zero();
                            let u = nz(face.cross(if face.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }), Vec3::X);
                            let v = face.cross(u);
                            let q: Vec<egui::Pos2> = (0..=64)
                                .filter_map(|k| {
                                    let t = k as f32 / 64.0 * std::f32::consts::TAU;
                                    to_screen(o + (u * t.cos() + v * t.sin()) * len * 1.08)
                                })
                                .collect();
                            if q.len() > 2 {
                                pads.push((Pad::View, q));
                            }
                        }
                        _ => {
                            if let Some(c) = to_screen(o) {
                                pads.push((Pad::Uniform, vec![c]));
                            }
                        }
                    }
                }
                let near = |q: egui::Pos2, pts: &[egui::Pos2]| {
                    pts.windows(2)
                        .map(|w| {
                            let (a, b) = (w[0], w[1]);
                            let ab = b - a;
                            let t = ((q - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
                            (a + ab * t - q).length()
                        })
                        .fold(f32::MAX, f32::min)
                };
                let ghit = |q: egui::Pos2| {
                    handles
                        .iter()
                        .enumerate()
                        .map(|(k, h)| (k, near(q, &h.1)))
                        .filter(|x| x.1 < 8.0)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|x| x.0)
                };
                let pad_hit = |q: egui::Pos2| -> Option<usize> {
                    pads.iter().position(|(k, pts)| match k {
                        Pad::Plane(_) => inside_quad(q, pts),
                        Pad::Free | Pad::Uniform => pts[0].distance(q) < 9.0,
                        Pad::View => near(q, pts) < 6.0,
                    })
                };
                let hot_pad = hover_q.and_then(pad_hit);
                let hot = hover_q.filter(|_| hot_pad.is_none()).and_then(ghit);
                let active = match self.drag {
                    Some(Drag::GMove(_, a)) | Some(Drag::GTurn(_, _, a, _)) => Some(a),
                    _ => None,
                };
                let axis_colour = [crate::theme::AXIS_X, crate::theme::AXIS_Y, crate::theme::AXIS_Z];
                for (n, (kind, pts)) in pads.iter().enumerate() {
                    let on = hot_pad == Some(n);
                    match kind {
                        Pad::Plane(k) => {
                            let c = if on { theme::ACCENT } else { axis_colour[*k] };
                            painter.add(egui::Shape::convex_polygon(
                                pts.clone(),
                                c.gamma_multiply(if on { 0.8 } else { 0.35 }),
                                egui::Stroke::new(1.5, c),
                            ));
                        }
                        Pad::Free => {
                            painter.circle(
                                pts[0],
                                if on { 8.0 } else { 6.5 },
                                if on { theme::ACCENT } else { theme::TEXT },
                                egui::Stroke::new(1.5, theme::BACKGROUND),
                            );
                        }
                        Pad::View => {
                            painter.add(egui::Shape::line(
                                pts.clone(),
                                egui::Stroke::new(
                                    if on { 3.0 } else { 1.5 },
                                    if on { theme::ACCENT } else { crate::theme::a(crate::theme::TEXT, 150) },
                                ),
                            ));
                        }
                        Pad::Uniform => {
                            let r = Rect::from_center_size(pts[0], egui::Vec2::splat(if on { 14.0 } else { 11.0 }));
                            painter.rect(
                                r,
                                2.0,
                                if on { theme::ACCENT } else { theme::TEXT },
                                egui::Stroke::new(1.5, theme::BACKGROUND),
                                egui::StrokeKind::Outside,
                            );
                        }
                    }
                }
                for (k, (a, pts)) in handles.iter().enumerate() {
                    let base = [crate::theme::AXIS_X, crate::theme::AXIS_Y, crate::theme::AXIS_Z][k.min(2)];
                    let on = hot == Some(k) || active == Some(*a);
                    let c = if on { theme::ACCENT } else { base };
                    let st = egui::Stroke::new(if on { 3.5 } else { 2.5 }, c);
                    painter.add(egui::Shape::line(
                        pts.clone(),
                        egui::Stroke::new(st.width + 2.0, crate::theme::a(crate::theme::BACKGROUND, 110)),
                    ));
                    painter.add(egui::Shape::line(pts.clone(), st));
                    if self.gizmo == 0 {
                        if let Some(tipq) = pts.last() {
                            painter.circle(*tipq, if on { 7.0 } else { 5.5 }, c, egui::Stroke::new(1.5, theme::BACKGROUND));
                        }
                    }
                    if self.gizmo == 3 {
                        if let Some(tipq) = pts.last() {
                            painter.rect(
                                Rect::from_center_size(*tipq, egui::Vec2::splat(if on { 13.0 } else { 10.0 })),
                                1.0,
                                c,
                                egui::Stroke::new(1.5, theme::BACKGROUND),
                                egui::StrokeKind::Outside,
                            );
                        }
                    }
                }
                let resp = ui.interact(rect, ui.scope_id().with("pose_view"), egui::Sense::click_and_drag());
                if let Some(q) = hover_q {
                    let readout = match self.drag {
                        Some(Drag::GMove(pi, _) | Drag::GPlane(pi, _)) => self.sc().props.get(pi).map(|p| {
                            let m = [0, 1, 2].map(|k| p.pos[k] - self.grabbed.pos[k]);
                            format!("moved x {:.2}  y {:.2}  z {:.2} m", m[0], m[1], m[2])
                        }),
                        Some(Drag::GTurn(..)) => Some(format!("turned {:.0}°", self.grabbed.applied.to_degrees())),
                        Some(Drag::GScale(pi, _)) => self.sc().props.get(pi).map(|p| {
                            if is_mann(p) {
                                format!("height {:.2} m", p.height)
                            } else {
                                format!("size {:.2} × {:.2} × {:.2}", p.size[0], p.size[1], p.size[2])
                            }
                        }),
                        _ => None,
                    };
                    if let Some(text) = readout {
                        let g = painter.layout_no_wrap(
                            format!("{text}   (Ctrl snaps)"),
                            egui::FontId::proportional(crate::theme::text::BODY),
                            theme::TEXT,
                        );
                        let at =
                            pos2((q.x + 16.0).min(rect.right() - g.size().x - 8.0), (q.y + 18.0).min(rect.bottom() - g.size().y - 8.0));
                        painter.rect_filled(
                            Rect::from_min_size(at, g.size()).expand(5.0),
                            4.0,
                            crate::theme::a(crate::theme::BACKGROUND, 190),
                        );
                        painter.galley(at, g, theme::TEXT);
                    }
                }
                let (sel0, ids) = (self.sel, std::mem::take(&mut self.ids));
                let pick = |q: egui::Pos2| -> Option<(usize, Option<usize>)> {
                    if let Some((j, _)) =
                        dots.iter().filter(|(_, d)| d.distance(q) < 9.0).min_by(|a, b| a.1.distance(q).total_cmp(&b.1.distance(q)))
                    {
                        return sel0.map(|s| (s, Some(*j)));
                    }
                    let (u, v) = ((q.x - rect.left()) / rect.width(), (q.y - rect.top()) / rect.height());
                    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                        return None;
                    }
                    let id = *ids.get((v * ph as f32) as usize * pw + (u * pw as f32) as usize)?;
                    if id == 0 {
                        return None;
                    }
                    Some(((id >> 5) as usize - 1, (id & 31).checked_sub(1).map(|j| j as usize)))
                };
                let ray_y = |q: egui::Pos2, y: f32| -> Option<Vec3> {
                    let d = cam.ray((q.x - rect.left()) / rect.width(), (q.y - rect.top()) / rect.height(), aspect);
                    ((d.y.abs() > 1e-3) && ((y - cam.eye.y) / d.y) > 0.0).then(|| cam.eye + d * ((y - cam.eye.y) / d.y))
                };
                let per_pt = |p: Vec3| cam.view(p).z.max(0.05) / (cam.f * rect.height() * 0.5);
                let (mods, dt) = ctx.input(|i| (i.modifiers, i.stable_dt.min(0.1)));
                if resp.hovered() && ctx.input(|i| i.pointer.button_pressed(PointerButton::Secondary)) {
                    self.flying = true;
                }
                if self.flying {
                    if !ctx.input(|i| i.pointer.secondary_down()) {
                        self.flying = false;
                    } else {
                        let (d, keys, sc) = ctx.input(|i| {
                            use egui::Key;
                            (
                                i.pointer.delta(),
                                [Key::W, Key::S, Key::A, Key::D, Key::Q, Key::E].map(|k| i.key_down(k)),
                                i.smooth_scroll_delta.y,
                            )
                        });
                        if sc != 0.0 {
                            self.speed = (self.speed * (1.0 + sc * 0.003)).clamp(0.3, 12.0);
                        }
                        let sp = self.speed * if mods.shift { 3.0 } else { 1.0 } * dt;
                        let flat = Vec3::new(cam.fwd.x, 0.0, cam.fwd.z).normalize_or_zero();
                        let mv = (cam.fwd * (keys[0] as i32 - keys[1] as i32) as f32
                            + cam.right * (keys[3] as i32 - keys[2] as i32) as f32
                            + Vec3::Y * (keys[5] as i32 - keys[4] as i32) as f32)
                            * sp;
                        let _ = flat;
                        let v = &mut self.sc_mut().view;
                        v.yaw += d.x * 0.25;
                        v.pitch = (v.pitch - d.y * 0.25).clamp(-89.0, 89.0);
                        v.pos = (Vec3::from(v.pos) + mv).into();
                        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                        ctx.request_repaint();
                    }
                }
                if let Some(q) = resp.interact_pointer_pos().or(resp.hover_pos()) {
                    if resp.drag_started_by(PointerButton::Primary) {
                        let q0 = ctx.input(|i| i.pointer.press_origin()).unwrap_or(q);
                        let pad = pad_hit(q0).and_then(|n| Some((pads.get(n)?.0, gf?)));
                        let gh = ghit(q0).filter(|_| pad.is_none()).and_then(|k| Some((k, handles.get(k)?.0, gf?)));
                        if let Some((si, _, o, _)) = gf
                            && let Some(p) = self.sc().props.get(si)
                        {
                            self.grabbed = Grabbed { pos: p.pos, size: p.size, height: p.height, turned: 0.0, applied: 0.0, centre: o };
                        }
                        let turn_from = |o: Vec3| {
                            let c = to_screen(o).unwrap_or(q0);
                            (q0.y - c.y).atan2(q0.x - c.x)
                        };
                        self.drag = if let Some((kind, (si, j, o, axes))) = pad {
                            Some(match kind {
                                Pad::Plane(k) => Drag::GPlane(si, axes[k]),
                                Pad::Free => Drag::GPlane(si, cam.fwd),
                                Pad::View => Drag::GTurn(si, j, (cam.eye - o).normalize_or_zero(), turn_from(o)),
                                Pad::Uniform => Drag::GScale(si, None),
                            })
                        } else if let Some((k, axis, (si, j, o, _))) = gh {
                            Some(match self.gizmo {
                                0 => Drag::GMove(si, axis),
                                3 => Drag::GScale(si, Some(k)),
                                _ => Drag::GTurn(si, j, axis, turn_from(o)),
                            })
                        } else if mods.alt {
                            Some(Drag::Orbit(self.focus()))
                        } else {
                            match pick(q0) {
                                Some((pi, Some(j))) if j > 0 && self.sc().props.get(pi).is_some_and(is_mann) => {
                                    self.sel = Some(pi);
                                    self.joint = Some(j);
                                    let w = fk(&self.sc().props[pi]);
                                    Some(if mods.command {
                                        Drag::Twist(pi, j)
                                    } else if ENDS.contains(&j) && !mods.shift {
                                        Drag::Reach(pi, j, joint_pos(&w, j))
                                    } else {
                                        Drag::Joint(pi, j)
                                    })
                                }
                                Some((pi, _)) => {
                                    self.sel = Some(pi);
                                    self.joint = self.sc().props.get(pi).filter(|p| is_mann(p)).map(|_| 0);
                                    let p = &self.sc().props[pi];
                                    Some(if mods.command {
                                        Drag::Turn(pi)
                                    } else if mods.shift {
                                        Drag::Lift(pi)
                                    } else {
                                        let f = ray_y(q0, p.pos[1]).unwrap_or(Vec3::from(p.pos));
                                        Drag::Move(pi, Vec2::new(p.pos[0] - f.x, p.pos[2] - f.z))
                                    })
                                }
                                None => Some(Drag::Orbit(self.focus())),
                            }
                        };
                    }
                    if resp.drag_started_by(PointerButton::Middle) {
                        self.drag = Some(Drag::Pan);
                    }
                    if resp.clicked() {
                        match pick(q) {
                            Some((pi, j)) => {
                                self.sel = Some(pi);
                                self.joint = if self.sc().props.get(pi).is_some_and(is_mann) { j } else { None };
                            }
                            None => {
                                self.sel = None;
                                self.joint = None;
                            }
                        }
                    }
                    let d = resp.drag_delta();
                    if resp.dragged() && d != egui::Vec2::ZERO {
                        match self.drag {
                            Some(Drag::GMove(pi, axis)) => {
                                let o = self.grabbed.centre;
                                let len = (o - cam.eye).length() * 0.16;
                                if let (Some(a), Some(b)) = (to_screen(o), to_screen(o + axis * len)) {
                                    let dir = b - a;
                                    let l = dir.length();
                                    if l > 2.0 {
                                        let from = ctx.input(|i| i.pointer.press_origin()).unwrap_or(q);
                                        let mut amt = (q - from).dot(dir / l) * len / l;
                                        if mods.command {
                                            amt = snap(amt, 0.1);
                                        }
                                        let start = self.grabbed.pos;
                                        let p = &mut self.sc_mut().props[pi];
                                        for k in 0..3 {
                                            p.pos[k] = start[k] + axis[k] * amt;
                                        }
                                    }
                                }
                            }
                            Some(Drag::GPlane(pi, normal)) => {
                                let o = self.grabbed.centre;
                                let from = ctx.input(|i| i.pointer.press_origin()).unwrap_or(q);
                                let hit = |at: egui::Pos2| {
                                    plane_hit(
                                        cam.eye,
                                        cam.ray((at.x - rect.left()) / rect.width(), (at.y - rect.top()) / rect.height(), aspect),
                                        o,
                                        normal,
                                    )
                                };
                                if let (Some(a), Some(b)) = (hit(from), hit(q)) {
                                    let start = self.grabbed.pos;
                                    let p = &mut self.sc_mut().props[pi];
                                    for k in 0..3 {
                                        let moved = (b - a)[k];
                                        p.pos[k] = start[k] + if mods.command { snap(moved, 0.1) } else { moved };
                                    }
                                }
                            }
                            Some(Drag::GScale(pi, axis)) => {
                                let from = ctx.input(|i| i.pointer.press_origin()).unwrap_or(q);
                                let o = self.grabbed.centre;
                                if let Some(c) = to_screen(o) {
                                    let mut k = scale_by(c, from, q);
                                    if mods.command {
                                        k = snap(k, 0.1).max(0.1);
                                    }
                                    let g = self.grabbed;
                                    let p = &mut self.sc_mut().props[pi];
                                    if is_mann(p) {
                                        p.height = (g.height * k).clamp(0.5, 2.5);
                                    } else {
                                        for a in 0..3 {
                                            if axis.is_none_or(|x| x == a) {
                                                p.size[a] = (g.size[a] * k).clamp(0.05, 20.0);
                                            }
                                        }
                                    }
                                }
                            }
                            Some(Drag::GTurn(pi, j, axis, last)) => {
                                if let Some((_, _, o, _)) = gf {
                                    if let Some(c) = to_screen(o) {
                                        let ang = (q.y - c.y).atan2(q.x - c.x);
                                        let mut da = ang - last;
                                        if da > std::f32::consts::PI {
                                            da -= std::f32::consts::TAU;
                                        }
                                        if da < -std::f32::consts::PI {
                                            da += std::f32::consts::TAU;
                                        }
                                        self.grabbed.turned += if axis.dot(cam.eye - o) > 0.0 { -da } else { da };
                                        let want =
                                            if mods.command { snap(self.grabbed.turned, 15f32.to_radians()) } else { self.grabbed.turned };
                                        let world = want - self.grabbed.applied;
                                        self.grabbed.applied = want;
                                        let dq = Quat::from_axis_angle(axis, world);
                                        let p = &mut self.sc_mut().props[pi];
                                        match j {
                                            Some(j) => {
                                                let w = fk(p);
                                                let pw = parent_rot(p, &w, j);
                                                let nq = (pw.inverse() * dq * pw) * jq(p, j);
                                                set_jq(p, j, nq);
                                            }
                                            None => {
                                                let (a, b, cc) = (dq * prop_rot(p)).to_euler(EulerRot::YXZ);
                                                p.rot = [a.to_degrees().rem_euclid(360.0), b.to_degrees(), cc.to_degrees()];
                                            }
                                        }
                                        self.drag = Some(Drag::GTurn(pi, j, axis, ang));
                                    }
                                }
                            }
                            Some(Drag::Move(pi, off)) => {
                                let y = self.sc().props[pi].pos[1];
                                if let Some(f) = ray_y(q, y) {
                                    let p = &mut self.sc_mut().props[pi];
                                    p.pos[0] = f.x + off.x;
                                    p.pos[2] = f.z + off.y;
                                }
                                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                            }
                            Some(Drag::Lift(pi)) => {
                                let k = per_pt(Vec3::from(self.sc().props[pi].pos));
                                self.sc_mut().props[pi].pos[1] -= d.y * k;
                            }
                            Some(Drag::Turn(pi)) => {
                                let p = &mut self.sc_mut().props[pi];
                                p.rot[0] = (p.rot[0] + d.x * 0.5).rem_euclid(360.0);
                            }
                            Some(Drag::Joint(pi, j)) => {
                                let p = &mut self.sc_mut().props[pi];
                                let w = fk(p);
                                let o = joint_pos(&w, j);
                                let tip = tip_of(p, &w, j);
                                let k = per_pt(tip);
                                aim(p, j, tip - o, tip + (cam.right * d.x - cam.up * d.y) * k - o);
                            }
                            Some(Drag::Twist(pi, j)) => {
                                let p = &mut self.sc_mut().props[pi];
                                let q = jq(p, j) * Quat::from_rotation_y(d.x * 0.012);
                                set_jq(p, j, q);
                            }
                            Some(Drag::Reach(pi, j, t)) => {
                                let t = t + (cam.right * d.x - cam.up * d.y) * per_pt(t);
                                self.drag = Some(Drag::Reach(pi, j, t));
                                let prop = &mut self.sc_mut().props[pi];
                                reach(prop, j, t);
                                if prop.pins.iter().any(|q| q.0 as usize == j) {
                                    pin(prop, j);
                                }
                            }
                            Some(Drag::Orbit(f)) => {
                                let v = &mut self.sc_mut().view;
                                let dist = (Vec3::from(v.pos) - f).length().max(0.2);
                                v.yaw += d.x * 0.3;
                                v.pitch = (v.pitch - d.y * 0.3).clamp(-89.0, 89.0);
                                let c = cam_of(v);
                                v.pos = (f - c.fwd * dist).into();
                            }
                            Some(Drag::Pan) => {
                                let k = per_pt(self.focus());
                                let v = &mut self.sc_mut().view;
                                v.pos = (Vec3::from(v.pos) - cam.right * d.x * k + cam.up * d.y * k).into();
                            }
                            None => {}
                        }
                    }
                    if resp.hovered() && !self.flying {
                        let sc = ctx.input(|i| i.smooth_scroll_delta.y);
                        if sc != 0.0 {
                            let v = &mut self.sc_mut().view;
                            v.pos = (Vec3::from(v.pos) + cam.fwd * sc * 0.006).into();
                        }
                    }
                    if let Some(c) = self.carry {
                        if ctx.input(|i| i.pointer.any_released()) && rect.contains(q) {
                            let at = ray_y(q, 0.0).filter(|p| (*p - cam.eye).length() < 30.0).unwrap_or_else(|| self.spot());
                            self.add(c, at);
                            self.carry = None;
                        }
                    }
                }
                if resp.drag_stopped() || !ctx.input(|i| i.pointer.any_down()) {
                    self.drag = None;
                }
                for k in 0..self.sc().props.len() {
                    if !self.sc().props[k].pins.is_empty() {
                        let mut held = self.sc().props[k].clone();
                        if hold_pins(&mut held) {
                            self.sc_mut().props[k] = held;
                        }
                    }
                }
                self.ids = ids;
                if let (Some(c), Some(q)) = (self.carry, ctx.input(|i| i.pointer.hover_pos())) {
                    let n = match c {
                        Carry::Prop(k) => PROPS[k as usize].to_string(),
                        Carry::Figure(f) => FIGS[f as usize].to_string(),
                        Carry::Custom(k) => self.figures.get(k).map_or_else(String::new, |f| f.1.name.clone()),
                        Carry::Mesh(m) => self.meshes.get(m).map_or_else(String::new, |m| m.name.clone()),
                    };
                    ui.painter().text(
                        q + vec2(14.0, 4.0),
                        egui::Align2::LEFT_CENTER,
                        n,
                        egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                        theme::ACCENT,
                    );
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if ctx.input(|i| i.pointer.any_released()) {
                    self.carry = None;
                }
            },
        );
        if !self.flying && !ctx.text_edit_focused() {
            ctx.input_mut(|i| {
                use egui::{Key, Modifiers};
                if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y) {
                    self.todo.push("redo");
                } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                    self.todo.push("undo");
                }
                if i.consume_key(Modifiers::SHIFT, Key::D) || i.consume_key(Modifiers::COMMAND, Key::D) {
                    self.todo.push("dup");
                }
                if i.key_pressed(Key::Delete) || i.key_pressed(Key::X) {
                    self.todo.push("delete");
                }
                if i.modifiers.shift && i.key_pressed(Key::R) {
                    self.todo.push("turnback");
                } else if i.key_pressed(Key::R) {
                    self.todo.push("turn");
                }
                if i.key_pressed(Key::W) {
                    self.gizmo = 0;
                }
                if i.key_pressed(Key::E) {
                    self.gizmo = 1;
                }
                if i.key_pressed(Key::S) && !i.modifiers.command {
                    self.gizmo = 3;
                }
                if i.key_pressed(Key::M) {
                    self.todo.push("mirror");
                }
                if i.key_pressed(Key::F) {
                    self.todo.push("frame");
                }
                if i.key_pressed(Key::Home) {
                    self.todo.push("home");
                }
                if i.key_pressed(Key::Escape) {
                    if self.joint.is_some_and(|j| j > 0) {
                        self.joint = None;
                    } else {
                        self.sel = None;
                        self.joint = None;
                    }
                }
            });
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        if !ctx.input(|i| i.pointer.any_down()) && still(&self.doc) != still(self.hist.last()) {
            self.hist.record(&self.doc);
        }
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn help(&self) -> &'static str {
        "Scenes (left) each keep a set, props and camera: Posing corner (grid floor and two white walls), Grid floor, White void, Room\nMove: hold the right button to look round and fly with WASD (Q / E down and up, Shift faster, scroll to change speed); drag empty space to orbit, middle-drag to pan, scroll to move in; F frames the picked thing, Home resets the camera\nPose the mannequin: drag a body part to swing it from its joint; drag a hand or foot to reach with the whole arm or leg (Shift swings just that part); Ctrl+drag twists; the dots pick joints, even hidden ones; exact angles on the right\nMove props: drag to slide on the floor, Shift+drag to raise, Ctrl+drag to turn; R / Shift+R turn 15°; Shift+D duplicate, Del delete, M mirror a pose\nPresets: stand, walk, run, sit (feet stay on the floor, so it sits on a chair), kneel, lie down and more\nShaded or Line art (white with black outlines), perspective Guides, Render saves the scene as PNG"
    }
    fn load_example(&mut self, _cx: &mut TabCtx) {
        let mut left = mannequin(-0.55, 0.0);
        apply_preset(&mut left, 1);
        left.pos[1] -= lowest(&left);
        left.rot[0] = 35.0;
        let mut right = mannequin(0.65, -0.2);
        right.rot[0] = -30.0;
        right.color = [150, 180, 205];
        let table = Prop { kind: 1, pos: [0.1, 0.35, 0.55], size: [0.9, 0.7, 0.5], color: [176, 128, 88], ..Prop::default() };
        let s = self.sc_mut();
        s.name = "Two friends talking".into();
        s.props = vec![left, right, table];
        self.sel = None;
        self.rev += 1;
    }
    fn forge_files(&mut self, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.save_entries(cx).is_empty() {
            return vec![];
        }
        let (w, h) = SIZES[self.doc.size as usize % SIZES.len()];
        let (sc, meshes) = (self.sc().clone(), self.meshes.clone());
        vec![crate::auto_export::ForgeFile::later("sprites", format!("{stem} pose.png"), move || {
            actions::picture(&sc, &meshes, w, h).unwrap_or_default()
        })]
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() && self.meshes.is_empty() && self.figures.is_empty() {
            vec![]
        } else {
            let mut v = vec![("pose.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
            for (i, m) in self.meshes.iter().enumerate() {
                v.push((format!("mesh/{i}.json"), serde_json::to_vec(&**m).unwrap_or_default()));
            }
            for (i, (_, m)) in self.figures.iter().enumerate() {
                v.push((format!("figure/{i}.json"), serde_json::to_vec(&**m).unwrap_or_default()));
            }
            v
        }
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Pose { rev, ..Pose::fresh() };
        self.doc = e.get("pose.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        if self.doc.scenes.is_empty() {
            self.doc = Doc::default();
        }
        let mut i = 0;
        while let Some(m) = e.get(&format!("mesh/{i}.json")).and_then(|b| crate::project::parse::<Mesh>(b)) {
            self.meshes.push(Arc::new(m));
            i += 1;
        }
        let mut i = 0;
        while let Some(m) = e.get(&format!("figure/{i}.json")).and_then(|b| crate::project::parse::<Rig>(b)) {
            if let Some(key) = register(&m) {
                self.figures.push((key, Arc::new(m)));
            }
            i += 1;
        }
        self.seen = self.doc.clone();
        self.hist.sync(&self.doc);
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Pose { rev, ..Pose::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Render this scene", "render"),
            ("New posing corner", "new0"),
            ("New grid floor scene", "new1"),
            ("New white void scene", "new2"),
            ("New room scene", "new3"),
            ("Mirror the pose", "mirror"),
            ("Frame the picked thing", "frame"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["render", "new0", "new1", "new2", "new3", "mirror", "frame"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/tabs/pose/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/tabs/pose/speed_tests.rs"]
mod speed_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/tabs/pose/picture_tests.rs"]
mod picture_tests;

#[cfg(test)]
pub(crate) fn hand_to_animate_for_test(p: &Prop, clip: &str, keys: &clips::Keys) -> anyhow::Result<std::path::PathBuf> {
    actions::hand_to_animate(p, clip, keys)
}
