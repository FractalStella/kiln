//! WORLD workspace: level environment (fog, sky, ambient, sun, tonemap, glow) with a live game-lit preview of the Build scene.
//!
//! The environment is `BuildScene::env` (shared with Build / GLB export). The preview is Build's own renderer in game-lighting mode
//! (see `preview.rs`); all env values are plain uniforms there, so slider drags cost one uniform write per frame - nothing scales with the scene.
//! `Env` edits are pushed to Build's undo as one "external edit" when the pointer is released (`touch_xf`).
use super::*;
use crate::tabs::build::{self, camera::Cam, glb, helpers::HelperGeo, model::*, render, sel::Sel};
use egui::{vec2, Color32, RichText};
use std::sync::RwLock;

pub mod preview;

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    let mut view = render::ViewOpts::default(); view.game = true; view.grid = false;
    Box::new(WorldTab { gpu: gpu.clone(), rs: rs.clone(), handle: build::level_handle(), cam: Cam::default(), through: None, view, transient: HelperGeo::default(), sel: Sel::default(), picker: build::picker::Picker::default(), marq: None,
        undo: vec![], undo_idx: 0, key: (0, 0), dirty: false, msg: String::new(), show_tres: false, framed: false })
}

pub struct WorldTab {
    gpu: Gpu, rs: egui_wgpu::RenderState, handle: Arc<RwLock<BuildScene>>, cam: Cam, through: Option<ObjId>, view: render::ViewOpts, transient: HelperGeo, sel: Sel, picker: build::picker::Picker, marq: Option<egui::Pos2>,
    undo: Vec<Env>, undo_idx: usize, key: (u64, u64), dirty: bool, msg: String, show_tres: bool, framed: bool,
}

fn hex(h: u32) -> [f32; 3] { [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0] }
/// Ready-made looks (all editable afterwards).
pub fn presets() -> Vec<(&'static str, Env)> {
    let mk = |fog: (bool, u32, bool, f32, f32, f32), sky: (u32, u32, u32), amb: (u32, f32), sun: (bool, u32, f32, f32, f32), tone: &str, glow: bool| Env {
        extra: Default::default(), sky_physical: false, sky_panorama: false, links: Default::default(), vol: Vol::default(), fog: Fog { on: fog.0, color: hex(fog.1), exp: fog.2, near: fog.3, far: fog.4, density: fog.5, ..Default::default() }, sky: Sky { top: hex(sky.0), horizon: hex(sky.1), ground: hex(sky.2) }, ambient: hex(amb.0), ambient_energy: amb.1,
        sun: Sun { on: sun.0, color: hex(sun.1), energy: sun.2, yaw: sun.3, pitch: sun.4 }, tonemap: tone.into(), glow, glow_intensity: 0.6 };
    vec![
        ("Dungeon (default)", Env::default()),
        ("Noon", mk((false, 0xb8d4f0, false, 30.0, 120.0, 0.01), (0x4a86d6, 0xbcd8f2, 0x6b6a5c), (0xa8b8d0, 0.8), (true, 0xfff4e0, 1.3, 40.0, -55.0), "aces", false)),
        ("Dusk", mk((true, 0x6a4a52, false, 10.0, 60.0, 0.02), (0x2b2f5e, 0xe08a5a, 0x2a2224), (0x8a7090, 0.55), (true, 0xff9a5a, 1.0, 250.0, -12.0), "filmic", true)),
        ("Night", mk((true, 0x0a0f1c, true, 5.0, 30.0, 0.06), (0x03050c, 0x101a30, 0x05060a), (0x384a78, 0.35), (true, 0x8aa0ff, 0.25, 200.0, -35.0), "filmic", false)),
        ("Swamp fog", mk((true, 0x44503c, true, 2.0, 25.0, 0.12), (0x30382c, 0x6a7a58, 0x20281c), (0x7a8a68, 0.7), (true, 0xd8e0a8, 0.5, 20.0, -40.0), "reinhard", false)),
    ]
}

