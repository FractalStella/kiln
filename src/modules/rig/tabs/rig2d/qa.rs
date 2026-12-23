use super::*;
use crate::theme;
use crate::ui::dialog::{Answer, Dialog};
use std::time::Instant;

pub struct Qa {
    pub wp_cap: f32,
    pub open_ask: Vec<PathBuf>,
    pub reparent: Option<u32>,
    pub rest_key: bool,
    pub(super) nudge: Option<(String, Instant, Option<Mode>)>,
    pub last_bones: Vec<u32>,
    pub ik: bool,
    pub ik_full: bool,
    pub show_names: bool,
    pub speed: f32,
    pub pose_clip: super::qol::PoseClip,
    pub(super) sync: super::sync::SyncState,
    pub simple: bool,
}
impl Default for Qa {
    fn default() -> Self {
        Self {
            simple: load_simple(),
            wp_cap: 1.0,
            open_ask: vec![],
            reparent: None,
            rest_key: true,
            nudge: None,
            last_bones: vec![],
            sync: Default::default(),
            ik: false,
            ik_full: false,
            show_names: false,
            speed: 1.0,
            pose_clip: vec![],
        }
    }
}

pub(super) fn prefs_path() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test) || crate::dev_env("KILN_INPUT").is_ok() || crate::dev_env("KILN_SCENARIO").is_ok())
        .map(|d| d.join("rig2d.json"))
}
pub(super) fn prefs_json() -> Option<serde_json::Value> {
    prefs_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok())
}
fn load_simple() -> bool {
    prefs_json().and_then(|v| v.get("simple").and_then(|x| x.as_bool())).unwrap_or(false)
}

impl Rig2d {
    pub(super) fn set_simple(&mut self, on: bool) {
        self.qa.simple = on;
        if on {
            if !matches!(self.tool, Tool::Select | Tool::Bone | Tool::Mesh | Tool::Pivot) {
                self.tool = Tool::Select;
            }
            self.x.curves = false;
            self.dr.open = false;
            self.ext_ui.assets_open = false;
            self.sc.cam_view = false;
            self.dirty = true;
        }
        self.save_prefs();
        self.status = if on {
            "Simple mode: bones, mesh bend, swap sets and opacity. Click Simple again for every tool".into()
        } else {
            "Full mode: every tool and panel".into()
        };
    }
    pub(super) fn nudge(&mut self, msg: impl Into<String>, switch: Option<Mode>) {
        let m = msg.into();
        self.status = m.clone();
        self.qa.nudge = Some((m, Instant::now(), switch));
    }

