//! Viewport: camera navigation, tool input, picking, previews, drawing the rendered image and egui overlays, keyboard shortcuts.
use super::*;
use egui::Align2;
use rayon::prelude::*;

fn axis_of(n: Vec3) -> usize { let a = n.abs(); if a.x >= a.y && a.x >= a.z { 0 } else if a.y >= a.z { 1 } else { 2 } }

impl BuildTab {
    /// The working area: one view or four, with the status bar under them.
    pub(super) fn viewport(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        if self.lv.play.is_some() { self.r.select_slot(0); self.play_frame(ui, scene, cx); return; }
        let ctx = ui.ctx().clone(); let full = ui.available_rect_before_wrap(); ui.advance_cursor_after_rect(full); #[cfg(test)] if !self.quad && crate::dev_env("KILN_SHOT_QUAD").is_ok() { self.toggle_quad(); }
        let bar = Rect::from_min_max(pos2(full.min.x, full.max.y - 24.0), full.max); let area = Rect::from_min_max(full.min, pos2(full.max.x, bar.min.y));
        if !self.quad { self.r.select_slot(0); ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| self.viewport_pane(ui, scene, cx)); }
        else {
            let (cx0, cy0) = (area.center().x, area.center().y); let g = 1.0; let rects = [Rect::from_min_max(area.min, pos2(cx0 - g, cy0 - g)), Rect::from_min_max(pos2(cx0 + g, area.min.y), pos2(area.max.x, cy0 - g)), Rect::from_min_max(pos2(area.min.x, cy0 + g), pos2(cx0 - g, area.max.y)), Rect::from_min_max(pos2(cx0 + g, cy0 + g), area.max)];
            // the pane under the pointer takes input; a drag keeps its pane until the button is released
            let busy = ctx.input(|i| i.pointer.any_down()) || self.gdrag.is_some() || self.modal.is_some() || self.grab;
            if !busy { if let Some(i) = ctx.input(|i| i.pointer.latest_pos()).and_then(|p| rects.iter().position(|r| r.contains(p))) { if i != self.pane { self.panes[self.pane] = self.cam.clone(); self.cam = self.panes[i].clone(); self.pane = i; self.hover = Default::default(); } } }
            let ppp = ctx.pixels_per_point(); let none = HelperGeo::default();
            for i in 0..4 { if i == self.pane { continue; } let r = rects[i]; self.r.select_slot(i); let fp = render::FrameParams { scene, shared: &*cx.shared, cam: &self.panes[i], px: ((r.width() * ppp) as u32, (r.height() * ppp) as u32), view: &self.view, sel: &self.sel, work_y: self.work_y, hover: render::Hover::default(), transient: &none }; let tex = self.r.render(&fp); let p = ui.painter_at(r); if let Some(t) = tex { p.image(t, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); } p.text(r.min + vec2(8.0, 6.0), Align2::LEFT_TOP, self.panes[i].view.label(), egui::FontId::proportional(11.5), crate::theme::BONE3); }
            self.r.select_slot(self.pane); let r = rects[self.pane]; ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| self.viewport_pane(ui, scene, cx));
            let p = ui.painter(); p.text(r.min + vec2(8.0, 6.0), Align2::LEFT_TOP, self.cam.view.label(), egui::FontId::proportional(11.5), crate::theme::BONE); p.line_segment([pos2(cx0, area.min.y), pos2(cx0, area.max.y)], egui::Stroke::new(2.0, crate::theme::INK1)); p.line_segment([pos2(area.min.x, cy0), pos2(area.max.x, cy0)], egui::Stroke::new(2.0, crate::theme::INK1)); p.rect_stroke(r, 0.0, egui::Stroke::new(1.0, crate::theme::LINE), egui::StrokeKind::Inside);
        }
        // the status bar says what the tool does now, and how big the model is
        let p = ui.painter_at(bar); p.rect_filled(bar, 0.0, crate::theme::INK1); p.line_segment([bar.left_top(), bar.right_top()], egui::Stroke::new(1.0, crate::theme::LINE));
        let (step, msg) = self.coach(scene); let g = p.text(bar.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, step, egui::FontId::new(11.5, crate::theme::semibold()), crate::theme::BONE);
        let stats = match self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()) { Some(o) => format!("{}  ·  {} verts  {} faces  {} tris", o.name, o.mesh.verts.len(), o.mesh.faces.len(), o.mesh.tri_count()), None => format!("{} objects  ·  {} tris", scene.objects.len(), self.r.stats.tris) };
        let right = p.text(bar.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, stats, egui::FontId::proportional(11.5), crate::theme::BONE3);
        let right = if self.iso.is_some() { p.text(right.left_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, "Isolated (/ to exit)", egui::FontId::proportional(11.5), crate::theme::EMBER_HI) } else { right };
        // the hint gets the room left between the labels; when it does not fit it ends in "…" and hovering shows all of it
        let room = (right.left() - 12.0 - (g.right() + 10.0)).max(0.0);
        let mut job = egui::text::LayoutJob::simple_singleline(msg.clone(), egui::FontId::proportional(11.5), crate::theme::BONE2);
        job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: false, overflow_character: Some('…') };
        let galley = ui.fonts_mut(|f| f.layout_job(job)); let cut = galley.elided;
        p.galley(egui::pos2(g.right() + 10.0, bar.center().y - galley.size().y / 2.0), galley, crate::theme::BONE2);
        if cut { ui.interact(bar, ui.scope_id().with("coach_bar"), egui::Sense::hover()).on_hover_text(msg); }
    }
    fn viewport_pane(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone(); let ppp = ctx.pixels_per_point();
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        self.vp_rect = rect; let hovered = resp.hovered(); let (w, h) = (rect.width().max(1.0), rect.height().max(1.0));
        let ptr = ctx.input(|i| i.pointer.latest_pos()); let mods = ctx.input(|i| i.modifiers);
        let (pressed, down, released) = ctx.input(|i| (i.pointer.button_pressed(PointerButton::Primary), i.pointer.primary_down(), i.pointer.button_released(PointerButton::Primary)));
        // a right-click while G / R / S is running cancels it, as in Blender
        let cancelled = self.grab && ctx.input(|i| i.pointer.button_pressed(PointerButton::Secondary)); if cancelled { self.cancel_modal(scene); self.no_menu = true; }
        // ---- camera
        if resp.dragged_by(PointerButton::Secondary) && !self.grab { let d = resp.drag_delta(); if self.cam.view == ViewName::Persp { self.cam.orbit(d.x, d.y); } else { self.cam.pan(d.x, d.y, h); }
            if self.cam.view == ViewName::Persp && self.cam.through.is_none() {
                let k = |key| ctx.input(|i| i.key_down(key)); let mut mv = Vec3::ZERO;
                if k(Key::W) { mv.z += 1.0; } if k(Key::S) { mv.z -= 1.0; } if k(Key::D) { mv.x += 1.0; } if k(Key::A) { mv.x -= 1.0; } if k(Key::E) { mv.y += 1.0; } if k(Key::Q) { mv.y -= 1.0; }
                if mv != Vec3::ZERO { self.cam.fly(mv.normalize() * (if mods.shift { 24.0 } else { 8.0 }) * cx.dt.max(0.001)); ctx.request_repaint(); } }
            if self.block.is_some() { self.block = None; } }
        if resp.dragged_by(PointerButton::Middle) { let d = resp.drag_delta();
            if self.kind == Kind::Model && mods.shift { self.cam.pan(d.x, d.y, h); } else if self.kind == Kind::Model && (mods.ctrl || mods.command) { self.cam.zoom(-d.y * 0.5); }
            else if self.kind == Kind::Model { if self.cam.view != ViewName::Persp { self.cam.set_view(ViewName::Persp); } self.cam.orbit(d.x, d.y); } else { self.cam.pan(d.x, d.y, h); } }
        if hovered { let sc = ctx.input(|i| i.smooth_scroll_delta.y); if sc != 0.0 && self.shelf_drag.is_none() { self.cam.zoom(sc); } }
        self.transient = HelperGeo::default(); self.hud.clear();
        // the mesh in edit mode is drawn undeformed (rest pose, matching the edit overlays): pick it the same way
        self.picker.rest = if self.sel.mode != Mode::Object { self.sel.active() } else { None };
        let in_rect = |p: Option<egui::Pos2>| p.filter(|p| rect.contains(*p));
        let aspect = w / h;
        // ---- shelf drag & drop
        if let Some(key) = self.shelf_drag.clone() {
            self.hud = "Drop to place - release over the viewport".into(); if let Some(p) = in_rect(ptr) { self.ghost_preview(scene, &key, self.ray(rect, p)); }
            if ctx.input(|i| i.pointer.any_released()) { if let Some(p) = in_rect(ptr) { self.drop_shelf(scene, cx, &key, self.ray(rect, p)); } self.shelf_drag = None; }
        }
        if self.modal.is_some() && !matches!(self.tool, Tool::Extrude | Tool::Inset | Tool::Bevel | Tool::LoopCut) { self.modal_cancel(scene); }
        // a tool keeps the selection mode it works in, so a mode it cannot use is never current
        self.vp_ppp = ppp; { let allowed = self.tool.modes(); if !allowed.contains(&self.sel.mode) && self.sel.active().is_some_and(|i| scene.obj(i).is_some_and(|o| o.is_mesh())) && self.modal.is_none() { let m = allowed[0]; self.set_mode(scene, m); } }
        if hovered { let icon = if self.modal.is_some() || self.gdrag.is_some() { Some(egui::CursorIcon::Grabbing) } else if matches!(self.tool, Tool::Select | Tool::Pose) { None } else { Some(egui::CursorIcon::Crosshair) }; if let Some(i) = icon { ctx.set_cursor_icon(i); } }
        // mirror-X editing: show the plane
        if self.sel.mode != Mode::Object { if let Some(id) = self.sel.active() { if let Some(o) = scene.obj(id).filter(|o| o.sym_x && o.is_mesh() && !o.mesh.verts.is_empty()) { let (a, b) = BuildScene::local_bounds(o); let w = scene.world_of(id); let c = |y: f32, z: f32| w.transform_point3(Vec3::new(0.0, y, z)); let r = [c(a.y, a.z), c(b.y, a.z), c(b.y, b.z), c(a.y, b.z)]; for k in 0..4 { helpers::line(&mut self.transient.lines_top, r[k], r[(k + 1) % 4], [0.45, 0.75, 1.0, 0.8]); } } } }
        // ---- primary button by tool
        self.vp_shift = ctx.input(|i| i.modifiers.shift);
        if self.mat_drag.is_some() { self.drop_preview(scene, rect, ptr); }
        if self.shelf_drag.is_none() && self.mat_drag.is_none() { match self.tool {
            Tool::Select | Tool::Pose => { let pt = ui.painter_at(rect); if !self.brush_handles(scene, rect, in_rect(ptr), hovered, pressed, down, &pt) { self.select_input(scene, rect, ppp, ptr, hovered, pressed, down, released, mods); } }
            Tool::Opening => self.opening_input(scene, rect, in_rect(ptr), hovered, pressed),
            Tool::Clip => { let enter = ctx.input(|i| i.key_pressed(Key::Enter)); self.clip_input(scene, rect, in_rect(ptr), hovered, pressed, (enter, false, false, false)); }
            Tool::Measure => { let pt = ui.painter_at(rect); self.measure_input(scene, rect, in_rect(ptr), hovered, pressed, &pt); }
            Tool::Poly => { let k = ctx.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Backspace))); self.poly_input(scene, rect, in_rect(ptr), hovered, pressed, k); }
            Tool::Sculpt => self.sculpt_input(scene, cx, rect, in_rect(ptr), hovered, pressed, down, released, mods),
            Tool::Scatter => self.scatter_input(scene, rect, in_rect(ptr), hovered, pressed, down, released, mods),
            Tool::Path => { self.vp_alt = mods.alt; let go = std::mem::take(&mut self.path_go); let k = ctx.input(|i| (i.key_pressed(Key::Enter) || go, i.key_pressed(Key::Escape), i.key_pressed(Key::Backspace))); self.path_input(scene, rect, in_rect(ptr), hovered, pressed, k); }
            Tool::Block | Tool::Room | Tool::Fog => self.block_input(scene, rect, ptr, hovered, pressed, down, released),
            Tool::Bone => self.bone_input(scene, rect, ptr, hovered, pressed, down, released),
            Tool::ModelPaint => self.mpaint_input(scene, cx, rect, ptr, hovered, pressed, down, released, mods),
            Tool::Knife => self.knife_input(scene, rect, in_rect(ptr), hovered, pressed, released, mods),
            Tool::Hole => self.hole_input(scene, rect, in_rect(ptr), hovered, pressed, down),
            Tool::Extrude => self.face_drag_input(scene, rect, in_rect(ptr), hovered, pressed, down, tools::DragKind::Extrude),
            Tool::Inset => self.face_drag_input(scene, rect, in_rect(ptr), hovered, pressed, down, tools::DragKind::Inset),
            Tool::Bevel => self.bevel_input(scene, rect, ppp, in_rect(ptr), hovered, pressed, down),
            Tool::LoopCut => self.loop_input(scene, rect, ppp, in_rect(ptr), hovered, pressed, down),
            Tool::Subdivide => self.subdivide_input(scene, rect, in_rect(ptr), hovered, pressed, mods),
            Tool::Collider => self.collider_input(scene, rect, in_rect(ptr), hovered, pressed),
            Tool::Merge => self.merge_input(scene, rect, ppp, in_rect(ptr), hovered, pressed, released),
            Tool::Separate => self.separate_input(scene, rect, in_rect(ptr), hovered, pressed),
            Tool::Mirror => self.mirror_input(scene, rect, in_rect(ptr), hovered, pressed),
            Tool::Linked => self.linked_input(scene, rect, in_rect(ptr), hovered, pressed, mods),
            Tool::Light => if pressed && hovered { if let Some(p) = in_rect(ptr) { if let Some(pt) = self.point_under(scene, self.ray(rect, p)) { let k = self.light_kind; let pl = self.place(pt, 0.0); ops::add_entity(scene, &mut self.sel, k, &pl); self.commit(scene, "add light"); } } },
            Tool::Camera => if pressed && hovered { if let Some(p) = in_rect(ptr) { if let Some(pt) = self.point_under(scene, self.ray(rect, p)) { let q = Quat::from_mat4(&self.cam.view_matrix().inverse()); let e = q.to_euler(glam::EulerRot::XYZ); ops::add_camera(scene, &mut self.sel, pt, Vec3::new(e.0, e.1, e.2)); self.commit(scene, "add camera"); } } },
            Tool::TexPaint => if pressed && hovered { if let Some(p) = in_rect(ptr) { if let Some(hit) = self.pick_obj(scene, self.ray(rect, p)) { if let Some(fi) = hit.face {
                let mat = self.active_mat; let clip = self.lv.tx_clip; if let Some(o) = scene.obj_mut(hit.id) { if o.is_mesh() { if mods.alt { let f = &o.mesh.faces[fi as usize]; if let Some(m) = f.m { self.active_mat = Some(m); } self.lv.tx_clip = Some((f.m, f.tx)); self.toast("Picked texture and mapping (Ctrl+click stamps both)"); } else {
                    let stamp = (mods.ctrl || mods.command).then_some(clip).flatten(); let m = o.mesh_mut(); let put = |f: &mut emesh::Face| { match stamp { Some((cm, tx)) => { f.m = cm.or(mat); f.tx = emesh::Tx { auto: true, ..tx }; } None => f.m = mat } };
                    if mods.shift { for f in m.faces.iter_mut() { put(f); } } else { put(&mut m.faces[fi as usize]); } scene.touch(); self.commit(scene, "paint texture"); } } } } } } },
            Tool::VPaint => {
                if (pressed && hovered) || (self.painting && down) { if let Some(p) = in_rect(ptr) { if pressed { self.painting = true; } if let Some(hit) = self.pick_obj(scene, self.ray(rect, p)) { if scene.obj(hit.id).is_some_and(|o| o.is_mesh()) {
                    let target = if mods.alt { [1.0; 3] } else { render::lin3(self.paint_color) }; let st = self.paint_strength * if mods.shift { -1.0 } else { 1.0 }; let tgt = if mods.shift { [1.0; 3] } else { target };
                    ops::paint_at(scene, hit.id, hit.point, self.paint_radius, tgt, st.abs() * 0.5); } } } }
                if released && self.painting { self.painting = false; self.commit(scene, "vertex paint"); }
            }
        } }
        // ---- previews
        self.block_preview(scene);
        if self.kind == Kind::Level { self.draw_links(scene); self.draw_walkable(scene); }
        if !self.lv.check.leak.is_empty() { let l = self.lv.check.leak.clone(); for w in l.windows(2) { helpers::line(&mut self.transient.lines_top, w[0], w[1], [1.0, 0.2, 0.15, 1.0]); } }
        if let Some(b) = &self.bone { helpers::line(&mut self.transient.lines_top, b.head, b.tail, [1.0, 0.54, 0.16, 1.0]); self.hud = format!("bone {:.2}", b.head.distance(b.tail)); }
        // ---- render
        let px = ((w * ppp) as u32, (h * ppp) as u32);
        let fp = render::FrameParams { scene, shared: &*cx.shared, cam: &self.cam, px, view: &self.view, sel: &self.sel, work_y: self.work_y, hover: self.hover, transient: &self.transient };
        let tex = self.r.render(&fp); if self.r.animating() { ctx.request_repaint(); } for wn in render::take_warnings() { self.toast(wn); }
        if self.selftest == 1 && self.rendered { self.selftest = 2; ctx.request_repaint(); }
        else if self.selftest == 2 {
            self.selftest = 3; let vis = self.r.box_select_objects(scene, &self.cam, px, [0.0, 0.0, px.0 as f32, px.1 as f32], true); let n = scene.objects.iter().enumerate().filter(|(i, o)| o.is_mesh() && vis[*i]).count();
            let none = self.r.box_select_objects(scene, &self.cam, px, [0.0, 0.0, 3.0, 3.0], true).iter().filter(|b| **b).count(); let vis_only = self.r.box_select_objects(scene, &self.cam, px, [0.0, 0.0, px.0 as f32, px.1 as f32], false).iter().filter(|b| **b).count();
            println!("selftest: object box select by geometry: x-ray {n} meshes, visible-only {vis_only}, tiny corner rect {none}"); assert!(n > 5 && vis_only <= n && vis_only > 0);
            if crate::dev_env("KILN_SELALL").is_ok() { let ids: Vec<ObjId> = scene.objects.iter().filter(|o| o.is_mesh()).map(|o| o.id).collect(); self.sel.set_objs(ids, scene); } ctx.request_repaint();
        } else if self.selftest == 3 { self.selftest = 4; println!("selftest: outline edges for {} selected objects (no 48 cap): {}", self.sel.objs.len(), self.r.outline_edges()); if crate::dev_env("KILN_SELALL").is_ok() { assert!(self.sel.objs.len() > 20 && self.r.outline_edges() > 100); } }
        let painter = ui.painter_at(rect);
        if let Some(t) = tex { painter.image(t, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); self.rendered = true; }
        // ---- gizmo
        if let Some((org, basis)) = self.gizmo_frame(scene) {
            let view = gizmo::GView { cam: &self.cam, size: Vec2::new(w, h), origin: org, basis }; let active = self.gdrag.as_ref().map(|g| g.d.handle);
            gizmo::draw(&painter, rect, self.gizmo_mode, &view, self.gizmo_hover, active);
        }
        if self.tool == Tool::Knife { self.knife_draw(scene, &painter, rect); }
        if let (Some(t), Some(p)) = (self.mat_drag, ptr) { if let Some(img) = (t != u32::MAX).then(|| self.thumb(&ctx, cx.shared, t)).flatten() { ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("mat_drag"))).image(img, Rect::from_center_size(p, vec2(44.0, 44.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(220)); } }
        if self.tool == Tool::Merge { self.merge_draw(scene, &painter, rect, in_rect(ptr)); }
        // ---- marquee + overlays
        if let (Some(s), Some(p)) = (self.box_start, ptr) { if self.gdrag.is_none() && down && s.distance(p) > 5.0 { let r = Rect::from_two_pos(s, p); painter.rect(r, 0.0, Color32::from_rgba_unmultiplied(255, 106, 26, 22), egui::Stroke::new(1.0, Color32::from_rgb(255, 106, 26)), egui::StrokeKind::Inside); } }
        let _ = aspect;
        if !self.hud.is_empty() { painter.text(rect.center_top() + vec2(0.0, 12.0), Align2::CENTER_TOP, &self.hud, egui::FontId::proportional(14.0), Color32::from_rgb(255, 200, 120)); }
        self.axis_widget(ui, rect);
        if !self.grab && !self.no_menu { resp.context_menu(|ui| self.view_menu(ui, scene)); } if ctx.input(|i| i.pointer.any_released()) && !cancelled { self.no_menu = false; }
        // Shift+A: the add menu at the pointer, as in Blender; shapes go to the centre of the world (Blender's 3D cursor)
        if let Some(at) = self.add_menu { let mut add: Option<&'static str> = None; let mut tool: Option<Tool> = None;
            let area = egui::Area::new(egui::Id::unique("build_add")).fixed_pos(at).order(egui::Order::Foreground).show(&ctx, |ui| { egui::Frame::popup(ui.style()).show(ui, |ui| { ui.set_min_width(170.0);
                ui.label(egui::RichText::new("Add").strong()); ui.separator(); ui.label(egui::RichText::new("Mesh").small().color(crate::theme::BONE3));
                for (l, k) in [("Cube", "box"), ("Plane", "plane"), ("Cylinder", "cylinder"), ("Cone", "cone"), ("Sphere", "sphere"), ("Torus", "torus"), ("Pyramid", "pyramid"), ("Dome", "dome"), ("Tube", "tube"), ("Wedge", "wedge"), ("Prism", "prism")] { if ui.button(l).clicked() { add = Some(k); } }
                ui.separator(); for (l, t) in [("Bone", Tool::Bone), ("Light", Tool::Light), ("Camera", Tool::Camera)] { if ui.button(l).clicked() { tool = Some(t); } } }); });
            let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)));
            if let Some(k) = add { let pl = ops::Place { x: 0.0, y: 0.0, z: 0.0, rot_y: 0.0, snap: self.snap }; let mt = self.active_mat; if ops::add_primitive(scene, &mut self.sel, cx.shared, k, &pl, mt).is_some() { self.commit(scene, "add shape"); } self.add_menu = None; }
            else if let Some(t) = tool { self.set_tool(t); self.add_menu = None; } else if outside { self.add_menu = None; } }
        self.ctrl_held = mods.ctrl || mods.command;
        if let Some((t, at)) = &self.toast { if at.elapsed().as_secs_f32() < 3.0 { let r = Rect::from_center_size(rect.center_bottom() - vec2(0.0, 80.0), vec2(8.0 * t.len() as f32 + 24.0, 26.0)); painter.rect_filled(r, 5.0, Color32::from_black_alpha(200)); painter.text(r.center(), Align2::CENTER_CENTER, t, egui::FontId::proportional(13.0), Color32::WHITE); ctx.request_repaint_after(std::time::Duration::from_millis(500)); } else { self.toast = None; } }
    }

    /// Where the knife would land: a corner of the face under the cursor if close on screen, otherwise the nearest point on its edges (local space).
    fn knife_snap(&self, scene: &BuildScene, id: ObjId, hit: &picker::PickHit, rect: Rect, cursor: egui::Pos2, mid: bool) -> Option<Vec3> {
        let o = scene.obj(id)?; let f = o.mesh.faces.get(hit.face? as usize)?; let w = scene.world_of(id); let lp = w.inverse().transform_point3(hit.point); let size = Vec2::new(rect.width(), rect.height()); let cur = Vec2::new(cursor.x - rect.min.x, cursor.y - rect.min.y);
        let near = f.v.iter().map(|v| emesh::v3(o.mesh.verts[*v as usize])).map(|p| (self.cam.project(w.transform_point3(p), size).0.distance(cur), p)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        if near.0 < 12.0 { return Some(near.1); }
        let l = f.v.len(); (0..l).map(|i| { let (a, b) = (emesh::v3(o.mesh.verts[f.v[i] as usize]), emesh::v3(o.mesh.verts[f.v[(i + 1) % l] as usize])); let e = b - a; let t = if mid { 0.5 } else { ((lp - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0) }; let d = (a + e * ((lp - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0)).distance(lp); (d, a + e * t) }).min_by(|x, y| x.0.total_cmp(&y.0)).map(|x| x.1)
    }
    fn grab_ready(&self, scene: &BuildScene) -> bool { match self.sel.mode { Mode::Object => !self.sel.objs.is_empty(), _ => self.sel.active().and_then(|i| scene.obj(i)).is_some_and(|o| !self.sel.sel_verts(&o.mesh).is_empty()) } }
    /// Move the selection in the camera plane: dragging it, or G.
    fn begin_free_move(&mut self, scene: &BuildScene, rect: Rect, p: egui::Pos2) {
        let Some((org, _)) = self.gizmo_frame(scene) else { return }; let size = Vec2::new(rect.width(), rect.height()); let f = self.cam.forward(); let r = f.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X); let u = r.cross(f);
        let keep = self.gizmo_mode; self.gizmo_mode = GizmoMode::Translate; let cam = self.cam.clone(); let v = gizmo::GView { cam: &cam, size, origin: org, basis: [r, u, f] }; let ray = self.ray(rect, p); self.begin_gizmo(scene, gizmo::Handle::Plane(2), &v, ray, Vec2::new(p.x - rect.min.x, p.y - rect.min.y)); self.gizmo_mode = keep; if let Some(g) = &mut self.gdrag { g.free = true; }
    }
    /// Just outside the silhouette the ray hits nothing: still take the visible edge within reach on screen.
    fn knife_near_edge(&self, scene: &BuildScene, id: ObjId, rect: Rect, p: egui::Pos2, mid: bool) -> Option<Vec3> {
        let o = scene.obj(id)?; let w = scene.world_of(id); let eye = w.inverse().transform_point3(self.cam.eye()); let size = Vec2::new(rect.width(), rect.height()); let cur = Vec2::new(p.x - rect.min.x, p.y - rect.min.y); let mut best: Option<(f32, Vec3)> = None;
        for f in &o.mesh.faces { if (o.mesh.face_center(f) - eye).dot(o.mesh.face_normal(f)) >= 0.0 { continue; } let l = f.v.len();
            for i in 0..l { let (a, b) = (emesh::v3(o.mesh.verts[f.v[i] as usize]), emesh::v3(o.mesh.verts[f.v[(i + 1) % l] as usize])); let (sa, sb) = (self.cam.project(w.transform_point3(a), size).0, self.cam.project(w.transform_point3(b), size).0); let e = sb - sa; let t = ((cur - sa).dot(e) / e.length_squared().max(1e-6)).clamp(0.0, 1.0); let d = (sa + e * t).distance(cur); if d < 14.0 && best.is_none_or(|x| d < x.0) { best = Some((d, a.lerp(b, if mid { 0.5 } else { t }))); } } }
        best.map(|x| x.1)
    }
    fn knife_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<egui::Pos2>, hovered: bool, pressed: bool, released: bool, mods: egui::Modifiers) {
        self.knife_hover = None; let Some(p) = ptr else { return }; let ray = self.ray(rect, p);
        let active = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh()));
        let Some(id) = active else { if pressed && hovered { if let Some(h) = self.pick_obj(scene, ray) { if scene.obj(h.id).is_some_and(|o| o.is_mesh()) { self.sel.set_objs(vec![h.id], scene); self.set_mode(scene, Mode::Edge); } } } return };
        if self.sel.mode == Mode::Object { self.set_mode(scene, Mode::Edge); }
        if let Some(h) = self.picker.pick_object(scene, id, ray.0, ray.1) { self.knife_hover = self.knife_snap(scene, id, &h, rect, p, mods.shift); }
        if self.knife_hover.is_none() { self.knife_hover = self.knife_near_edge(scene, id, rect, p, mods.shift); }
        if pressed && hovered { if let Some(h) = self.knife_hover { if self.knife.last().is_none_or(|l| l.distance(h) > 1e-5) { self.knife.push(h); } } }
        // press on one edge, release on another: a single straight cut
        if pressed && hovered { self.knife_press = Some(p); }
        if released { if let Some(s) = self.knife_press.take() { if s.distance(p) > 8.0 && self.knife.len() == 1 { if let Some(h) = self.knife_hover { if self.knife[0].distance(h) > 1e-5 { self.knife.push(h); self.knife_finish(scene); return; } } } } }
        if !self.knife.is_empty() { self.hud = format!("Knife: {} points. Enter cuts, Esc cancels", self.knife.len()); }
    }
    /// While a texture is dragged over the view: outline what it would land on.
    fn drop_preview(&mut self, scene: &BuildScene, rect: Rect, ptr: Option<egui::Pos2>) {
        let Some(p) = ptr.filter(|p| rect.contains(*p)) else { return }; let Some(h) = self.pick_obj(scene, self.ray(rect, p)) else { return }; let Some(o) = scene.obj(h.id).filter(|o| o.is_mesh()) else { return };
        let w = scene.world_of(h.id); let shift = self.vp_shift; let c = [1.0, 0.62, 0.2, 1.0]; let mut wire = |f: &emesh::Face| { let l = f.v.len(); for i in 0..l { let (a, b) = (emesh::v3(o.mesh.verts[f.v[i] as usize]), emesh::v3(o.mesh.verts[f.v[(i + 1) % l] as usize])); helpers::line(&mut self.transient.lines_top, w.transform_point3(a), w.transform_point3(b), c); } };
        if shift { if let Some(f) = h.face.and_then(|f| o.mesh.faces.get(f as usize)) { wire(f); } } else { for f in &o.mesh.faces { wire(f); } }
        self.hud = if shift { format!("Drop on this face of {}", o.name) } else { format!("Drop on {} (Shift: one face)", o.name) };
    }
    fn knife_finish(&mut self, scene: &mut BuildScene) {
        let pts = std::mem::take(&mut self.knife); if pts.len() < 2 { self.toast("Knife: click at least two points"); return; }
        let Some(id) = self.sel.active() else { return }; if scene.obj(id).is_none() { return; } let eye = scene.world_of(id).inverse().transform_point3(self.cam.eye());
        self.run(scene, |s, sel| ops::knife(s, sel, &pts, eye));
    }
    fn knife_draw(&self, scene: &BuildScene, painter: &egui::Painter, rect: Rect) {
        let Some(id) = self.sel.active() else { return }; if scene.obj(id).is_none() { return; } let w = scene.world_of(id); let size = Vec2::new(rect.width(), rect.height());
        let sc = |p: Vec3| { let s = self.cam.project(w.transform_point3(p), size).0; pos2(rect.min.x + s.x, rect.min.y + s.y) }; let col = Color32::from_rgb(255, 200, 90); let mut prev: Option<egui::Pos2> = None;
        for p in self.knife.iter().chain(self.knife_hover.iter()) { let q = sc(*p); if let Some(a) = prev { painter.line_segment([a, q], egui::Stroke::new(1.5, col)); } painter.circle_filled(q, 3.5, col); prev = Some(q); }
    }

    /// Corner widget: where the axes point, click one to look along it.
    fn axis_widget(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let c = rect.right_top() + vec2(-40.0, 40.0); let v = self.cam.view_matrix(); let mut items: Vec<(f32, egui::Vec2, &str, ViewName, Color32, bool)> = vec![];
        for (a, name, pos, neg, col) in [(Vec3::X, "X", ViewName::Right, ViewName::Left, gizmo::axis_color(0)), (Vec3::Y, "Y", ViewName::Top, ViewName::Bottom, gizmo::axis_color(1)), (Vec3::Z, "Z", ViewName::Front, ViewName::Back, gizmo::axis_color(2))] { let d = v.transform_vector3(a); items.push((d.z, vec2(d.x, -d.y) * 26.0, name, pos, col, true)); items.push((-d.z, vec2(-d.x, d.y) * 26.0, "", neg, col, false)); }
        items.sort_by(|a, b| a.0.total_cmp(&b.0)); let p = ui.painter_at(rect); let mut pick = None; let bg = Rect::from_center_size(c, vec2(72.0, 72.0));
        let any = ui.rect_contains_pointer(bg); if any { p.circle_filled(c, 36.0, Color32::from_black_alpha(90)); }
        for (i, (_, off, name, view, col, front)) in items.iter().enumerate() { let at = c + *off; if *front { p.line_segment([c, at], egui::Stroke::new(1.5, *col)); } let r = ui.interact(Rect::from_center_size(at, vec2(16.0, 16.0)), ui.scope_id().with(("axis", i)), egui::Sense::click()); let hot = r.hovered(); p.circle_filled(at, if *front { 7.5 } else { 5.0 }, if *front || hot { *col } else { col.gamma_multiply(0.45) }); if hot { p.circle_stroke(at, 8.5, egui::Stroke::new(1.0, Color32::WHITE)); } if !name.is_empty() { p.text(at, Align2::CENTER_CENTER, *name, egui::FontId::proportional(10.0), Color32::BLACK); } if r.on_hover_text(view.label()).clicked() { pick = Some(*view); } }
        if let Some(v) = pick { self.cam.set_view(v); }
    }
    /// Right-click on the view: what can be done here.
    fn view_menu(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.set_min_width(190.0); let edit = self.sel.mode != Mode::Object; let n = if edit { self.sel.sub_count() } else { self.sel.objs.len() }; let row = |ui: &mut egui::Ui, on: bool, l: &str, k: &str| ui.add_enabled(on, egui::Button::new(l).shortcut_text(k)).clicked();
        if edit {
            if row(ui, n > 0, "Move", "G") { self.grab_req = true; ui.close(); } if row(ui, n > 0, "Fill", "") { let m = self.active_mat; self.run(scene, |s, sel| ops::fill_selection(s, sel, m)); ui.close(); } if row(ui, n > 0, "Dissolve", "") { self.run(scene, |s, sel| ops::dissolve_selection(s, sel)); ui.close(); } if row(ui, n > 0, "Delete", "X") { self.run(scene, |s, sel| ops::delete_selection(s, sel)); ui.close(); }
            ui.separator(); if row(ui, n > 0, "Select linked", "L") { ops::select_linked(scene, &mut self.sel); ui.close(); } if row(ui, n > 0, "Grow selection", "=") { ops::grow(scene, &mut self.sel); ui.close(); } if row(ui, true, "Invert selection", "Ctrl+I") { ops::invert(scene, &mut self.sel); ui.close(); }
            ui.separator(); if row(ui, true, "Back to object mode", "Tab") { self.set_tool(Tool::Select); self.set_mode(scene, Mode::Object); ui.close(); }
        } else {
            if row(ui, n > 0, "Move", "G") { self.grab_req = true; ui.close(); } if row(ui, n > 0, "Duplicate and move", "Shift+D") { self.run(scene, |s, sel| ops::duplicate(s, sel)); self.grab_req = true; ui.close(); } if row(ui, n > 0, "Rename", "F2") { self.begin_rename(scene); ui.close(); } if row(ui, n > 0, "Delete", "X") { self.run(scene, |s, sel| ops::delete_selection(s, sel)); ui.close(); }
            ui.separator(); if row(ui, n > 0, "Edit mesh", "Tab") { self.set_mode(scene, Mode::Face); ui.close(); } if row(ui, n > 0, "Hide", "H") { for id in self.sel.objs.clone() { if let Some(o) = scene.obj_mut(id) { o.visible = false; } } scene.touch(); self.commit(scene, "hide"); ui.close(); } if row(ui, n > 0 || self.iso.is_some(), if self.iso.is_some() { "Exit isolate" } else { "Isolate" }, "/") { self.toggle_isolate(scene); ui.close(); }
        }
        ui.separator(); if row(ui, true, "Frame", "F") { self.focus(scene); ui.close(); } if row(ui, true, if self.quad { "One view" } else { "Four views" }, "Alt+Q") { self.toggle_quad(); ui.close(); }
    }
    pub(super) fn toggle_quad(&mut self) {
        self.quad = !self.quad;
        if self.quad { let mk = |v: ViewName, c: &Cam| { let mut k = c.clone(); k.set_view(v); k }; let cam = self.cam.clone(); self.panes = [mk(ViewName::Top, &cam), mk(ViewName::Front, &cam), mk(ViewName::Right, &cam), { let mut k = cam.clone(); if k.view != ViewName::Persp { k.set_view(ViewName::Persp); } k }]; self.pane = 3; self.cam = self.panes[3].clone(); }
    }
    pub(super) fn toggle_isolate(&mut self, scene: &mut BuildScene) {
        match self.iso.take() { Some(saved) => { for (id, v) in saved { if let Some(o) = scene.obj_mut(id) { o.visible = v; } } }
            None => { if self.sel.objs.is_empty() { return; } self.iso = Some(scene.objects.iter().map(|o| (o.id, o.visible)).collect()); let keep = self.sel.objs.clone(); for o in scene.objects.iter_mut() { if o.is_mesh() && !keep.contains(&o.id) { o.visible = false; } } } }
        scene.touch(); self.key = (scene.sgen, scene.xgen);
    }
    pub(super) fn begin_rename(&mut self, scene: &BuildScene) { if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)) { self.rename = Some(o.name.clone()); } }
    pub(super) fn rename_popup_pub(&mut self, ctx: &egui::Context, scene: &mut BuildScene) {
        let Some(mut n) = self.rename.take() else { return }; let at = self.vp_rect.center_top() + vec2(-120.0, 40.0); let (mut done, mut cancel) = (false, false);
        egui::Area::new(egui::Id::unique("rename")).fixed_pos(at).order(egui::Order::Foreground).show(ctx, |ui| { egui::Frame::popup(ui.style()).show(ui, |ui| { ui.label("Rename"); let r = ui.add(egui::TextEdit::singleline(&mut n).desired_width(220.0)); r.request_focus(); done = ui.input(|i| i.key_pressed(Key::Enter)); cancel = ui.input(|i| i.key_pressed(Key::Escape)); }); });
        if done { if let Some(id) = self.sel.active() { let u = scene.unique_name(&n, Some(id)); if let Some(o) = scene.obj_mut(id) { o.name = u; } scene.reindex(); scene.touch(); self.commit(scene, "rename"); } } else if !cancel { self.rename = Some(n); }
    }
    pub(super) fn history_window(&mut self, ctx: &egui::Context, scene: &mut BuildScene) {
        if !self.history { return; } let mut open = true; let mut go = None;
        egui::Window::new("History").open(&mut open).default_size(vec2(240.0, 320.0)).default_pos(self.vp_rect.right_top() + vec2(-260.0, 40.0)).show(ctx, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| { for (i, s) in self.undo.iter().enumerate() { if ui.selectable_label(i == self.undo_idx, &s.label).on_hover_text("Go back to this point").clicked() { go = Some(i); } } }); });
        self.history = open; if let Some(i) = go { self.undo_idx = i; self.restore(scene, i); }
    }
    /// Commands for Ctrl+K.
    pub(super) fn run_named(&mut self, id: &str, scene: &mut BuildScene) {
        if let Some(t) = id.strip_prefix("tool:") { if let Some(t) = TOOLS.iter().find(|x| x.name() == t).copied() { self.set_tool(t); } return; }
        match id { "quad" => self.toggle_quad(), "frame" => self.focus(scene), "history" => self.history = !self.history, "uv" => self.uv.open = !self.uv.open, "isolate" => self.toggle_isolate(scene), "undo" => self.do_undo(scene), "redo" => self.do_redo(scene), "rename" => self.begin_rename(scene), "wire" => self.view.wire = !self.view.wire, "snap" => self.snap = !self.snap,
            "recalc" => self.run(scene, |s, sel| ops::recalc_selection(s, sel)), "fill" => { let m = self.active_mat; self.run(scene, |s, sel| ops::fill_selection(s, sel, m)); } "bridge" => self.run(scene, |s, sel| ops::bridge_selection(s, sel)), "dissolve" => self.run(scene, |s, sel| ops::dissolve_selection(s, sel)), _ => {} }
    }
    fn coach(&self, scene: &BuildScene) -> (String, String) {
        let m = self.sel.mode; let n = self.sel.sub_count(); let o = self.sel.active().and_then(|i| scene.obj(i));
        match self.tool {
            Tool::Clip => ("Clip".into(), "Select brushes, then click 2 points in a flat view (or 3 on surfaces). Tab: which side stays. Enter cuts, Backspace removes a point.".into()),
            Tool::Measure => ("Measure".into(), "Click two points: the distance and its x / y / z parts show in the view.".into()),
            Tool::Poly => ("Poly shape".into(), "Click the outline on the floor (any shape), Enter or a click on the first point raises it to the height above.".into()),
            Tool::Sculpt => ("Terrain".into(), "Make a terrain above, then drag over it: Raise, Lower, Smooth, Flatten or Paint. Shift lowers, [ ] brush size.".into()),
            Tool::Scatter => ("Scatter".into(), "Pick what to scatter above (the selected object), then drag over surfaces. Shift erases.".into()),
            Tool::Path => ("Corridor / wall / stairs".into(), "Click points on the floor; Enter or a click on the last point builds it. Backspace removes a point, Alt bends freely.".into()),
            Tool::Opening => ("Door / window".into(), "Pick door, window or opening above, then click a wall. It cuts through and adds the door or glass.".into()),
            Tool::Hole => ("HOLE".into(), "Pick a shape above. Drag on a surface to size the hole, or click to reuse the last size. Enter cuts.".into()),
            Tool::Extrude => ("EXTRUDE".into(), "Press a face and drag to pull it out or push it in. Shift-select several faces first to move them together.".into()),
            Tool::Inset => ("Inset".into(), "Press a face and drag to make a smaller face inside it. Esc cancels.".into()),
            Tool::Bevel => ("Bevel".into(), "Press an edge and drag to round it off. Esc cancels.".into()),
            Tool::LoopCut => ("Loop cut".into(), "Hover an edge to preview the ring. Press and drag to slide it, release to cut.".into()),
            Tool::Subdivide => ("Subdivide".into(), "Click a face to split it. Shift-click for the whole mesh. Smooth rounds the whole mesh.".into()),
            Tool::Collider => ("Collider".into(), "Pick a type above, then click meshes to apply it. Green wire shows what collides.".into()),
            Tool::Fog => ("Fog wall".into(), "Drag the footprint, move up and click for the height. Its settings are in the Object tab on the right.".into()),
            Tool::Merge => ("Merge".into(), "Drag a vertex onto another, or click one then the other. Selected vertices go together. Esc cancels.".into()),
            Tool::Separate => ("Separate".into(), "Click a connected part to make it its own object. Clicking a selected face splits off the selection.".into()),
            Tool::Mirror => ("Mirror".into(), "Pick an axis above, then click a mesh. Symmetrize keeps the side you click and copies it across.".into()),
            Tool::Linked => ("Select linked".into(), "Click a part to select everything connected to it. Shift adds to the selection.".into()),
            Tool::Knife => ("Knife".into(), "Drag from one edge to another to cut, or click several points and press Enter. Shift = edge middle.".into()),
            Tool::Block => ("Block".into(), "Drag the footprint on the grid, then move up and click for height. Esc cancels.".into()),
            Tool::Room => ("Room".into(), "Drag to draw a hollow room (walls face inward), then click for the ceiling height.".into()),
            Tool::Bone => ("Bone".into(), "Drag to draw a bone. Press on the selected bone's tail to chain. Ctrl+P parents meshes to it.".into()),
            Tool::Pose => ("Pose".into(), "Click a bone and rotate it (W move, E rotate). I keys the selection.".into()),
            Tool::Light => (format!("Light: {}", self.light_kind), "Click a surface to drop a light. Shift+L cycles omni / spot / sun.".into()),
            Tool::Camera => ("Camera".into(), "Click to place a camera facing where the view looks. Use 'Look through' in the inspector.".into()),
            Tool::TexPaint => ("Texture brush".into(), "Pick a texture in the Textures shelf below, click faces to paint. Shift = whole object, Alt = pick.".into()),
            Tool::ModelPaint => ("Paint ON MODEL".into(), "Drag on the model to paint into its texture (GPU). Alt = pick color, [ ] brush size, Ctrl+Z undo. Needs 'Unwrap + create texture' (Material tab).".into()),
            Tool::VPaint => ("Vertex color".into(), "Drag over a mesh to paint. Shift lightens, Alt resets. Color in Material > Vertex color.".into()),
            Tool::Select => if o.is_some_and(|o| o.cutter) { ("Hole shape".into(), "Move (W), rotate (E) and scale (R) it into the mesh. Enter cuts the hole.".into()) } else if m == Mode::Object && self.sel.objs.is_empty() { ("Start".into(), if scene.objects.len() > 1 { "Click an object, or drag a shape in from the Shapes shelf below. B draws a block.".into() } else { "Press B and drag on the grid, or drag a shape in from the Shapes shelf below.".into() }) }
                else if m == Mode::Object && o.is_some_and(|o| !o.is_mesh()) && self.sel.objs.len() == 1 { (o.map(|o| o.name.clone()).unwrap_or_default(), "Drag the arrows to move (W), rotate (E). Click it again to select what's behind it.".into()) }
                else if m == Mode::Object { (o.map(|o| o.name.clone()).unwrap_or_default(), "Drag the arrows to move (W), rotate (E), scale (R). Tab edits faces and vertices.".into()) }
                else if o.is_some_and(|o| o.valid_skin().is_some()) { (format!("{} mode: skinned mesh", m.label()), "Shown in rest pose while editing (skinning resumes in object mode). Weights follow the edit.".into()) }
                else if n == 0 { (format!("{} mode", m.label()), "Click to select, drag an element to move it, drag empty space for a box. Shift adds. Alt+click selects a loop.".into()) }
                else { (format!("{} {}", n, m.label()), "Drag the selection or the arrows to move. G moves with the mouse (X, Y, Z lock an axis). Alt+click selects a loop.".into()) },
        }
    }

    fn drop_shelf(&mut self, scene: &mut BuildScene, cx: &mut TabCtx, key: &str, ray: (Vec3, Vec3)) {
        let (o, d) = ray; let g = scene.grid;
        let (pt, y) = match self.pick_obj(scene, ray) { Some(h) => (h.point, if h.normal.y > 0.5 { h.point.y } else { ops::snap(h.point.y, g, self.snap) }), None => { if d.y.abs() < 1e-6 { return; } let t = (self.work_y - o.y) / d.y; if t <= 0.0 { return; } (o + d * t, self.work_y) } };
        let pl = ops::Place { x: pt.x, y, z: pt.z, rot_y: 0.0, snap: self.snap };
        self.tool = Tool::Select;
        self.lv.drop_normal = self.pick_obj(scene, ray).map(|h| h.normal);
        if self.kind == Kind::Level && self.level_drop(scene, cx, key, &pl) {}
        else if let Some(e) = key.strip_prefix("ent:") { ops::add_entity(scene, &mut self.sel, e, &pl); self.commit(scene, "add entity"); }
        else { let m = self.active_mat; if ops::add_primitive(scene, &mut self.sel, cx.shared, key, &pl, m).is_some() { self.commit(scene, "add shape"); } }
    }

    // ------------------------------------------------------------ select / gizmo input
    fn select_input(&mut self, scene: &mut BuildScene, rect: Rect, ppp: f32, ptr: Option<egui::Pos2>, hovered: bool, pressed: bool, down: bool, released: bool, mods: egui::Modifiers) {
        let (w, h) = (rect.width(), rect.height()); let size = Vec2::new(w, h);
        let frame = self.gizmo_frame(scene);
        let local = |p: egui::Pos2| Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
        // gizmo hover
        self.gizmo_hover = None;
        if let (Some((org, basis)), Some(p), true) = (&frame, ptr, hovered && self.gdrag.is_none()) { let v = gizmo::GView { cam: &self.cam, size, origin: *org, basis: *basis }; self.gizmo_hover = gizmo::hit_test(self.gizmo_mode, &v, local(p)); }
        // G: the selection follows the mouse until a click
        if self.grab_req { self.grab_req = false; if let Some(p) = ptr { self.begin_modal(scene, rect, p); } }
        if self.grab {
            // X / Y / Z (Shift: the plane across that axis) lock the move, turn or scale; pressing it again lets go
            if let Some((k, plane)) = self.modal_axis.take() { let lock = if self.modal_lock == Some((k, plane)) { None } else { Some((k, plane)) }; self.modal_lock = lock;
                let ray = ptr.map(|p| self.ray(rect, p)); let kind = self.modal_kind; let cam = self.cam.clone();
                if let (Some(g), Some(p), Some(ray)) = (&mut self.gdrag, ptr, ray) { let o = g.d.origin; let fwd = cam.forward(); let r = fwd.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X); let u = r.cross(fwd);
                    let (basis, mode, hd) = match (lock, kind) { (Some((k, false)), GizmoMode::Translate) => ([Vec3::X, Vec3::Y, Vec3::Z], GizmoMode::Translate, gizmo::Handle::Axis(k)), (Some((k, true)), GizmoMode::Translate) => ([Vec3::X, Vec3::Y, Vec3::Z], GizmoMode::Translate, gizmo::Handle::Plane(k)),
                        (Some((k, _)), GizmoMode::Rotate) => ([Vec3::X, Vec3::Y, Vec3::Z], GizmoMode::Rotate, gizmo::Handle::Ring(k)), (Some((k, _)), GizmoMode::Scale) => ([Vec3::X, Vec3::Y, Vec3::Z], GizmoMode::Scale, gizmo::Handle::Axis(k)),
                        (None, GizmoMode::Translate) => ([r, u, fwd], GizmoMode::Translate, gizmo::Handle::Plane(2)), (None, GizmoMode::Rotate) => ([r, u, fwd], GizmoMode::Rotate, gizmo::Handle::Ring(2)), (None, GizmoMode::Scale) => ([Vec3::X, Vec3::Y, Vec3::Z], GizmoMode::Scale, gizmo::Handle::Uniform) };
                    let v = gizmo::GView { cam: &cam, size, origin: o, basis }; g.d = gizmo::begin(mode, hd, &v, ray, local(p)); g.free = lock.is_none() && kind == GizmoMode::Translate; } }
            let typed = (!self.modal_num.is_empty()).then(|| self.modal_num.parse::<f32>().unwrap_or(0.0));
            match (typed, self.modal_kind, self.modal_lock) {
                // a typed value: exact, along the locked axis (X when nothing is locked)
                (Some(v), GizmoMode::Translate, lk) => { let k = lk.map_or(0, |l| l.0); let mut t = Vec3::ZERO; t[k] = v; self.apply_delta(scene, gizmo::Delta::Translate(t)); }
                (Some(v), GizmoMode::Rotate, lk) => { let axis = lk.map_or(-self.cam.forward(), |l| [Vec3::X, Vec3::Y, Vec3::Z][l.0]); self.apply_delta(scene, gizmo::Delta::Rotate { axis, angle: v.to_radians() }); }
                (Some(v), GizmoMode::Scale, lk) => { let s = match lk { Some((k, _)) => { let mut s = Vec3::ONE; s[k] = v; s } None => Vec3::splat(v) }; self.apply_delta(scene, gizmo::Delta::Scale(s)); }
                // scaling with nothing locked follows the pointer's distance from the pivot, as in Blender
                (None, GizmoMode::Scale, None) => if let Some(p) = ptr { if let Some(g) = &self.gdrag { let c = self.cam.project(g.d.origin, size).0; let (d0, d1) = ((self.modal_m0 - c).length().max(4.0), (local(p) - c).length()); let f = d1 / d0; let f = if self.snap != self.ctrl_held { ((f / 0.1).round() * 0.1).max(0.1) } else { f }; self.apply_delta(scene, gizmo::Delta::Scale(Vec3::splat(f))); } },
                (None, _, _) => if let Some(p) = ptr { let ray = self.ray(rect, p); self.update_gizmo(scene, ray, local(p)); },
            }
            let what = match self.modal_kind { GizmoMode::Translate => "Move", GizmoMode::Rotate => "Rotate", GizmoMode::Scale => "Scale" };
            let lock = match self.modal_lock { Some((k, false)) => format!(" along {}", ["X", "Y", "Z"][k]), Some((k, true)) => format!(" across {}", ["X", "Y", "Z"][k]), None => String::new() };
            self.hud = format!("{what}{lock}{}   ·   click or Enter confirms, Esc or right-click cancels, X Y Z lock, type a value", if self.modal_num.is_empty() { String::new() } else { format!(": {}", self.modal_num) });
            if pressed || std::mem::take(&mut self.modal_confirm) { self.grab = false; self.modal_num.clear(); self.modal_lock = None; if let Some(g) = self.gdrag.take() { if matches!(g.kind, DragKind::Verts { .. }) { scene.touch(); } self.commit(scene, &what.to_lowercase()); } } return; }
        // pressing on an element and dragging moves it; pressing on empty space draws a box
        if let (Some(s), Some(p), true) = (self.tweak, ptr, down) { if s.distance(p) > 5.0 { self.tweak = None; let mut on = self.element_selected(scene, rect, ppp, s); if !on { self.click_select(scene, rect, ppp, s, egui::Modifiers::NONE); on = self.grab_ready(scene); } if on { self.begin_free_move(scene, rect, s); } } }
        if pressed && hovered { if let Some(p) = ptr {
            if std::mem::take(&mut self.box_next) { self.box_start = Some(p); }
            else if let (Some((org, basis)), Some(hd)) = (&frame, self.gizmo_hover) { let cam = self.cam.clone(); let v = gizmo::GView { cam: &cam, size, origin: *org, basis: *basis }; let ray = self.ray(rect, p); self.begin_gizmo(scene, hd, &v, ray, local(p)); }
            else if self.tool == Tool::Select && !mods.shift && !mods.ctrl && !mods.alt && self.element_under(scene, rect, ppp, p) { self.tweak = Some(p); }
            else { self.box_start = Some(p); }
        } }
        if down { if let (Some(p), true) = (ptr, self.gdrag.is_some()) { let ray = self.ray(rect, p); self.update_gizmo(scene, ray, local(p)); } }
        if released {
            if let Some(g) = self.gdrag.take() { if g.moved { if matches!(g.kind, DragKind::Verts { .. }) { scene.touch(); } self.commit(scene, "transform"); } }
            else if let (Some(s), Some(_)) = (self.tweak.take(), ptr) { self.click_select(scene, rect, ppp, s, mods); }
            else if let (Some(s), Some(p)) = (self.box_start.take(), ptr) { if s.distance(p) > 5.0 { self.box_select(scene, rect, ppp, s, p, mods); } else { self.click_select(scene, rect, ppp, p, mods); } }
            self.box_start = None;
        }
        // hover highlight for sub-elements (GPU ID pass for verts/edges, BVH ray for faces)
        let want = self.tool == Tool::Select && self.sel.mode != Mode::Object && !down && self.gizmo_hover.is_none();
        match (want, ptr.filter(|p| rect.contains(*p) && hovered)) {
            (true, Some(p)) => { let key = (p.x, p.y); if self.last_hover_pos != Some(key) { self.last_hover_pos = Some(key); self.update_hover(scene, rect, ppp, p); } }
            _ => { if self.hover.vert.is_some() || self.hover.edge.is_some() || self.hover.face.is_some() { self.hover = Default::default(); } self.last_hover_pos = None; }
        }
    }
    fn element_under(&mut self, scene: &BuildScene, rect: Rect, ppp: f32, p: egui::Pos2) -> bool {
        let ray = self.ray(rect, p); if self.sel.mode == Mode::Object { return self.pick_obj(scene, ray).is_some(); } let Some(id) = self.sel.active() else { return false }; let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32); let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        match self.sel.mode { Mode::Vertex => self.pick_vert(scene, id, px, cur, 12.0 * ppp).is_some(), Mode::Edge => self.pick_edge(scene, id, px, cur, 9.0 * ppp).is_some(), _ => self.picker.pick_object(scene, id, ray.0, ray.1).and_then(|h| h.face).is_some() }
    }
    fn element_selected(&mut self, scene: &BuildScene, rect: Rect, ppp: f32, p: egui::Pos2) -> bool {
        let ray = self.ray(rect, p); if self.sel.mode == Mode::Object { return self.pick_obj(scene, ray).is_some_and(|h| self.sel.objs.contains(&h.id)); } let Some(id) = self.sel.active() else { return false }; let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32); let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        match self.sel.mode { Mode::Vertex => self.pick_vert(scene, id, px, cur, 12.0 * ppp).is_some_and(|v| self.sel.verts.contains(&v)), Mode::Edge => { let e = self.pick_edge(scene, id, px, cur, 9.0 * ppp); e.is_some_and(|e| self.sel.edges.contains(&emesh::edge_key(e.0, e.1))) } _ => self.picker.pick_object(scene, id, ray.0, ray.1).and_then(|h| h.face).is_some_and(|f| self.sel.faces.contains(&(f as usize))) }
    }
    /// Nearest visible vertex of `id` to `cur` (pixels of a `px` view) within `rad`; with x-ray a hidden one when none is visible.
    /// CPU: projects the vertices and checks the few candidates against the mesh BVH (the old GPU id pass waited on the GPU every hover).
    pub(super) fn pick_vert(&mut self, scene: &BuildScene, id: ObjId, px: (u32, u32), cur: Vec2, rad: f32) -> Option<u32> {
        let o = scene.obj(id).filter(|o| o.is_mesh() && !o.mesh.faces.is_empty())?;
        if o.mesh.verts.len() > 400_000 { return self.r.pick_element(scene, id, render::PickKind::Vert, &self.cam, px, cur, rad, self.view.xray); }
        let w = scene.world_of(id); let size = Vec2::new(px.0 as f32, px.1 as f32); let cam = &self.cam;
        let mut c: Vec<(f32, u32, Vec3)> = o.mesh.verts.par_iter().enumerate().filter_map(|(i, p)| { let q = w.transform_point3(emesh::v3(*p)); let (s, _, ok) = cam.project(q, size); let d = (s - cur).length(); (ok && d <= rad).then_some((d, i as u32, q)) }).collect();
        c.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, i, q) in c.iter().take(24) { if self.visible_point(scene, id, q, size) { return Some(i); } }
        if self.view.xray { c.first().map(|x| x.1) } else { None }
    }
    /// Nearest visible edge (sorted vertex pair) of `id`, as `pick_vert`.
    pub(super) fn pick_edge(&mut self, scene: &BuildScene, id: ObjId, px: (u32, u32), cur: Vec2, rad: f32) -> Option<(u32, u32)> {
        let o = scene.obj(id).filter(|o| o.is_mesh() && !o.mesh.faces.is_empty())?;
        if o.mesh.verts.len() > 400_000 { return self.r.pick_element(scene, id, render::PickKind::Edge, &self.cam, px, cur, rad, self.view.xray).and_then(|i| self.r.edge_of(id, i)); }
        let edges = match &self.edge_cache { Some((i, r, e)) if *i == id && *r == o.rev => e.clone(), _ => { let e = Arc::new(emesh::EdgeTable::build(&o.mesh).edges); self.edge_cache = Some((id, o.rev, e.clone())); e } };
        let w = scene.world_of(id); let size = Vec2::new(px.0 as f32, px.1 as f32); let cam = &self.cam;
        let sp: Vec<(Vec2, bool, Vec3)> = o.mesh.verts.par_iter().map(|p| { let q = w.transform_point3(emesh::v3(*p)); let (s, _, ok) = cam.project(q, size); (s, ok, q) }).collect();
        let mut c: Vec<(f32, (u32, u32), Vec3)> = edges.par_iter().filter_map(|e| { let (a, b) = (sp[e.0 as usize], sp[e.1 as usize]); if !a.1 || !b.1 { return None; }
            let ab = b.0 - a.0; let t = ((cur - a.0).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0); let d = (a.0 + ab * t - cur).length(); (d <= rad).then(|| (d, *e, a.2.lerp(b.2, t))) }).collect();
        c.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, e, q) in c.iter().take(24) { let mid = (sp[e.0 as usize].2 + sp[e.1 as usize].2) * 0.5; if self.visible_point(scene, id, q, size) || self.visible_point(scene, id, mid, size) { return Some(e); } }
        if self.view.xray { c.first().map(|x| x.1) } else { None }
    }
    /// True when nothing of mesh `id` lies in front of world point `q` (seen from the camera).
    fn visible_point(&mut self, scene: &BuildScene, id: ObjId, q: Vec3, size: Vec2) -> bool {
        let (s, _, ok) = self.cam.project(q, size); if !ok { return false; } let ndc = Vec2::new(s.x / size.x * 2.0 - 1.0, 1.0 - s.y / size.y * 2.0);
        let (ro, rd) = self.cam.ray(ndc, size.x / size.y.max(1.0)); let tv = (q - ro).dot(rd) / rd.length_squared().max(1e-12);
        match self.picker.pick_object(scene, id, ro, rd) { Some(h) => h.t >= tv - (tv.abs() * 2e-3).max(1e-4), None => true }
    }
    fn update_hover(&mut self, scene: &BuildScene, rect: Rect, ppp: f32, p: egui::Pos2) {
        let Some(id) = self.sel.active() else { return }; self.hover = Default::default();
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32); let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        match self.sel.mode {
            Mode::Vertex => self.hover.vert = self.pick_vert(scene, id, px, cur, 12.0 * ppp),
            Mode::Edge => self.hover.edge = self.pick_edge(scene, id, px, cur, 9.0 * ppp),
            Mode::Face => { let ray = self.ray(rect, p); self.hover.face = self.picker.pick_object(scene, id, ray.0, ray.1).and_then(|h| h.face); }
            Mode::Object => {}
        }
    }
    fn click_select(&mut self, scene: &mut BuildScene, rect: Rect, ppp: f32, p: egui::Pos2, mods: egui::Modifiers) {
        let (add, tog) = (mods.shift, mods.command || mods.ctrl); let ray = self.ray(rect, p);
        if self.sel.mode == Mode::Object {
            let (w, v) = (scene.world_matrices(), scene.effective_visible()); let pose = self.tool == Tool::Pose;
            let skip: Vec<ObjId> = if !add && !tog && !mods.alt && self.sel.objs.len() == 1 && scene.obj(self.sel.objs[0]).is_some_and(|o| !o.is_mesh()) { self.sel.objs.clone() } else { vec![] };
            // Alt-click = material eyedropper: meshes only (a bone in front must not swallow the click)
            if mods.alt { if let Some(m) = self.picker.pick(scene, &w, &v, ray.0, ray.1, &|o| o.is_mesh()).and_then(|h| h.face.and_then(|f| scene.obj(h.id).and_then(|o| o.mesh.faces.get(f as usize)).and_then(|f| f.m))) { self.active_mat = Some(m); } return; }
            let hv = self.view.helpers;
            let h = self.picker.pick_select(scene, &w, &v, ray.0, ray.1, &move |o| !pose || o.kind == ObjKind::Bone, &skip, hv).or_else(|| if skip.is_empty() { None } else { self.picker.pick_select(scene, &w, &v, ray.0, ray.1, &move |o| !pose || o.kind == ObjKind::Bone, &[], hv) });
            let Some(h) = h else { if !add && !tog { self.sel.set_objs(vec![], scene); } return };
            let mut ids = self.sel.objs.clone();
            if tog { if ids.contains(&h.id) { ids.retain(|i| *i != h.id); } else { ids.push(h.id); } } else if add { ids.retain(|i| *i != h.id); ids.push(h.id); } else { ids = vec![h.id]; }
            self.sel.set_objs(ids, scene); return;
        }
        if mods.alt { if let Some(id) = self.sel.active() { if let Some(o) = scene.obj(id) {
            if self.sel.mode == Mode::Edge { let (px, cur) = (((rect.width() * ppp) as u32, (rect.height() * ppp) as u32), Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp)); if let Some(e) = self.pick_edge(scene, id, px, cur, 9.0 * ppp) { let l = meshtools::edge_loop(&o.mesh, emesh::edge_key(e.0, e.1)); if !add { self.sel.clear_sub(); } self.sel.edges.extend(l); self.sel.touch(); return; } }
            if self.sel.mode == Mode::Face { if let Some(h) = self.picker.pick_object(scene, id, ray.0, ray.1) { if let Some(f) = h.face { let lp = scene.world_of(id).inverse().transform_point3(h.point); let l = meshtools::face_ring(&o.mesh, f as usize, lp); if !add { self.sel.clear_sub(); } self.sel.faces.extend(l); self.sel.touch(); return; } } }
        } } }
        let Some(id) = self.sel.active() else { return }; let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32); let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        enum K { V(u32), E((u32, u32)), F(usize) }
        let k = match self.sel.mode {
            Mode::Vertex => self.pick_vert(scene, id, px, cur, 12.0 * ppp).map(K::V),
            Mode::Edge => self.pick_edge(scene, id, px, cur, 9.0 * ppp).map(K::E),
            _ => self.picker.pick_object(scene, id, ray.0, ray.1).and_then(|h| h.face).map(|f| K::F(f as usize)),
        };
        let Some(k) = k else {
            if let Some(h) = self.pick_obj(scene, ray) { if h.id != id && scene.obj(h.id).is_some_and(|o| o.is_mesh()) { self.sel.set_objs(vec![h.id], scene); return; } }
            if !add && !tog { self.sel.clear_sub(); } self.sel.touch(); return;
        };
        if !add && !tog { self.sel.clear_sub(); }
        match k { K::V(v) => { if tog && self.sel.verts.contains(&v) { self.sel.verts.remove(&v); } else { self.sel.verts.insert(v); } }
            K::E(e) => { if tog && self.sel.edges.contains(&e) { self.sel.edges.remove(&e); } else { self.sel.edges.insert(e); } }
            K::F(f) => { if mods.alt { if let Some(m) = scene.obj(id).and_then(|o| o.mesh.faces[f].m) { self.active_mat = Some(m); } } if tog && self.sel.faces.contains(&f) { self.sel.faces.remove(&f); } else { self.sel.faces.insert(f); } } }
        self.sel.touch();
    }
    fn box_select(&mut self, scene: &mut BuildScene, rect: Rect, ppp: f32, a: egui::Pos2, b: egui::Pos2, mods: egui::Modifiers) {
        let r = Rect::from_two_pos(a, b); let additive = mods.shift || mods.command || mods.ctrl; let size = Vec2::new(rect.width(), rect.height());
        if self.sel.mode == Mode::Object {
            // meshes: GPU pass over the real triangles (visible-only, or everything touched with x-ray / Alt held); other objects (lights, bones, markers...): their origin
            let w = scene.world_matrices(); let cam = &self.cam; let rel = Rect::from_min_max(pos2(r.min.x - rect.min.x, r.min.y - rect.min.y), pos2(r.max.x - rect.min.x, r.max.y - rect.min.y));
            let rp = [rel.min.x * ppp, rel.min.y * ppp, rel.max.x * ppp, rel.max.y * ppp]; let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
            let hit = self.r.box_select_objects(scene, cam, px, rp, self.view.xray != mods.alt);
            let inside = |p: Vec3| { let (s, _, ok) = cam.project(p, size); ok && rel.contains(pos2(s.x, s.y)) };
            let hv = self.view.helpers; let ids: Vec<ObjId> = scene.objects.par_iter().enumerate().filter(|(_, o)| o.visible && !o.locked && (self.tool != Tool::Pose || o.kind == ObjKind::Bone) && (hv || o.is_mesh())).filter(|(i, o)| {
                if o.is_mesh() && !o.mesh.faces.is_empty() { hit.get(*i).copied().unwrap_or(false) } else { inside(w[*i].transform_point3(Vec3::ZERO)) } }).map(|(_, o)| o.id).collect();
            let mut all = if additive { self.sel.objs.clone() } else { vec![] }; for i in ids { if !all.contains(&i) { all.push(i); } } self.sel.set_objs(all, scene); return;
        }
        let Some(id) = self.sel.active() else { return }; let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let rp = [(r.min.x - rect.min.x) * ppp, (r.min.y - rect.min.y) * ppp, (r.max.x - rect.min.x) * ppp, (r.max.y - rect.min.y) * ppp];
        let inside = self.r.box_select(scene, id, &self.cam, px, rp); let Some(o) = scene.obj(id) else { return };
        let vs: HashSet<u32> = inside.iter().enumerate().filter(|(_, b)| **b).map(|(i, _)| i as u32).collect();
        if !additive { self.sel.clear_sub(); }
        match self.sel.mode { Mode::Vertex => self.sel.verts.extend(vs), Mode::Edge => self.sel.edges.extend(emesh::edges_of_verts(&o.mesh, &vs)), _ => self.sel.faces.extend(emesh::faces_of_verts(&o.mesh, &vs, true)) }
        self.sel.touch();
    }

    // ------------------------------------------------------------ block / room tool
    fn block_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<egui::Pos2>, hovered: bool, pressed: bool, down: bool, released: bool) {
        let g = scene.grid; let snap_on = self.snap; let snap = move |v: f32| if snap_on { (v / g).round() * g } else { v }; let room = self.tool == Tool::Room;
        let Some(p) = ptr else { return };
        if pressed && hovered {
            if let Some(b) = &self.block { if b.phase == 2 { self.block_commit(scene); return; } }
            let ray = self.ray(rect, p);
            let (n, ax, d) = if self.cam.view != ViewName::Persp { let n = self.cam.view.basis().0; let ax = axis_of(n); (n, ax, if self.cam.view == ViewName::Top { self.work_y } else { 0.0 }) }
                else if let Some(h) = self.pick_obj(scene, ray) { let ax = axis_of(h.normal); let mut n = Vec3::ZERO; n[ax] = if h.normal[ax] >= 0.0 { 1.0 } else { -1.0 }; (n, ax, snap(h.point[ax]) * n[ax]) } else { (Vec3::Y, 1, self.work_y) };
            let Some(pt) = ray_plane(ray, n * d, n) else { return }; let mut sp = Vec3::new(snap(pt.x), snap(pt.y), snap(pt.z)); sp[ax] = d * n[ax];
            self.block = Some(BlockSt { phase: 1, ax, n, d, p0: sp, p1: sp, h: 0.0, room });
        }
        let Some(mut b) = self.block.take() else { return }; let ray = self.ray(rect, p); let depth = if self.block_depth > 0.0 { self.block_depth } else { g * 4.0 };
        if b.phase == 1 && down { if let Some(pt) = ray_plane(ray, b.n * b.d, b.n) { let mut q = Vec3::new(snap(pt.x), snap(pt.y), snap(pt.z)); q[b.ax] = b.p0[b.ax]; b.p1 = q; } }
        if b.phase == 2 { let cd = self.cam.forward(); let side = cd - b.n * cd.dot(b.n); if side.length_squared() > 1e-4 { let side = side.normalize(); if let Some(pt) = ray_plane(ray, b.p1, side) { b.h = snap((pt - b.p1).dot(b.n)); if b.h.abs() < 1e-6 { b.h = g; } } } }
        if b.phase == 1 && released { let mut dv = b.p1 - b.p0; dv[b.ax] = 0.0; if dv.length() < g * 0.5 { return; } if self.cam.view == ViewName::Persp { b.phase = 2; b.h = depth.min(g * 2.0).max(g); } else { b.h = if b.room && self.block_depth <= 0.0 { (3.0 / g).round().max(1.0) * g } else { depth }; b.phase = 2; self.block = Some(b); self.block_commit(scene); return; } }
        self.block = Some(b);
    }
    fn block_box(&self, scene: &BuildScene) -> Option<(Vec3, Vec3)> {
        let b = self.block.as_ref()?; let depth = if self.block_depth > 0.0 { self.block_depth } else { scene.grid * 4.0 };
        let s = if b.n[b.ax] >= 0.0 { 1.0 } else { -1.0 }; let c0 = b.p0[b.ax]; let hv = if b.phase >= 2 { b.h * s } else { s * depth * 0.0 + 0.0 }; let hv = if b.phase >= 2 { hv } else { s * depth.min(scene.grid * 4.0) * 0.0 + 0.0 };
        let (mut mn, mut mx) = (b.p0.min(b.p1), b.p0.max(b.p1)); let ext = if b.phase >= 2 { hv } else { s * 0.02 };
        mn[b.ax] = c0.min(c0 + ext); mx[b.ax] = c0.max(c0 + ext); Some((mn, mx))
    }
    fn block_preview(&mut self, scene: &BuildScene) {
        let Some((mn, mx)) = self.block_box(scene) else { return }; let o = [1.0, 0.42, 0.1, 1.0];
        helpers::wire_box(&mut self.transient.lines_top, mn, mx, o); helpers::fill_box(&mut self.transient.tris_top, mn, mx, [1.0, 0.42, 0.1, 0.18]);
        let s = mx - mn; self.hud = format!("{:.2} x {:.2} x {:.2}{}", s.x, s.y, s.z, if self.block.as_ref().is_some_and(|b| b.phase == 2) { "   click to confirm" } else { "" });
    }
    fn block_commit(&mut self, scene: &mut BuildScene) {
        let fog = self.tool == Tool::Fog;
        if let Some((mn, mx)) = self.block_box(scene) { let room = self.block.as_ref().is_some_and(|b| b.room); self.block = None; let m = self.active_mat; if ops::add_block(scene, &mut self.sel, mn, mx, room, m).is_some() { if fog { if let Some(id) = self.sel.active() { let nm = scene.unique_name("Fog", Some(id)); if let Some(o) = scene.obj_mut(id) { o.fog = Some(FogVol::default()); o.collision = Collision::None; o.name = nm; } scene.reindex(); scene.touch(); } } self.commit(scene, if fog { "draw fog wall" } else { "draw block" }); } } else { self.block = None; }
    }

    // ------------------------------------------------------------ bone tool
    fn bone_input(&mut self, scene: &mut BuildScene, rect: Rect, ptr: Option<egui::Pos2>, hovered: bool, pressed: bool, down: bool, released: bool) {
        let Some(p) = ptr else { return }; let ray = self.ray(rect, p); let size = Vec2::new(rect.width(), rect.height());
        if pressed && hovered {
            let (mut head, mut parent) = (None, None);
            if let Some(a) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.kind == ObjKind::Bone) { let tail = scene.world_of(a.id).transform_point3(Vec3::Y * a.length); let (s, _, ok) = self.cam.project(tail, size); if ok && (s - Vec2::new(p.x - rect.min.x, p.y - rect.min.y)).length() < 24.0 { head = Some(tail); parent = Some(a.id); } }
            if head.is_none() { head = self.point_under(scene, ray); }
            if let Some(hd) = head { self.bone = Some(BoneSt { head: hd, parent, tail: hd, normal: -self.cam.forward() }); }
        }
        if down { if let Some(b) = &mut self.bone { if let Some(pt) = ray_plane(ray, b.head, b.normal) { b.tail = pt; } } }
        if released { if let Some(b) = self.bone.take() { if b.head.distance(b.tail) >= 0.05 { ops::add_bone(scene, &mut self.sel, b.head, b.tail, b.parent); self.commit(scene, "add bone"); } } }
    }

    // ------------------------------------------------------------ keyboard
    pub(super) fn handle_keys(&mut self, ctx: &egui::Context, scene: &mut BuildScene, cx: &mut TabCtx) {
        if ctx.text_edit_focused() { return; }
        if self.lv.play.is_some() { return; }
        // Tab (focus navigation) would otherwise park focus on the first button and kill every shortcut: drop non-text focus
        if let Some(id) = ctx.memory(|m| m.focused()) { ctx.memory_mut(|m| m.surrender_focus(id)); }
        // RMB held = fly mode: W/A/S/D/Q/E move the camera, they must not switch tools / select all
        if ctx.input(|i| i.pointer.secondary_down()) { return; }
        let (m, pressed): (egui::Modifiers, Vec<Key>) = ctx.input(|i| (i.modifiers, i.events.iter().filter_map(|e| if let egui::Event::Key { key, pressed: true, repeat: false, .. } = e { Some(*key) } else { None }).collect()));
        let ctrl = m.command || m.ctrl;
        for k in pressed {
            if self.grab {
                match k { Key::X | Key::Y | Key::Z => self.modal_axis = Some((match k { Key::X => 0, Key::Y => 1, _ => 2 }, m.shift)),
                    Key::Num0 | Key::Num1 | Key::Num2 | Key::Num3 | Key::Num4 | Key::Num5 | Key::Num6 | Key::Num7 | Key::Num8 | Key::Num9 => { let d = k.name().chars().last().unwrap_or('0'); self.modal_num.push(d); }
                    Key::Period => if !self.modal_num.contains('.') { self.modal_num.push('.'); }, Key::Minus => { if self.modal_num.starts_with('-') { self.modal_num.remove(0); } else { self.modal_num.insert(0, '-'); } }
                    Key::Backspace => { self.modal_num.pop(); } Key::Enter => self.modal_confirm = true, _ => {} }
                if k != Key::Escape { continue; } }
            else if self.gdrag.is_some() && k != Key::Escape { continue; }
            if self.kind == Kind::Model && self.blender_key(k, m, scene) { continue; }
            if ctrl && m.shift && self.kind == Kind::Level && matches!(k, Key::C | Key::V) && self.sel.mode != Mode::Object { if k == Key::C { if let Some((id, fs)) = ops::target_faces(scene, &self.sel) { if let Some(f) = fs.first().and_then(|f| scene.obj(id).and_then(|o| o.mesh.faces.get(*f))) { self.lv.tx_clip = Some((f.m, f.tx)); self.toast("Texture copied"); } } } else { self.paste_mapping(scene, true); } continue; }
            if m.alt && k == Key::T && self.kind == Kind::Level { scene.tex_lock = !scene.tex_lock; let on = scene.tex_lock; self.commit(scene, "texture lock"); self.toast(if on { "Texture lock on" } else { "Texture lock off" }); continue; }
            if ctrl && m.shift && k == Key::H && self.kind == Kind::Level { self.hollow(scene); continue; }
            if ctrl { match k {
                Key::Z => { if self.tool == Tool::ModelPaint && !m.shift && self.paint_undo(cx) { continue; } if m.shift { self.do_redo(scene) } else { self.do_undo(scene) } }
                Key::B => { let w = self.bevel_w; self.run(scene, |s, sel| ops::bevel(s, sel, w)); } Key::Y => self.do_redo(scene),
                Key::D => self.run(scene, |s, sel| ops::duplicate(s, sel)), Key::J => self.run(scene, |s, sel| ops::join(s, sel)), Key::P => self.run(scene, |s, sel| ops::parent_to_active(s, sel)),
                Key::A => ops::select_all(scene, &mut self.sel), Key::I => ops::invert(scene, &mut self.sel),
                Key::C => if self.sel.mode == Mode::Object { self.clip = self.sel.objs.iter().filter_map(|i| scene.obj(*i).cloned()).collect(); self.toast(format!("Copied {}", self.clip.len())); },
                Key::V => self.paste(scene), _ => {} } continue; }
            if m.shift && k == Key::D { self.run(scene, |s, sel| ops::duplicate(s, sel)); if self.tool == Tool::Select { self.grab_req = true; } continue; }
            if m.alt && k == Key::A { ops::select_none(scene, &mut self.sel); continue; }
            if m.alt && k == Key::P { self.run(scene, |s, sel| ops::clear_parent(s, sel)); continue; }
            if m.alt && k == Key::H { for o in scene.objects.iter_mut() { o.visible = true; } scene.touch(); self.commit(scene, "unhide"); continue; }
            if m.shift && k == Key::L { if self.tool == Tool::Light { self.light_kind = match self.light_kind { "omni" => "spot", "spot" => "dir", _ => "omni" }; } else { self.set_tool(Tool::Light); } continue; }
            if m.shift && k == Key::K { self.set_tool(Tool::Camera); continue; }
            if m.shift && k == Key::E { self.set_tool(Tool::Extrude); continue; }
            if m.alt && k == Key::Q { self.toggle_quad(); continue; }
            if k == Key::F2 { self.begin_rename(scene); continue; }
            if self.kind == Kind::Level && !ctrl && !m.alt {
                let t = match (k, m.shift) { (Key::S, false) => Some(Tool::Clip), (Key::R, true) => Some(Tool::Measure), (Key::N, true) => Some(Tool::Poly), (Key::T, true) => Some(Tool::Sculpt), (Key::S, true) => Some(Tool::Scatter), _ => None };
                if let Some(t) = t { self.set_tool(t); continue; }
                if self.tool == Tool::Clip && matches!(k, Key::Tab | Key::Backspace) { if k == Key::Tab { self.lv.clip.keep = (self.lv.clip.keep + 1) % 3; } else { self.lv.clip.pts.pop(); } continue; }
                if self.tool == Tool::Poly && k == Key::Backspace { continue; }
                if k == Key::Escape && (!self.lv.clip.pts.is_empty() || !self.lv.measure.is_empty() || !self.lv.poly.pts.is_empty()) { self.lv.clip.pts.clear(); self.lv.measure.clear(); self.lv.poly.pts.clear(); continue; }
            }
            if k == Key::F5 && self.kind == Kind::Level { if m.ctrl || m.command { self.run_in_godot(scene, cx); } else { self.start_play(scene, ctx, m.shift); } continue; }
            if k == Key::F7 && self.kind == Kind::Level { self.lv.check.open = true; self.run_checks(scene, cx.shared); continue; }
            if !ctrl && !m.alt && k == Key::Slash { self.toggle_isolate(scene); continue; }
            if !ctrl && !m.alt && k == Key::Home { let keep = std::mem::take(&mut self.sel.objs); self.focus(scene); self.sel.objs = keep; continue; }
            if !ctrl && !m.alt && !m.shift && k == Key::Z && !self.grab { self.view.wire = !self.view.wire; continue; }
            if m.shift && k == Key::U { self.uv.open = !self.uv.open; continue; }
            if m.command && matches!(k, Key::Num1 | Key::Num3 | Key::Num7) { self.cam.set_view(match k { Key::Num1 => ViewName::Front, Key::Num3 => ViewName::Right, _ => ViewName::Top }); continue; }
            if m.shift && k == Key::G { self.snap = !self.snap; self.toast(if self.snap { "Snap on" } else { "Snap off" }); continue; }
            if m.shift && k == Key::O { self.soft_on = !self.soft_on; continue; }
            if m.shift && k == Key::M { self.set_tool(Tool::Merge); continue; }
            if m.shift && k == Key::P { self.set_tool(Tool::Separate); continue; }
            if m.shift && k == Key::X { self.set_tool(Tool::Mirror); continue; }
            if m.shift && k == Key::B { self.set_tool(Tool::Bevel); continue; }
            if m.shift && k == Key::C { self.set_tool(Tool::Collider); continue; }
            if m.shift && k == Key::F { self.set_tool(Tool::Fog); continue; }
            if k == Key::I && self.tool == Tool::Pose { KEYS.lock().unwrap_or_else(|e| e.into_inner()).extend(self.sel.objs.iter().copied()); self.toast("Keyed selection requested (Animate tab consumes it)"); continue; }
            let face_sel = self.sel.mode == Mode::Face && !self.sel.faces.is_empty();
            match k {
                Key::Num1 | Key::Num2 | Key::Num3 | Key::Num4 => { let want = match k { Key::Num1 => Mode::Vertex, Key::Num2 => Mode::Edge, Key::Num3 => Mode::Face, _ => Mode::Object }; if self.tool.modes().contains(&want) { self.set_mode(scene, want); } else { let note = self.tool.mode_note(); self.toast(note); } }
                Key::W => { self.set_tool(Tool::Select); self.gizmo_mode = GizmoMode::Translate; }
                Key::E => { if face_sel && self.tool == Tool::Select && m.shift { let d = self.extrude_dist; self.run(scene, |s, sel| ops::extrude(s, sel, d)); } else { self.set_tool(Tool::Select); self.gizmo_mode = GizmoMode::Rotate; } }
                Key::R => { self.set_tool(Tool::Select); self.gizmo_mode = GizmoMode::Scale; }
                Key::D if self.kind == Kind::Level => self.set_tool(Tool::Opening),
                Key::C if self.kind == Kind::Level && !m.shift && !m.ctrl => self.set_tool(Tool::Path),
                Key::V => self.set_tool(Tool::Knife), Key::O => self.set_tool(Tool::Hole), Key::I => self.set_tool(Tool::Inset), Key::U => self.set_tool(Tool::Subdivide), Key::Enter => if self.tool == Tool::Knife { self.knife_finish(scene); } else if self.sel.objs.iter().any(|i| scene.obj(*i).is_some_and(|o| o.cutter)) { self.cut_hole(scene); }, Key::B => self.set_tool(Tool::Block), Key::N => self.set_tool(Tool::Room), Key::J => self.set_tool(Tool::Bone), Key::T => self.set_tool(Tool::TexPaint), Key::C => self.set_tool(Tool::VPaint), Key::Q => self.set_tool(Tool::Select),
                Key::P => if face_sel { self.run(scene, |s, sel| ops::separate(s, sel)) } else { self.set_tool(Tool::Pose) },
                Key::A => ops::select_all(scene, &mut self.sel), Key::F | Key::Period => self.focus(scene),
                Key::X | Key::Delete | Key::Backspace => self.run(scene, |s, sel| ops::delete_selection(s, sel)),
                Key::L => if self.sel.sub_count() > 0 { ops::select_linked(scene, &mut self.sel); } else { self.set_tool(Tool::Linked); }, Key::Equals => ops::grow(scene, &mut self.sel), Key::K => self.set_tool(Tool::LoopCut),
                Key::G => { if self.tool == Tool::Select && self.grab_ready(scene) { self.grab_req = true; } else if self.tool != Tool::Select { self.snap = !self.snap; } }
                Key::Escape => { if self.add_menu.take().is_some() {} else if self.gdrag.is_some() { self.cancel_modal(scene); } else if self.merge_from.is_some() { self.merge_from = None; } else if self.modal.is_some() { self.modal_cancel(scene); } else if self.hole.drag.is_some() { self.hole.drag = None; } else if self.hole_return && self.sel.objs.iter().any(|i| scene.obj(*i).is_some_and(|o| o.cutter)) { self.cancel_hole(scene); } else if !self.knife.is_empty() { self.knife.clear(); } else if self.block.is_some() { self.block = None; } else if self.bone.is_some() { self.bone = None; } else if self.tool != Tool::Select { self.set_tool(Tool::Select); } else { ops::select_none(scene, &mut self.sel); } }
                Key::Tab if self.tool.modes().len() < 2 => { let note = self.tool.mode_note(); self.toast(note); }
                Key::Tab => { if self.sel.mode == Mode::Object { let m2 = self.last_edit_mode; self.set_mode(scene, m2); } else { self.last_edit_mode = self.sel.mode; self.set_mode(scene, Mode::Object); } }
                Key::OpenBracket | Key::CloseBracket if self.tool == Tool::ModelPaint => { self.mp.size = (self.mp.size + if k == Key::CloseBracket { 1.0 } else { -1.0 }).clamp(1.0, 32.0); }
                Key::M => self.set_tool(Tool::ModelPaint),
                Key::OpenBracket | Key::CloseBracket => { let l = [0.0625, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0]; let i = l.iter().position(|v| (*v - scene.grid).abs() < 1e-4).unwrap_or(3) as i32 + if k == Key::CloseBracket { 1 } else { -1 }; scene.grid = l[i.clamp(0, 6) as usize]; self.commit(scene, "grid"); }
                Key::Num5 => self.cam.set_view(if self.cam.view == ViewName::Persp { ViewName::Top } else { ViewName::Persp }), Key::Num7 => self.cam.set_view(ViewName::Top), Key::Num9 => self.cam.set_view(ViewName::Front), Key::Num0 => self.cam.set_view(ViewName::Persp),
                Key::H => { for id in self.sel.objs.clone() { if let Some(o) = scene.obj_mut(id) { o.visible = false; } } scene.touch(); self.commit(scene, "hide"); }
                _ => {}
            }
        }
        let _ = cx;
    }
    /// Wireframe ghost of the shape being dragged from the shelf, snapped like the final placement (see `drop_shelf` / `ops::add_primitive`).
    fn ghost_preview(&mut self, scene: &BuildScene, key: &str, ray: (Vec3, Vec3)) {
        let (o, d) = ray; let g = scene.grid;
        let (pt, y) = match self.pick_obj(scene, ray) { Some(h) => (h.point, if h.normal.y > 0.5 { h.point.y } else { ops::snap(h.point.y, g, self.snap) }), None => { if d.y.abs() < 1e-6 { return; } let t = (self.work_y - o.y) / d.y; if t <= 0.0 { return; } (o + d * t, self.work_y) } };
        let (x, z) = (ops::snap(pt.x, g, self.snap), ops::snap(pt.z, g, self.snap)); let col = [1.0, 0.62, 0.2, 0.9];
        if key.starts_with("ent:") { let c = Vec3::new(x, y + 0.3, z); for a in [Vec3::X, Vec3::Y, Vec3::Z] { helpers::line(&mut self.transient.lines_top, c - a * 0.3, c + a * 0.3, col); } return; }
        if self.ghost.as_ref().is_none_or(|(k, _, _)| k != key) {
            let Some(m) = emesh::make_prim(key) else { return }; let et = emesh::EdgeTable::build(&m); let by = m.bounds().min.y;
            self.ghost = Some((key.to_string(), et.edges.iter().map(|e| (emesh::v3(m.verts[e.0 as usize]), emesh::v3(m.verts[e.1 as usize]))).collect(), by));
        }
        if let Some((_, edges, by)) = &self.ghost { let off = Vec3::new(x, y - *by, z); for (a, b) in edges { helpers::line(&mut self.transient.lines_top, *a + off, *b + off, col); }
            helpers::line(&mut self.transient.lines_top, Vec3::new(x, y, z), Vec3::new(x, y + 0.001, z), col); }
    }
    /// Start G / R / S at the pointer (Model's Blender-style transform; G alone is also used by Level).
    fn begin_modal(&mut self, scene: &BuildScene, rect: Rect, p: egui::Pos2) {
        self.modal_num.clear(); self.modal_lock = None; self.modal_m0 = Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
        match self.modal_kind {
            GizmoMode::Translate => self.begin_free_move(scene, rect, p),
            kind => { let Some((org, _)) = self.gizmo_frame(scene) else { return }; let size = Vec2::new(rect.width(), rect.height()); let f = self.cam.forward(); let r = f.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X); let u = r.cross(f);
                let basis = if kind == GizmoMode::Rotate { [r, u, f] } else { [Vec3::X, Vec3::Y, Vec3::Z] }; let keep = self.gizmo_mode; self.gizmo_mode = kind; let cam = self.cam.clone(); let v = gizmo::GView { cam: &cam, size, origin: org, basis }; let ray = self.ray(rect, p);
                self.begin_gizmo(scene, if kind == GizmoMode::Rotate { gizmo::Handle::Ring(2) } else { gizmo::Handle::Uniform }, &v, ray, self.modal_m0); self.gizmo_mode = keep; }
        }
        self.grab = self.gdrag.is_some();
    }
    fn cancel_modal(&mut self, scene: &mut BuildScene) { self.gdrag = None; self.grab = false; self.tweak = None; self.modal_num.clear(); self.modal_lock = None; let i = self.undo_idx; self.restore(scene, i); self.toast("Cancelled"); }
    /// Model's keymap, the same as Blender's. Returns true when the key was taken.
    fn blender_key(&mut self, k: Key, m: egui::Modifiers, scene: &mut BuildScene) -> bool {
        let ctrl = m.command || m.ctrl; let (shift, alt) = (m.shift, m.alt); let edit = self.sel.mode != Mode::Object; let plain = !ctrl && !shift && !alt;
        let start = |s: &mut Self, kind: GizmoMode, scene: &BuildScene| { if s.grab_ready(scene) { s.set_tool(Tool::Select); s.modal_kind = kind; s.grab_req = true; } else { s.toast("Select something first"); } };
        match k {
            Key::G if plain => start(self, GizmoMode::Translate, scene),
            Key::R if plain => start(self, GizmoMode::Rotate, scene),
            Key::S if plain => start(self, GizmoMode::Scale, scene),
            Key::A if shift && !ctrl => { self.add_menu = self.last_hover_pos.map(|(x, y)| egui::pos2(x, y)).or(Some(self.vp_rect.center())); }
            // E extrudes in place and starts moving the new part, as in Blender
            Key::E if plain => { if edit && self.sel.sub_count() > 0 { match ops::extrude(scene, &mut self.sel, 0.0) { Ok(l) => { self.sel.touch(); self.commit(scene, l); self.modal_kind = GizmoMode::Translate; self.grab_req = true; } Err(e) => self.toast(e) } } else { self.set_tool(Tool::Extrude); } }
            Key::I if plain => self.set_tool(Tool::Inset),
            Key::R if ctrl && !shift => self.set_tool(Tool::LoopCut),
            Key::K if plain => self.set_tool(Tool::Knife),
            Key::M if plain => { if edit { self.set_tool(Tool::Merge); self.toast("Merge: drag a vertex onto another"); } }
            Key::P if plain && edit => { self.run(scene, |s, sel| ops::separate(s, sel)); }
            Key::F if plain && edit => { let mt = self.active_mat; self.run(scene, |s, sel| ops::fill_selection(s, sel, mt)); }
            Key::L if ctrl && !shift => ops::select_linked(scene, &mut self.sel),
            Key::B if plain => { self.box_next = true; self.toast("Drag to box select"); }
            Key::O if plain => { self.soft_on = !self.soft_on; self.toast(if self.soft_on { "Proportional editing on" } else { "Proportional editing off" }); }
            Key::H if shift && !ctrl => { let keep: HashSet<ObjId> = self.sel.objs.iter().copied().collect(); for o in scene.objects.iter_mut() { if !keep.contains(&o.id) { o.visible = false; } } scene.touch(); self.commit(scene, "hide others"); }
            Key::Z if alt && !ctrl => { self.view.xray = !self.view.xray; self.toast(if self.view.xray { "X-ray on" } else { "X-ray off" }); }
            Key::N if plain => self.hide_side = !self.hide_side,
            Key::T if plain => self.hide_tools = !self.hide_tools,
            Key::Home if plain => { let keep = std::mem::take(&mut self.sel.objs); self.focus(scene); self.sel.objs = keep; }
            // the number row stands in for the numpad (Blender's "emulate numpad"): in edit modes 1 2 3 stay vertex / edge / face
            Key::Num1 | Key::Num3 | Key::Num7 if !alt && (!edit || ctrl || k == Key::Num7) => self.cam.set_view(match (k, ctrl) { (Key::Num1, false) => ViewName::Front, (Key::Num1, true) => ViewName::Back, (Key::Num3, false) => ViewName::Right, (Key::Num3, true) => ViewName::Left, (_, false) => ViewName::Top, _ => ViewName::Bottom }),
            Key::Num5 if plain => self.cam.set_view(if self.cam.view == ViewName::Persp { ViewName::Front } else { ViewName::Persp }),
            Key::Num0 if plain => self.cam.set_view(ViewName::Persp),
            Key::Num9 if plain => self.cam.set_view(match self.cam.view { ViewName::Front => ViewName::Back, ViewName::Back => ViewName::Front, ViewName::Left => ViewName::Right, ViewName::Right => ViewName::Left, ViewName::Top => ViewName::Bottom, ViewName::Bottom => ViewName::Top, v => v }),
            _ => return false,
        }
        true
    }
    pub(super) fn set_tool(&mut self, t: Tool) { if !self.kind.allows(t) { return; } self.tool = t; self.merge_from = None; self.knife.clear(); self.hole.drag = None; self.hole_return = false; self.loop_prev = None; if t == Tool::Collider { self.view.colliders = true; } self.block = None; self.bone = None; if t == Tool::Pose { self.gizmo_mode = GizmoMode::Rotate; self.sel.mode = Mode::Object; self.sel.clear_sub(); self.sel.touch(); } self.hover = Default::default(); }
    pub(super) fn set_mode(&mut self, scene: &BuildScene, m: Mode) { if let Err(e) = ops::set_mode(scene, &mut self.sel, m) { self.toast(e); } self.hover = Default::default(); }
    fn paste(&mut self, scene: &mut BuildScene) {
        if self.clip.is_empty() { return; } let mut ids = vec![]; let g = scene.grid;
        let mut map = HashMap::new();
        for s in self.clip.clone() { let mut c = s.clone(); c.id = scene.alloc_obj_id(); c.name = scene.unique_name(&s.name, None); c.pos[0] += g; c.pos[2] += g; c.rev = next_gen(); map.insert(s.id, c.id); ids.push(c.id); scene.objects.push(c); scene.reindex(); }
        let extra = ops::dup_skeletons(scene, &ids, &mut map, Vec3::new(g, 0.0, g)); ids.extend(extra);
        scene.touch(); self.sel.mode = Mode::Object; self.sel.set_objs(ids, scene); self.commit(scene, "paste");
    }
}
fn ray_plane(ray: (Vec3, Vec3), p: Vec3, n: Vec3) -> Option<Vec3> { let den = ray.1.dot(n); if den.abs() < 1e-7 { return None; } let t = (p - ray.0).dot(n) / den; if t < 0.0 { None } else { Some(ray.0 + ray.1 * t) } }