fn color_row(ui: &mut egui::Ui, label: &str, c: &mut [f32; 3]) -> bool { ui.horizontal(|ui| { ui.add_sized([62.0, 18.0], egui::Label::new(label)); crate::theme::color_rgb(ui, c).changed() }).inner }
fn drag(ui: &mut egui::Ui, label: &str, v: &mut f32, speed: f32, range: std::ops::RangeInclusive<f32>) -> bool { ui.label(label); ui.add(crate::theme::drag_value(v).speed(speed).range(range).max_decimals(3)).changed() }

impl WorldTab {
    /// Top bar (Godot's environment editor over a game view): preset, camera, view | Export.
    fn top_bar(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) -> Action {
        let mut act = Action::None; let cams: Vec<(ObjId, String)> = scene.objects.iter().filter(|o| o.kind == ObjKind::Camera).map(|o| (o.id, o.name.clone())).collect(); let engine = crate::unity::name();
        let me = std::cell::RefCell::new((&mut *self, &mut *scene, &mut act));
        crate::theme::top_bar(ui, "world", |ui| {
            let mut g = me.borrow_mut(); let (this, scene, _) = &mut *g;
            ui.label(RichText::new("Preset").color(crate::theme::BONE3));
            egui::ComboBox::from_id_salt("world_preset").selected_text("Choose a look…").width(140.0).show_ui(ui, |ui| { for (n, p) in presets() { if ui.selectable_label(false, n).clicked() { scene.env = p; this.dirty = true; } } }).response.on_hover_text("Start from a ready-made sky, fog and light. Everything stays editable on the right");
            ui.add_space(8.0); ui.label(RichText::new("Camera").color(crate::theme::BONE3));
            let cur = this.through.and_then(|id| cams.iter().find(|c| c.0 == id)).map_or("Free view".to_string(), |c| c.1.clone());
            egui::ComboBox::from_id_salt("world_cam").selected_text(cur).width(120.0).show_ui(ui, |ui| { if ui.selectable_label(this.through.is_none(), "Free view").clicked() { this.through = None; this.cam.through = None; } for (id, name) in &cams { if ui.selectable_label(this.through == Some(*id), name).clicked() { this.through = Some(*id); } } }).response.on_hover_text("Look through a camera of the level, or move freely (right-drag orbits)");
            ui.add_space(4.0);
            ui.menu_button(this.view.menu_label(), |ui| { ui.set_min_width(300.0); ui.label(RichText::new("The level with game lighting and fog. These settings are exported with the level.").small().color(crate::theme::BONE3)); render::view_ui(ui, "world", &mut this.view, render::ViewUi { game: false, xray: false, shading: false }); }); if this.view.filter_animates() { ui.ctx().request_repaint(); }
        }, |ui| {
            let mut g = me.borrow_mut(); let (this, scene, act) = &mut *g;
            let r = crate::theme::primary_button(ui, "export", &format!("Export to {engine}"), "Export the level with this environment, or just the environment");
            egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| { ui.set_min_width(280.0); let unity = crate::unity::is_unity();
                crate::theme::section(ui, "Export as");
                if ui.add(egui::Button::new(RichText::new(format!("{engine} bundle…")).strong()).min_size(vec2(ui.available_width(), 26.0))).on_hover_text(if unity { "Pick a folder in Assets: the level as a prefab with its environment, colliders, fog walls and clips" } else { "GLB (with animations) + textures + environment + .tscn + post-import script" }).clicked() { **act = Action::Bundle; ui.close(); }
                ui.label(RichText::new("The whole level with this sky, fog and light").small().color(crate::theme::BONE3)); ui.add_space(4.0);
                if ui.add(egui::Button::new(RichText::new(if unity { "Environment only…" } else { "Environment only (_env.tres)…" }).strong()).min_size(vec2(ui.available_width(), 26.0))).clicked() { **act = Action::SaveTres; ui.close(); }
                ui.label(RichText::new(if unity { "Sky, fog and light settings for your own scene" } else { "A WorldEnvironment resource for your own scene" }).small().color(crate::theme::BONE3));
                crate::theme::section(ui, "Options");
                ui.checkbox(&mut scene.export_env, "Include environment in the bundle").on_hover_text("Bundles carry this sky, fog, ambient light and sun. Off: the level uses your scene's own");
                if !unity { ui.checkbox(&mut this.show_tres, "Show the .tres text"); }
                if !this.msg.is_empty() { ui.add_space(4.0); ui.label(RichText::new(&this.msg).small().color(crate::theme::BONE2)); } });
        });
        act
    }
    /// The environment inspector (Godot's Environment resource, grouped the same way).
    fn env_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let e = &mut scene.env; let mut ch = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::CollapsingHeader::new(RichText::new("Fog").strong()).default_open(true).show(ui, |ui| {
                ch |= ui.checkbox(&mut e.fog.on, "enabled").changed(); ch |= color_row(ui, "color", &mut e.fog.color);
                let unity = crate::unity::is_unity();
                let mode_name = if !e.fog.exp { if unity { "Linear" } else { "Depth" } } else if e.fog.exp2 && unity { "Exponential squared" } else { "Exponential" };
                ui.horizontal_wrapped(|ui| { ui.label("mode"); egui::ComboBox::from_id_salt("fogmode").selected_text(mode_name).show_ui(ui, |ui| {
                    if ui.selectable_label(!e.fog.exp, if unity { "Linear" } else { "Depth" }).clicked() { e.fog.exp = false; e.fog.exp2 = false; ch = true; }
                    if ui.selectable_label(e.fog.exp && !(e.fog.exp2 && unity), "Exponential").clicked() { e.fog.exp = true; e.fog.exp2 = false; ch = true; }
                    if unity && ui.selectable_label(e.fog.exp && e.fog.exp2, "Exponential squared").clicked() { e.fog.exp = true; e.fog.exp2 = true; ch = true; } }); });
                if e.fog.exp { ui.horizontal_wrapped(|ui| { ch |= drag(ui, "density", &mut e.fog.density, 0.002, 0.0..=1.0); }); }
                else { ui.horizontal_wrapped(|ui| { ch |= drag(ui, "near", &mut e.fog.near, 0.25, 0.0..=500.0); ch |= drag(ui, "far", &mut e.fog.far, 0.5, 0.1..=1000.0); if e.fog.far < e.fog.near + 0.1 { e.fog.far = e.fog.near + 0.1; } }); }
                if unity { ui.small("Unity's fog has only these settings, and it does not cover the sky. The options below stay for Godot."); }
                ui.add_enabled_ui(!unity, |ui| {
                    if !e.fog.exp { ui.horizontal_wrapped(|ui| { ch |= drag(ui, "strength", &mut e.fog.strength, 0.01, 0.0..=1.0); ch |= drag(ui, "curve", &mut e.fog.curve, 0.02, 0.01..=16.0); }); }
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "light energy", &mut e.fog.light_energy, 0.02, 0.0..=16.0); ch |= drag(ui, "sun scatter", &mut e.fog.sun_scatter, 0.01, 0.0..=16.0); });
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "aerial perspective", &mut e.fog.aerial, 0.01, 0.0..=1.0); ch |= drag(ui, "sky affect", &mut e.fog.sky_affect, 0.01, 0.0..=1.0); });
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "height", &mut e.fog.height, 0.1, -1000.0..=1000.0); ch |= drag(ui, "height density", &mut e.fog.height_density, 0.002, -10.0..=10.0); });
                });
            });
            egui::CollapsingHeader::new(RichText::new("Volumetric fog").strong()).default_open(e.vol.on).show(ui, |ui| {
                ch |= ui.checkbox(&mut e.vol.on, "enabled").on_hover_text(if crate::unity::is_unity() { "Unity has no volumetric fog on URP or Built-in: with normal fog off, it exports as exponential fog of this density and color" } else { "Real volumetric fog in Godot. Needs the Forward+ renderer. The preview here is a close match: Godot's reacts to every light and blends over time" }).changed();
                ui.add_enabled_ui(e.vol.on, |ui| {
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "density", &mut e.vol.density, 0.002, 0.0..=8.0); ch |= drag(ui, "length", &mut e.vol.length, 0.5, 0.0..=1024.0); });
                    ch |= color_row(ui, "albedo", &mut e.vol.albedo); ch |= color_row(ui, "emission", &mut e.vol.emission);
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "emission energy", &mut e.vol.emission_energy, 0.02, 0.0..=1024.0); ch |= drag(ui, "anisotropy", &mut e.vol.anisotropy, 0.01, -0.9..=0.9); });
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "ambient inject", &mut e.vol.ambient_inject, 0.01, 0.0..=16.0); ch |= drag(ui, "GI inject", &mut e.vol.gi_inject, 0.01, 0.0..=16.0); });
                    ui.horizontal_wrapped(|ui| { ch |= drag(ui, "detail spread", &mut e.vol.detail_spread, 0.02, 0.5..=6.0); ch |= drag(ui, "sky affect", &mut e.vol.sky_affect, 0.01, 0.0..=1.0); });
                    ui.horizontal_wrapped(|ui| { ch |= ui.checkbox(&mut e.vol.temporal, "temporal reprojection").changed(); ch |= drag(ui, "amount", &mut e.vol.temporal_amount, 0.01, 0.5..=0.985); });
                    ui.small("GI inject, detail spread and temporal reprojection have no visible effect in this preview, only in Godot.");
                });
            });
            egui::CollapsingHeader::new(RichText::new("Sky").strong()).default_open(true).show(ui, |ui| {
                ch |= color_row(ui, "top", &mut e.sky.top); ch |= color_row(ui, "horizon", &mut e.sky.horizon); ch |= color_row(ui, "ground", &mut e.sky.ground);
                ui.small("Exports as a ProceduralSkyMaterial. With fog on the preview background is the fog color (fog also covers the sky in Godot); turn fog off to see the gradient.");
            });
            egui::CollapsingHeader::new(RichText::new("Ambient + Sun").strong()).default_open(true).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| { ch |= color_row(ui, "ambient", &mut e.ambient); ch |= drag(ui, "energy", &mut e.ambient_energy, 0.02, 0.0..=8.0); });
                ch |= ui.checkbox(&mut e.sun.on, "sun light").changed();
                ui.horizontal_wrapped(|ui| { ch |= color_row(ui, "sun", &mut e.sun.color); ch |= drag(ui, "energy", &mut e.sun.energy, 0.02, 0.0..=16.0); });
                ui.horizontal_wrapped(|ui| { ch |= drag(ui, "yaw", &mut e.sun.yaw, 1.0, -720.0..=720.0); ch |= drag(ui, "pitch", &mut e.sun.pitch, 1.0, -89.0..=0.0); });
            });
            egui::CollapsingHeader::new(RichText::new("Post").strong()).default_open(true).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| { ui.label("tonemap"); egui::ComboBox::from_id_salt("tone").selected_text(e.tonemap.clone()).show_ui(ui, |ui| {
                    for t in ["linear", "reinhard", "filmic", "aces"] { if ui.selectable_label(e.tonemap == t, t).clicked() { e.tonemap = t.into(); ch = true; } } }); });
                ui.horizontal_wrapped(|ui| { ch |= ui.checkbox(&mut e.glow, "glow").changed(); ch |= drag(ui, "intensity", &mut e.glow_intensity, 0.02, 0.0..=4.0); });
                ui.small("Preview glow is an approximation (highlight lift, no blur); the real bloom happens in Godot (Unity exports skip glow).");
            });
            ui.separator();
            egui::CollapsingHeader::new(RichText::new(format!("All {} settings", crate::unity::name())).strong()).show(ui, |ui| {
                { let cur = if e.sky_panorama { 2 } else if e.sky_physical { 1 } else { 0 }; let unity = crate::unity::is_unity(); ui.horizontal_wrapped(|ui| { ui.label("sky"); for (k, l) in [(0, "Procedural"), (1, "Physical"), (2, "Panorama")] { if unity && k == 1 { continue; } if ui.selectable_label(cur == k, l).clicked() && cur != k { e.sky_physical = k == 1; e.sky_panorama = k == 2; ch = true; } } }); if unity && e.sky_panorama { ch |= crate::unity::links_ui(ui, &["PanoramaSkyMaterial"], &mut e.links, cx.shared, "w_pano"); } }
                if crate::unity::is_unity() {
                    ch |= crate::unity::props_ui(ui, &["RenderSettings"], &mut e.extra, "w_rs");
                    if crate::unity::pipeline() == Some(crate::unity::Pipeline::Urp) { ui.label(RichText::new("Post-processing (URP Volume)").small()); ch |= crate::unity::props_ui(ui, crate::unity::unity_table::VOLUME, &mut e.extra, "w_vol"); ch |= crate::unity::links_ui(ui, crate::unity::unity_table::VOLUME, &mut e.links, cx.shared, "w_voll"); ui.small("Turn on Post Processing on your camera to see these."); }
                    else { ui.small("Post-processing needs URP: Built-in has no Volume system without an extra package."); }
                } else {
                    ch |= crate::unity::links_ui(ui, &["Environment"], &mut e.links, cx.shared, "w_envl"); ch |= crate::unity::links_ui(ui, &["WorldEnvironment"], &mut e.links, cx.shared, "w_wel");
                    ch |= crate::unity::props_ui(ui, &["Environment"], &mut e.extra, "w_env");
                    { let cls = if e.sky_panorama { "PanoramaSkyMaterial" } else if e.sky_physical { "PhysicalSkyMaterial" } else { "ProceduralSkyMaterial" }; ch |= crate::unity::props_ui(ui, &[cls], &mut e.extra, "w_sky"); ch |= crate::unity::links_ui(ui, &[cls], &mut e.links, cx.shared, "w_skyl"); }
                    ui.label(RichText::new("Sun").small()); ch |= crate::unity::props_ui(ui, &["Light3D", "DirectionalLight3D"], &mut e.extra, "w_sun"); ch |= crate::unity::links_ui(ui, &["Light3D"], &mut e.links, cx.shared, "w_sunl");
                    ui.label(RichText::new("Camera attributes").small()); ch |= crate::unity::props_ui(ui, &["CameraAttributesPractical"], &mut e.extra, "w_cam");
                    ui.small("Exposure, brightness, contrast, saturation and background show in this preview. The others (SSAO, SSIL, SSR, SDFGI, glow detail...) only show in Godot.");
                }
            });
        });
        let _ = cx; if ch { self.dirty = true; }
    }
}

