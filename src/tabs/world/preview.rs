//! A 3D preview of the shared Build scene rendered through Build's own `render::Renderer` (no second renderer implementation).
//! One renderer instance is shared by the WORLD and ANIMATE tabs (thread-local, created lazily on first use) so mesh / material caches are reused
//! between them. Also holds the small camera-navigation helper both tabs use.
use crate::tabs::{build::{camera::Cam, helpers::HelperGeo, model::*, render, sel::Sel}, Shared};
use crate::gpu::Gpu;
use eframe::{egui, egui_wgpu};
use egui::{pos2, Color32, PointerButton, Rect};
use glam::Vec3;
use std::cell::RefCell;

thread_local! { static RENDERER: RefCell<Option<render::Renderer>> = const { RefCell::new(None) }; }

/// Render `scene` into the shared offscreen target and paint it into `rect`.
pub fn paint(ui: &egui::Ui, rect: Rect, gpu: &Gpu, rs: &egui_wgpu::RenderState, scene: &BuildScene, shared: &Shared, cam: &Cam, view: &render::ViewOpts, sel: &Sel, transient: &HelperGeo) {
    let ppp = ui.ctx().pixels_per_point(); let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
    let tex = RENDERER.with(|r| { let mut r = r.borrow_mut(); let r = r.get_or_insert_with(|| render::Renderer::new(gpu, rs));
        r.render(&render::FrameParams { scene, shared, cam, px, view, sel, work_y: 0.0, hover: Default::default(), transient }) });
    if let Some(t) = tex { ui.painter_at(rect).image(t, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
}

/// Camera navigation shared by both tabs: RMB orbit (+WASDQE fly), MMB pan, wheel zoom, Home frames the scene.
pub fn navigate(ui: &egui::Ui, resp: &egui::Response, cam: &mut Cam, scene: &BuildScene, dt: f32) {
    let ctx = ui.ctx(); let h = resp.rect.height().max(1.0);
    if resp.dragged_by(PointerButton::Secondary) {
        let d = resp.drag_delta(); cam.orbit(d.x, d.y);
        let k = |key| ctx.input(|i| i.key_down(key)); let mut mv = Vec3::ZERO;
        if k(egui::Key::W) { mv.z += 1.0; } if k(egui::Key::S) { mv.z -= 1.0; } if k(egui::Key::D) { mv.x += 1.0; } if k(egui::Key::A) { mv.x -= 1.0; } if k(egui::Key::E) { mv.y += 1.0; } if k(egui::Key::Q) { mv.y -= 1.0; }
        if mv != Vec3::ZERO { cam.fly(mv.normalize() * (if ctx.input(|i| i.modifiers.shift) { 24.0 } else { 8.0 }) * dt.max(0.001)); ctx.request_repaint(); }
    }
    if resp.dragged_by(PointerButton::Middle) { let d = resp.drag_delta(); cam.pan(d.x, d.y, h); }
    if resp.hovered() {
        let sc = ctx.input(|i| i.smooth_scroll_delta.y); if sc != 0.0 { cam.zoom(sc); }
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Home)) { frame_all(cam, scene); }
    }
}
pub fn frame_all(cam: &mut Cam, scene: &BuildScene) {
    let w = scene.world_matrices(); let (mut mn, mut mx) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for (i, o) in scene.objects.iter().enumerate() { if o.is_mesh() && o.mesh.verts.is_empty() { continue; } let (a, b) = scene.world_bounds(i, &w[i]); mn = mn.min(a); mx = mx.max(b); }
    cam.frame(mn, mx);
}

/// Test / demo content for the headless scenarios: a lit room with props, a posable humanoid and a short bone chain.
/// Returns (humanoid root id, first bone id).
pub fn demo_scene(scene: &mut BuildScene, shared: &mut Shared) -> (ObjId, ObjId) {
    use crate::tabs::build::{emesh, ops};
    let mut sel = Sel::default();
    let mut px = vec![0u8; 64 * 64 * 4];
    for y in 0..64 { for x in 0..64 { let c: [u8; 3] = if (x / 8 + y / 8) % 2 == 1 { [122, 111, 93] } else { [156, 144, 122] }; let edge = x == 0 || y == 0 || x == 63 || y == 63; let c = if edge { [61, 54, 43] } else { c }; let i = (y * 64 + x) * 4; px[i..i + 3].copy_from_slice(&c); px[i + 3] = 255; } }
    let t = shared.add_texture("checker", 64, 64, px); let m = Some(scene.new_material("checker", Some(t)));
    let mut fl = emesh::make_box(16.0, 0.5, 16.0); for f in fl.faces.iter_mut() { f.m = m; } let fid = scene.add_mesh_object("Floor", fl); scene.obj_mut(fid).unwrap().pos = [0.0, -0.25, 0.0];
    let at = |x: f32, z: f32| ops::Place { x, y: 0.0, z, rot_y: 0.0, snap: true };
    for (k, x, z) in [("pillar", -4.0, -4.0), ("pillar", 4.0, -4.0), ("pillar", -4.0, 4.0), ("rock", -3.0, 2.0), ("tree", 5.0, 3.0), ("stairs", 3.0, -1.0)] { ops::add_primitive(scene, &mut sel, shared, k, &at(x, z), m); }
    ops::add_entity(scene, &mut sel, "omni", &ops::Place { x: 0.0, y: 0.5, z: 2.5, rot_y: 0.0, snap: false });
    ops::add_entity(scene, &mut sel, "spot", &ops::Place { x: -3.0, y: 1.0, z: -2.0, rot_y: 0.0, snap: false });
    ops::add_camera(scene, &mut sel, Vec3::new(6.0, 0.0, 7.0), Vec3::new(-0.25, 0.55, 0.0));
    let hum = ops::add_humanoid(scene, &mut sel, &ops::Place { x: 0.0, y: 0.0, z: 0.0, rot_y: 0.0, snap: false }, m);
    let b1 = ops::add_bone(scene, &mut sel, Vec3::new(-2.0, 0.0, 0.5), Vec3::new(-2.0, 1.0, 0.5), None);
    let b2 = ops::add_bone(scene, &mut sel, Vec3::new(-2.0, 1.0, 0.5), Vec3::new(-1.6, 1.8, 0.5), Some(b1)); let _ = b2;
    let mut bm = emesh::make_box(0.3, 1.8, 0.3); for f in bm.faces.iter_mut() { f.m = m; } let pole = scene.add_mesh_object("Pole", bm); scene.obj_mut(pole).unwrap().pos = [-2.0, 0.9, 0.5]; scene.set_parent(pole, Some(b1));
    scene.reindex(); scene.touch(); (hum, b1)
}
