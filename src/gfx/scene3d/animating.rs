//! Model's Animate mode. The bar, the tool column, the docks and the view are the ones of Shape (`panels.rs`, `ui`);
//! this file runs the `Animator` inside them and adds the timeline panel.
use super::model_ops::Pivot;
use super::*;
use crate::gfx::scene3d::animate::{self, Animator, Stage};

pub(super) const STATE: &str = "animate.json";
pub(super) const COMMANDS: [(&str, &str); 5] = [
    ("Animation: play or pause", "anim:play"),
    ("Animation: insert key", "anim:key"),
    ("Animation: remove keys at the playhead", "anim:unkey"),
    ("Animation: add a marker", "anim:marker"),
    ("Animation: new clip", "anim:clip"),
];

impl BuildTab {
    /// The animator, with the tab's selection, camera, view settings and gizmo. While it is out the tab's own are not
    /// there: `put_animator` brings them back.
    fn take_animator(&mut self) -> Box<Animator> {
        let mut a = self.anim.take().unwrap_or_else(|| Box::new(animate::new()));
        self.trade(&mut a);
        a
    }

    fn put_animator(&mut self, mut a: Box<Animator>) {
        self.trade(&mut a);
        self.anim = Some(a);
    }

    fn trade(&mut self, a: &mut Animator) {
        std::mem::swap(&mut self.sel, &mut a.sel);
        std::mem::swap(&mut self.cam, &mut a.cam);
        std::mem::swap(&mut self.view, &mut a.view);
        std::mem::swap(&mut self.gizmo_mode, &mut a.gizmo_mode);
    }

    /// Lets the animator work on the scene, then makes the undo steps it asked for.
    fn animator<R>(&mut self, scene: &mut BuildScene, work: impl FnOnce(&mut Animator, &mut BuildScene) -> R) -> R {
        let mut a = self.take_animator();
        let out = work(&mut a, scene);
        self.settle(&mut a, scene);
        self.put_animator(a);
        out
    }

    /// Runs `work` with the scene as it stands at the playhead; None before there is one.
    pub(super) fn with_posed<R>(&mut self, work: impl FnOnce(&mut Self, &BuildScene) -> R) -> Option<R> {
        let posed = self.anim.as_mut()?.posed.take()?;
        let out = work(self, &posed);
        self.anim.as_mut()?.posed = Some(posed);
        Some(out)
    }

    pub(crate) fn mode_switch(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let mut on = self.animating;
        if crate::theme::segmented(
            ui,
            &mut on,
            &[
                (false, "Shape", "Shape, paint and rig. The model shows its rest pose"),
                (true, "Animate", "Pose and keyframe: timeline, graph editor, clips and sounds"),
            ],
        ) && on != self.animating
        {
            if on {
                self.enter_animate(scene);
            } else {
                self.leave_animate(scene);
            }
            ui.ctx().request_repaint();
        }
        ui.add_space(4.0);
    }

    pub(super) fn enter_animate(&mut self, scene: &mut BuildScene) {
        if self.animating || self.kind != Kind::Model {
            return;
        }
        self.uv_let_go(scene);
        self.still.open = false;
        self.go_to_mode(scene, 0);
        self.gdrag = None;
        self.grab = false;
        self.painting = false;
        let framed = self.rendered;
        self.animator(scene, |a, _| a.framed = framed);
        self.animating = true;
        self.anim_back = if self.mk.workspace == 6 { 0 } else { self.mk.workspace };
        self.mk.workspace = 6;
        self.want_panel = Some(docks::TIMELINE);
    }

    pub(super) fn leave_animate(&mut self, scene: &mut BuildScene) {
        if !self.animating {
            return;
        }
        self.animator(scene, |a, scene| {
            a.flush(scene);
            a.playing = false;
        });
        self.picker.invalidate();
        self.animating = false;
        self.mk.workspace = self.anim_back;
        self.key = (scene.sgen, scene.xgen);
    }

    fn absorb_steps(&mut self, a: &mut Animator, scene: &BuildScene) {
        if a.steps.is_empty() {
            return;
        }
        for step in a.steps.drain(..) {
            self.push_owned(step, "animation");
        }
        self.key = (scene.sgen, scene.xgen);
    }

