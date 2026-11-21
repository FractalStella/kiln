//! UX fixes from hands-on QA: the "open a file while a rig is open" choice, mode nudges with a one-click switch, the Setup / Animate badge,
//! re-parenting a bone by clicking its new parent (R), Key all, the automatic rest key at 0 s and the weight-share cap.
use super::*;
use crate::theme;
use std::time::Instant;

pub struct Qa {
    /// Weights tool: Add stops at this weight, so several bones can share one area (0.5 = half each)
    pub wp_cap: f32,
    /// files waiting for the "add as layers / replace the rig" answer
    pub open_ask: Vec<PathBuf>,
    /// R: the bone being re-parented; the next canvas click picks its parent
    pub reparent: Option<u32>,
    /// first key of a channel at t > 0 also keys the rest value at 0 s (Moho-style frame 0)
    pub rest_key: bool,
    pub(super) nudge: Option<(String, Instant, Option<Mode>)>,
    /// bones selected most recently: skinning a layer picked after them uses only these
    pub last_bones: Vec<u32>,
    /// Animate: dragging a bone bends its chain to follow the mouse (IK); `ik_full` = up to the root bone instead of bone + parent
    pub ik: bool, pub ik_full: bool,
    pub show_names: bool,
    /// playback speed (1 = real time)
    pub speed: f32,
    pub pose_clip: super::qol::PoseClip,
    pub(super) sync: super::sync::SyncState,
    /// Simple mode: only the basics (bones, mesh bend, swap sets, opacity / visibility keys); remembered between runs
    pub simple: bool,
}
impl Default for Qa { fn default() -> Self { Self { simple: load_simple(), wp_cap: 1.0, open_ask: vec![], reparent: None, rest_key: true, nudge: None, last_bones: vec![], sync: Default::default(), ik: false, ik_full: false, show_names: false, speed: 1.0, pose_clip: vec![] } } }

pub(super) fn prefs_path() -> Option<PathBuf> { crate::shell::data_dir(cfg!(test) || crate::dev_env("KILN_INPUT").is_ok() || crate::dev_env("KILN_SCENARIO").is_ok()).map(|d| d.join("rig2d.json")) }
/// Rig 2D's own settings file (Simple mode, export settings).
pub(super) fn prefs_json() -> Option<serde_json::Value> { prefs_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()) }
fn load_simple() -> bool { prefs_json().and_then(|v| v.get("simple").and_then(|x| x.as_bool())).unwrap_or(false) }

impl Rig2d {
    /// Switch Simple mode: tools and panels it hides are left (tool back to Select, dope sheet instead of curves) and the choice is saved.
    pub(super) fn set_simple(&mut self, on: bool) {
        self.qa.simple = on;
        if on { if !matches!(self.tool, Tool::Select | Tool::Bone | Tool::Mesh | Tool::Pivot) { self.tool = Tool::Select; } self.x.curves = false; self.dr.open = false; self.ext_ui.assets_open = false; self.sc.cam_view = false; self.dirty = true; }
        self.save_prefs();
        self.status = if on { "Simple mode: bones, mesh bend, swap sets and opacity. Click Simple again for every tool".into() } else { "Full mode: every tool and panel".into() };
    }
    /// A message shown big on the canvas for a few seconds (and in the status bar); `switch` adds a button that changes mode.
    pub(super) fn nudge(&mut self, msg: impl Into<String>, switch: Option<Mode>) { let m = msg.into(); self.status = m.clone(); self.qa.nudge = Some((m, Instant::now(), switch)); }