impl WorldTab {
    /// Object selection in the preview (no transform tools here): Ctrl/Shift click toggles, drag in empty space is a marquee, Ctrl+A selects all.
    fn select(&mut self, ui: &mut egui::Ui, rect: egui::Rect, resp: &egui::Response, scene: &BuildScene) {
        let ctx = ui.ctx().clone(); let (mods, ptr, pressed, released) = ctx.input(|i| (i.modifiers, i.pointer.latest_pos(), i.pointer.button_pressed(egui::PointerButton::Primary), i.pointer.button_released(egui::PointerButton::Primary)));
        if self.sel.objs.iter().any(|i| scene.obj(*i).is_none()) { self.sel.validate(scene); }
        if resp.hovered() && !ctx.text_edit_focused() && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A)) { let ids = scene.objects.iter().filter(|o| !o.locked).map(|o| o.id).collect(); self.sel.set_objs(ids, scene); }
        let size = glam::Vec2::new(rect.width().max(1.0), rect.height().max(1.0));
        if pressed && resp.hovered() { if let Some(p) = ptr.filter(|p| rect.contains(*p)) { self.marq = Some(p); } }
        if let (Some(a), true) = (self.marq, released) { self.marq = None; let b = ptr.unwrap_or(a); let additive = mods.shift || mods.command || mods.ctrl;
            if a.distance(b) < 4.0 {
                let ray = self.cam.ray(glam::Vec2::new((a.x - rect.min.x) / size.x * 2.0 - 1.0, 1.0 - (a.y - rect.min.y) / size.y * 2.0), size.x / size.y);
                let (wm, vis) = (scene.world_matrices(), scene.effective_visible()); let hv = self.view.helpers; let hit = self.picker.pick_select(scene, &wm, &vis, ray.0, ray.1, &|_| true, &[], hv).map(|h| h.id);
                let ids = build::multisel::click_ids(&self.sel.objs, hit, mods); self.sel.set_objs(ids, scene);
            } else {
                let r = egui::Rect::from_two_pos(egui::pos2(a.x - rect.min.x, a.y - rect.min.y), egui::pos2(b.x - rect.min.x, b.y - rect.min.y));
                let hv = self.view.helpers; let ids = build::multisel::box_ids(scene, &self.cam, size, r, &move |o| hv || o.is_mesh()); let all = build::multisel::merge(&self.sel.objs, ids, additive); self.sel.set_objs(all, scene);
            } }
        if let (Some(a), Some(b)) = (self.marq, ptr) { build::multisel::draw_marquee(&ui.painter_at(rect), a, b); }
    }
}

