use super::*;
use egui::Align2;
use rayon::prelude::*;

fn axis_of(n: Vec3) -> usize {
    let a = n.abs();
    if a.x >= a.y && a.x >= a.z {
        0
    } else if a.y >= a.z {
        1
    } else {
        2
    }
}

impl BuildTab {
    pub(super) fn viewport(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        if self.lv.play.is_some() {
            self.r.select_slot(0);
            self.play_frame(ui, scene, cx);
            return;
        }
        let ctx = ui.ctx().clone();
        let full = ui.available_rect_before_wrap();
        ui.advance_cursor_after_rect(full);
        #[cfg(test)]
        if !self.quad && crate::dev_env("KILN_SHOT_QUAD").is_ok() {
            self.toggle_quad();
        }
        let bar = Rect::from_min_max(pos2(full.min.x, full.max.y - 24.0), full.max);
        let area = Rect::from_min_max(full.min, pos2(full.max.x, bar.min.y));
        if !self.quad {
            self.r.select_slot(0);
            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| self.viewport_pane(ui, scene, cx));
        } else {
            let (cx0, cy0) = (area.center().x, area.center().y);
            let g = 1.0;
            let rects = [
                Rect::from_min_max(area.min, pos2(cx0 - g, cy0 - g)),
                Rect::from_min_max(pos2(cx0 + g, area.min.y), pos2(area.max.x, cy0 - g)),
                Rect::from_min_max(pos2(area.min.x, cy0 + g), pos2(cx0 - g, area.max.y)),
                Rect::from_min_max(pos2(cx0 + g, cy0 + g), area.max),
            ];
            let busy = ctx.input(|i| i.pointer.any_down()) || self.gdrag.is_some() || self.modal.is_some() || self.grab;
            if !busy {
                if let Some(i) = ctx.input(|i| i.pointer.latest_pos()).and_then(|p| rects.iter().position(|r| r.contains(p))) {
                    if i != self.pane {
                        self.panes[self.pane] = self.cam.clone();
                        self.cam = self.panes[i].clone();
                        self.pane = i;
                        self.hover = Default::default();
                    }
                }
            }
            let ppp = ctx.pixels_per_point();
            let none = HelperGeo::default();
            for i in 0..4 {
                if i == self.pane {
                    continue;
                }
                let r = rects[i];
                self.r.select_slot(i);
                let fp = render::FrameParams {
                    scene,
                    shared: &*cx.shared,
                    cam: &self.panes[i],
                    px: ((r.width() * ppp) as u32, (r.height() * ppp) as u32),
                    view: &self.view,
                    sel: &self.sel,
                    work_y: self.work_y,
                    hover: render::Hover::default(),
                    transient: &none,
                };
                let tex = self.r.render(&fp);
                let p = ui.painter_at(r);
                if let Some(t) = tex {
                    p.image(t, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                }
                p.text(
                    r.min + vec2(8.0, 6.0),
                    Align2::LEFT_TOP,
                    self.panes[i].view.label(),
                    egui::FontId::proportional(crate::theme::text::BODY),
                    crate::theme::TEXT_MUTED,
                );
            }
            self.r.select_slot(self.pane);
            let r = rects[self.pane];
            ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| self.viewport_pane(ui, scene, cx));
            let p = ui.painter();
            p.text(
                r.min + vec2(8.0, 6.0),
                Align2::LEFT_TOP,
                self.cam.view.label(),
                egui::FontId::proportional(crate::theme::text::BODY),
                crate::theme::TEXT,
            );
            p.line_segment([pos2(cx0, area.min.y), pos2(cx0, area.max.y)], egui::Stroke::new(2.0, crate::theme::SURFACE_SUNKEN));
            p.line_segment([pos2(area.min.x, cy0), pos2(area.max.x, cy0)], egui::Stroke::new(2.0, crate::theme::SURFACE_SUNKEN));
            p.rect_stroke(r, 0.0, egui::Stroke::new(1.0, crate::theme::BORDER), egui::StrokeKind::Inside);
        }
        let p = ui.painter_at(bar);
        p.rect_filled(bar, 0.0, crate::theme::SURFACE_SUNKEN);
        p.line_segment([bar.left_top(), bar.right_top()], egui::Stroke::new(1.0, crate::theme::BORDER));
        let (step, msg) = self.coach(scene);
        let g = p.text(
            bar.left_center() + vec2(10.0, 0.0),
            Align2::LEFT_CENTER,
            step,
            egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()),
            crate::theme::TEXT,
        );
        let stats = match self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()) {
            Some(o) => format!("{}  ·  {} verts  {} faces  {} tris", o.name, o.mesh.verts.len(), o.mesh.faces.len(), o.mesh.tri_count()),
            None => format!("{} objects  ·  {} tris", scene.objects.len(), self.r.stats.tris),
        };
        let right = p.text(
            bar.right_center() - vec2(10.0, 0.0),
            Align2::RIGHT_CENTER,
            stats,
            egui::FontId::proportional(crate::theme::text::BODY),
            crate::theme::TEXT_MUTED,
        );
        let right = if self.iso.is_some() {
            p.text(
                right.left_center() - vec2(12.0, 0.0),
                Align2::RIGHT_CENTER,
                "Isolated (/ to exit)",
                egui::FontId::proportional(crate::theme::text::BODY),
                crate::theme::ACCENT,
            )
        } else {
            right
        };
        let room = (right.left() - 12.0 - (g.right() + 10.0)).max(0.0);
        let mut job = egui::text::LayoutJob::simple_singleline(
            msg.clone(),
            egui::FontId::proportional(crate::theme::text::BODY),
            crate::theme::TEXT_SECONDARY,
        );
        job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: false, overflow_character: Some('…') };
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let cut = galley.elided;
        p.galley(egui::pos2(g.right() + 10.0, bar.center().y - galley.size().y / 2.0), galley, crate::theme::TEXT_SECONDARY);
        if cut {
            ui.interact(bar, ui.scope_id().with("coach_bar"), egui::Sense::hover()).on_hover_text(msg);
        }
    }
    fn viewport_pane(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        crate::wallpaper::exclude(rect);
        self.vp_rect = rect;
        let hovered = resp.hovered();
        let (w, h) = (rect.width().max(1.0), rect.height().max(1.0));
        let ptr = ctx.input(|i| i.pointer.latest_pos());
        let mods = ctx.input(|i| i.modifiers);
        if self.grab || self.mk.keyed {
            let said: Vec<String> =
                ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None }).collect());
            for t in said {
                xform::push_operator(&mut self.modal_num, &t);
            }
        }
        // Read outside ctx.input: asking the context inside its own input lock deadlocks.
        let vp = ctx.viewport_id();
        ctx.input(|i| {
            for e in &crate::platform::tablet::merged(vp, &i.events) {
                if let egui::Event::Touch { phase, force, .. } = e {
                    self.sculpt.pen = crate::modules::pen_force(self.sculpt.pen, *phase, *force);
                }
            }
        });
        if ctx.input(|i| i.pointer.button_released(PointerButton::Primary))
            && !ctx.input(|i| crate::platform::tablet::merged(vp, &i.events).iter().any(|e| matches!(e, egui::Event::Touch { .. })))
        {
            self.sculpt.pen = None;
        }
        let (pressed, down, released) = ctx.input(|i| {
            (i.pointer.button_pressed(PointerButton::Primary), i.pointer.primary_down(), i.pointer.button_released(PointerButton::Primary))
        });
        let covered = self.mk.menu.is_some() || self.mk.search.is_some();
        let (pressed, released) = (pressed && !covered, released && !covered);
        let right_press = ctx.input(|i| i.pointer.button_pressed(PointerButton::Secondary));
        if self.kind == Kind::Model && right_press && mods.shift && !self.grab && !self.mk.keyed {
            if let Some(p) = ptr.filter(|p| rect.contains(*p)) {
                let ray = self.ray(rect, p);
                let (from, toward) = (ray.0, ray.1);
                let ahead = self.cam.forward();
                let at = self.pick_obj(scene, ray).map(|h| h.point).or_else(|| {
                    let slope = toward.dot(ahead);
                    (slope.abs() > 1e-5).then(|| from + toward * ((self.cam.target - from).dot(ahead) / slope))
                });
                if let Some(at) = at {
                    self.mk.cursor = at;
                    self.mk.cursor_turn = self
                        .pick_obj(scene, ray)
                        .map_or(Quat::IDENTITY, |h| Quat::from_rotation_arc(Vec3::Y, h.normal.try_normalize().unwrap_or(Vec3::Y)));
                    self.no_menu = true;
                }
            }
        }
        if self.kind == Kind::Model
            && right_press
            && (mods.ctrl || mods.command)
            && !mods.shift
            && !self.grab
            && !self.mk.keyed
            && self.tool == Tool::Select
        {
            if let Some(p) = ptr.filter(|p| rect.contains(*p)) {
                self.no_menu = true;
                self.mk.lasso = Some(vec![p]);
            }
        }
        if let Some(mut path) = self.mk.lasso.take() {
            self.no_menu = true;
            if ctx.input(|i| i.pointer.secondary_down()) {
                if let Some(p) = ptr {
                    if path.last().is_none_or(|l| l.distance(p) > 2.0) {
                        path.push(p);
                    }
                }
                self.mk.lasso = Some(path);
                ctx.request_repaint();
            } else {
                let from = path[0];
                let reach = path.iter().map(|p| p.distance(from)).fold(0.0, f32::max);
                if reach < 6.0 {
                    if self.editing() {
                        let ray = self.ray(rect, from);
                        self.extrude_to(scene, ray);
                    }
                } else {
                    self.lasso_select(scene, rect, &path, mods.shift);
                }
            }
        }
        let walking = self.walk_step(&ctx, cx.dt);
        if self.tool == Tool::ModelPaint {
            self.pm.textures = cx.shared.textures.iter().map(|t| (t.id, t.name.clone())).collect();
        }
        let (right_press, pressed, released, hovered) =
            if walking { (false, false, false, false) } else { (right_press, pressed, released, hovered) };
        let mut tool_down = down;
        let mut tool_pressed = pressed;
        if self.mk.keyed {
            if self.modal.is_some() {
                if right_press {
                    self.no_menu = true;
                    self.keyed_right_click(scene);
                    tool_down = false;
                    tool_pressed = false;
                } else {
                    tool_down = !(pressed || std::mem::take(&mut self.modal_confirm));
                    tool_pressed = false;
                }
            } else if right_press {
                self.no_menu = true;
                self.end_keyed();
            }
        }
        let cancelled = self.grab && ctx.input(|i| i.pointer.button_pressed(PointerButton::Secondary));
        if cancelled {
            self.cancel_modal(scene);
            self.no_menu = true;
        }
        if resp.dragged_by(PointerButton::Secondary) && !self.grab && self.mk.lasso.is_none() && !walking {
            let d = resp.drag_delta();
            if self.cam.view == ViewName::Persp {
                self.cam.orbit(d.x, d.y);
            } else {
                self.cam.pan(d.x, d.y, h);
            }
            if self.cam.view == ViewName::Persp && self.cam.through.is_none() {
                let k = |key| ctx.input(|i| i.key_down(key));
                let mut mv = Vec3::ZERO;
                if k(Key::W) {
                    mv.z += 1.0;
                }
                if k(Key::S) {
                    mv.z -= 1.0;
                }
                if k(Key::D) {
                    mv.x += 1.0;
                }
                if k(Key::A) {
                    mv.x -= 1.0;
                }
                if k(Key::E) {
                    mv.y += 1.0;
                }
                if k(Key::Q) {
                    mv.y -= 1.0;
                }
                if mv != Vec3::ZERO {
                    self.cam.fly(mv.normalize() * (if mods.shift { 24.0 } else { 8.0 }) * cx.dt.max(0.001));
                    ctx.request_repaint();
                }
            }
            if self.block.is_some() {
                self.block = None;
            }
        }
        if resp.dragged_by(PointerButton::Middle) {
            let d = resp.drag_delta();
            if self.kind == Kind::Model && mods.shift {
                self.cam.pan(d.x, d.y, h);
            } else if self.kind == Kind::Model && (mods.ctrl || mods.command) {
                self.cam.zoom(-d.y * 0.5);
            } else if self.kind == Kind::Model {
                if self.cam.view != ViewName::Persp {
                    self.cam.set_view(ViewName::Persp);
                }
                self.cam.orbit(d.x, d.y);
            } else {
                self.cam.pan(d.x, d.y, h);
            }
        }
        if self.mk.keyed && self.tool == Tool::LoopCut && self.modal.is_none() {
            let steps: i32 = ctx.input(|i| {
                i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() as i32 } else { 0 }).sum()
            });
            if steps != 0 {
                self.cut_n = (self.cut_n as i32 + steps).clamp(1, 64) as u32;
                self.loop_prev = None;
            }
        } else if self.keyed_bevel() {
            let steps: i32 = ctx.input(|i| {
                i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() as i32 } else { 0 }).sum()
            });
            if steps != 0 {
                self.bevel_segments(scene, steps);
            }
        } else if self.grab && self.soft_on && self.kind == Kind::Model {
            let steps: i32 = ctx.input(|i| {
                i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() as i32 } else { 0 }).sum()
            });
            self.resize_proportional(scene, steps);
        } else if hovered && self.mk.circle.is_none() {
            let sc = ctx.input(|i| i.smooth_scroll_delta.y);
            if sc != 0.0 && self.shelf_drag.is_none() {
                self.cam.zoom(sc);
            }
        }
        self.transient = HelperGeo::default();
        self.hud.clear();
        if scene.sync_linked() {
            scene.touch();
            self.key = (scene.sgen, scene.xgen);
        }
        if self.soft_on && self.kind == Kind::Model {
            if let Some(at) = self.gdrag.as_ref().map(|g| g.d.origin) {
                let (right, up) = (self.cam.right() * self.soft_radius, self.cam.up() * self.soft_radius);
                let ring: Vec<Vec3> = (0..=48)
                    .map(|k| {
                        let a = k as f32 / 48.0 * std::f32::consts::TAU;
                        at + right * a.cos() + up * a.sin()
                    })
                    .collect();
                for w in ring.windows(2) {
                    helpers::line(&mut self.transient.lines_top, w[0], w[1], [0.8, 0.8, 0.75, 0.7]);
                }
            }
        }
        if let Some(p) = self.mk.snap_mark.filter(|_| self.gdrag.is_some()) {
            let r = self.cam.pixel_scale(p, rect.height()) * 9.0;
            let (right, up) = (self.cam.right() * r, self.cam.up() * r);
            let ring = [p + right, p + up, p - right, p - up];
            for k in 0..4 {
                helpers::line(&mut self.transient.lines_top, ring[k], ring[(k + 1) % 4], [1.0, 0.85, 0.2, 1.0]);
            }
        }
        if self.view.helpers {
            self.draw_wires(scene);
        }
        self.overlay_geometry(scene);
        if self.editing() {
            if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| !o.mesh.marks.is_empty()) {
                let w = scene.world_of(o.id);
                for k in &o.mesh.marks {
                    let (Some(a), Some(b)) = (o.mesh.verts.get(k.a as usize), o.mesh.verts.get(k.b as usize)) else { continue };
                    let colour = if k.crease > 0.0 {
                        [0.93, 0.25, 0.85, 1.0]
                    } else if k.sharp {
                        [0.2, 0.85, 0.95, 1.0]
                    } else {
                        [0.35, 0.5, 1.0, 1.0]
                    };
                    helpers::line(
                        &mut self.transient.lines_top,
                        w.transform_point3(Vec3::from(*a)),
                        w.transform_point3(Vec3::from(*b)),
                        colour,
                    );
                }
            }
        }
        if self.editing() {
            if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)) {
                if !o.mesh.seams.is_empty() {
                    let w = scene.world_of(o.id);
                    for s in &o.mesh.seams {
                        if let (Some(a), Some(b)) = (o.mesh.verts.get(s[0] as usize), o.mesh.verts.get(s[1] as usize)) {
                            helpers::line(
                                &mut self.transient.lines_top,
                                w.transform_point3(Vec3::from(*a)),
                                w.transform_point3(Vec3::from(*b)),
                                [0.95, 0.2, 0.15, 1.0],
                            );
                        }
                    }
                }
            }
        }
        self.picker.rest = if self.sel.mode != Mode::Object { self.sel.active() } else { None };
        let in_rect = |p: Option<egui::Pos2>| p.filter(|p| rect.contains(*p));
        let aspect = w / h;
        if let Some(key) = self.shelf_drag.clone() {
            self.hud = "Drop to place - release over the viewport".into();
            if let Some(p) = in_rect(ptr) {
                self.ghost_preview(scene, &key, self.ray(rect, p));
            }
            if ctx.input(|i| i.pointer.any_released()) {
                if let Some(p) = in_rect(ptr) {
                    self.drop_shelf(scene, cx, &key, self.ray(rect, p));
                }
                self.shelf_drag = None;
            }
        }
        if self.modal.is_some() && !matches!(self.tool, Tool::Extrude | Tool::Inset | Tool::Bevel | Tool::LoopCut) {
            self.modal_cancel(scene);
        }
        self.vp_ppp = ppp;
        {
            let allowed = self.tool.modes();
            if !allowed.contains(&self.sel.mode)
                && self.sel.active().is_some_and(|i| scene.obj(i).is_some_and(|o| o.is_mesh()))
                && self.modal.is_none()
            {
                let m = allowed[0];
                self.set_mode(scene, m);
            }
        }
        if hovered {
            let icon = if self.modal.is_some() || self.gdrag.is_some() {
                Some(egui::CursorIcon::Grabbing)
            } else if matches!(self.tool, Tool::Select | Tool::Pose) {
                None
            } else {
                Some(egui::CursorIcon::Crosshair)
            };
            if let Some(i) = icon {
                ctx.set_cursor_icon(i);
            }
        }
        if self.sel.mode != Mode::Object {
            if let Some(id) = self.sel.active() {
                if let Some(o) = scene.obj(id).filter(|o| o.sym_x && o.is_mesh() && !o.mesh.verts.is_empty()) {
                    let (a, b) = BuildScene::local_bounds(o);
                    let w = scene.world_of(id);
                    let c = |y: f32, z: f32| w.transform_point3(Vec3::new(0.0, y, z));
                    let r = [c(a.y, a.z), c(b.y, a.z), c(b.y, b.z), c(a.y, b.z)];
                    for k in 0..4 {
                        helpers::line(&mut self.transient.lines_top, r[k], r[(k + 1) % 4], [0.45, 0.75, 1.0, 0.8]);
                    }
                }
            }
        }
        self.vp_shift = ctx.input(|i| i.modifiers.shift);
        if self.mat_drag.is_some() {
            self.drop_preview(scene, rect, ptr);
        }
        if self.shelf_drag.is_none() && self.mat_drag.is_none() && self.mk.circle.is_none() {
            match self.tool {
                Tool::Select | Tool::Pose => {
                    let pt = ui.painter_at(rect);
                    if !self.brush_handles(scene, rect, in_rect(ptr), hovered, pressed, down, &pt) {
                        self.select_input(scene, rect, ppp, ptr, hovered, pressed, down, released, mods);
                    }
                }
                Tool::Opening => self.opening_input(scene, rect, in_rect(ptr), hovered, pressed),
                Tool::Clip => {
                    let enter = ctx.input(|i| i.key_pressed(Key::Enter));
                    self.clip_input(scene, rect, in_rect(ptr), hovered, pressed, (enter, false, false, false));
                }
                Tool::Measure => {
                    let pt = ui.painter_at(rect);
                    self.measure_input(scene, rect, in_rect(ptr), hovered, pressed, &pt);
                }
                Tool::Poly => {
                    let k = ctx.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Backspace)));
                    self.poly_input(scene, rect, in_rect(ptr), hovered, pressed, k);
                }
                Tool::Brush => self.brush_input(scene, rect, in_rect(ptr), hovered, pressed, down, released, mods, cx.dt),
                Tool::Curve => self.curve_input(scene, rect, in_rect(ptr), hovered, pressed, down, released, mods),
                Tool::Annotate => self.annotate_input(scene, rect, in_rect(ptr), hovered, pressed, down, released, mods),
                Tool::Sculpt => self.sculpt_input(scene, cx, rect, in_rect(ptr), hovered, pressed, down, released, mods),
                Tool::Weights => self.weight_input(scene, rect, in_rect(ptr), hovered, pressed, down, released, mods),
                Tool::Scatter => self.scatter_input(scene, rect, in_rect(ptr), hovered, pressed, down, released, mods),
                Tool::Path => {
                    self.vp_alt = mods.alt;
                    let go = std::mem::take(&mut self.path_go);
                    let k = ctx.input(|i| (i.key_pressed(Key::Enter) || go, i.key_pressed(Key::Escape), i.key_pressed(Key::Backspace)));
                    self.path_input(scene, rect, in_rect(ptr), hovered, pressed, k);
                }
                Tool::Block | Tool::Room | Tool::Fog => self.block_input(scene, rect, ptr, hovered, pressed, down, released),
                Tool::Bone => {
                    if !self.bone_follow(scene, rect, ptr, pressed && hovered) {
                        self.bone_input(scene, rect, ptr, hovered, pressed, down, released)
                    }
                }
                Tool::ModelPaint => {
                    if self.kind == Kind::Model && self.pm.tool != paintmore::TexTool::Brush {
                        let over = ui.painter_at(rect);
                        self.texture_tool_input(scene, cx, rect, ptr, hovered, pressed, down, released, mods, &over)
                    } else {
                        self.mpaint_input(scene, cx, rect, ptr, hovered, pressed, down, released, mods)
                    }
                }
                Tool::Knife => self.knife_input(scene, rect, in_rect(ptr), hovered, pressed, released, mods),
                Tool::Hole => self.hole_input(scene, rect, in_rect(ptr), hovered, pressed, down),
                Tool::Extrude => self.face_drag_input(
                    scene,
                    rect,
                    if self.mk.keyed && self.modal.is_some() { ptr } else { in_rect(ptr) },
                    hovered,
                    tool_pressed,
                    tool_down,
                    tools::DragKind::Extrude,
                ),
                Tool::Inset => self.face_drag_input(
                    scene,
                    rect,
                    if self.mk.keyed && self.modal.is_some() { ptr } else { in_rect(ptr) },
                    hovered,
                    tool_pressed,
                    tool_down,
                    tools::DragKind::Inset,
                ),
                Tool::Bevel => self.bevel_input(
                    scene,
                    rect,
                    ppp,
                    if self.mk.keyed && self.modal.is_some() { ptr } else { in_rect(ptr) },
                    hovered,
                    tool_pressed,
                    tool_down,
                ),
                Tool::LoopCut => self.loop_input(
                    scene,
                    rect,
                    ppp,
                    if self.mk.keyed && self.modal.is_some() { ptr } else { in_rect(ptr) },
                    hovered,
                    tool_pressed,
                    tool_down,
                ),
                Tool::Subdivide => self.subdivide_input(scene, rect, in_rect(ptr), hovered, pressed, mods),
                Tool::Collider => self.collider_input(scene, rect, in_rect(ptr), hovered, pressed),
                Tool::Merge => self.merge_input(scene, rect, ppp, in_rect(ptr), hovered, pressed, released),
                Tool::Separate => self.separate_input(scene, rect, in_rect(ptr), hovered, pressed),
                Tool::Mirror => self.mirror_input(scene, rect, in_rect(ptr), hovered, pressed),
                Tool::Linked => self.linked_input(scene, rect, in_rect(ptr), hovered, pressed, mods),
                Tool::Light => {
                    if pressed && hovered {
                        if let Some(p) = in_rect(ptr) {
                            if let Some(pt) = self.point_under(scene, self.ray(rect, p)) {
                                let k = self.light_kind;
                                let pl = self.place(pt, 0.0);
                                ops::add_entity(scene, &mut self.sel, k, &pl);
                                self.commit(scene, "add light");
                            }
                        }
                    }
                }
                Tool::Camera => {
                    if pressed && hovered {
                        if let Some(p) = in_rect(ptr) {
                            if let Some(pt) = self.point_under(scene, self.ray(rect, p)) {
                                let q = Quat::from_mat4(&self.cam.view_matrix().inverse());
                                let e = q.to_euler(glam::EulerRot::XYZ);
                                ops::add_camera(scene, &mut self.sel, pt, Vec3::new(e.0, e.1, e.2));
                                self.commit(scene, "add camera");
                            }
                        }
                    }
                }
                Tool::TexPaint => {
                    if pressed && hovered {
                        if let Some(p) = in_rect(ptr) {
                            if let Some(hit) = self.pick_obj(scene, self.ray(rect, p)) {
                                if let Some(fi) = hit.face {
                                    let mat = self.active_mat;
                                    let clip = self.lv.tx_clip;
                                    if let Some(o) = scene.obj_mut(hit.id) {
                                        if o.is_mesh() {
                                            if mods.alt {
                                                let f = &o.mesh.faces[fi as usize];
                                                if let Some(m) = f.m {
                                                    self.active_mat = Some(m);
                                                }
                                                self.lv.tx_clip = Some((f.m, f.tx));
                                                self.toast("Picked texture and mapping (Ctrl+click stamps both)");
                                            } else {
                                                let stamp = (mods.ctrl || mods.command).then_some(clip).flatten();
                                                let m = o.mesh_mut();
                                                let put = |f: &mut emesh::Face| match stamp {
                                                    Some((cm, tx)) => {
                                                        f.m = cm.or(mat);
                                                        f.tx = emesh::Tx { auto: true, ..tx };
                                                    }
                                                    None => f.m = mat,
                                                };
                                                if mods.shift {
                                                    for f in m.faces.iter_mut() {
                                                        put(f);
                                                    }
                                                } else {
                                                    put(&mut m.faces[fi as usize]);
                                                }
                                                scene.touch();
                                                self.commit(scene, "paint texture");
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Tool::VPaint if self.kind == Kind::Model => {
                    let over = ui.painter_at(rect);
                    self.vpaint_input(scene, rect, ptr, hovered, pressed, down, released, mods, &over)
                }
                Tool::VPaint => {
                    if (pressed && hovered) || (self.painting && down) {
                        if let Some(p) = in_rect(ptr) {
                            if pressed {
                                self.painting = true;
                            }
                            if let Some(hit) = self.pick_obj(scene, self.ray(rect, p)) {
                                if scene.obj(hit.id).is_some_and(|o| o.is_mesh()) {
                                    let target = if mods.alt { [1.0; 3] } else { render::lin3(self.paint_color) };
                                    let st = self.paint_strength * if mods.shift { -1.0 } else { 1.0 };
                                    let tgt = if mods.shift { [1.0; 3] } else { target };
                                    ops::paint_at(scene, hit.id, hit.point, self.paint_radius, tgt, st.abs() * 0.5);
                                }
                            }
                        }
                    }
                    if released && self.painting {
                        self.painting = false;
                        self.commit(scene, "vertex paint");
                    }
                }
            }
        }
        if self.mk.keyed {
            if self.modal.is_some() {
                self.mk.keyed_had_modal = true;
                if !self.modal_num.is_empty() {
                    ctx.request_repaint();
                }
            } else if self.mk.keyed_had_modal || !matches!(self.tool, Tool::LoopCut) {
                self.end_keyed();
            }
            if self.tool == Tool::LoopCut && self.modal.is_none() && self.mk.keyed && self.hud.is_empty() {
                self.hud = format!(
                    "Loop cut: {} cut{}   ·   hover an edge, wheel changes the number, click to cut, Esc cancels",
                    self.cut_n,
                    if self.cut_n == 1 { "" } else { "s" }
                );
            }
        }
        if self.kind == Kind::Model {
            self.keep_hidden_in_edit_only(scene);
        }
        self.weight_overlay(scene);
        self.block_preview(scene);
        if self.kind == Kind::Level {
            self.draw_links(scene);
            self.draw_walkable(scene);
        }
        if !self.lv.check.leak.is_empty() {
            let l = self.lv.check.leak.clone();
            for w in l.windows(2) {
                helpers::line(&mut self.transient.lines_top, w[0], w[1], [1.0, 0.2, 0.15, 1.0]);
            }
        }
        if let Some(b) = &self.bone {
            helpers::line(&mut self.transient.lines_top, b.head, b.tail, [1.0, 0.54, 0.16, 1.0]);
            self.hud = format!("bone {:.2}", b.head.distance(b.tail));
        }
        let px = ((w * ppp) as u32, (h * ppp) as u32);
        let playback = self.phys.preview_scene(scene);
        if playback.is_some() {
            self.hud = "Playing back the simulation   ·   Stop preview in the Physics panel to edit".into();
        }
        let fp = render::FrameParams {
            scene: playback.as_deref().unwrap_or(scene),
            shared: &*cx.shared,
            cam: &self.cam,
            px,
            view: &self.view,
            sel: &self.sel,
            work_y: self.work_y,
            hover: self.hover,
            transient: &self.transient,
        };
        let tex = self.r.render(&fp);
        if self.r.animating() {
            ctx.request_repaint();
        }
        for wn in render::take_warnings() {
            self.toast(wn);
        }
        if self.selftest == 1 && self.rendered {
            self.selftest = 2;
            ctx.request_repaint();
        } else if self.selftest == 2 && px.0 > 200 && px.1 > 200 {
            self.selftest = 3;
            let vis = self.r.box_select_objects(scene, &self.cam, px, [0.0, 0.0, px.0 as f32, px.1 as f32], true);
            let n = scene.objects.iter().enumerate().filter(|(i, o)| o.is_mesh() && vis[*i]).count();
            let none = self.r.box_select_objects(scene, &self.cam, px, [0.0, 0.0, 3.0, 3.0], true).iter().filter(|b| **b).count();
            let vis_only =
                self.r.box_select_objects(scene, &self.cam, px, [0.0, 0.0, px.0 as f32, px.1 as f32], false).iter().filter(|b| **b).count();
            println!("selftest: object box select by geometry: x-ray {n} meshes, visible-only {vis_only}, tiny corner rect {none}");
            assert!(vis_only <= n);
            if scene.objects.iter().filter(|o| o.is_mesh() && o.visible).count() == self.selftest_shown {
                assert!(n > 5 && vis_only > 0);
            }
            if crate::dev_env("KILN_SELALL").is_ok() {
                let ids: Vec<ObjId> = scene.objects.iter().filter(|o| o.is_mesh()).map(|o| o.id).collect();
                self.sel.set_objs(ids, scene);
            }
            ctx.request_repaint();
        } else if self.selftest == 3 {
            self.selftest = 4;
            println!("selftest: outline edges for {} selected objects (no 48 cap): {}", self.sel.objs.len(), self.r.outline_edges());
            if crate::dev_env("KILN_SELALL").is_ok() {
                assert!(self.sel.objs.len() > 20 && self.r.outline_edges() > 100);
            }
        }
        let painter = ui.painter_at(rect);
        if let Some(t) = tex {
            painter.image(t, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
            self.rendered = true;
        }
        if let Some((org, basis)) = self.gizmo_frame(scene) {
            let view = gizmo::GView { cam: &self.cam, size: Vec2::new(w, h), origin: org, basis };
            let active = self.gdrag.as_ref().map(|g| g.d.handle);
            gizmo::draw(&painter, rect, self.gizmo_mode, &view, self.gizmo_hover, active, self.view.zup);
        }
        if self.tool == Tool::Knife {
            self.knife_draw(scene, &painter, rect);
        }
        self.overlay_labels(scene, rect, &painter);
        if let Some(path) = &self.mk.lasso {
            for w in path.windows(2) {
                painter.line_segment([w[0], w[1]], egui::Stroke::new(1.5, crate::theme::DECORATION));
            }
            if path.len() > 2 {
                painter.line_segment([path[path.len() - 1], path[0]], egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 90)));
            }
        }
        if self.kind == Kind::Model {
            self.draw_cursor(rect, &painter);
            self.circle_input(scene, rect, &ctx, &painter);
        }
        if let (Some(t), Some(p)) = (self.mat_drag, ptr) {
            if let Some(img) = (t != u32::MAX).then(|| self.thumb(&ctx, cx.shared, t)).flatten() {
                ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("mat_drag"))).image(
                    img,
                    Rect::from_center_size(p, vec2(44.0, 44.0)),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    crate::theme::a(crate::theme::TEXT, 220),
                );
            }
        }
        if self.tool == Tool::Merge {
            self.merge_draw(scene, &painter, rect, in_rect(ptr));
        }
        if let (Some(s), Some(p)) = (self.box_start, ptr) {
            if self.gdrag.is_none() && down && s.distance(p) > 5.0 {
                let r = Rect::from_two_pos(s, p);
                painter.rect(
                    r,
                    0.0,
                    crate::theme::a(crate::theme::ACCENT, 22),
                    egui::Stroke::new(1.0, crate::theme::ACCENT),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let _ = aspect;
        if !self.hud.is_empty() {
            painter.text(
                rect.center_top() + vec2(0.0, 12.0),
                Align2::CENTER_TOP,
                &self.hud,
                egui::FontId::proportional(crate::theme::text::BODY),
                crate::theme::DECORATION,
            );
        }
        self.axis_widget(ui, rect);
        if !self.grab && !self.no_menu && !self.mk.keyed && self.mk.circle.is_none() && !mods.shift {
            resp.context_menu(|ui| if self.kind == Kind::Model { self.context_items(ui, scene, cx) } else { self.view_menu(ui, scene) });
        }
        if ctx.input(|i| i.pointer.any_released()) && !cancelled {
            self.no_menu = false;
        }
        if let Some(at) = self.add_menu {
            let mut add: Option<&'static str> = None;
            let mut tool: Option<Tool> = None;
            let area = egui::Area::new(egui::Id::unique("build_add")).fixed_pos(at).order(egui::Order::Foreground).show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(170.0);
                    ui.label(egui::RichText::new("Add").strong());
                    ui.separator();
                    ui.label(egui::RichText::new("Mesh").small().color(crate::theme::TEXT_MUTED));
                    for (l, k) in [
                        ("Cube", "box"),
                        ("Plane", "plane"),
                        ("Cylinder", "cylinder"),
                        ("Cone", "cone"),
                        (if self.kind == Kind::Model { "UV Sphere" } else { "Sphere" }, "sphere"),
                        ("Torus", "torus"),
                        ("Pyramid", "pyramid"),
                        ("Dome", "dome"),
                        ("Tube", "tube"),
                        ("Wedge", "wedge"),
                        ("Prism", "prism"),
                    ] {
                        if crate::theme::btn_any(ui, l).clicked() {
                            add = Some(k);
                        }
                    }
                    ui.separator();
                    for (l, t) in [("Bone", Tool::Bone), ("Light", Tool::Light), ("Camera", Tool::Camera)] {
                        if crate::theme::btn_any(ui, l).clicked() {
                            tool = Some(t);
                        }
                    }
                });
            });
            let outside =
                ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)));
            if let Some(k) = add {
                let at = if self.kind == Kind::Model { self.mk.cursor } else { Vec3::ZERO };
                let pl = ops::Place { x: at.x, y: at.y, z: at.z, rot_y: 0.0, snap: self.snap && self.kind == Kind::Level };
                let mt = self.active_mat;
                if ops::add_primitive(scene, &mut self.sel, cx.shared, k, &pl, mt).is_some() {
                    self.as_model_primitive(scene, k);
                }
                self.add_menu = None;
            } else if let Some(t) = tool {
                self.set_tool(t);
                self.add_menu = None;
            } else if outside {
                self.add_menu = None;
            }
        }
        self.ctrl_held = mods.ctrl || mods.command;
        if self.kind == Kind::Model {
            self.adjust_panel(scene, &ctx);
            self.model_popups(scene, cx, &ctx);
        }
        if let Some((t, at)) = &self.toast {
            if at.elapsed().as_secs_f32() < 3.0 {
                let r = Rect::from_center_size(rect.center_bottom() - vec2(0.0, 80.0), vec2(8.0 * t.len() as f32 + 24.0, 26.0));
                painter.rect_filled(r, 5.0, crate::theme::a(crate::theme::BACKGROUND, 200));
                painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    t,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    crate::theme::TEXT,
                );
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            } else {
                self.toast = None;
            }
        }
    }

    fn knife_snap(&self, scene: &BuildScene, id: ObjId, hit: &picker::PickHit, rect: Rect, cursor: egui::Pos2, mid: bool) -> Option<Vec3> {
        let o = scene.obj(id)?;
        let f = o.mesh.faces.get(hit.face? as usize)?;
        let w = scene.world_of(id);
        let lp = w.inverse().transform_point3(hit.point);
        let size = Vec2::new(rect.width(), rect.height());
        let cur = Vec2::new(cursor.x - rect.min.x, cursor.y - rect.min.y);
        let near =
            f.v.iter()
                .map(|v| emesh::v3(o.mesh.verts[*v as usize]))
                .map(|p| (self.cam.project(w.transform_point3(p), size).0.distance(cur), p))
                .min_by(|a, b| a.0.total_cmp(&b.0))?;
        if near.0 < 12.0 {
            return Some(near.1);
        }
        let l = f.v.len();
        (0..l)
            .map(|i| {
                let (a, b) = (emesh::v3(o.mesh.verts[f.v[i] as usize]), emesh::v3(o.mesh.verts[f.v[(i + 1) % l] as usize]));
                let e = b - a;
                let t = if mid { 0.5 } else { ((lp - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0) };
                let d = (a + e * ((lp - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0)).distance(lp);
                (d, a + e * t)
            })
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|x| x.1)
    }
    pub(super) fn grab_ready(&self, scene: &BuildScene) -> bool {
        match self.sel.mode {
            Mode::Object => !self.sel.objs.is_empty(),
            _ => self.sel.active().and_then(|i| scene.obj(i)).is_some_and(|o| !self.sel.sel_verts(&o.mesh).is_empty()),
        }
    }
    fn begin_free_move(&mut self, scene: &BuildScene, rect: Rect, p: egui::Pos2) {
        let Some((org, _)) = self.gizmo_frame(scene) else { return };
        let size = Vec2::new(rect.width(), rect.height());
        let f = self.cam.forward();
        let r = f.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let u = r.cross(f);
        let keep = self.gizmo_mode;
        self.gizmo_mode = GizmoMode::Translate;
        let cam = self.cam.clone();
        let v = gizmo::GView { cam: &cam, size, origin: org, basis: [r, u, f] };
        let ray = self.ray(rect, p);
        self.begin_gizmo(scene, gizmo::Handle::Plane(2), &v, ray, Vec2::new(p.x - rect.min.x, p.y - rect.min.y));
        self.gizmo_mode = keep;
        if let Some(g) = &mut self.gdrag {
            g.free = true;
        }
    }
    fn knife_near_edge(&self, scene: &BuildScene, id: ObjId, rect: Rect, p: egui::Pos2, mid: bool) -> Option<Vec3> {
        let o = scene.obj(id)?;
        let w = scene.world_of(id);
        let eye = w.inverse().transform_point3(self.cam.eye());
        let size = Vec2::new(rect.width(), rect.height());
        let cur = Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
        let mut best: Option<(f32, Vec3)> = None;
        for f in &o.mesh.faces {
            if (o.mesh.face_center(f) - eye).dot(o.mesh.face_normal(f)) >= 0.0 {
                continue;
            }
            let l = f.v.len();
            for i in 0..l {
                let (a, b) = (emesh::v3(o.mesh.verts[f.v[i] as usize]), emesh::v3(o.mesh.verts[f.v[(i + 1) % l] as usize]));
                let (sa, sb) = (self.cam.project(w.transform_point3(a), size).0, self.cam.project(w.transform_point3(b), size).0);
                let e = sb - sa;
                let t = ((cur - sa).dot(e) / e.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let d = (sa + e * t).distance(cur);
                if d < 14.0 && best.is_none_or(|x| d < x.0) {
                    best = Some((d, a.lerp(b, if mid { 0.5 } else { t })));
                }
            }
        }
        best.map(|x| x.1)
    }
    fn knife_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        released: bool,
        mods: egui::Modifiers,
    ) {
        self.knife_hover = None;
        let Some(p) = ptr else { return };
        let ray = self.ray(rect, p);
        let active = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh()));
        let Some(id) = active else {
            if pressed && hovered {
                if let Some(h) = self.pick_obj(scene, ray) {
                    if scene.obj(h.id).is_some_and(|o| o.is_mesh()) {
                        self.sel.set_objs(vec![h.id], scene);
                        self.set_mode(scene, Mode::Edge);
                    }
                }
            }
            return;
        };
        if self.sel.mode == Mode::Object {
            self.set_mode(scene, Mode::Edge);
        }
        if let Some(h) = self.picker.pick_object(scene, id, ray.0, ray.1) {
            self.knife_hover = self.knife_snap(scene, id, &h, rect, p, mods.shift);
        }
        if self.knife_hover.is_none() {
            self.knife_hover = self.knife_near_edge(scene, id, rect, p, mods.shift);
        }
        if pressed && hovered {
            if let Some(h) = self.knife_hover {
                if self.knife.last().is_none_or(|l| l.distance(h) > 1e-5) {
                    self.knife.push(h);
                }
            }
        }
        if pressed && hovered {
            self.knife_press = Some(p);
        }
        if released {
            if let Some(s) = self.knife_press.take() {
                if s.distance(p) > 8.0 && self.knife.len() == 1 {
                    if let Some(h) = self.knife_hover {
                        if self.knife[0].distance(h) > 1e-5 {
                            self.knife.push(h);
                            self.knife_finish(scene);
                            return;
                        }
                    }
                }
            }
        }
        if !self.knife.is_empty() {
            self.hud = format!("Knife: {} points. Enter cuts, Esc cancels", self.knife.len());
        }
    }
    fn drop_preview(&mut self, scene: &BuildScene, rect: Rect, ptr: Option<egui::Pos2>) {
        let Some(p) = ptr.filter(|p| rect.contains(*p)) else { return };
        let Some(h) = self.pick_obj(scene, self.ray(rect, p)) else { return };
        let Some(o) = scene.obj(h.id).filter(|o| o.is_mesh()) else { return };
        let w = scene.world_of(h.id);
        let shift = self.vp_shift;
        let c = [1.0, 0.62, 0.2, 1.0];
        let mut wire = |f: &emesh::Face| {
            let l = f.v.len();
            for i in 0..l {
                let (a, b) = (emesh::v3(o.mesh.verts[f.v[i] as usize]), emesh::v3(o.mesh.verts[f.v[(i + 1) % l] as usize]));
                helpers::line(&mut self.transient.lines_top, w.transform_point3(a), w.transform_point3(b), c);
            }
        };
        if shift {
            if let Some(f) = h.face.and_then(|f| o.mesh.faces.get(f as usize)) {
                wire(f);
            }
        } else {
            for f in &o.mesh.faces {
                wire(f);
            }
        }
        self.hud = if shift { format!("Drop on this face of {}", o.name) } else { format!("Drop on {} (Shift: one face)", o.name) };
    }
    fn knife_finish(&mut self, scene: &mut BuildScene) {
        let pts = std::mem::take(&mut self.knife);
        if pts.len() < 2 {
            self.toast("Knife: click at least two points");
            return;
        }
        let Some(id) = self.sel.active() else { return };
        if scene.obj(id).is_none() {
            return;
        }
        let eye = scene.world_of(id).inverse().transform_point3(self.cam.eye());
        self.run(scene, |s, sel| ops::knife(s, sel, &pts, eye));
    }
    fn knife_draw(&self, scene: &BuildScene, painter: &egui::Painter, rect: Rect) {
        let Some(id) = self.sel.active() else { return };
        if scene.obj(id).is_none() {
            return;
        }
        let w = scene.world_of(id);
        let size = Vec2::new(rect.width(), rect.height());
        let sc = |p: Vec3| {
            let s = self.cam.project(w.transform_point3(p), size).0;
            pos2(rect.min.x + s.x, rect.min.y + s.y)
        };
        let col = crate::theme::DECORATION;
        let mut prev: Option<egui::Pos2> = None;
        for p in self.knife.iter().chain(self.knife_hover.iter()) {
            let q = sc(*p);
            if let Some(a) = prev {
                painter.line_segment([a, q], egui::Stroke::new(1.5, col));
            }
            painter.circle_filled(q, 3.5, col);
            prev = Some(q);
        }
    }

    fn axis_widget(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let c = rect.right_top() + vec2(-40.0, 40.0);
        let v = self.cam.view_matrix();
        let mut items: Vec<(f32, egui::Vec2, &str, ViewName, Color32, bool)> = vec![];
        let (x, red, green, blue) =
            ((Vec3::X, "X", ViewName::Right, ViewName::Left), gizmo::axis_color(0), gizmo::axis_color(1), gizmo::axis_color(2));
        let axes = if self.view.zup {
            [
                (x.0, x.1, x.2, x.3, red),
                (Vec3::Y, "Z", ViewName::Top, ViewName::Bottom, blue),
                (Vec3::NEG_Z, "Y", ViewName::Back, ViewName::Front, green),
            ]
        } else {
            [
                (x.0, x.1, x.2, x.3, red),
                (Vec3::Y, "Y", ViewName::Top, ViewName::Bottom, green),
                (Vec3::Z, "Z", ViewName::Front, ViewName::Back, blue),
            ]
        };
        for (a, name, pos, neg, col) in axes {
            let d = v.transform_vector3(a);
            items.push((d.z, vec2(d.x, -d.y) * 26.0, name, pos, col, true));
            items.push((-d.z, vec2(-d.x, d.y) * 26.0, "", neg, col, false));
        }
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        let p = ui.painter_at(rect);
        let mut pick = None;
        let bg = Rect::from_center_size(c, vec2(72.0, 72.0));
        let any = ui.rect_contains_pointer(bg);
        if any {
            p.circle_filled(c, 36.0, crate::theme::a(crate::theme::BACKGROUND, 90));
        }
        for (i, (_, off, name, view, col, front)) in items.iter().enumerate() {
            let at = c + *off;
            if *front {
                p.line_segment([c, at], egui::Stroke::new(1.5, *col));
            }
            let r = ui.interact(Rect::from_center_size(at, vec2(16.0, 16.0)), ui.scope_id().with(("axis", i)), egui::Sense::click());
            let hot = r.hovered();
            p.circle_filled(at, if *front { 7.5 } else { 5.0 }, if *front || hot { *col } else { col.gamma_multiply(0.45) });
            if hot {
                p.circle_stroke(at, 8.5, egui::Stroke::new(1.0, crate::theme::TEXT));
            }
            if !name.is_empty() {
                p.text(at, Align2::CENTER_CENTER, *name, egui::FontId::proportional(crate::theme::text::SMALL), crate::theme::BACKGROUND);
            }
            if r.on_hover_text(view.label()).clicked() {
                pick = Some(*view);
            }
        }
        if let Some(v) = pick {
            self.cam.set_view(v);
        }
    }
    fn view_menu(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        ui.set_min_width(190.0);
        let edit = self.sel.mode != Mode::Object;
        let n = if edit { self.sel.sub_count() } else { self.sel.objs.len() };
        let row = |ui: &mut egui::Ui, on: bool, l: &str, k: &str| {
            ui.add_enabled(on, egui::Button::new(l).shortcut_text(k)).on_disabled_hover_text("Select something first").clicked()
        };
        if edit {
            if row(ui, n > 0, "Move", "G") {
                self.grab_req = true;
                ui.close();
            }
            if row(ui, n > 0, "Fill", "") {
                let m = self.active_mat;
                self.run(scene, |s, sel| ops::fill_selection(s, sel, m));
                ui.close();
            }
            if row(ui, n > 0, "Dissolve", "") {
                self.run(scene, |s, sel| ops::dissolve_selection(s, sel));
                ui.close();
            }
            if row(ui, n > 0, "Delete", "X") {
                self.run(scene, |s, sel| ops::delete_selection(s, sel));
                ui.close();
            }
            ui.separator();
            if row(ui, n > 0, "Select linked", "L") {
                ops::select_linked(scene, &mut self.sel);
                ui.close();
            }
            if row(ui, n > 0, "Grow selection", "=") {
                ops::grow(scene, &mut self.sel);
                ui.close();
            }
            if row(ui, true, "Invert selection", "Ctrl+I") {
                ops::invert(scene, &mut self.sel);
                ui.close();
            }
            ui.separator();
            if row(ui, true, "Back to object mode", "Tab") {
                self.set_tool(Tool::Select);
                self.set_mode(scene, Mode::Object);
                ui.close();
            }
        } else {
            if row(ui, n > 0, "Move", "G") {
                self.grab_req = true;
                ui.close();
            }
            if row(ui, n > 0, "Duplicate and move", "Shift+D") {
                self.run(scene, |s, sel| ops::duplicate(s, sel));
                self.grab_req = true;
                ui.close();
            }
            if row(ui, n > 0, "Rename", "F2") {
                self.begin_rename(scene);
                ui.close();
            }
            if row(ui, n > 0, "Delete", "X") {
                self.run(scene, |s, sel| ops::delete_selection(s, sel));
                ui.close();
            }
            ui.separator();
            if row(ui, n > 0, "Edit mesh", "Tab") {
                self.set_mode(scene, Mode::Face);
                ui.close();
            }
            if row(ui, n > 0, "Hide", "H") {
                for id in self.sel.objs.clone() {
                    if let Some(o) = scene.obj_mut(id) {
                        o.visible = false;
                    }
                }
                scene.touch();
                self.commit(scene, "hide");
                ui.close();
            }
            if row(ui, n > 0 || self.iso.is_some(), if self.iso.is_some() { "Exit isolate" } else { "Isolate" }, "/") {
                self.toggle_isolate(scene);
                ui.close();
            }
        }
        ui.separator();
        if row(ui, true, "Frame", "F") {
            self.focus(scene);
            ui.close();
        }
        if row(ui, true, if self.quad { "One view" } else { "Four views" }, "Alt+Q") {
            self.toggle_quad();
            ui.close();
        }
    }
    pub(super) fn toggle_quad(&mut self) {
        self.quad = !self.quad;
        if self.quad {
            let mk = |v: ViewName, c: &Cam| {
                let mut k = c.clone();
                k.set_view(v);
                k
            };
            let cam = self.cam.clone();
            self.panes = [mk(ViewName::Top, &cam), mk(ViewName::Front, &cam), mk(ViewName::Right, &cam), {
                let mut k = cam.clone();
                if k.view != ViewName::Persp {
                    k.set_view(ViewName::Persp);
                }
                k
            }];
            self.pane = 3;
            self.cam = self.panes[3].clone();
        }
    }
    pub(super) fn toggle_isolate(&mut self, scene: &mut BuildScene) {
        match self.iso.take() {
            Some(saved) => {
                for (id, v) in saved {
                    if let Some(o) = scene.obj_mut(id) {
                        o.visible = v;
                    }
                }
            }
            None => {
                if self.sel.objs.is_empty() {
                    return;
                }
                self.iso = Some(scene.objects.iter().map(|o| (o.id, o.visible)).collect());
                let keep = self.sel.objs.clone();
                for o in scene.objects.iter_mut() {
                    if o.is_mesh() && !keep.contains(&o.id) {
                        o.visible = false;
                    }
                }
            }
        }
        scene.touch();
        self.key = (scene.sgen, scene.xgen);
    }
    pub(super) fn begin_rename(&mut self, scene: &BuildScene) {
        if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)) {
            self.rename = Some(o.name.clone());
        }
    }
    pub(super) fn rename_popup_pub(&mut self, ctx: &egui::Context, scene: &mut BuildScene) {
        let Some(mut n) = self.rename.take() else { return };
        let at = self.vp_rect.center_top() + vec2(-120.0, 40.0);
        let (mut done, mut cancel) = (false, false);
        egui::Area::new(egui::Id::unique("rename")).fixed_pos(at).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label("Rename");
                let r = ui.add(egui::TextEdit::singleline(&mut n).desired_width(220.0));
                r.request_focus();
                done = ui.input(|i| i.key_pressed(Key::Enter));
                cancel = ui.input(|i| i.key_pressed(Key::Escape));
            });
        });
        if done {
            if let Some(id) = self.sel.active() {
                let u = scene.unique_name(&n, Some(id));
                if let Some(o) = scene.obj_mut(id) {
                    o.name = u;
                }
                scene.reindex();
                scene.touch();
                self.commit(scene, "rename");
            }
        } else if !cancel {
            self.rename = Some(n);
        }
    }
    pub(super) fn history_window(&mut self, ctx: &egui::Context, scene: &mut BuildScene) {
        if !self.history {
            return;
        }
        let mut open = true;
        let mut go = None;
        egui::Window::new("History")
            .open(&mut open)
            .default_size(vec2(240.0, 320.0))
            .default_pos(self.vp_rect.right_top() + vec2(-260.0, 40.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                    for (i, s) in self.undo.iter().enumerate() {
                        if ui.selectable_label(i == self.undo_idx, &s.label).on_hover_text("Go back to this point").clicked() {
                            go = Some(i);
                        }
                    }
                });
            });
        self.history = open;
        if let Some(i) = go {
            self.undo_idx = i;
            self.restore(scene, i);
        }
    }
    pub(super) fn run_named(&mut self, id: &str, scene: &mut BuildScene) {
        if let Some(t) = id.strip_prefix("tool:") {
            if let Some(t) = TOOLS.iter().find(|x| x.name() == t).copied() {
                self.set_tool(t);
            }
            return;
        }
        match id {
            "animate" => self.workspace(scene, 6),
            "modelling" => self.leave_animate(scene),
            "quad" => self.toggle_quad(),
            "frame" => self.focus(scene),
            "history" => self.history = !self.history,
            "uv" => self.uv.open = !self.uv.open,
            "isolate" => self.toggle_isolate(scene),
            "undo" => self.do_undo(scene),
            "redo" => self.do_redo(scene),
            "rename" => self.begin_rename(scene),
            "wire" => self.view.wire = !self.view.wire,
            "snap" => self.snap = !self.snap,
            "recalc" => self.run(scene, |s, sel| ops::recalc_selection(s, sel)),
            "fill" => {
                let m = self.active_mat;
                self.run(scene, |s, sel| ops::fill_selection(s, sel, m));
            }
            "bridge" => self.run(scene, |s, sel| ops::bridge_selection(s, sel)),
            "dissolve" => self.run(scene, |s, sel| ops::dissolve_selection(s, sel)),
            _ => {}
        }
    }
    fn coach(&self, scene: &BuildScene) -> (String, String) {
        let m = self.sel.mode;
        let n = self.sel.sub_count();
        let o = self.sel.active().and_then(|i| scene.obj(i));
        match self.tool {
            Tool::Clip => ("Clip".into(), "Select brushes, then click 2 points in a flat view (or 3 on surfaces). Tab: which side stays. Enter cuts, Backspace removes a point.".into()),
            Tool::Measure => ("Measure".into(), "Click two points: the distance and its x / y / z parts show in the view.".into()),
            Tool::Poly => ("Poly shape".into(), "Click the outline on the floor (any shape), Enter or a click on the first point raises it to the height above.".into()),
            Tool::Annotate => ("Annotate".into(), "Drag to write or sketch on the model. Notes are saved with the scene and never exported. Ctrl drag rubs out.".into()),
            Tool::Curve => ("Edit curve".into(), "Click a point or a handle and drag it. E extrudes, Ctrl click adds a point, V changes the handle type, C closes, X deletes, [ ] thickness, Tab leaves.".into()),
            Tool::Brush => ("Sculpt mesh".into(), "Drag on a mesh. Ctrl reverses the brush, Shift smooths, [ ] changes the size. Turn on Dynamic detail, or Remesh, when there are too few faces.".into()),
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
            Tool::Room => ("Room".into(), "Drag the floor plan, then click for the height. Solid walls, floor and ceiling (thickness and ceiling in the options bar).".into()),
            Tool::Bone => ("Bone".into(), "Drag to draw, E extrudes from the tip, Shift+D duplicates, X deletes. Ctrl+P parents bones to the active one.".into()),
            Tool::Pose => ("Pose".into(), "Click a bone, W moves, E rotates. Alt+R and Alt+G clear. Ctrl+C, Ctrl+V, Ctrl+Shift+V copy and paste.".into()),
            Tool::Light => (format!("Light: {}", self.light_kind), "Click a surface to drop a light. Shift+L cycles omni / spot / sun / area.".into()),
            Tool::Camera => ("Camera".into(), "Click to place a camera facing where the view looks. Use 'Look through' in the inspector.".into()),
            Tool::TexPaint => ("Texture brush".into(), "Pick a texture in the Textures shelf below, click faces to paint. Shift = whole object, Alt = pick.".into()),
            Tool::ModelPaint => ("Paint ON MODEL".into(), "Drag on the model to paint into its texture (GPU). Alt = pick color, [ ] brush size, Ctrl+Z undo. Needs 'Unwrap + create texture' (Material tab).".into()),
            Tool::Weights => ("Weight paint".into(), "Drag to paint the chosen bone. Shift blurs, Ctrl takes away, Alt+click picks a bone, [ ] size.".into()),
            Tool::VPaint => ("Vertex color".into(), if self.kind == Kind::Model { "Drag to paint the points of a mesh. Brushes and blend modes are above. Shift blurs, Alt paints white, Shift X picks a colour.".into() } else { "Drag over a mesh to paint. Shift lightens, Alt resets. Color in Material > Vertex color.".into() }),
            Tool::Select => if self.kind == Kind::Model && !o.is_some_and(|o| o.cutter) { let name = if m == Mode::Object { o.map_or_else(|| "Object mode".to_string(), |o| o.name.clone()) } else { format!("{n} {}", m.label()) }; (name, if m == Mode::Object { "G move, R rotate, S scale. Tab edits the mesh. Shift A adds. F3 searches every tool.".to_string() } else { "1 2 3 select mode. E extrude, I inset, Ctrl B bevel, Ctrl R loop cut, K knife. F3 searches every tool.".to_string() }) } else if o.is_some_and(|o| o.cutter) { ("Hole shape".into(), "Move (W), rotate (E) and scale (R) it into the mesh. Enter cuts the hole.".into()) } else if m == Mode::Object && self.sel.objs.is_empty() { ("Start".into(), if scene.objects.len() > 1 { "Click an object, or drag a shape in from the Shapes shelf below. B draws a block.".into() } else { "Press B and drag on the grid, or drag a shape in from the Shapes shelf below.".into() }) }
                else if m == Mode::Object && o.is_some_and(|o| !o.is_mesh()) && self.sel.objs.len() == 1 { (o.map(|o| o.name.clone()).unwrap_or_default(), "Drag the arrows to move (W), rotate (E). Click it again to select what's behind it.".into()) }
                else if m == Mode::Object { (o.map(|o| o.name.clone()).unwrap_or_default(), "Drag the arrows to move (W), rotate (E), scale (R). Tab edits faces and vertices.".into()) }
                else if o.is_some_and(|o| o.valid_skin().is_some()) { (format!("{} mode: skinned mesh", m.label()), "Shown in rest pose while editing (skinning resumes in object mode). Weights follow the edit.".into()) }
                else if n == 0 { (format!("{} mode", m.label()), "Click to select, drag an element to move it, drag empty space for a box. Shift adds. Alt+click selects a loop.".into()) }
                else { (format!("{} {}", n, m.label()), "Drag or G to move, then X Y Z to lock an axis. Alt+click picks a loop.".into()) },
        }
    }

    fn drop_shelf(&mut self, scene: &mut BuildScene, cx: &mut TabCtx, key: &str, ray: (Vec3, Vec3)) {
        let (o, d) = ray;
        let g = scene.grid;
        let (pt, y) = match self.pick_obj(scene, ray) {
            Some(h) => (h.point, if h.normal.y > 0.5 { h.point.y } else { ops::snap(h.point.y, g, self.snap) }),
            None => {
                if d.y.abs() < 1e-6 {
                    return;
                }
                let t = (self.work_y - o.y) / d.y;
                if t <= 0.0 {
                    return;
                }
                (o + d * t, self.work_y)
            }
        };
        let pl = ops::Place { x: pt.x, y, z: pt.z, rot_y: 0.0, snap: self.snap };
        self.tool = Tool::Select;
        self.lv.drop_normal = self.pick_obj(scene, ray).map(|h| h.normal);
        if self.kind == Kind::Level && self.level_drop(scene, cx, key, &pl) {
        } else if let Some(e) = key.strip_prefix("ent:") {
            ops::add_entity(scene, &mut self.sel, e, &pl);
            self.commit(scene, "add entity");
        } else {
            let m = self.active_mat;
            if ops::add_primitive(scene, &mut self.sel, cx.shared, key, &pl, m).is_some() {
                self.commit(scene, "add shape");
            }
        }
    }

    fn select_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ppp: f32,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
        mods: egui::Modifiers,
    ) {
        let (w, h) = (rect.width(), rect.height());
        let size = Vec2::new(w, h);
        let frame = self.gizmo_frame(scene);
        let local = |p: egui::Pos2| Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
        self.gizmo_hover = None;
        if let (Some((org, basis)), Some(p), true) = (&frame, ptr, hovered && self.gdrag.is_none()) {
            let v = gizmo::GView { cam: &self.cam, size, origin: *org, basis: *basis };
            self.gizmo_hover = gizmo::hit_test(self.gizmo_mode, &v, local(p));
        }
        if self.grab_req {
            self.grab_req = false;
            if let Some(p) = ptr {
                self.begin_modal(scene, rect, p);
            }
        }
        if self.grab {
            let ptr = ptr.map(|p| if self.kind == Kind::Model { self.mk.precise(p, mods.shift) } else { p });
            if let Some((k, plane)) = self.modal_axis.take() {
                let lock = if self.modal_lock != Some((k, plane)) {
                    self.mk.local_axis = false;
                    Some((k, plane))
                } else if self.kind == Kind::Model && !self.mk.local_axis {
                    self.mk.local_axis = true;
                    Some((k, plane))
                } else {
                    self.mk.local_axis = false;
                    None
                };
                self.modal_lock = lock;
                self.mk.axis = None;
                let chosen = if self.kind == Kind::Model { self.mk.orient } else { xform::Orient::Global };
                let used = match (self.mk.local_axis, chosen) {
                    (false, o) => o,
                    (true, xform::Orient::Global) => xform::Orient::Local,
                    (true, _) => xform::Orient::Global,
                };
                let own = self.orient_basis(scene, used);
                let ray = ptr.map(|p| self.ray(rect, p));
                let kind = self.modal_kind;
                let cam = self.cam.clone();
                if let (Some(g), Some(p), Some(ray)) = (&mut self.gdrag, ptr, ray) {
                    let o = g.d.origin;
                    let fwd = cam.forward();
                    let r = fwd.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
                    let u = r.cross(fwd);
                    let (basis, mode, hd) = match (lock, kind) {
                        (Some((k, false)), GizmoMode::Translate) => (own, GizmoMode::Translate, gizmo::Handle::Axis(k)),
                        (Some((k, true)), GizmoMode::Translate) => (own, GizmoMode::Translate, gizmo::Handle::Plane(k)),
                        (Some((k, _)), GizmoMode::Rotate) => (own, GizmoMode::Rotate, gizmo::Handle::Ring(k)),
                        (Some((k, _)), GizmoMode::Scale) => (own, GizmoMode::Scale, gizmo::Handle::Axis(k)),
                        (None, GizmoMode::Translate) => ([r, u, fwd], GizmoMode::Translate, gizmo::Handle::Plane(2)),
                        (None, GizmoMode::Rotate) => ([r, u, fwd], GizmoMode::Rotate, gizmo::Handle::Ring(2)),
                        (None, GizmoMode::Scale) => ([Vec3::X, Vec3::Y, Vec3::Z], GizmoMode::Scale, gizmo::Handle::Uniform),
                    };
                    let v = gizmo::GView { cam: &cam, size, origin: o, basis };
                    g.d = gizmo::begin(mode, hd, &v, ray, local(p));
                    g.free = lock.is_none() && kind == GizmoMode::Translate;
                }
            }
            let typed = (!self.modal_num.is_empty()).then(|| xform::typed_value(&self.modal_num).unwrap_or(0.0));
            match (typed, self.modal_kind, self.modal_lock) {
                (Some(v), GizmoMode::Translate, lk) => {
                    let k = lk.map_or(0, |l| l.0);
                    let along = lk.and_then(|_| self.gdrag.as_ref().map(|g| g.d.basis[k])).unwrap_or_else(|| {
                        let mut a = Vec3::ZERO;
                        a[k] = 1.0;
                        a
                    });
                    let mut t = along * v * model_keys::axis_sign(self.view.zup, k);
                    if let (None, Some(normal)) = (lk, self.mk.axis) {
                        t = normal * v;
                    }
                    self.apply_delta(scene, gizmo::Delta::Translate(t));
                }
                (Some(v), GizmoMode::Rotate, lk) => {
                    let z_up = self.view.zup;
                    let basis = self.gdrag.as_ref().map_or([Vec3::X, Vec3::Y, Vec3::Z], |g| g.d.basis);
                    let axis = lk.map_or(-self.cam.forward(), |l| basis[l.0] * model_keys::axis_sign(z_up, l.0));
                    self.apply_delta(scene, gizmo::Delta::Rotate { axis, angle: v.to_radians() });
                }
                (Some(v), GizmoMode::Scale, lk) => {
                    let s = match lk {
                        Some((k, _)) => {
                            let mut s = Vec3::ONE;
                            s[k] = v;
                            s
                        }
                        None => Vec3::splat(v),
                    };
                    self.apply_delta(scene, gizmo::Delta::Scale(s));
                }
                (None, GizmoMode::Scale, None) => {
                    if let Some(p) = ptr {
                        if let Some(g) = &self.gdrag {
                            let c = self.cam.project(g.d.origin, size).0;
                            let (d0, d1) = ((self.modal_m0 - c).length().max(4.0), (local(p) - c).length());
                            let f = d1 / d0;
                            let f = if self.snap != self.ctrl_held { ((f / 0.1).round() * 0.1).max(0.1) } else { f };
                            self.apply_delta(scene, gizmo::Delta::Scale(Vec3::splat(f)));
                        }
                    }
                }
                (None, _, _) => {
                    if let Some(p) = ptr {
                        let ray = self.ray(rect, p);
                        self.update_gizmo(scene, ray, local(p));
                    }
                }
            }
            let what = match self.modal_kind {
                GizmoMode::Translate => "Move",
                GizmoMode::Rotate => "Rotate",
                GizmoMode::Scale => "Scale",
            };
            let space = if self.mk.local_axis { "local " } else { "" };
            let lock = match self.modal_lock {
                Some((k, false)) => format!(" along {space}{}", model_keys::axis_name(self.view.zup, k)),
                Some((k, true)) => format!(" across {space}{}", model_keys::axis_name(self.view.zup, k)),
                None => {
                    if self.mk.axis.is_some() {
                        " along the normal".to_string()
                    } else {
                        String::new()
                    }
                }
            };
            self.hud = format!(
                "{what}{lock}{}   ·   click or Enter confirms, Esc or right-click cancels, X Y Z lock, type a value",
                if self.modal_num.is_empty() { String::new() } else { format!(": {}", self.modal_num) }
            );
            if pressed || std::mem::take(&mut self.modal_confirm) {
                self.grab = false;
                self.modal_num.clear();
                let free = self.modal_lock.take().is_none();
                let normal = self.mk.axis.take();
                let extruded = self.mk.extruding.take();
                if let Some(g) = self.gdrag.take() {
                    if matches!(g.kind, DragKind::Verts { .. }) {
                        scene.touch();
                    }
                    self.commit(scene, &what.to_lowercase());
                }
                if let (true, Some(normal), Some((base, faces)), Some(id)) = (free, normal, extruded, self.sel.active()) {
                    let distance = scene.obj(id).map(|o| {
                        let w = scene.world_of(id);
                        let moved: Vec3 = faces
                            .iter()
                            .filter(|f| **f < o.mesh.faces.len() && **f < base.mesh.faces.len())
                            .map(|f| {
                                w.transform_point3(o.mesh.face_center(&o.mesh.faces[*f]))
                                    - w.transform_point3(base.mesh.face_center(&base.mesh.faces[*f]))
                            })
                            .sum::<Vec3>()
                            / faces.len().max(1) as f32;
                        moved.dot(normal)
                            / w.transform_vector3(base.mesh.face_normal(&base.mesh.faces[faces.iter().copied().min().unwrap_or(0)]))
                                .length()
                                .max(1e-6)
                    });
                    if let Some(distance) = distance {
                        if self.undo_idx > 0 {
                            self.undo.remove(self.undo_idx - 1);
                            self.undo_idx -= 1;
                        }
                        self.remember_adjust(
                            model_ops::Adjust::Extrude { distance },
                            id,
                            base,
                            faces,
                            HashSet::new(),
                            HashSet::new(),
                            Mode::Face,
                        );
                    }
                }
                if let Some(next) = self.modal_next.take() {
                    self.modal_kind = next;
                    self.grab_req = true;
                }
            }
            return;
        }
        if let (Some(s), Some(p), true) = (self.tweak, ptr, down) {
            if s.distance(p) > 5.0 {
                self.tweak = None;
                let mut on = self.element_selected(scene, rect, ppp, s);
                if !on {
                    self.click_select(scene, rect, ppp, s, egui::Modifiers::NONE);
                    on = self.grab_ready(scene);
                }
                if on {
                    self.begin_free_move(scene, rect, s);
                }
            }
        }
        if pressed && hovered {
            if let Some(p) = ptr {
                if std::mem::take(&mut self.box_next) {
                    self.box_start = Some(p);
                } else if let (Some((org, basis)), Some(hd)) = (&frame, self.gizmo_hover) {
                    let cam = self.cam.clone();
                    let v = gizmo::GView { cam: &cam, size, origin: *org, basis: *basis };
                    let ray = self.ray(rect, p);
                    self.mk.on_gizmo = Some(p);
                    self.begin_gizmo(scene, hd, &v, ray, local(p));
                } else if self.tool == Tool::Select && !mods.shift && !mods.ctrl && !mods.alt && self.element_under(scene, rect, ppp, p) {
                    self.tweak = Some(p);
                } else {
                    self.box_start = Some(p);
                }
            }
        }
        if down {
            if let (Some(p), true) = (ptr, self.gdrag.is_some()) {
                let ray = self.ray(rect, p);
                self.update_gizmo(scene, ray, local(p));
            }
        }
        if released {
            let through = self.mk.on_gizmo.take().filter(|s| self.kind == Kind::Model && ptr.is_some_and(|p| s.distance(p) <= 5.0));
            if let Some(g) = self.gdrag.take() {
                if g.moved && through.is_none() {
                    if matches!(g.kind, DragKind::Verts { .. }) {
                        scene.touch();
                    }
                    self.commit(scene, "transform");
                } else if let Some(s) = through {
                    self.click_select(scene, rect, ppp, s, mods);
                }
            } else if let (Some(s), Some(_)) = (self.tweak.take(), ptr) {
                self.click_select(scene, rect, ppp, s, mods);
            } else if let (Some(s), Some(p)) = (self.box_start.take(), ptr) {
                if s.distance(p) > 5.0 {
                    self.box_select(scene, rect, ppp, s, p, mods);
                } else {
                    self.click_select(scene, rect, ppp, p, mods);
                }
            }
            self.box_start = None;
        }
        let want = self.tool == Tool::Select && self.sel.mode != Mode::Object && !down && self.gizmo_hover.is_none();
        match (want, ptr.filter(|p| rect.contains(*p) && hovered)) {
            (true, Some(p)) => {
                let key = (p.x, p.y);
                if self.last_hover_pos != Some(key) {
                    self.last_hover_pos = Some(key);
                    self.update_hover(scene, rect, ppp, p);
                }
            }
            _ => {
                if self.hover.vert.is_some() || self.hover.edge.is_some() || self.hover.face.is_some() {
                    self.hover = Default::default();
                }
                self.last_hover_pos = None;
            }
        }
    }
    fn element_under(&mut self, scene: &BuildScene, rect: Rect, ppp: f32, p: egui::Pos2) -> bool {
        let ray = self.ray(rect, p);
        if self.sel.mode == Mode::Object {
            return self.pick_obj(scene, ray).is_some();
        }
        let Some(id) = self.sel.active() else { return false };
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        match self.sel.mode {
            Mode::Vertex => self.pick_vert(scene, id, px, cur, 12.0 * ppp).is_some(),
            Mode::Edge => self.pick_edge(scene, id, px, cur, 9.0 * ppp).is_some(),
            _ => self.picker.pick_object(scene, id, ray.0, ray.1).and_then(|h| h.face).is_some(),
        }
    }
    fn element_selected(&mut self, scene: &BuildScene, rect: Rect, ppp: f32, p: egui::Pos2) -> bool {
        let ray = self.ray(rect, p);
        if self.sel.mode == Mode::Object {
            return self.pick_obj(scene, ray).is_some_and(|h| self.sel.objs.contains(&h.id));
        }
        let Some(id) = self.sel.active() else { return false };
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        match self.sel.mode {
            Mode::Vertex => self.pick_vert(scene, id, px, cur, 12.0 * ppp).is_some_and(|v| self.sel.verts.contains(&v)),
            Mode::Edge => {
                let e = self.pick_edge(scene, id, px, cur, 9.0 * ppp);
                e.is_some_and(|e| self.sel.edges.contains(&emesh::edge_key(e.0, e.1)))
            }
            _ => self
                .picker
                .pick_object(scene, id, ray.0, ray.1)
                .and_then(|h| h.face)
                .is_some_and(|f| self.sel.faces.contains(&(f as usize))),
        }
    }
    fn draw_wires(&mut self, scene: &BuildScene) {
        if !scene.objects.iter().any(|o| o.is_mesh() && !o.mesh.wires.is_empty()) {
            return;
        }
        let (world, shown) = (scene.world_matrices(), scene.effective_visible());
        let edited = if self.editing() { self.sel.active() } else { None };
        for (i, o) in scene.objects.iter().enumerate() {
            if !shown[i] || !o.is_mesh() || o.mesh.wires.is_empty() || Some(o.id) == edited {
                continue;
            }
            let col = if self.sel.objs.contains(&o.id) { [1.0, 0.62, 0.2, 1.0] } else { [0.72, 0.68, 0.6, 1.0] };
            let w = world[i];
            let drawn = super::modifiers::shown(o, false, false);
            for pair in drawn.mesh.wires.iter().take(60_000) {
                let a = w.transform_point3(Vec3::from(drawn.mesh.verts[pair[0] as usize]));
                if pair[0] != pair[1] {
                    helpers::line(&mut self.transient.lines, a, w.transform_point3(Vec3::from(drawn.mesh.verts[pair[1] as usize])), col);
                    continue;
                }
                let r = self.cam.pixel_scale(a, 600.0) * 3.0;
                let (right, up) = (self.cam.right() * r, self.cam.up() * r);
                for (from, to) in [(a - right, a + right), (a - up, a + up)] {
                    helpers::line(&mut self.transient.lines, from, to, col);
                }
            }
        }
    }
    pub(super) fn pick_vert(&mut self, scene: &BuildScene, id: ObjId, px: (u32, u32), cur: Vec2, rad: f32) -> Option<u32> {
        let o = scene.obj(id).filter(|o| o.is_mesh() && o.mesh.has_geometry())?;
        let gone = model_ops::hidden_only(&o.mesh);
        if o.mesh.verts.len() > 400_000 {
            return self.r.pick_element(scene, id, render::PickKind::Vert, &self.cam, px, cur, rad, self.view.xray);
        }
        let w = scene.world_of(id);
        let size = Vec2::new(px.0 as f32, px.1 as f32);
        let cam = &self.cam;
        let mut c: Vec<(f32, u32, Vec3)> = o
            .mesh
            .verts
            .par_iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let q = w.transform_point3(emesh::v3(*p));
                let (s, _, ok) = cam.project(q, size);
                let d = (s - cur).length();
                (ok && d <= rad && !gone.contains(&(i as u32))).then_some((d, i as u32, q))
            })
            .collect();
        c.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, i, q) in c.iter().take(24) {
            if self.visible_point(scene, id, q, size) {
                return Some(i);
            }
        }
        if self.view.xray { c.first().map(|x| x.1) } else { None }
    }
    pub(super) fn pick_edge(&mut self, scene: &BuildScene, id: ObjId, px: (u32, u32), cur: Vec2, rad: f32) -> Option<(u32, u32)> {
        let o = scene.obj(id).filter(|o| o.is_mesh() && o.mesh.has_geometry())?;
        if o.mesh.verts.len() > 400_000 {
            return self
                .r
                .pick_element(scene, id, render::PickKind::Edge, &self.cam, px, cur, rad, self.view.xray)
                .and_then(|i| self.r.edge_of(id, i));
        }
        let edges = match &self.edge_cache {
            Some((i, r, e)) if *i == id && *r == o.rev => e.clone(),
            _ => {
                let e = Arc::new(o.mesh.all_edges());
                self.edge_cache = Some((id, o.rev, e.clone()));
                e
            }
        };
        let w = scene.world_of(id);
        let size = Vec2::new(px.0 as f32, px.1 as f32);
        let cam = &self.cam;
        let sp: Vec<(Vec2, bool, Vec3)> = o
            .mesh
            .verts
            .par_iter()
            .map(|p| {
                let q = w.transform_point3(emesh::v3(*p));
                let (s, _, ok) = cam.project(q, size);
                (s, ok, q)
            })
            .collect();
        let mut c: Vec<(f32, (u32, u32), Vec3)> = edges
            .par_iter()
            .filter_map(|e| {
                let (a, b) = (sp[e.0 as usize], sp[e.1 as usize]);
                if !a.1 || !b.1 {
                    return None;
                }
                let ab = b.0 - a.0;
                let t = ((cur - a.0).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let d = (a.0 + ab * t - cur).length();
                (d <= rad).then(|| (d, *e, a.2.lerp(b.2, t)))
            })
            .collect();
        c.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, e, q) in c.iter().take(24) {
            let mid = (sp[e.0 as usize].2 + sp[e.1 as usize].2) * 0.5;
            if self.visible_point(scene, id, q, size) || self.visible_point(scene, id, mid, size) {
                return Some(e);
            }
        }
        if self.view.xray { c.first().map(|x| x.1) } else { None }
    }
    fn visible_point(&mut self, scene: &BuildScene, id: ObjId, q: Vec3, size: Vec2) -> bool {
        let (s, _, ok) = self.cam.project(q, size);
        if !ok {
            return false;
        }
        let ndc = Vec2::new(s.x / size.x * 2.0 - 1.0, 1.0 - s.y / size.y * 2.0);
        let (ro, rd) = self.cam.ray(ndc, size.x / size.y.max(1.0));
        let tv = (q - ro).dot(rd) / rd.length_squared().max(1e-12);
        match self.picker.pick_object(scene, id, ro, rd) {
            Some(h) => h.t >= tv - (tv.abs() * 2e-3).max(1e-4),
            None => true,
        }
    }
    fn update_hover(&mut self, scene: &BuildScene, rect: Rect, ppp: f32, p: egui::Pos2) {
        let Some(id) = self.sel.active() else { return };
        self.hover = Default::default();
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        match self.sel.mode {
            Mode::Vertex => self.hover.vert = self.pick_vert(scene, id, px, cur, 12.0 * ppp),
            Mode::Edge => self.hover.edge = self.pick_edge(scene, id, px, cur, 9.0 * ppp),
            Mode::Face => {
                let ray = self.ray(rect, p);
                self.hover.face = self.picker.pick_object(scene, id, ray.0, ray.1).and_then(|h| h.face);
            }
            Mode::Object => {}
        }
    }
    fn click_select(&mut self, scene: &mut BuildScene, rect: Rect, ppp: f32, p: egui::Pos2, mods: egui::Modifiers) {
        let (add, tog) = (mods.shift, mods.command || mods.ctrl);
        let ray = self.ray(rect, p);
        let modelling = self.kind == Kind::Model;
        if modelling && tog && !mods.alt && self.sel.mode != Mode::Object && self.select_path(scene, rect, ppp, p) {
            return;
        }
        if self.sel.mode == Mode::Object {
            let (w, v) = (scene.world_matrices(), scene.effective_visible());
            let pose = self.tool == Tool::Pose;
            let skip: Vec<ObjId> =
                if !add && !tog && !mods.alt && self.sel.objs.len() == 1 && scene.obj(self.sel.objs[0]).is_some_and(|o| !o.is_mesh()) {
                    self.sel.objs.clone()
                } else {
                    vec![]
                };
            if mods.alt {
                if let Some(m) = self
                    .picker
                    .pick(scene, &w, &v, ray.0, ray.1, &|o| o.is_mesh())
                    .and_then(|h| h.face.and_then(|f| scene.obj(h.id).and_then(|o| o.mesh.faces.get(f as usize)).and_then(|f| f.m)))
                {
                    self.active_mat = Some(m);
                }
                return;
            }
            let hv = self.view.helpers;
            let hidden_bones: HashSet<ObjId> = scene.objects.iter().filter(|o| rig::hidden(scene, o)).map(|o| o.id).collect();
            let veiled = &hidden_bones;
            let h = self
                .picker
                .pick_select(
                    scene,
                    &w,
                    &v,
                    ray.0,
                    ray.1,
                    &move |o| (!pose || o.kind == ObjKind::Bone) && !veiled.contains(&o.id),
                    &skip,
                    hv,
                )
                .or_else(|| {
                    if skip.is_empty() {
                        None
                    } else {
                        self.picker.pick_select(
                            scene,
                            &w,
                            &v,
                            ray.0,
                            ray.1,
                            &move |o| (!pose || o.kind == ObjKind::Bone) && !veiled.contains(&o.id),
                            &[],
                            hv,
                        )
                    }
                });
            let Some(h) = h else {
                if !add && !tog {
                    self.sel.set_objs(vec![], scene);
                }
                return;
            };
            let mut ids = self.sel.objs.clone();
            if modelling && add {
                if ids.last() == Some(&h.id) {
                    ids.pop();
                } else {
                    ids.retain(|i| *i != h.id);
                    ids.push(h.id);
                }
            } else if tog {
                if ids.contains(&h.id) {
                    ids.retain(|i| *i != h.id);
                } else {
                    ids.push(h.id);
                }
            } else if add {
                ids.retain(|i| *i != h.id);
                ids.push(h.id);
            } else {
                ids = vec![h.id];
            }
            self.sel.set_objs(ids, scene);
            return;
        }
        if mods.alt {
            if let Some(id) = self.sel.active() {
                if let Some(o) = scene.obj(id) {
                    if modelling && tog && self.sel.mode == Mode::Edge {
                        let (px, cur) = (
                            ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32),
                            Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp),
                        );
                        if let Some(e) = self.pick_edge(scene, id, px, cur, 9.0 * ppp) {
                            let ring = meshplus::edge_ring(&o.mesh, &[emesh::edge_key(e.0, e.1)].into());
                            if !add {
                                self.sel.clear_sub();
                            }
                            self.sel.edges.extend(ring);
                            self.sel.touch();
                            return;
                        }
                    }
                    if self.sel.mode == Mode::Edge {
                        let (px, cur) = (
                            ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32),
                            Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp),
                        );
                        if let Some(e) = self.pick_edge(scene, id, px, cur, 9.0 * ppp) {
                            let l = meshtools::edge_loop(&o.mesh, emesh::edge_key(e.0, e.1));
                            if !add {
                                self.sel.clear_sub();
                            }
                            self.sel.edges.extend(l);
                            self.sel.touch();
                            return;
                        }
                    }
                    if self.sel.mode == Mode::Face {
                        if let Some(h) = self.picker.pick_object(scene, id, ray.0, ray.1) {
                            if let Some(f) = h.face {
                                let lp = scene.world_of(id).inverse().transform_point3(h.point);
                                let l = meshtools::face_ring(&o.mesh, f as usize, lp);
                                if !add {
                                    self.sel.clear_sub();
                                }
                                self.sel.faces.extend(l);
                                self.sel.touch();
                                return;
                            }
                        }
                    }
                }
            }
        }
        let Some(id) = self.sel.active() else { return };
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        enum K {
            V(u32),
            E((u32, u32)),
            F(usize),
        }
        let k = match self.sel.mode {
            Mode::Vertex => self.pick_vert(scene, id, px, cur, 12.0 * ppp).map(K::V),
            Mode::Edge => self.pick_edge(scene, id, px, cur, 9.0 * ppp).map(K::E),
            _ => self.picker.pick_object(scene, id, ray.0, ray.1).and_then(|h| h.face).map(|f| K::F(f as usize)),
        };
        let Some(k) = k else {
            if let Some(h) = self.pick_obj(scene, ray) {
                if h.id != id && scene.obj(h.id).is_some_and(|o| o.is_mesh()) {
                    self.sel.set_objs(vec![h.id], scene);
                    return;
                }
            }
            if !add && !tog {
                self.sel.clear_sub();
            }
            self.sel.touch();
            return;
        };
        if !add && !tog {
            self.sel.clear_sub();
        }
        let tog = tog || (modelling && add);
        let chosen = match k {
            K::V(v) => model_keys::Elem::Vert(v),
            K::E(e) => model_keys::Elem::Edge(emesh::edge_key(e.0, e.1)),
            K::F(f) => model_keys::Elem::Face(f),
        };
        if !tog || self.mk.first.is_none() {
            self.mk.first = Some(chosen);
        }
        self.mk.clicked = Some(chosen);
        match k {
            K::V(v) => {
                if tog && self.sel.verts.contains(&v) {
                    self.sel.verts.remove(&v);
                } else {
                    self.sel.verts.insert(v);
                }
            }
            K::E(e) => {
                if tog && self.sel.edges.contains(&e) {
                    self.sel.edges.remove(&e);
                } else {
                    self.sel.edges.insert(e);
                }
            }
            K::F(f) => {
                if mods.alt {
                    if let Some(m) = scene.obj(id).and_then(|o| o.mesh.faces[f].m) {
                        self.active_mat = Some(m);
                    }
                }
                if tog && self.sel.faces.contains(&f) {
                    self.sel.faces.remove(&f);
                } else {
                    self.sel.faces.insert(f);
                }
            }
        }
        self.sel.touch();
    }
    fn select_path(&mut self, scene: &BuildScene, rect: Rect, ppp: f32, p: egui::Pos2) -> bool {
        use model_keys::Elem;
        let (Some(id), Some(from)) = (self.sel.active(), self.mk.clicked) else { return false };
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let cur = Vec2::new((p.x - rect.min.x) * ppp, (p.y - rect.min.y) * ppp);
        let ray = self.ray(rect, p);
        let to = match self.sel.mode {
            Mode::Vertex => self.pick_vert(scene, id, px, cur, 12.0 * ppp).map(Elem::Vert),
            Mode::Edge => self.pick_edge(scene, id, px, cur, 9.0 * ppp).map(|e| Elem::Edge(emesh::edge_key(e.0, e.1))),
            _ => self.picker.pick_object(scene, id, ray.0, ray.1).and_then(|h| h.face).map(|f| Elem::Face(f as usize)),
        };
        let (Some(to), Some(o)) = (to, scene.obj(id)) else { return false };
        let Some(path) = model_keys::shortest_path(&o.mesh, from, to) else { return false };
        for step in path {
            match step {
                Elem::Vert(v) => {
                    self.sel.verts.insert(v);
                }
                Elem::Edge(e) => {
                    self.sel.edges.insert(e);
                }
                Elem::Face(f) => {
                    self.sel.faces.insert(f);
                }
            }
        }
        self.mk.clicked = Some(to);
        self.sel.touch();
        true
    }
    fn box_select(&mut self, scene: &mut BuildScene, rect: Rect, ppp: f32, a: egui::Pos2, b: egui::Pos2, mods: egui::Modifiers) {
        let r = Rect::from_two_pos(a, b);
        let additive = mods.shift || mods.command || mods.ctrl;
        let size = Vec2::new(rect.width(), rect.height());
        if self.sel.mode == Mode::Object {
            let w = scene.world_matrices();
            let cam = &self.cam;
            let rel =
                Rect::from_min_max(pos2(r.min.x - rect.min.x, r.min.y - rect.min.y), pos2(r.max.x - rect.min.x, r.max.y - rect.min.y));
            let rp = [rel.min.x * ppp, rel.min.y * ppp, rel.max.x * ppp, rel.max.y * ppp];
            let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
            let hit = self.r.box_select_objects(scene, cam, px, rp, self.view.xray != mods.alt);
            let inside = |p: Vec3| {
                let (s, _, ok) = cam.project(p, size);
                ok && rel.contains(pos2(s.x, s.y))
            };
            let hv = self.view.helpers;
            let ids: Vec<ObjId> = scene
                .objects
                .par_iter()
                .enumerate()
                .filter(|(_, o)| o.visible && !o.locked && (self.tool != Tool::Pose || o.kind == ObjKind::Bone) && (hv || o.is_mesh()))
                .filter(|(i, o)| {
                    if o.is_mesh() && !o.mesh.faces.is_empty() {
                        hit.get(*i).copied().unwrap_or(false)
                    } else if o.is_mesh() && !o.mesh.wires.is_empty() {
                        o.mesh.verts.iter().any(|p| inside(w[*i].transform_point3(Vec3::from(*p))))
                    } else {
                        inside(w[*i].transform_point3(Vec3::ZERO))
                    }
                })
                .map(|(_, o)| o.id)
                .collect();
            let mut all = if additive { self.sel.objs.clone() } else { vec![] };
            for i in ids {
                if !all.contains(&i) {
                    all.push(i);
                }
            }
            self.sel.set_objs(all, scene);
            return;
        }
        let Some(id) = self.sel.active() else { return };
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let rp = [(r.min.x - rect.min.x) * ppp, (r.min.y - rect.min.y) * ppp, (r.max.x - rect.min.x) * ppp, (r.max.y - rect.min.y) * ppp];
        let inside = self.r.box_select(scene, id, &self.cam, px, rp);
        let Some(o) = scene.obj(id) else { return };
        let vs: HashSet<u32> = inside.iter().enumerate().filter(|(_, b)| **b).map(|(i, _)| i as u32).collect();
        if !additive {
            self.sel.clear_sub();
        }
        match self.sel.mode {
            Mode::Vertex => self.sel.verts.extend(vs),
            Mode::Edge => self.sel.edges.extend(emesh::edges_of_verts(&o.mesh, &vs)),
            _ => self.sel.faces.extend(emesh::faces_of_verts(&o.mesh, &vs, true)),
        }
        self.sel.touch();
    }

    fn block_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
    ) {
        let g = scene.grid;
        let snap_on = self.snap;
        let snap = move |v: f32| if snap_on { (v / g).round() * g } else { v };
        let room = self.tool == Tool::Room;
        let Some(p) = ptr else { return };
        if pressed && hovered {
            if let Some(b) = &self.block {
                if b.phase == 2 {
                    self.block_commit(scene);
                    return;
                }
            }
            let ray = self.ray(rect, p);
            let (n, ax, d) = if self.cam.view != ViewName::Persp {
                let n = self.cam.view.basis().0;
                let ax = axis_of(n);
                (n, ax, if self.cam.view == ViewName::Top { self.work_y } else { 0.0 })
            } else if let Some(h) = self.pick_obj(scene, ray) {
                let ax = axis_of(h.normal);
                let mut n = Vec3::ZERO;
                n[ax] = if h.normal[ax] >= 0.0 { 1.0 } else { -1.0 };
                (n, ax, snap(h.point[ax]) * n[ax])
            } else {
                (Vec3::Y, 1, self.work_y)
            };
            let Some(pt) = ray_plane(ray, n * d, n) else { return };
            let mut sp = Vec3::new(snap(pt.x), snap(pt.y), snap(pt.z));
            sp[ax] = d * n[ax];
            self.block = Some(BlockSt { phase: 1, ax, n, d, p0: sp, p1: sp, h: 0.0, room });
        }
        let Some(mut b) = self.block.take() else { return };
        let ray = self.ray(rect, p);
        let depth = if self.block_depth > 0.0 { self.block_depth } else { g * 4.0 };
        if b.phase == 1 && down {
            if let Some(pt) = ray_plane(ray, b.n * b.d, b.n) {
                let mut q = Vec3::new(snap(pt.x), snap(pt.y), snap(pt.z));
                q[b.ax] = b.p0[b.ax];
                b.p1 = q;
            }
        }
        if b.phase == 2 {
            let cd = self.cam.forward();
            let side = cd - b.n * cd.dot(b.n);
            if side.length_squared() > 1e-4 {
                let side = side.normalize();
                if let Some(pt) = ray_plane(ray, b.p1, side) {
                    b.h = snap((pt - b.p1).dot(b.n));
                    if b.h.abs() < 1e-6 {
                        b.h = g;
                    }
                }
            }
        }
        if b.phase == 1 && released {
            let mut dv = b.p1 - b.p0;
            dv[b.ax] = 0.0;
            if dv.length() < g * 0.5 {
                return;
            }
            if self.cam.view == ViewName::Persp {
                b.phase = 2;
                b.h = depth.min(g * 2.0).max(g);
            } else {
                b.h = if b.room && self.block_depth <= 0.0 { (3.0 / g).round().max(1.0) * g } else { depth };
                b.phase = 2;
                self.block = Some(b);
                self.block_commit(scene);
                return;
            }
        }
        self.block = Some(b);
    }
    fn block_box(&self, scene: &BuildScene) -> Option<(Vec3, Vec3)> {
        let b = self.block.as_ref()?;
        let depth = if self.block_depth > 0.0 { self.block_depth } else { scene.grid * 4.0 };
        let s = if b.n[b.ax] >= 0.0 { 1.0 } else { -1.0 };
        let c0 = b.p0[b.ax];
        let hv = if b.phase >= 2 { b.h * s } else { s * depth * 0.0 + 0.0 };
        let hv = if b.phase >= 2 { hv } else { s * depth.min(scene.grid * 4.0) * 0.0 + 0.0 };
        let (mut mn, mut mx) = (b.p0.min(b.p1), b.p0.max(b.p1));
        let ext = if b.phase >= 2 { hv } else { s * 0.02 };
        mn[b.ax] = c0.min(c0 + ext);
        mx[b.ax] = c0.max(c0 + ext);
        Some((mn, mx))
    }
    fn block_preview(&mut self, scene: &BuildScene) {
        let Some((mn, mx)) = self.block_box(scene) else { return };
        let o = [1.0, 0.42, 0.1, 1.0];
        helpers::wire_box(&mut self.transient.lines_top, mn, mx, o);
        helpers::fill_box(&mut self.transient.tris_top, mn, mx, [1.0, 0.42, 0.1, 0.18]);
        let s = mx - mn;
        self.hud = format!(
            "{:.2} x {:.2} x {:.2}{}",
            s.x,
            s.y,
            s.z,
            if self.block.as_ref().is_some_and(|b| b.phase == 2) { "   click to confirm" } else { "" }
        );
    }
    fn block_commit(&mut self, scene: &mut BuildScene) {
        let fog = self.tool == Tool::Fog;
        if let Some((mn, mx)) = self.block_box(scene) {
            let room = self.block.as_ref().is_some_and(|b| b.room);
            self.block = None;
            let m = self.active_mat;
            if let Some(nid) = ops::add_block(scene, &mut self.sel, mn, mx, room, m, self.lv.clip.wall, self.lv.clip.roof) {
                if room && self.lv.clip.carve {
                    match ops::carve_room(scene, nid) {
                        Ok(Some(i)) => {
                            self.sel.set_objs(vec![i], scene);
                            self.toast("Rooms joined: walls opened where they overlap");
                        }
                        Err(e) => self.toast(&format!("Rooms overlap but could not join: {e}")),
                        _ => {}
                    }
                }
                if fog {
                    if let Some(id) = self.sel.active() {
                        let nm = scene.unique_name("Fog", Some(id));
                        if let Some(o) = scene.obj_mut(id) {
                            o.fog = Some(FogVol::default());
                            o.collision = Collision::None;
                            o.name = nm;
                        }
                        scene.reindex();
                        scene.touch();
                    }
                }
                self.commit(scene, if fog { "draw fog wall" } else { "draw block" });
            }
        } else {
            self.block = None;
        }
    }

    fn bone_input(
        &mut self,
        scene: &mut BuildScene,
        rect: Rect,
        ptr: Option<egui::Pos2>,
        hovered: bool,
        pressed: bool,
        down: bool,
        released: bool,
    ) {
        let Some(p) = ptr else { return };
        let ray = self.ray(rect, p);
        let size = Vec2::new(rect.width(), rect.height());
        if pressed && hovered {
            let (mut head, mut parent) = (None, None);
            if let Some(a) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.kind == ObjKind::Bone) {
                let tail = scene.world_of(a.id).transform_point3(Vec3::Y * a.length);
                let (s, _, ok) = self.cam.project(tail, size);
                if ok && (s - Vec2::new(p.x - rect.min.x, p.y - rect.min.y)).length() < 24.0 {
                    head = Some(tail);
                    parent = Some(a.id);
                }
            }
            if head.is_none() {
                head = self.point_under(scene, ray);
            }
            if let Some(hd) = head {
                self.bone = Some(BoneSt { head: hd, parent, tail: hd, normal: -self.cam.forward() });
            }
        }
        if down {
            if let Some(b) = &mut self.bone {
                if let Some(pt) = ray_plane(ray, b.head, b.normal) {
                    b.tail = pt;
                }
            }
        }
        if released {
            if let Some(b) = self.bone.take() {
                if b.head.distance(b.tail) >= 0.05 {
                    let id = ops::add_bone(scene, &mut self.sel, b.head, b.tail, b.parent);
                    rig::set_rest(scene, &[id]);
                    if let Some(parent) = b.parent {
                        if rig::tail(scene, parent).distance(b.head) < 1e-3 {
                            if let Some(d) = rig::data_mut(scene, id) {
                                d.connected = true;
                            }
                        }
                    }
                    if self.rg.x_mirror && (b.head.x.abs() > 0.005 || b.tail.x.abs() > 0.005) {
                        rig::symmetrize(scene, &[id]);
                    }
                    self.commit(scene, "add bone");
                }
            }
        }
    }

    pub(super) fn handle_keys(&mut self, ctx: &egui::Context, scene: &mut BuildScene, cx: &mut TabCtx) {
        if ctx.text_edit_focused() {
            return;
        }
        if self.lv.play.is_some() {
            return;
        }
        if let Some(id) = ctx.memory(|m| m.focused()) {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        if ctx.input(|i| i.pointer.secondary_down()) {
            return;
        }
        let (m, pressed): (egui::Modifiers, Vec<Key>) = ctx.input(|i| {
            (
                i.modifiers,
                i.events
                    .iter()
                    .filter_map(|e| if let egui::Event::Key { key, pressed: true, repeat: false, .. } = e { Some(*key) } else { None })
                    .collect(),
            )
        });
        let ctrl = m.command || m.ctrl;
        let in_uv =
            self.uv.modal.is_some() || (self.uv.open && ctx.input(|i| i.pointer.latest_pos()).is_some_and(|p| self.uv.canvas.contains(p)));
        for k in pressed {
            if in_uv
                && !ctrl
                && matches!(
                    k,
                    Key::G
                        | Key::R
                        | Key::S
                        | Key::A
                        | Key::L
                        | Key::X
                        | Key::Y
                        | Key::Enter
                        | Key::Escape
                        | Key::Num0
                        | Key::Num1
                        | Key::Num2
                        | Key::Num3
                        | Key::Num4
                        | Key::Num5
                        | Key::Num6
                        | Key::Num7
                        | Key::Num8
                        | Key::Num9
                        | Key::Period
                        | Key::Minus
                        | Key::Backspace
                )
            {
                continue;
            }
            if self.grab {
                if k == Key::G && self.kind == Kind::Model && self.sel.mode != Mode::Object && self.modal_kind == GizmoMode::Translate {
                    self.cancel_modal(scene);
                    self.toast = None;
                    self.exec(model_keys::Cmd::EdgeSlide, scene, cx, ctx);
                    continue;
                }
                let switch_to = match k {
                    Key::G => Some(GizmoMode::Translate),
                    Key::R => Some(GizmoMode::Rotate),
                    Key::S => Some(GizmoMode::Scale),
                    _ => None,
                };
                if let Some(next) = switch_to.filter(|n| self.kind == Kind::Model && *n != self.modal_kind && self.gdrag.is_some()) {
                    self.modal_next = Some(next);
                    self.modal_confirm = true;
                    continue;
                }
                match k {
                    Key::X | Key::Y | Key::Z => {
                        self.modal_axis = Some((
                            model_keys::shown_axis(
                                self.view.zup,
                                match k {
                                    Key::X => 0,
                                    Key::Y => 1,
                                    _ => 2,
                                },
                            )
                            .0,
                            m.shift,
                        ))
                    }
                    Key::Num0
                    | Key::Num1
                    | Key::Num2
                    | Key::Num3
                    | Key::Num4
                    | Key::Num5
                    | Key::Num6
                    | Key::Num7
                    | Key::Num8
                    | Key::Num9 => {
                        let d = k.name().chars().last().unwrap_or('0');
                        self.modal_num.push(d);
                    }
                    Key::Period => xform::push_dot(&mut self.modal_num),
                    Key::Minus => {
                        if self.modal_num.starts_with('-') {
                            self.modal_num.remove(0);
                        } else {
                            self.modal_num.insert(0, '-');
                        }
                    }
                    Key::Backspace => {
                        self.modal_num.pop();
                    }
                    Key::Enter => self.modal_confirm = true,
                    _ => {}
                }
                if k != Key::Escape {
                    continue;
                }
            } else if self.gdrag.is_some() && k != Key::Escape {
                continue;
            }
            if self.kind == Kind::Model && self.rig_key(k, m, scene) {
                continue;
            }
            if self.kind == Kind::Model
                && self.tool == Tool::Brush
                && matches!(k, Key::PageUp | Key::PageDown)
                && self.multires_key(scene, k == Key::PageUp)
            {
                continue;
            }
            if self.kind == Kind::Model && self.model_key(k, m, scene, cx, ctx) {
                continue;
            }
            if ctrl && m.shift && self.kind == Kind::Level && matches!(k, Key::C | Key::V) && self.sel.mode != Mode::Object {
                if k == Key::C {
                    if let Some((id, fs)) = ops::target_faces(scene, &self.sel) {
                        if let Some(f) = fs.first().and_then(|f| scene.obj(id).and_then(|o| o.mesh.faces.get(*f))) {
                            self.lv.tx_clip = Some((f.m, f.tx));
                            self.toast("Texture copied");
                        }
                    }
                } else {
                    self.paste_mapping(scene, true);
                }
                continue;
            }
            if m.alt && k == Key::T && self.kind == Kind::Level {
                scene.tex_lock = !scene.tex_lock;
                let on = scene.tex_lock;
                self.commit(scene, "texture lock");
                self.toast(if on { "Texture lock on" } else { "Texture lock off" });
                continue;
            }
            if ctrl && m.shift && k == Key::H && self.kind == Kind::Level {
                self.hollow(scene);
                continue;
            }
            if ctrl {
                match k {
                    Key::Z => {
                        if self.tool == Tool::ModelPaint && !m.shift && self.paint_undo(cx) {
                            continue;
                        }
                        if m.shift { self.do_redo(scene) } else { self.do_undo(scene) }
                    }
                    Key::B => {
                        let w = self.bevel_w;
                        self.run(scene, |s, sel| ops::bevel(s, sel, w));
                    }
                    Key::Y => self.do_redo(scene),
                    Key::D => self.run(scene, |s, sel| ops::duplicate(s, sel)),
                    Key::J => self.run(scene, |s, sel| ops::join(s, sel)),
                    Key::P => self.run(scene, |s, sel| ops::parent_to_active(s, sel)),
                    Key::A => ops::select_all(scene, &mut self.sel),
                    Key::I => ops::invert(scene, &mut self.sel),
                    Key::C => {
                        if self.sel.mode == Mode::Object {
                            self.clip = self.sel.objs.iter().filter_map(|i| scene.obj(*i).cloned()).collect();
                            self.toast(format!("Copied {}", self.clip.len()));
                        }
                    }
                    Key::V => self.paste(scene),
                    _ => {}
                }
                continue;
            }
            if m.shift && k == Key::D {
                self.run(scene, |s, sel| ops::duplicate(s, sel));
                if self.tool == Tool::Select {
                    self.grab_req = true;
                }
                continue;
            }
            if m.alt && k == Key::A {
                ops::select_none(scene, &mut self.sel);
                continue;
            }
            if m.alt && k == Key::P {
                self.run(scene, |s, sel| ops::clear_parent(s, sel));
                continue;
            }
            if m.alt && k == Key::H {
                for o in scene.objects.iter_mut() {
                    o.visible = true;
                }
                scene.touch();
                self.commit(scene, "unhide");
                continue;
            }
            if m.shift && k == Key::L {
                if self.tool == Tool::Light {
                    self.light_kind = match self.light_kind {
                        "omni" => "spot",
                        "spot" => "dir",
                        "dir" => "area",
                        _ => "omni",
                    };
                } else {
                    self.set_tool(Tool::Light);
                }
                continue;
            }
            if m.shift && k == Key::K {
                self.set_tool(Tool::Camera);
                continue;
            }
            if m.shift && k == Key::E {
                self.set_tool(Tool::Extrude);
                continue;
            }
            if m.alt && k == Key::Q {
                self.toggle_quad();
                continue;
            }
            if k == Key::F2 {
                self.begin_rename(scene);
                continue;
            }
            if self.kind == Kind::Level && !ctrl && !m.alt {
                let t = match (k, m.shift) {
                    (Key::S, false) => Some(Tool::Clip),
                    (Key::R, true) => Some(Tool::Measure),
                    (Key::N, true) => Some(Tool::Poly),
                    (Key::T, true) => Some(Tool::Sculpt),
                    (Key::S, true) => Some(Tool::Scatter),
                    _ => None,
                };
                if let Some(t) = t {
                    self.set_tool(t);
                    continue;
                }
                if self.tool == Tool::Clip && matches!(k, Key::Tab | Key::Backspace) {
                    if k == Key::Tab {
                        self.lv.clip.keep = (self.lv.clip.keep + 1) % 3;
                    } else {
                        self.lv.clip.pts.pop();
                    }
                    continue;
                }
                if self.tool == Tool::Poly && k == Key::Backspace {
                    continue;
                }
                if k == Key::Escape && (!self.lv.clip.pts.is_empty() || !self.lv.measure.is_empty() || !self.lv.poly.pts.is_empty()) {
                    self.lv.clip.pts.clear();
                    self.lv.measure.clear();
                    self.lv.poly.pts.clear();
                    continue;
                }
            }
            if k == Key::F5 && self.kind == Kind::Level {
                if m.ctrl || m.command {
                    self.run_in_godot(scene, cx);
                } else {
                    self.start_play(scene, ctx, m.shift);
                }
                continue;
            }
            if k == Key::F7 && self.kind == Kind::Level {
                self.lv.check.open = true;
                self.run_checks(scene, cx.shared);
                continue;
            }
            if !ctrl && !m.alt && k == Key::Slash {
                self.toggle_isolate(scene);
                continue;
            }
            if !ctrl && !m.alt && k == Key::Home {
                let keep = std::mem::take(&mut self.sel.objs);
                self.focus(scene);
                self.sel.objs = keep;
                continue;
            }
            if !ctrl && !m.alt && !m.shift && k == Key::Z && !self.grab {
                self.view.wire = !self.view.wire;
                continue;
            }
            if m.shift && k == Key::U {
                self.uv.open = !self.uv.open;
                continue;
            }
            if m.command && matches!(k, Key::Num1 | Key::Num3 | Key::Num7) {
                self.cam.set_view(match k {
                    Key::Num1 => ViewName::Front,
                    Key::Num3 => ViewName::Right,
                    _ => ViewName::Top,
                });
                continue;
            }
            if m.shift && k == Key::G {
                self.snap = !self.snap;
                self.toast(if self.snap { "Snap on" } else { "Snap off" });
                continue;
            }
            if m.shift && k == Key::O {
                self.soft_on = !self.soft_on;
                continue;
            }
            if m.shift && k == Key::M {
                self.set_tool(Tool::Merge);
                continue;
            }
            if m.shift && k == Key::P {
                self.set_tool(Tool::Separate);
                continue;
            }
            if m.shift && k == Key::X {
                self.set_tool(Tool::Mirror);
                continue;
            }
            if m.shift && k == Key::B {
                self.set_tool(Tool::Bevel);
                continue;
            }
            if m.shift && k == Key::C {
                self.set_tool(Tool::Collider);
                continue;
            }
            if m.shift && k == Key::F {
                self.set_tool(Tool::Fog);
                continue;
            }
            if k == Key::I && self.tool == Tool::Pose {
                if self.sel.objs.is_empty() {
                    self.toast("select an object first");
                } else {
                    KEYS.lock().unwrap_or_else(|e| e.into_inner()).extend(self.sel.objs.iter().copied());
                }
                continue;
            }
            let face_sel = self.sel.mode == Mode::Face && !self.sel.faces.is_empty();
            match k {
                Key::Num1 | Key::Num2 | Key::Num3 | Key::Num4 => {
                    let want = match k {
                        Key::Num1 => Mode::Vertex,
                        Key::Num2 => Mode::Edge,
                        Key::Num3 => Mode::Face,
                        _ => Mode::Object,
                    };
                    if self.tool.modes().contains(&want) {
                        self.set_mode(scene, want);
                    } else {
                        let note = self.tool.mode_note();
                        self.toast(note);
                    }
                }
                Key::W => {
                    self.set_tool(Tool::Select);
                    self.gizmo_mode = GizmoMode::Translate;
                }
                Key::E => {
                    if face_sel && self.tool == Tool::Select && m.shift {
                        let d = self.extrude_dist;
                        self.run(scene, |s, sel| ops::extrude(s, sel, d));
                    } else {
                        self.set_tool(Tool::Select);
                        self.gizmo_mode = GizmoMode::Rotate;
                    }
                }
                Key::R => {
                    self.set_tool(Tool::Select);
                    self.gizmo_mode = GizmoMode::Scale;
                }
                Key::D if self.kind == Kind::Level => self.set_tool(Tool::Opening),
                Key::C if self.kind == Kind::Level && !m.shift && !m.ctrl => self.set_tool(Tool::Path),
                Key::V => self.set_tool(Tool::Knife),
                Key::O => self.set_tool(Tool::Hole),
                Key::I => self.set_tool(Tool::Inset),
                Key::U => self.set_tool(Tool::Subdivide),
                Key::Enter => {
                    if self.tool == Tool::Knife {
                        self.knife_finish(scene);
                    } else if self.sel.objs.iter().any(|i| scene.obj(*i).is_some_and(|o| o.cutter)) {
                        self.cut_hole(scene);
                    }
                }
                Key::B => self.set_tool(Tool::Block),
                Key::N => self.set_tool(Tool::Room),
                Key::J => self.set_tool(Tool::Bone),
                Key::T => self.set_tool(Tool::TexPaint),
                Key::C => self.set_tool(Tool::VPaint),
                Key::Q if m.shift && self.kind == Kind::Model => self.set_tool(Tool::Brush),
                Key::Q => self.set_tool(Tool::Select),
                Key::P => {
                    if face_sel {
                        self.run(scene, |s, sel| ops::separate(s, sel))
                    } else {
                        self.set_tool(Tool::Pose)
                    }
                }
                Key::A => ops::select_all(scene, &mut self.sel),
                Key::F | Key::Period => self.focus(scene),
                Key::X | Key::Delete | Key::Backspace => self.run(scene, |s, sel| ops::delete_selection(s, sel)),
                Key::L => {
                    if self.sel.sub_count() > 0 {
                        ops::select_linked(scene, &mut self.sel);
                    } else {
                        self.set_tool(Tool::Linked);
                    }
                }
                Key::Equals => ops::grow(scene, &mut self.sel),
                Key::K => self.set_tool(Tool::LoopCut),
                Key::G => {
                    if self.tool == Tool::Select && self.grab_ready(scene) {
                        self.grab_req = true;
                    } else if self.tool != Tool::Select {
                        self.snap = !self.snap;
                    }
                }
                Key::Escape => {
                    if self.add_menu.take().is_some() {
                    } else if self.gdrag.is_some() {
                        self.cancel_modal(scene);
                    } else if self.merge_from.is_some() {
                        self.merge_from = None;
                    } else if self.modal.is_some() {
                        self.modal_cancel(scene);
                    } else if self.hole.drag.is_some() {
                        self.hole.drag = None;
                    } else if self.hole_return && self.sel.objs.iter().any(|i| scene.obj(*i).is_some_and(|o| o.cutter)) {
                        self.cancel_hole(scene);
                    } else if !self.knife.is_empty() {
                        self.knife.clear();
                    } else if self.block.is_some() {
                        self.block = None;
                    } else if self.bone.is_some() {
                        self.bone = None;
                    } else if self.tool != Tool::Select {
                        self.set_tool(Tool::Select);
                    } else {
                        ops::select_none(scene, &mut self.sel);
                    }
                }
                Key::OpenBracket | Key::CloseBracket if self.tool == Tool::Weights => {
                    self.wp.radius = (self.wp.radius * if k == Key::CloseBracket { 1.15 } else { 1.0 / 1.15 }).clamp(0.02, 20.0);
                }
                Key::OpenBracket | Key::CloseBracket if self.tool == Tool::Brush => {
                    self.brush.radius = (self.brush.radius * if k == Key::CloseBracket { 1.15 } else { 1.0 / 1.15 }).clamp(0.01, 5.0);
                }
                Key::Tab if self.tool.modes().len() < 2 => {
                    let note = self.tool.mode_note();
                    self.toast(note);
                }
                Key::Tab => {
                    if self.sel.mode == Mode::Object {
                        let m2 = self.last_edit_mode;
                        self.set_mode(scene, m2);
                    } else {
                        self.last_edit_mode = self.sel.mode;
                        self.set_mode(scene, Mode::Object);
                    }
                }
                Key::OpenBracket | Key::CloseBracket if self.tool == Tool::ModelPaint => {
                    self.mp.size = (self.mp.size + if k == Key::CloseBracket { 1.0 } else { -1.0 }).clamp(1.0, 32.0);
                }
                Key::M => self.set_tool(Tool::ModelPaint),
                Key::OpenBracket | Key::CloseBracket => {
                    let l = [0.0625, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0];
                    let i = l.iter().position(|v| (*v - scene.grid).abs() < 1e-4).unwrap_or(3) as i32
                        + if k == Key::CloseBracket { 1 } else { -1 };
                    scene.grid = l[i.clamp(0, 6) as usize];
                    self.commit(scene, "grid");
                }
                Key::Num5 => self.cam.set_view(if self.cam.view == ViewName::Persp { ViewName::Top } else { ViewName::Persp }),
                Key::Num7 => self.cam.set_view(ViewName::Top),
                Key::Num9 => self.cam.set_view(ViewName::Front),
                Key::Num0 => self.cam.set_view(ViewName::Persp),
                Key::H => {
                    for id in self.sel.objs.clone() {
                        if let Some(o) = scene.obj_mut(id) {
                            o.visible = false;
                        }
                    }
                    scene.touch();
                    self.commit(scene, "hide");
                }
                _ => {}
            }
        }
        let _ = cx;
    }
    fn ghost_preview(&mut self, scene: &BuildScene, key: &str, ray: (Vec3, Vec3)) {
        let (o, d) = ray;
        let g = scene.grid;
        let (pt, y) = match self.pick_obj(scene, ray) {
            Some(h) => (h.point, if h.normal.y > 0.5 { h.point.y } else { ops::snap(h.point.y, g, self.snap) }),
            None => {
                if d.y.abs() < 1e-6 {
                    return;
                }
                let t = (self.work_y - o.y) / d.y;
                if t <= 0.0 {
                    return;
                }
                (o + d * t, self.work_y)
            }
        };
        let (x, z) = (ops::snap(pt.x, g, self.snap), ops::snap(pt.z, g, self.snap));
        let col = [1.0, 0.62, 0.2, 0.9];
        if key.starts_with("ent:") {
            let c = Vec3::new(x, y + 0.3, z);
            for a in [Vec3::X, Vec3::Y, Vec3::Z] {
                helpers::line(&mut self.transient.lines_top, c - a * 0.3, c + a * 0.3, col);
            }
            return;
        }
        if self.ghost.as_ref().is_none_or(|(k, _, _)| k != key) {
            let Some(m) = emesh::make_prim(key) else { return };
            let et = emesh::EdgeTable::build(&m);
            let by = m.bounds().min.y;
            self.ghost = Some((
                key.to_string(),
                et.edges.iter().map(|e| (emesh::v3(m.verts[e.0 as usize]), emesh::v3(m.verts[e.1 as usize]))).collect(),
                by,
            ));
        }
        if let Some((_, edges, by)) = &self.ghost {
            let off = Vec3::new(x, y - *by, z);
            for (a, b) in edges {
                helpers::line(&mut self.transient.lines_top, *a + off, *b + off, col);
            }
            helpers::line(&mut self.transient.lines_top, Vec3::new(x, y, z), Vec3::new(x, y + 0.001, z), col);
        }
    }
    fn begin_modal(&mut self, scene: &BuildScene, rect: Rect, p: egui::Pos2) {
        self.modal_num.clear();
        self.modal_lock = None;
        self.mk.local_axis = false;
        self.mk.reset_precision();
        self.modal_m0 = Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
        self.gizmo_mode = self.modal_kind;
        match self.modal_kind {
            GizmoMode::Translate => self.begin_free_move(scene, rect, p),
            kind => {
                let Some((org, _)) = self.gizmo_frame(scene) else { return };
                let size = Vec2::new(rect.width(), rect.height());
                let f = self.cam.forward();
                let r = f.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
                let u = r.cross(f);
                let basis = if kind == GizmoMode::Rotate { [r, u, f] } else { [Vec3::X, Vec3::Y, Vec3::Z] };
                self.gizmo_mode = kind;
                let cam = self.cam.clone();
                let v = gizmo::GView { cam: &cam, size, origin: org, basis };
                let ray = self.ray(rect, p);
                self.begin_gizmo(
                    scene,
                    if kind == GizmoMode::Rotate { gizmo::Handle::Ring(2) } else { gizmo::Handle::Uniform },
                    &v,
                    ray,
                    self.modal_m0,
                );
            }
        }
        self.grab = self.gdrag.is_some();
        if let (true, Some(normal), GizmoMode::Translate) = (self.grab, self.mk.axis, self.modal_kind) {
            if let Some((org, _)) = self.gizmo_frame(scene) {
                let size = Vec2::new(rect.width(), rect.height());
                let side = normal.any_orthonormal_vector();
                let cam = self.cam.clone();
                let view = gizmo::GView { cam: &cam, size, origin: org, basis: [normal, side, normal.cross(side)] };
                let ray = self.ray(rect, p);
                if let Some(g) = &mut self.gdrag {
                    g.d = gizmo::begin(GizmoMode::Translate, gizmo::Handle::Axis(0), &view, ray, self.modal_m0);
                    g.free = false;
                }
            }
        }
    }
    fn cancel_modal(&mut self, scene: &mut BuildScene) {
        self.mk.extruding = None;
        self.mk.axis = None;
        self.gdrag = None;
        self.grab = false;
        self.tweak = None;
        self.modal_num.clear();
        self.modal_lock = None;
        let i = self.undo_idx;
        self.restore(scene, i);
        self.toast("Cancelled");
    }
    pub(super) fn set_tool(&mut self, t: Tool) {
        if !self.kind.allows(t) {
            return;
        }
        if matches!(t, Tool::VPaint | Tool::ModelPaint) {
            self.keep_face_mask();
        }
        self.tool = t;
        self.merge_from = None;
        self.knife.clear();
        self.hole.drag = None;
        self.hole_return = false;
        self.loop_prev = None;
        if t == Tool::Collider {
            self.view.colliders = true;
        }
        self.block = None;
        self.bone = None;
        if t == Tool::Pose {
            self.gizmo_mode = GizmoMode::Rotate;
            self.sel.mode = Mode::Object;
            self.sel.clear_sub();
            self.sel.touch();
        }
        self.hover = Default::default();
    }
    pub(super) fn set_mode(&mut self, scene: &BuildScene, m: Mode) {
        if m != Mode::Object {
            if let Some(o) = self.sel.active().and_then(|i| scene.obj(i)) {
                if o.curve.is_some() || o.text.is_some() {
                    let what = if o.curve.is_some() {
                        "A curve is edited by its points (Tab). Convert to mesh to edit faces"
                    } else {
                        "Text is edited in the side panel. Convert to mesh to edit faces"
                    };
                    self.toast(what);
                    return;
                }
            }
        }
        if let Err(e) = ops::set_mode(scene, &mut self.sel, m) {
            self.toast(format!("{e:#}"));
        }
        self.hover = Default::default();
    }
    pub(super) fn paste(&mut self, scene: &mut BuildScene) {
        if self.clip.is_empty() {
            return;
        }
        let mut ids = vec![];
        let g = scene.grid;
        let mut map = HashMap::new();
        for s in self.clip.clone() {
            let mut c = s.clone();
            c.id = scene.alloc_obj_id();
            c.name = scene.unique_name(&s.name, None);
            c.pos[0] += g;
            c.pos[2] += g;
            c.rev = next_gen();
            map.insert(s.id, c.id);
            ids.push(c.id);
            scene.objects.push(c);
            scene.reindex();
        }
        let extra = ops::dup_skeletons(scene, &ids, &mut map, Vec3::new(g, 0.0, g));
        ids.extend(extra);
        scene.touch();
        self.sel.mode = Mode::Object;
        self.sel.set_objs(ids, scene);
        self.commit(scene, "paste");
    }
}
pub(super) fn ray_plane(ray: (Vec3, Vec3), p: Vec3, n: Vec3) -> Option<Vec3> {
    let den = ray.1.dot(n);
    if den.abs() < 1e-7 {
        return None;
    }
    let t = (p - ray.0).dot(n) / den;
    if t < 0.0 { None } else { Some(ray.0 + ray.1 * t) }
}