    pub(super) fn mode_overlay(&mut self, ui: &egui::Ui, rect: Rect) {
        let anim = self.mode == Mode::Animate;
        let mut badge = None;
        egui::Area::new(egui::Id::unique("rig2d_mode_badge")).fixed_pos(rect.left_bottom() + vec2(10.0, -36.0)).order(egui::Order::Middle).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).fill(if anim { ui.style().visuals.window_fill } else { theme::CONTROL }).inner_margin(egui::Margin::symmetric(8, 3)).show(ui, |ui| { ui.horizontal(|ui| {
                let (t, tip) = if anim { (format!("ANIMATE  ·  {:.2} s", self.t), "Animate: moving, rotating or scaling records keys at the playhead.\nClick (or Tab) to go back to Setup and edit the rest pose: bones, binding, meshes.") }
                    else { ("SETUP  ·  rest pose".to_string(), "Setup: edits change the rest pose (draw bones, bind layers, shape meshes).\nClick (or Tab) to switch to Animate and record keys.") };
                if ui.add(egui::Label::new(egui::RichText::new(t).strong().color(theme::TEXT)).sense(egui::Sense::click())).on_hover_text(tip).clicked() { badge = Some(if anim { Mode::Setup } else { Mode::Animate }); }
            }); });
        });
        if let Some(m) = badge {
            self.set_mode(m);
        }
        let prompt = self.qa.reparent.map(|b| {
            (format!("Re-parent '{}': click the new parent bone · click empty space = no parent · Esc cancels", self.bone_name(b)), None)
        });
        let live = self.qa.nudge.as_ref().filter(|n| n.1.elapsed().as_secs_f32() < 4.5).map(|n| (n.0.clone(), n.2));
        let Some((msg, switch)) = prompt.or(live) else {
            self.qa.nudge = None;
            return;
        };
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        let mut go = None;
        let mut close = false;
        egui::Area::new(egui::Id::unique("rig2d_nudge"))
            .fixed_pos(pos2(rect.center().x, rect.min.y + 52.0))
            .pivot(egui::Align2::CENTER_TOP)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).stroke(Stroke::new(1.0, theme::ACCENT)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(msg).color(theme::TEXT));
                        if let Some(m) = switch {
                            if crate::theme::btn_any(ui, if m == Mode::Setup { "Switch to Setup" } else { "Switch to Animate" }).clicked() {
                                go = Some(m);
                            }
                        }
                        if self.qa.reparent.is_none() && crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                            close = true;
                        }
                    });
                });
            });
        if let Some(m) = go {
            self.set_mode(m);
            self.qa.nudge = None;
        }
        if close {
            self.qa.nudge = None;
        }
    }

    pub(super) fn begin_reparent(&mut self) {
        let Sel::Bone(b) = self.sel else {
            self.nudge("Select a bone first, then press R and click its new parent", None);
            return;
        };
        if self.mode == Mode::Animate {
            self.nudge("Re-parenting changes the skeleton: do it in Setup", Some(Mode::Setup));
            return;
        }
        self.qa.reparent = Some(b);
    }
    pub(super) fn reparent_click(&mut self, origin: Pos2, p: Pos2) -> bool {
        let Some(child) = self.qa.reparent.take() else { return false };
        let np = self.hit_bone(origin, p);
        if np == Some(child) {
            self.qa.reparent = Some(child);
            return true;
        }
        if !self.reparent_bone(child, np) && self.status.contains("own child") {
            self.nudge("A bone can't be parented to its own child", None);
        }
        self.sel_only(Sel::Bone(child));
        true
    }

    pub(super) fn key_all(&mut self) {
        let Some(doc) = &self.doc else { return };
        let bones: Vec<u32> = doc.bones.iter().map(|b| b.id).collect();
        let nodes: Vec<Id> = (0..doc.nodes.len()).filter(|i| doc.is_live(*i) && !doc.is_bound(*i) && !doc.fx.is_effect(*i)).collect();
        if self.mode != Mode::Animate {
            self.set_mode(Mode::Animate);
        }
        let rest = std::mem::replace(&mut self.qa.rest_key, false);
        for t in bones.iter().map(|b| Target::Bone(*b)).chain(nodes.iter().map(|i| Target::Node(*i))) {
            for c in [Chan::X, Chan::Y, Chan::Rot, Chan::Sx, Chan::Sy] {
                let v = self.cur_val(t, c);
                self.set_chan_nr(t, c, v);
            }
        }
        self.qa.rest_key = rest;
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
        self.nudge(crate::pl(format!("Keyed the whole pose at {:.2} s: {} bone(s), {} layer(s)", self.t, bones.len(), nodes.len())), None);
    }
    pub(super) fn rest_val(&self, t: Target, c: Chan) -> Option<f32> {
        let d = self.doc.as_ref()?;
        Some(match t {
            Target::Node(i) => {
                let x = &d.nodes.get(i)?.xf;
                match c {
                    Chan::X => x.x,
                    Chan::Y => x.y,
                    Chan::Rot => x.rot,
                    Chan::Sx => x.sx,
                    Chan::Sy => x.sy,
                    Chan::Alpha => x.alpha,
                }
            }
            Target::Bone(b) => {
                let x = d.bones.iter().find(|x| x.id == b)?;
                match c {
                    Chan::X => x.x,
                    Chan::Y => x.y,
                    Chan::Rot => x.rot,
                    Chan::Sx => x.sx,
                    Chan::Sy => x.sy,
                    Chan::Alpha => 1.0,
                }
            }
        })
    }

    pub(super) fn ask_open(&mut self, p: PathBuf) {
        if !self.qa.open_ask.contains(&p) {
            self.qa.open_ask.push(p);
        }
    }
    pub(super) fn open_ask_dialog(&mut self, ctx: &egui::Context) {
        if self.qa.open_ask.is_empty() {
            return;
        }
        let files = self.qa.open_ask.clone();
        let images = files.iter().all(|p| images::is_image(p));
        let name = |p: &PathBuf| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string());
        let mut act: Option<u8> = None;
        let one = files.len() == 1;
        // What each button does, in the order they are added. The one that keeps the open rig comes first.
        let mut choices: Vec<(&str, &str, u8)> = Vec::new();
        if images {
            let label = if one { "Add as a new layer" } else { "Add as new layers" };
            choices.push((label, "Keeps the current rig and adds the picture(s) on top", 1));
        }
        if one && super::sync::syncable(&files[0]) {
            choices.push((
                "Follow it as the rig's source",
                "Keeps the current rig and links it to this file: saving the file updates the layers (bones, weights and keys stay)",
                3,
            ));
        }
        if one {
            choices.push((
                "Replace the current rig",
                "Closes the current rig and opens this file instead. Save first (Ctrl+S) if you want to keep it.",
                2,
            ));
        }
        let title = if one { format!("Open {}", name(&files[0])) } else { format!("Open {} files", files.len()) };
        let mut form = Dialog::new(title).wide();
        for (i, (label, tip, what)) in choices.iter().enumerate() {
            form = if i == 0 { form.main(*label).tip(*tip) } else { form.other(*label, *tip) };
            // Alone, it is the main button: Enter must not throw the open rig away.
            if i == 0 && *what == 2 {
                form = form.destroys();
            }
        }
        let answer = form.show(ctx, |ui, _| {
            crate::theme::note(ui, crate::theme::Tone::Gold, "A rig is already open in Rig 2D. Kiln shows one rig at a time.");
        });
        match answer {
            Answer::Waiting => {}
            Answer::Cancel => act = Some(0),
            Answer::Main => act = choices.first().map(|c| c.2),
            Answer::Other(i) => act = choices.get(i + 1).map(|c| c.2),
        }
        match act {
            Some(1) => {
                self.qa.open_ask.clear();
                self.add_image_layers(&files, None);
            }
            Some(2) => {
                self.qa.open_ask.clear();
                self.start_open(files[0].clone());
            }
            Some(3) => {
                self.qa.open_ask.clear();
                self.link_source_file(files[0].clone());
            }
            Some(_) => self.qa.open_ask.clear(),
            None => {}
        }
    }
}