    fn settle(&mut self, a: &mut Animator, scene: &mut BuildScene) {
        self.absorb_steps(a, scene);
        for redo in std::mem::take(&mut a.undo_asked) {
            a.flush(scene);
            self.absorb_steps(a, scene);
            if redo {
                self.do_redo(scene);
            } else {
                self.do_undo(scene);
            }
            a.after_undo(scene);
        }
        self.key = (scene.sgen, scene.xgen);
    }

    pub(super) fn key_from_model(&mut self, scene: &mut BuildScene, asked: Vec<ObjId>) {
        self.animator(scene, |a, scene| a.key_requested(scene, asked));
    }

    pub(super) fn animate_drop(&mut self, p: &std::path::Path, scene: &mut BuildScene) {
        self.animator(scene, |a, scene| a.drop_audio(p, scene));
    }

    /// The command that was picked. One that only shaping answers goes back to Shape and stays pending for it.
    fn animate_pending(&mut self, scene: &mut BuildScene) {
        let Some(c) = self.pending.take() else { return };
        match c.as_str() {
            "undo" | "redo" => self.animator(scene, |a, _| a.undo_asked.push(c == "redo")),
            "animate" => {}
            "modelling" => self.leave_animate(scene),
            "quad" | "frame" | "history" | "uv" | "isolate" | "rename" | "wire" | "snap" => self.run_named(&c, scene),
            other if other.starts_with("anim:") => self.animator(scene, |a, scene| a.run_command(other, scene)),
            _ => {
                self.leave_animate(scene);
                self.pending = Some(c);
            }
        }
    }