enum Action { None, SaveTres, Bundle }

impl Tab for WorldTab {
    fn id(&self) -> &'static str { "world" }
    fn help(&self) -> &'static str { "Right-drag - orbit      Middle-drag - pan      Wheel - zoom      Click - select (Ctrl+A all)\nFog, sky, sun, ambient light, tonemap and glow on the right are exported as <name>_env.tres and in the Godot bundle\nFilter (preview only): try a look; add it in Shaders > Screen FX to use it in the game\nCamera: look through a scene camera instead of the free view" }
    fn title(&self) -> &'static str { "WORLD" }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let handle = self.handle.clone(); let mut g = handle.write().unwrap_or_else(|e| e.into_inner()); let scene: &mut BuildScene = &mut g; let ctx = ui.ctx().clone();
        if self.undo.is_empty() || (scene.sgen, scene.xgen) != self.key { self.undo = vec![scene.env.clone()]; self.undo_idx = 0; self.key = (scene.sgen, scene.xgen); }
        if !self.framed && !scene.objects.is_empty() { self.framed = true; preview::frame_all(&mut self.cam, scene); }
        if !ctx.text_edit_focused() && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) {
            let redo = ctx.input(|i| i.modifiers.shift);
            // (nothing to undo/redo: keep going, returning here would skip drawing the whole tab for a frame)
            let moved = if redo && self.undo_idx + 1 < self.undo.len() { self.undo_idx += 1; true } else if !redo && self.undo_idx > 0 { self.undo_idx -= 1; true } else { false };
            if moved { scene.env = self.undo[self.undo_idx].clone(); scene.touch_xf(); self.key = (scene.sgen, scene.xgen); }
        }

        let act = self.top_bar(ui, scene);
        { let w = (ui.available_width() * 0.25).clamp(280.0, 380.0); egui::Panel::right("world_side").default_size(w).size_range(240.0..=440.0).frame(crate::theme::card()).show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.env_panel(ui, scene, cx))); }
        if self.show_tres && !crate::unity::is_unity() { let mut open = true; egui::Window::new("Environment .tres").open(&mut open).default_size(vec2(420.0, 360.0)).show(&ctx, |ui| { let mut t = glb::env_tres(&scene.env); egui::ScrollArea::vertical().show(ui, |ui| ui.add(egui::TextEdit::multiline(&mut t).code_editor().desired_width(f32::INFINITY).interactive(false))); }); self.show_tres = open; }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
            preview::navigate(ui, &resp, &mut self.cam, scene, cx.dt); if self.cam.through.is_none() && resp.dragged() { self.through = None; }
            if let Some(id) = self.through { if let (Some(o), true) = (scene.obj(id), true) { let fov = o.cam.as_ref().map(|c| c.fov).unwrap_or(50.0); self.cam.look_through(scene.world_of(id), fov); } else { self.through = None; } }
            preview::paint(ui, rect, &self.gpu, &self.rs, scene, cx.shared, &self.cam, &self.view, &self.sel, &self.transient);
            self.select(ui, rect, &resp, scene);
            if scene.objects.is_empty() { if crate::theme::empty_state(ui, rect, "No level yet", "World lights and fogs the level you build in Level.", &["Open Level"]) == Some(0) { crate::tabs::request_tab("level"); } }
            let e = &scene.env;
            let fog = if !e.fog.on { "fog off".to_string() } else if e.fog.exp { format!("fog exp {:.3}", e.fog.density) } else { format!("fog {:.1}-{:.1}", e.fog.near, e.fog.far) };
            let hud = format!("game lighting  |  {fog}  |  {}{}  |  {} tris", e.tonemap, if e.glow { " + glow" } else { "" }, scene.tri_count());
            let warn = render::take_warnings(); if let Some(w) = warn.last() { self.msg = w.clone(); }
            let p = ui.painter_at(rect); let galley = p.layout_no_wrap(hud, egui::FontId::monospace(12.0), Color32::from_gray(235)); let r = egui::Rect::from_min_size(rect.left_bottom() + vec2(8.0, -8.0 - galley.size().y), galley.size());
            p.rect_filled(r.expand(4.0), 3.0, Color32::from_black_alpha(150)); p.galley(r.min, galley, Color32::WHITE);
        });
        // commit once the pointer is up: one undo step, one transform-counter bump (never per drag frame)
        if self.dirty && !ctx.input(|i| i.pointer.any_down()) {
            self.dirty = false;
            let a = serde_json::to_string(&scene.env).unwrap_or_default(); let b = serde_json::to_string(&self.undo[self.undo_idx]).unwrap_or_default();
            if a != b { self.undo.truncate(self.undo_idx + 1); self.undo.push(scene.env.clone()); self.undo_idx = self.undo.len() - 1; if self.undo.len() > 100 { self.undo.remove(0); self.undo_idx -= 1; } scene.touch_xf(); self.key = (scene.sgen, scene.xgen); }
        }
        // a bundle folder chosen in an earlier frame (the dialog runs off the UI thread) exports like a button press
        let pending = crate::tabs::fd::take_peek("world_bundle");
        let snapshot = if matches!(act, Action::None) && !pending { None } else { Some(scene.clone()) }; drop(g);
        if let Some(s) = snapshot { self.export(act, &s, cx); }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let c = &self.cam; vec![("view.json".into(), serde_json::to_vec(&serde_json::json!({"psx": self.view.psx, "target": c.target.to_array(), "yaw": c.yaw, "pitch": c.pitch, "dist": c.dist})).unwrap_or_default())]
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        if let Some(v) = e.get("view.json").and_then(|b| crate::project::parse::<serde_json::Value>(b)) {
            self.view.psx = v["psx"].as_bool().unwrap_or(false); let f = |k: &str| v[k].as_f64().map(|x| x as f32);
            if let (Some(y), Some(p), Some(d), Some(t)) = (f("yaw"), f("pitch"), f("dist"), v["target"].as_array().filter(|a| a.len() == 3)) { self.cam.yaw = y; self.cam.pitch = p; self.cam.dist = d; self.cam.target = glam::Vec3::new(t[0].as_f64().unwrap_or(0.0) as f32, t[1].as_f64().unwrap_or(0.0) as f32, t[2].as_f64().unwrap_or(0.0) as f32); self.framed = true; }
        }
        self.undo.clear();
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        let handle = self.handle.clone(); let mut g = handle.write().unwrap_or_else(|e| e.into_inner()); let scene: &mut BuildScene = &mut g;
        if scene.objects.is_empty() { preview::demo_scene(scene, cx.shared); }
        let which = crate::dev_env("KILN_WORLD").unwrap_or_default();
        let mut env = presets().into_iter().find(|(n, _)| n.to_lowercase().starts_with(if which.is_empty() { "dusk" } else { &which })).map(|p| p.1).unwrap_or_default();
        if crate::dev_env("KILN_NOFOG").is_ok() { env.fog.on = false; }
        scene.env = env; scene.touch_xf(); self.dirty = true; self.framed = true; self.view.psx = crate::dev_env("KILN_PSX").is_ok();
        preview::frame_all(&mut self.cam, scene); self.cam.yaw = 0.7; self.cam.pitch = 0.28; self.cam.dist *= 0.8;
        // round-trip the export text: the .tres must reflect the edited environment
        let t = glb::env_tres(&scene.env); assert!(t.contains(&format!("fog_enabled = {}", scene.env.fog.on)) && t.contains("tonemap_mode"));
    }
}

