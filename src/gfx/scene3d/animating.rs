use super::*;
use crate::gfx::scene3d::animate::{self, Animator};

pub(super) const STATE: &str = "animate.json";
pub(super) const COMMANDS: [(&str, &str); 5] = [
    ("Animation: play or pause", "anim:play"),
    ("Animation: insert key", "anim:key"),
    ("Animation: remove keys at the playhead", "anim:unkey"),
    ("Animation: add a marker", "anim:marker"),
    ("Animation: new clip", "anim:clip"),
];

impl BuildTab {
    fn take_animator(&mut self) -> Box<Animator> {
        self.anim.take().unwrap_or_else(|| Box::new(animate::new(&self.gpu, &self.rs, self.handle.clone())))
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
        self.uv.open = false;
        self.still.open = false;
        self.hide_side = false;
        self.hide_tools = false;
        self.go_to_mode(scene, 0);
        self.gdrag = None;
        self.grab = false;
        self.painting = false;
        let mut a = self.take_animator();
        if self.rendered {
            a.cam = self.cam.clone();
            a.framed = true;
        } else {
            a.framed = false;
        }
        a.sel = Sel::default();
        a.sel.set_objs(self.sel.objs.clone(), scene);
        self.anim = Some(a);
        self.animating = true;
        self.anim_back = if self.mk.workspace == 6 { 0 } else { self.mk.workspace };
        self.mk.workspace = 6;
    }

    pub(super) fn leave_animate(&mut self, scene: &mut BuildScene) {
        if !self.animating {
            return;
        }
        let mut a = self.take_animator();
        a.flush(scene);
        a.playing = false;
        a.leave = false;
        self.absorb_steps(&mut a, scene);
        if a.framed {
            self.cam = a.cam.clone();
        }
        self.sel.set_objs(a.sel.objs.clone(), scene);
        self.picker.invalidate();
        self.anim = Some(a);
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
        if let Some(t) = self.toast.take() {
            a.toast = Some(t);
        }
        self.key = (scene.sgen, scene.xgen);
    }

    pub(super) fn key_from_model(&mut self, scene: &mut BuildScene, asked: Vec<ObjId>) {
        let mut a = self.take_animator();
        a.key_requested(scene, asked);
        self.absorb_steps(&mut a, scene);
        if let Some(t) = a.toast.take() {
            self.toast = Some(t);
        }
        self.anim = Some(a);
    }

    pub(super) fn animate_drop(&mut self, p: &std::path::Path, scene: &mut BuildScene) {
        let mut a = self.take_animator();
        a.drop_audio(p, scene);
        self.settle(&mut a, scene);
        self.anim = Some(a);
    }

    fn animate_pending(&mut self, a: &mut Animator, scene: &mut BuildScene) {
        let Some(c) = self.pending.take() else { return };
        match c.as_str() {
            "undo" => a.undo_asked.push(false),
            "redo" => a.undo_asked.push(true),
            "history" => self.history = !self.history,
            "animate" => {}
            "modelling" => a.leave = true,
            other if other.starts_with("anim:") => a.run_command(other, scene),
            _ => {
                a.leave = true;
                self.pending = Some(c);
            }
        }
    }

    pub(super) fn animate_frame(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        let mut a = self.take_animator();
        self.animate_pending(&mut a, scene);
        self.settle(&mut a, scene);
        if std::mem::take(&mut a.leave) {
            self.anim = Some(a);
            self.leave_animate(scene);
            ctx.request_repaint();
            self.top_bar(ui, scene, cx);
            return;
        }
        let asked = take_key_requests();
        if !asked.is_empty() {
            a.key_requested(scene, asked);
        }
        a.begin(&ctx, scene, cx.dt);
        self.settle(&mut a, scene);
        self.history_window(&ctx, scene);
        self.anim = Some(a);
        self.anim_top_bar(ui, scene, cx);
        if !self.animating {
            ctx.request_repaint();
            return;
        }
        let mut a = self.take_animator();
        self.settle(&mut a, scene);
        a.body(ui, scene, cx);
        self.settle(&mut a, scene);
        let leave = std::mem::take(&mut a.leave);
        self.anim = Some(a);
        self.rendered = true;
        if leave {
            self.leave_animate(scene);
            ctx.request_repaint();
        }
    }

    fn anim_top_bar(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let me = std::cell::RefCell::new((&mut *self, &mut *scene, &mut *cx));
        crate::theme::top_bar(
            ui,
            "model_animate",
            |ui| {
                let mut g = me.borrow_mut();
                let (this, scene, _) = &mut *g;
                this.mode_switch(ui, scene);
                if this.animating
                    && let Some(a) = this.anim.as_mut()
                {
                    a.bar_left(ui, scene);
                }
            },
            |ui| {
                let mut g = me.borrow_mut();
                let (this, scene, cx) = &mut *g;
                let r = crate::theme::primary_button(
                    ui,
                    "export",
                    "Export",
                    "Export the model with its clips: glTF for any 3D app, or a ready-to-drag engine bundle",
                );
                if std::mem::take(&mut this.export_asked) {
                    egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&r));
                }
                crate::theme::export_window(&r, |ui| {
                    this.export_menu(ui, scene, cx);
                });
                if crate::theme::quiet_button(ui, "Import…", "Import a 3D file (or drop one on the window)").clicked() {
                    panels::ask_import_dialog();
                }
                crate::theme::more_menu(ui, "More", |ui| {
                    let (back, forward) = (this.undo_idx > 0, this.undo_idx + 1 < this.undo.len());
                    if ui
                        .add_enabled(back, crate::theme::kit::Button::new("Undo").shortcut_text("Ctrl+Z"))
                        .on_disabled_hover_text("Nothing to undo yet")
                        .clicked()
                    {
                        this.pending = Some("undo".into());
                        ui.ctx().request_repaint();
                        ui.close();
                    }
                    if ui
                        .add_enabled(forward, crate::theme::kit::Button::new("Redo").shortcut_text("Ctrl+Shift+Z"))
                        .on_disabled_hover_text("Nothing to redo")
                        .clicked()
                    {
                        this.pending = Some("redo".into());
                        ui.ctx().request_repaint();
                        ui.close();
                    }
                    if crate::theme::kit::selectable_label(ui, this.history, "History…")
                        .on_hover_text("Every step you can go back to")
                        .clicked()
                    {
                        this.history = !this.history;
                        ui.close();
                    }
                });
                ui.add_space(6.0);
                this.workspace_box(ui, scene);
            },
        );
        self.poll_files(ui, scene, cx);
    }

    pub(super) fn anim_scenario(&mut self, cx: &mut TabCtx) {
        let handle = self.handle.clone();
        let mut g = handle.write().unwrap_or_else(|e| e.into_inner());
        let s: &mut BuildScene = &mut g;
        if !self.initialized {
            self.initialized = true;
            self.push_snap(s, "open");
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
        a.framed = true;
        self.anim = Some(a);
        self.key = (s.sgen, s.xgen);
    }
}