    /// Mode badge (bottom left of the canvas; red frame in Animate), the latest nudge, and the re-parent prompt.
    pub(super) fn mode_overlay(&mut self, ui: &egui::Ui, rect: Rect) {
        let painter = ui.painter_at(rect); let anim = self.mode == Mode::Animate; let red = Color32::from_rgb(225, 64, 52);
        painter.rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(if anim { 3.0 } else { 2.0 }, if anim { red.gamma_multiply(0.85) } else { theme::TEAL.gamma_multiply(0.7) }), egui::StrokeKind::Inside);
        let mut badge = None;
        egui::Area::new(egui::Id::unique("rig2d_mode_badge")).fixed_pos(rect.left_bottom() + vec2(10.0, -36.0)).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).fill(if anim { red.gamma_multiply(0.9) } else { theme::TEAL.gamma_multiply(0.55) }).inner_margin(egui::Margin::symmetric(8, 3)).show(ui, |ui| { ui.horizontal(|ui| {
                let (t, tip) = if anim { (format!("ANIMATE  ·  {:.2} s", self.t), "Animate: moving, rotating or scaling records keys at the playhead.\nClick (or Tab) to go back to Setup and edit the rest pose: bones, binding, meshes.") }
                    else { ("SETUP  ·  rest pose".to_string(), "Setup: edits change the rest pose (draw bones, bind layers, shape meshes).\nClick (or Tab) to switch to Animate and record keys.") };
                if ui.add(egui::Label::new(egui::RichText::new(t).strong().color(Color32::WHITE)).sense(egui::Sense::click())).on_hover_text(tip).clicked() { badge = Some(if anim { Mode::Setup } else { Mode::Animate }); }
            }); });
        });
        if let Some(m) = badge { self.set_mode(m); }
        let prompt = self.qa.reparent.map(|b| (format!("Re-parent '{}': click the new parent bone · click empty space = no parent · Esc cancels", self.bone_name(b)), None));
        let live = self.qa.nudge.as_ref().filter(|n| n.1.elapsed().as_secs_f32() < 4.5).map(|n| (n.0.clone(), n.2));
        let Some((msg, switch)) = prompt.or(live) else { self.qa.nudge = None; return };
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        let mut go = None; let mut close = false;
        egui::Area::new(egui::Id::unique("rig2d_nudge")).fixed_pos(pos2(rect.center().x, rect.min.y + 52.0)).pivot(egui::Align2::CENTER_TOP).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).stroke(Stroke::new(1.0, theme::EMBER)).show(ui, |ui| { ui.horizontal(|ui| {
                ui.label(egui::RichText::new(msg).color(theme::BONE));
                if let Some(m) = switch { if ui.button(if m == Mode::Setup { "Switch to Setup" } else { "Switch to Animate" }).clicked() { go = Some(m); } }
                if self.qa.reparent.is_none() && crate::theme::icon_btn(ui, "close", "Remove").clicked() { close = true; }
            }); });
        });
        if let Some(m) = go { self.set_mode(m); self.qa.nudge = None; } if close { self.qa.nudge = None; }
    }

    /// R / "Set parent": arm click-to-reparent for the selected bone.
    pub(super) fn begin_reparent(&mut self) {
        let Sel::Bone(b) = self.sel else { self.nudge("Select a bone first, then press R and click its new parent", None); return };
        if self.mode == Mode::Animate { self.nudge("Re-parenting changes the skeleton: do it in Setup", Some(Mode::Setup)); return; }
        self.qa.reparent = Some(b);
    }
    /// The click after R: a bone becomes the parent, empty space clears the parent. True when the click was used.
    pub(super) fn reparent_click(&mut self, origin: Pos2, p: Pos2) -> bool {
        let Some(child) = self.qa.reparent.take() else { return false };
        let np = self.hit_bone(origin, p);
        if np == Some(child) { self.qa.reparent = Some(child); return true; }
        if !self.reparent_bone(child, np) && self.status.contains("own child") { self.nudge("A bone can't be parented to its own child", None); }
        self.sel_only(Sel::Bone(child)); true
    }

    /// Key every bone and every layer that isn't skinned, at the playhead (Moho's "key the whole pose").
    pub(super) fn key_all(&mut self) {
        let Some(doc) = &self.doc else { return };
        let bones: Vec<u32> = doc.bones.iter().map(|b| b.id).collect();
        let nodes: Vec<Id> = (0..doc.nodes.len()).filter(|i| doc.is_live(*i) && !doc.is_bound(*i) && !doc.fx.is_effect(*i)).collect();
        if self.mode != Mode::Animate { self.set_mode(Mode::Animate); }
        let rest = std::mem::replace(&mut self.qa.rest_key, false);
        for t in bones.iter().map(|b| Target::Bone(*b)).chain(nodes.iter().map(|i| Target::Node(*i))) { for c in [Chan::X, Chan::Y, Chan::Rot, Chan::Sx, Chan::Sy] { let v = self.cur_val(t, c); self.set_chan_nr(t, c, v); } }
        self.qa.rest_key = rest;
        bump_rev(); self.dirty = true; self.refresh_pose(); self.commit();
        self.nudge(crate::pl(format!("Keyed the whole pose at {:.2} s: {} bone(s), {} layer(s)", self.t, bones.len(), nodes.len())), None);
    }
    /// Rest (Setup) value of a channel.
    pub(super) fn rest_val(&self, t: Target, c: Chan) -> Option<f32> {
        let d = self.doc.as_ref()?;
        Some(match t {
            Target::Node(i) => { let x = &d.nodes.get(i)?.xf; match c { Chan::X => x.x, Chan::Y => x.y, Chan::Rot => x.rot, Chan::Sx => x.sx, Chan::Sy => x.sy, Chan::Alpha => x.alpha } }
            Target::Bone(b) => { let x = d.bones.iter().find(|x| x.id == b)?; match c { Chan::X => x.x, Chan::Y => x.y, Chan::Rot => x.rot, Chan::Sx => x.sx, Chan::Sy => x.sy, Chan::Alpha => 1.0 } }
        })
    }

    /// Opening a file while a rig is open: ask instead of silently adding layers or replacing the rig.
    pub(super) fn ask_open(&mut self, p: PathBuf) { if !self.qa.open_ask.contains(&p) { self.qa.open_ask.push(p); } }
    pub(super) fn open_ask_dialog(&mut self, ctx: &egui::Context) {
        if self.qa.open_ask.is_empty() { return; }
        let files = self.qa.open_ask.clone(); let images = files.iter().all(|p| images::is_image(p));
        let name = |p: &PathBuf| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string());
        let mut act: Option<u8> = None;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { act = Some(0); }
        egui::Window::new("Open file").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(if files.len() == 1 { format!("Open '{}'", name(&files[0])) } else { format!("Open {} files", files.len()) });
            ui.label(egui::RichText::new("A rig is already open in Rig 2D. Kiln shows one rig at a time.").small().color(theme::BONE3));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if images && ui.button(if files.len() == 1 { "Add as a new layer" } else { "Add as new layers" }).on_hover_text("Keeps the current rig and adds the picture(s) on top").clicked() { act = Some(1); }
                if files.len() == 1 && super::sync::syncable(&files[0]) && ui.button("Follow it as the rig's source").on_hover_text("Keeps the current rig and links it to this file: saving the file updates the layers (bones, weights and keys stay)").clicked() { act = Some(3); }
                if files.len() == 1 && ui.button("Replace the current rig").on_hover_text("Closes the current rig and opens this file instead. Save first (Ctrl+S) if you want to keep it.").clicked() { act = Some(2); }
                if ui.button("Cancel  (Esc)").clicked() { act = Some(0); }
            });
        });
        match act {
            Some(1) => { self.qa.open_ask.clear(); self.add_image_layers(&files, None); }
            Some(2) => { self.qa.open_ask.clear(); self.start_open(files[0].clone()); }
            Some(3) => { self.qa.open_ask.clear(); self.link_source_file(files[0].clone()); }
            Some(_) => self.qa.open_ask.clear(),
            None => {}
        }
    }
}