impl WorldTab {
    fn export(&mut self, act: Action, scene: &BuildScene, cx: &mut TabCtx) {
        let base = glb::slug(&scene.name);
        match act {
            Action::SaveTres if crate::unity::is_unity() => { let p = crate::unity::pipeline().unwrap(); let n = format!("{base}_env.kiln.json"); let b = serde_json::to_vec_pretty(&glb::unity_env_doc(&scene, p)).unwrap_or_default(); crate::tabs::fd::save_into(|| rfd::FileDialog::new().set_title("Save the environment into this folder (inside your Unity project's Assets)"), move |dir| crate::unity::write_export(dir, &[(n, b)]).map_err(|e| format!("Export failed: {e}"))); }
            Action::SaveTres => { let (env, sh, b) = (scene.env.clone(), cx.shared.textures.clone(), base.clone()); crate::tabs::fd::save_into(|| rfd::FileDialog::new().set_title("Save the environment into this folder (inside your Godot project)"), move |dir| { let shared = Shared { textures: sh, next_id: 0 }; let mut files = vec![]; let t = glb::env_tres_files(&env, &shared, &crate::export::res_path(dir), &mut files); files.push((format!("{b}_env.tres"), t.into_bytes())); for (n, f) in &files { let p = dir.join(n); if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } std::fs::write(p, f).map_err(|e| format!("Export failed: {e}"))?; } Ok(format!("Wrote {} files to {}", files.len(), dir.display())) }); }
            Action::Bundle => { let e = crate::unity::name(); crate::tabs::fd::pick_folder("world_bundle", move || rfd::FileDialog::new().set_title(format!("Export the {e} bundle into this folder (inside your {e} project)"))); }
            Action::None => {}
        }
        if let Some(dir) = crate::tabs::fd::take("world_bundle") { {
                let res = crate::export::res_path(&dir);
                if crate::unity::is_unity() { self.msg = match glb::engine_bundle(scene, cx.shared, &dir) { Ok(files) => crate::unity::write_export(&dir, &files).unwrap_or_else(|e| format!("Export failed: {e}")), Err(e) => format!("Export failed: {e}") }; return; }
                self.msg = match glb::godot_bundle(scene, cx.shared, &res) {
                    Ok(files) => { let n = files.len(); let r: std::io::Result<()> = files.into_iter().try_for_each(|(name, bytes)| { let p = dir.join(&name); if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; } std::fs::write(p, bytes) });
                        match r { Ok(_) => format!("Wrote {n} files to {} (scene paths assume {res}/)", dir.display()), Err(e) => format!("Export failed: {e}") } }
                    Err(e) => format!("Export failed: {e}") }; } }
    }
}