    /// The keys that mean the same in Shape: the camera's and the panels'. The rest are the animator's.
    fn animate_keys(&mut self, ctx: &egui::Context, scene: &mut BuildScene, cx: &mut TabCtx) {
        let busy = self.mk.walk.is_some() || self.anim.as_ref().is_some_and(|a| a.takes_letters());
        if busy || crate::theme::keys_taken(ctx) || ctx.input(|i| i.pointer.secondary_down()) {
            return;
        }
        let pressed: Vec<(Key, egui::Modifiers)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
                .collect()
        });
        let in_uv = self.keys_in_uv(ctx);
        for (k, m) in pressed {
            let ctrl = m.command || m.ctrl;
            if in_uv && !ctrl && super::viewport::uv_key(k) {
                continue;
            }
            let shared = match k {
                Key::Num0 | Key::Num1 | Key::Num2 | Key::Num3 | Key::Num4 => m.is_none(),
                Key::Num5 | Key::Num6 | Key::Num7 | Key::Num8 | Key::Num9 => m.is_none(),
                Key::Home | Key::N | Key::T | Key::Slash => m.is_none(),
                Key::H => m.alt && !ctrl && !m.shift,
                Key::Space => ctrl,
                Key::Backtick => m.shift && !ctrl && !m.alt,
                Key::Q if m.alt => {
                    self.toggle_quad();
                    false
                }
                _ => false,
            };
            if shared {
                self.model_key(k, m, scene, cx, ctx);
            }
        }
    }

    /// Before a frame of Animate is drawn. A command may leave the mode here.
    pub(super) fn animate_start(&mut self, ctx: &egui::Context, scene: &mut BuildScene, cx: &mut TabCtx) {
        self.animate_pending(scene);
        if !self.animating {
            return;
        }
        self.animate_keys(ctx, scene, cx);
        let asked = take_key_requests();
        // On the UV panel the letters are its own, as in Shape.
        let ctrl = ctx.input(|i| i.modifiers.command || i.modifiers.ctrl);
        let keys = self.mk.walk.is_none() && (ctrl || !self.keys_in_uv(ctx));
        let aside = self.iso.clone();
        self.animator(scene, |a, scene| {
            if !asked.is_empty() {
                a.key_requested(scene, asked);
            }
            a.begin(ctx, scene, cx.dt, keys, aside.as_ref());
        });
    }

    /// After a frame of Animate. A tool of the column, Edit and what the panels start (painting, weights) belong to
    /// Shape: picking one goes back there with it.
    pub(super) fn animate_end(&mut self, ctx: &egui::Context, scene: &mut BuildScene) {
        self.animator(scene, |a, scene| a.finish(ctx, scene));
        self.collection_popup(scene, ctx);
        // A menu's Move freely waits for the next frame of Shape's view.
        if self.tool != Tool::Select || self.editing() || self.grab_req {
            self.leave_animate(scene);
            ctx.request_repaint();
        }
    }

    /// The view while animating: Shape's camera, helpers and shelf drops around the animator's picking and posing.
    pub(super) fn animate_pane(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        crate::wallpaper::exclude(rect);
        let mods = ctx.input(|i| i.modifiers);
        self.vp_rect = rect;
        self.vp_ppp = ctx.pixels_per_point();
        self.vp_shift = mods.shift;
        self.ctrl_held = mods.ctrl || mods.command;
        self.transient = HelperGeo::default();
        self.hud.clear();
        let walking = self.walk_step(&ctx, cx.dt);
        self.steer(&ctx, &resp, mods, walking, cx.dt);
        if resp.hovered() && !walking && self.shelf_drag.is_none() {
            let by = ctx.input(|i| i.smooth_scroll_delta.y);
            if by != 0.0 {
                self.cam.zoom(by);
            }
        }
        self.shelf_drop(scene, cx, rect, &ctx);
        self.animator(scene, |a, scene| a.pose(scene));
        let ptr = ctx.input(|i| i.pointer.latest_pos());
        let gizmo = self.with_posed(|this, posed| {
            if this.mat_drag.is_some() {
                this.drop_preview(posed, rect, ptr);
            }
            if this.view.helpers {
                this.draw_wires(posed);
            }
            this.overlay_geometry(posed);
            (this.gizmo_basis(posed), this.pivot_point(posed))
        });
        let (basis, pivot) = gizmo.unwrap_or((Vec3::AXES, None));
        let mut a = self.take_animator();
        let mut stage = Stage {
            r: &mut self.r,
            transient: &self.transient,
            aside: self.iso.as_ref(),
            work_y: self.work_y,
            basis,
            pivot,
            each: self.mk.pivot == Pivot::Individual,
            snap: self.snap,
            walking,
        };
        a.viewport(ui, &resp, scene, cx, &mut stage);
        self.settle(&mut a, scene);
        self.put_animator(a);
        self.rendered = true;
        if self.r.animating() {
            ctx.request_repaint();
        }
        let painter = ui.painter_at(rect);
        self.with_posed(|this, posed| this.overlay_labels(posed, rect, &painter));
        self.draw_cursor(rect, &painter);
        self.mat_drag_picture(&ctx, cx.shared);
        self.draw_hud(&painter, rect);
        self.axis_widget(ui, rect);
    }

    pub(super) fn pose_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        self.animator(scene, |a, scene| a.inspector(ui, scene));
    }

    pub(super) fn timeline_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        self.animator(scene, |a, scene| a.timeline(ui, scene));
    }

    pub(super) fn animate_options(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        self.animator(scene, |a, _| a.options(ui));
    }

    /// History went to another step: the animator's picked keys and pose are of the one before.
    pub(super) fn animate_went_back(&mut self, scene: &mut BuildScene) {
        self.animator(scene, |a, scene| a.after_undo(scene));
    }

    pub(super) fn anim_scenario(&mut self, cx: &mut TabCtx) {
        let handle = self.handle.clone();
        let mut g = handle.write().unwrap_or_else(|e| e.into_inner());
        let s: &mut BuildScene = &mut g;
        if !self.initialized {
            self.initialized = true;
            self.push_snap(s, super::history_panel::OPENED);
        }
        self.pending = None;
        self.enter_animate(s);
        let mut a = self.take_animator();
        let (walk, wave, arm) = a.scenario_keys(s, cx);
        let keys = |s: &BuildScene| s.anims.iter().find(|c| c.id == wave).map_or(0, |c| c.tracks[&arm].rot.len());
        self.settle(&mut a, s);
        a.undo_asked.push(false);
        self.settle(&mut a, s);
        assert_eq!(keys(s), 2, "one undo takes the paste back");
        a.undo_asked.push(true);
        self.settle(&mut a, s);
        assert_eq!(keys(s), 3, "redo brings it back");
        a.scenario_view(s, cx, walk);
        self.put_animator(a);
        self.key = (s.sgen, s.xgen);
    }
}
