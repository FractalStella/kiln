use super::{keyops::*, *};
use crate::theme;

pub(super) fn clip_list(ui: &mut egui::Ui, anims: &[(u32, String)], cur: Option<u32>) -> (Option<u32>, Option<(u32, usize)>) {
    let key = egui::Id::unique("rig2d_clip_drag");
    let mut held: Option<u32> = ui.data(|d| d.get_temp(key));
    let (mut pick, mut drop) = (None, None);
    let mut rects = vec![];
    for (id, n) in anims {
        let sel = cur == Some(*id) || held == Some(*id);
        let r = ui
            .add_sized(
                [ui.available_width().max(120.0), 20.0],
                crate::theme::kit::Button::new(n).selected(sel).frame(sel).sense(egui::Sense::click_and_drag()),
            )
            .on_hover_text("Click to edit this clip. Drag it up or down to change the clip order (also the order of exported clips)");
        if r.clicked() {
            pick = Some(*id);
            ui.close();
        }
        if r.drag_started() {
            held = Some(*id);
        }
        rects.push(r.rect);
    }
    if let Some(h) = held {
        let (y, down) = ui.input(|i| (i.pointer.latest_pos().map(|p| p.y), i.pointer.primary_down()));
        let slot = y.map(|y| rects.iter().filter(|r| y > r.center().y).count());
        if let (Some(slot), Some(first), Some(last)) = (slot, rects.first(), rects.last()) {
            let yy = if slot == 0 { first.min.y } else { rects[slot - 1].max.y };
            ui.painter().line_segment([pos2(first.min.x, yy), pos2(last.max.x, yy)], Stroke::new(2.0, theme::ACCENT));
        }
        if !down {
            if let Some(slot) = slot {
                drop = Some((h, slot));
            }
            held = None;
        }
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| match held {
        Some(h) => {
            d.insert_temp(key, h);
        }
        None => {
            d.remove::<u32>(key);
        }
    });
    (pick, drop)
}
pub(super) fn slot_index(from: usize, slot: usize, len: usize) -> usize {
    if slot > from { slot - 1 } else { slot }.min(len.saturating_sub(1))
}

#[derive(Clone, Debug)]
pub enum TlDrag {
    None,
    Scrub,
    Move { anchor: f32 },
    Marquee { from: Pos2, add: bool, base: Vec<KSel> },
}
pub struct Ext {
    pub ksel: Vec<KSel>,
    pub tl_drag: TlDrag,
    pub clip: Vec<ClipKey>,
    pub tl_all: bool,
    pub curves: bool,
    pub loop_at_playhead: bool,
    pub tscale: f32,
    pub tl_scroll: f32,
    pub tzoom: f32,
    pub tpan: f32,
    pub cv: curves::CurveState,
    pub soft_curve: u8,
    pub phys_on: bool,
    pub wp_bend: f32,
    pub mesh: meshui::MeshUi,
    pub ease_clip: Option<(Ease, [f32; 2], [f32; 2], Hnd)>,
    pub del_clip: Option<u32>,
    pub frames: Vec<i64>,
    pub xclip: Vec<(XRef, f32, Key)>,
    pub clip_frames: bool,
    pub sfx_lane: crate::sfx::ui::Lane,
}
impl Default for Ext {
    fn default() -> Self {
        Ext {
            ksel: vec![],
            tl_drag: TlDrag::None,
            clip: vec![],
            tl_all: false,
            curves: false,
            loop_at_playhead: false,
            tscale: 1.0,
            tl_scroll: 0.0,
            tzoom: 1.0,
            tpan: 0.0,
            cv: Default::default(),
            soft_curve: 0,
            phys_on: true,
            wp_bend: 0.0,
            mesh: Default::default(),
            ease_clip: None,
            sfx_lane: Default::default(),
            del_clip: None,
            frames: vec![],
            xclip: vec![],
            clip_frames: false,
        }
    }
}

impl Rig2d {
    pub(super) fn sel_target(&self) -> Option<Target> {
        match self.sel {
            Sel::Node(i) => Some(Target::Node(i)),
            Sel::Bone(b) => Some(Target::Bone(b)),
            Sel::None => None,
        }
    }
    pub(super) fn tl_targets(&self) -> Vec<Target> {
        if self.x.tl_all { self.cur_anim().map(all_targets).unwrap_or_default() } else { self.sel_target().into_iter().collect() }
    }
    pub(super) fn anim_mut(&mut self) -> Option<&mut Anim> {
        let id = self.anim?;
        self.doc.as_mut()?.anims.iter_mut().find(|a| a.id == id)
    }
    fn target_name(&self, t: Target) -> String {
        let Some(d) = &self.doc else { return String::new() };
        match t {
            Target::Node(i) => d.nodes.get(i).map_or("?".into(), |n| n.name.clone()),
            Target::Bone(b) => d.bones.iter().find(|x| x.id == b).map_or("?".into(), |x| format!("/{}", x.name)),
        }
    }
    pub(super) fn edit_keys(&mut self, f: impl FnOnce(&mut Anim, &mut Vec<KSel>) -> bool) {
        let mut sel = std::mem::take(&mut self.x.ksel);
        let ok = self.anim_mut().map_or(false, |a| f(a, &mut sel));
        self.x.ksel = sel;
        if ok {
            bump_rev();
            self.commit();
            self.dirty = true;
            self.refresh_pose();
        }
    }
    pub(super) fn delete_key(&mut self) {
        let fr = std::mem::take(&mut self.x.frames);
        self.edit_keys(|a, sel| {
            let n = delete_keys(a, sel) + delete_extras(a, &fr);
            sel.clear();
            n > 0
        });
    }
    pub(super) fn select_all_keys(&mut self, all: bool) {
        let t = if all { self.cur_anim().map(all_targets).unwrap_or_default() } else { self.tl_targets() };
        let s = self.cur_anim().map(|a| select_all(a, &t)).unwrap_or_default();
        self.status = format!("{} keys selected", s.len());
        self.x.frames = if all {
            self.cur_anim().map(|a| key_groups(s.clone(), &extra_times(a)).into_iter().map(|(t, _)| t).collect()).unwrap_or_default()
        } else {
            vec![]
        };
        self.x.ksel = s;
    }
    fn paste_keys_cmd(&mut self) {
        if self.x.clip.is_empty() && self.x.xclip.is_empty() {
            return;
        }
        let (clip, xclip, at, onto) =
            (self.x.clip.clone(), self.x.xclip.clone(), self.t, if self.x.clip_frames { None } else { self.sel_target() });
        let (mut ns, mut xt) = (vec![], vec![]);
        self.edit_keys(|a, sel| {
            ns = paste_keys(a, &clip, onto, at);
            xt = paste_extras(a, &xclip, at);
            *sel = ns.clone();
            true
        });
        self.x.frames = if self.x.clip_frames {
            let mut f: Vec<i64> = ns.iter().map(|k| k.t).chain(xt.iter().copied()).collect();
            f.sort();
            f.dedup();
            f
        } else {
            vec![]
        };
        self.status = format!("pasted {} keys at {:.2}s", ns.len() + xclip.len(), at);
    }
    fn copy_keys_cmd(&mut self) {
        if let Some(a) = self.cur_anim() {
            let mut c = copy_keys(a, &self.x.ksel);
            let fr = &self.x.frames;
            let mut xc = vec![];
            if !fr.is_empty() {
                let kmin = self.x.ksel.iter().map(|k| k.t).min();
                let t0 = fr.iter().copied().chain(kmin).min().unwrap_or(0);
                if let Some(km) = kmin {
                    for k in &mut c {
                        k.dt += (km - t0) as f32 / 10000.0;
                    }
                }
                xc = copy_extras(a, fr, t0);
            }
            self.status = format!("copied {} keys", c.len() + xc.len());
            if !c.is_empty() || !xc.is_empty() {
                self.x.clip_frames = !fr.is_empty();
                self.x.clip = c;
                self.x.xclip = xc;
            }
        }
    }
    fn loop_cmd(&mut self, pingpong: bool) {
        let mut targets: Vec<Target> = self.x.ksel.iter().map(|k| k.target).collect();
        targets.dedup();
        if targets.is_empty() {
            targets = self.tl_targets();
        }
        let mut extras = !self.x.frames.is_empty();
        if targets.is_empty() {
            extras = true;
            targets = self.cur_anim().map(all_targets).unwrap_or_default();
        }
        targets.sort_by_key(|g| format!("{g:?}"));
        targets.dedup();
        let (at_play, t, fps) = (self.x.loop_at_playhead, self.t, self.cur_anim().map_or(30.0, |a| a.fps));
        let mut n = 0;
        self.edit_keys(|a, _| {
            let at = if at_play { (t * fps).round() / fps } else { a.length };
            n = if pingpong { loop_pingpong(a, &targets) } else { loop_first(a, &targets, at) };
            if extras {
                n += loop_extras(a, pingpong, at);
            }
            n > 0
        });
        self.status = if n > 0 {
            format!("{} keys added ({})", n, if pingpong { "ping-pong loop" } else { "loop first" })
        } else {
            "nothing to loop: select a target with keys (or tick All targets)".into()
        };
    }

    pub(super) fn drop_clip(&mut self, aid: u32, slot: usize) {
        let Some(d) = self.doc.as_mut() else { return };
        let Some(from) = d.anims.iter().position(|a| a.id == aid) else { return };
        let to = slot_index(from, slot, d.anims.len());
        if to == from {
            return;
        }
        let a = d.anims.remove(from);
        d.anims.insert(to, a);
        self.commit();
        self.status = format!("clip moved to position {}", to + 1);
    }
    fn clip_menu(&mut self, ui: &mut egui::Ui) {
        if crate::theme::btn(ui, "New clip").clicked() {
            if let Some(d) = self.doc.as_mut() {
                let id = d.new_id();
                let n = d.anims.len() + 1;
                d.anims.push(Anim::new(id, &format!("anim{n}")));
                self.anim = Some(id);
                self.t = 0.0;
                self.commit();
            }
            ui.close();
        }
        if ui
            .add_enabled(self.anim.is_some(), crate::theme::kit::Button::new("Duplicate clip"))
            .on_disabled_hover_text("Make a clip first")
            .clicked()
        {
            if let Some(a) = self.cur_anim().cloned() {
                if let Some(d) = self.doc.as_mut() {
                    let mut c = a;
                    c.id = d.new_id();
                    c.name = format!("{}_copy", c.name);
                    self.anim = Some(c.id);
                    d.anims.push(c);
                    self.commit();
                }
            }
            ui.close();
        }
        if let Some(aid) = self.anim {
            let mut done = false;
            if let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| a.id == aid)) {
                ui.horizontal(|ui| {
                    ui.label("Name");
                    let r =
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut a.name).desired_width(120.0).align(egui::Align2::LEFT_CENTER));
                    done = r.lost_focus();
                });
            }
            if done {
                self.commit();
            }
            ui.separator();
            if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete clip…").color(crate::theme::DANGER)).clicked() {
                self.x.del_clip = Some(aid);
                ui.close();
            }
        }
    }
    pub(super) fn keys_menu(&mut self, ui: &mut egui::Ui) {
        let n = self.x.ksel.len();
        ui.label(egui::RichText::new(crate::pl(format!("{n} key(s) selected"))).small().color(theme::TEXT_MUTED));
        if crate::theme::btn_any(ui, "Select all  (Ctrl+A)")
            .on_hover_text(
                "All keys of the selected target; with All targets ticked, every target (Ctrl+Shift+A always selects every target)",
            )
            .clicked()
        {
            self.select_all_keys(false);
            ui.close();
        }
        let any = n > 0 || !self.x.frames.is_empty();
        if ui.add_enabled(any, crate::theme::kit::Button::new("Select none")).on_disabled_hover_text("Select keys first").clicked() {
            self.x.ksel.clear();
            self.x.frames.clear();
            ui.close();
        }
        if crate::theme::btn_any(ui, "Select frame at playhead")
            .on_hover_text("Every key of every bone and layer at the playhead (same as clicking the All keys row)")
            .clicked()
        {
            self.select_frame();
            ui.close();
        }
        ui.separator();
        if n > 0 {
            let first = self.cur_anim().and_then(|a| {
                self.x.ksel.first().and_then(|s| {
                    let tr = track_of(a, s.target)?;
                    s.ch.and_then(|c| tr.chan(c).iter().find(|k| tq(k.t) == s.t)).map(|k| k.e)
                })
            });
            crate::theme::kit::menu_button(ui, format!("Ease: {:?}", first.unwrap_or(Ease::Linear)), |ui| {
                for x in [Ease::Linear, Ease::Smooth, Ease::In, Ease::Out, Ease::Step, Ease::Bezier] {
                    if crate::theme::kit::selectable_label(ui, first == Some(x), format!("{x:?}")).clicked() {
                        self.edit_keys(|a, sel| {
                            set_ease(a, sel, x);
                            true
                        });
                        ui.close();
                    }
                }
            });
        }
        if ui.add_enabled(any, crate::theme::kit::Button::new("Copy  (Ctrl+C)")).on_disabled_hover_text("Select keys first").clicked() {
            self.copy_keys_cmd();
            ui.close();
        }
        if ui
            .add_enabled(!self.x.clip.is_empty() || !self.x.xclip.is_empty(), crate::theme::kit::Button::new("Paste at playhead  (Ctrl+V)"))
            .on_disabled_hover_text("Copy keys first")
            .on_hover_text("A clipboard from one target can be pasted onto another selected bone / layer")
            .clicked()
        {
            self.paste_keys_cmd();
            ui.close();
        }
        if ui
            .add_enabled(any, crate::theme::kit::Button::new("Duplicate at playhead"))
            .on_disabled_hover_text("Select keys first")
            .on_hover_text("Copy the selected keys and paste them at the playhead in one go")
            .clicked()
        {
            self.copy_keys_cmd();
            self.paste_keys_cmd();
            ui.close();
        }
        if crate::theme::btn_if(ui, any, crate::theme::danger("Delete  Del")).on_disabled_hover_text("Select keys first").clicked() {
            self.delete_key();
            ui.close();
        }
        ui.separator();
        crate::theme::enabled_group(ui, n > 0, "Select some keys first", |ui| {
            ui.horizontal(|ui| {
                ui.add(crate::theme::drag_value(&mut self.x.tscale).speed(0.01).range(0.1..=8.0).prefix("x "));
                if crate::theme::btn_any(ui, "Scale timing")
                    .on_hover_text(
                        "Scale the selected keys' times about the playhead (or the first selected key when the playhead is outside them)",
                    )
                    .clicked()
                {
                    let (f, t) = (self.x.tscale, self.t);
                    self.edit_keys(|a, sel| {
                        let lo = sel.iter().map(|s| s.t).min().unwrap_or(0) as f32 / 1e4;
                        let hi = sel.iter().map(|s| s.t).max().unwrap_or(0) as f32 / 1e4;
                        let piv = if t >= lo && t <= hi { t } else { lo };
                        scale_keys(a, sel, f, piv);
                        true
                    });
                }
            })
        });
        ui.separator();
        if crate::theme::btn_any(ui, "Loop: ping-pong")
            .on_hover_text("Append mirrored copies of all existing keys, in reverse order, after the last key. Extends the clip.")
            .clicked()
        {
            self.loop_cmd(true);
            ui.close();
        }
        if crate::theme::btn_any(ui, "Loop: repeat the first key")
            .on_hover_text("Append a copy of the first key so the animation loops seamlessly")
            .clicked()
        {
            self.loop_cmd(false);
            ui.close();
        }
        crate::forge_ui::toggle(ui, &mut self.x.loop_at_playhead, "...at the playhead (not the clip end)", "");
    }
    pub(super) fn select_frame(&mut self) {
        let Some(a) = self.cur_anim() else { return };
        let t = tq((self.t * a.fps).round() / a.fps);
        let g = key_groups(select_all(a, &all_targets(a)), &extra_times(a)).into_iter().find(|(x, _)| (*x - t).abs() < 5);
        let Some((ft, g)) = g else {
            self.status = "No keys at the playhead".into();
            return;
        };
        self.status = format!("{} keys selected at {:.2} s", g.len(), self.t);
        self.x.ksel = g;
        self.x.frames = vec![ft];
    }
    pub(super) fn timeline(&mut self, ui: &mut egui::Ui) {
        let typing = ui.ctx().text_edit_focused();
        self.multi.tl_hover = ui.ui_contains_pointer();
        if !typing {
            let (ctrl_a, all, copy, paste) = ui.ctx().input(|i| {
                (
                    i.modifiers.command && i.key_pressed(egui::Key::A),
                    i.modifiers.shift,
                    (!i.modifiers.shift && i.events.iter().any(|e| matches!(e, egui::Event::Copy)))
                        || (i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::C)),
                    (!i.modifiers.shift && i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))))
                        || (i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::V)),
                )
            });
            if ctrl_a && self.multi.tl_hover {
                self.select_all_keys(all);
            }
            if copy {
                self.copy_keys_cmd();
            }
            if paste {
                self.paste_keys_cmd();
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.y = crate::theme::size::GAP_S;
            let anims: Vec<(u32, String)> = self.doc.as_ref().map(|d| d.anims.iter().map(|a| (a.id, a.name.clone())).collect()).unwrap_or_default();
            let cur_name = self.cur_anim().map(|a| a.name.clone()).unwrap_or_else(|| "(no clip)".into());
            let (mut pick, mut drop) = (None, None);
            crate::theme::kit::ComboBox::from_id_salt("anim").width(120.0).selected_text(cur_name).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| { (pick, drop) = clip_list(ui, &anims, self.anim); }).response.on_hover_text("The animation clip being edited. Open it and drag clips to reorder them");
            if let Some(id) = pick { self.anim = Some(id); self.t = 0.0; self.x.ksel.clear(); self.x.frames.clear(); self.dirty = true; self.refresh_pose(); }
            if let Some((aid, slot)) = drop { self.drop_clip(aid, slot); }
            crate::theme::kit::menu_button(ui, "Clip", |ui| self.clip_menu(ui)).response.on_hover_text("New, duplicate, rename or delete animation clips");
            ui.separator();
            if theme::tool_button(ui, if self.playing { "stop" } else { "play" }, self.playing, if self.playing { "Stop" } else { "Play" }, "Space", "Play the current animation from the playhead").clicked() { self.toggle_play(); }
            let len = self.cur_anim().map_or(0.0, |a| a.length);
            let setup = self.mode == Mode::Setup;
            if setup { ui.label(egui::RichText::new("SETUP · locked").strong().color(theme::ACCENT)).on_hover_text("Setup edits the rest pose; the playhead does not move. Tab or Play switches to Animate"); }
            else if ui.add(crate::theme::drag_value(&mut self.t).speed(0.01).range(0.0..=len.max(0.0)).suffix(" s").fixed_decimals(2)).on_hover_text("Playhead time").changed() { self.dirty = true; self.refresh_pose(); }
            if let Some(aid) = self.anim { let (mut changed, mut done) = (false, false);
                if let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| a.id == aid)) {
                    let r = ui.add(crate::theme::drag_value(&mut a.length).speed(0.05).range(0.1..=600.0).prefix("length ").suffix(" s")); changed |= r.changed(); done |= r.drag_stopped() || r.lost_focus();
                    let r = ui.add(crate::theme::drag_value(&mut a.fps).speed(0.5).range(1.0..=120.0).suffix(" fps")); changed |= r.changed(); done |= r.drag_stopped() || r.lost_focus();
                    let r = crate::forge_ui::toggle_resp(ui, &mut a.looping, "Loop", "Play the clip in a loop (exports and the preview)"); changed |= r.changed(); done |= r.changed();
                }
                if changed { bump_rev(); self.dirty = true; } if done { self.commit(); } }
            if theme::tool_button(ui, "key", false, "Key the selection", "I", "Record position, rotation and scale of the selection at the playhead").clicked() { self.key_selected(); }
            if crate::theme::btn(ui, "Key all").on_hover_text("Shift+I: key every bone and every unskinned layer at the playhead (the whole pose)").clicked() { self.key_all(); }
            crate::theme::kit::menu_button(ui, "Reset", |ui| {
                if crate::theme::btn(ui, "Bones to Setup pose + key  (Shift+R)").on_hover_text("The selected bones (all bones when none is selected) go back to their Setup pose and get a key at the playhead").clicked() { self.reset_to_setup(); ui.close(); }
                if crate::theme::btn(ui, "Mesh deform to Setup + key").on_hover_text("The selected layers' mesh points (every deformed layer when none is selected) go back to their Setup shape and get a deform key at the playhead").clicked() { self.reset_deform(); ui.close(); }
            }).response.on_hover_text("Put bones or mesh deforms back to the Setup pose and key it at the playhead");
            if !self.qa.simple {
            if crate::theme::btn(ui, "Clean up").on_hover_text("Remove keys that change nothing in this clip (the motion stays exactly the same)").clicked() { self.clean_keys(); }
            crate::theme::kit::ComboBox::from_id_salt("pb_speed").width(58.0).selected_text(format!("{}x", self.qa.speed)).show_ui(ui, |ui| { for s in [0.1f32, 0.25, 0.5, 1.0, 1.5, 2.0] { crate::theme::kit::selectable_value(ui, &mut self.qa.speed, s, format!("{s}x")); } }).response.on_hover_text("Playback speed of the preview (exports keep the real timing)");
            crate::forge_ui::toggle(ui, &mut self.qa.rest_key, "Rest at 0", "Like Moho's frame 0: the first key you set later than 0 s also keys the Setup pose at 0 s, so the animation starts from the rest pose");
            ui.separator();
            if theme::tool_button(ui, "dope", !self.x.curves, "Dope sheet", "", "Keys as diamonds on rows").clicked() { self.x.curves = false; }
            if theme::tool_button(ui, "curve", self.x.curves, "Curves", "", "Value-over-time graph with Bezier handles").clicked() { self.x.curves = true; self.x.cv.fit_pending = true; }
            }
            crate::forge_ui::toggle(ui, &mut self.x.tl_all, "All targets", "Show / select / loop the keys of every animated bone and layer, not just the selection");
            let n = self.x.ksel.len();
            crate::theme::kit::menu_button(ui, if n > 0 { format!("Keys ({n})") } else { "Keys".to_string() }, |ui| self.keys_menu(ui)).response.on_hover_text("Ease, copy, paste, scale, loop and delete keys (also: right-click the keys)");
            if !self.qa.simple { fx_tracks::toolbar(self, ui); }
        });
        if let Some(cid) = self.x.del_clip {
            let name = self.doc.as_ref().and_then(|d| d.anims.iter().find(|a| a.id == cid)).map(|a| a.name.clone());
            match name {
                None => self.x.del_clip = None,
                Some(name) => {
                    let mut act = None;
                    egui::Window::new("Delete clip?")
                        .collapsible(false)
                        .resizable(false)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ui.ctx(), |ui| {
                            ui.label(format!("Delete the animation clip '{name}' and all its keys?"));
                            ui.label(egui::RichText::new("Ctrl+Z brings it back.").small().color(theme::TEXT_MUTED));
                            ui.horizontal(|ui| {
                                if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER)).clicked() {
                                    act = Some(true);
                                }
                                if crate::theme::btn(ui, "Cancel").clicked() {
                                    act = Some(false);
                                }
                            });
                        });
                    match act {
                        Some(true) => {
                            if let Some(d) = self.doc.as_mut() {
                                d.anims.retain(|a| a.id != cid);
                                self.anim = d.anims.first().map(|a| a.id);
                            }
                            self.playing = false;
                            self.x.ksel.clear();
                            self.x.del_clip = None;
                            self.dirty = true;
                            self.commit();
                        }
                        Some(false) => self.x.del_clip = None,
                        None => {}
                    }
                }
            }
        }
        if self.x.curves && self.mode == Mode::Animate {
            self.curves_view(ui);
        } else {
            self.dope(ui);
        }
    }

    fn dope(&mut self, ui: &mut egui::Ui) {
        let Some(a) = self.cur_anim().cloned() else {
            ui.add_space(6.0);
            ui.vertical_centered(|ui| {
                crate::forge_ui::empty(ui, "dope", "No animation yet", "Switch to Animate (Tab) and move something, or press +.")
            });
            return;
        };
        struct Row {
            label: String,
            target: Target,
            ch: Option<Chan>,
            head: bool,
            fx: Option<String>,
        }
        let mut rows: Vec<Row> = vec![];
        if self.x.tl_all {
            for tg in all_targets(&a) {
                rows.push(Row { label: self.target_name(tg), target: tg, ch: Some(Chan::X), head: true, fx: None });
                let tr = track_of(&a, tg).unwrap();
                for c in Chan::ALL {
                    if !tr.chan(c).is_empty() {
                        rows.push(Row { label: format!("  {}", c.label()), target: tg, ch: Some(c), head: false, fx: None });
                    }
                }
                if !tr.ffd.is_empty() {
                    rows.push(Row { label: "  Deform".into(), target: tg, ch: None, head: false, fx: None });
                }
            }
        } else if let Some(tg) = self.sel_target() {
            let chans: &[Chan] = if matches!(tg, Target::Bone(_)) { &Chan::ALL[..5] } else { &Chan::ALL };
            for c in chans {
                rows.push(Row {
                    label: if *c == Chan::Sx
                        && matches!(tg, Target::Node(i) if self.doc.as_ref().is_some_and(|d| d.ext.scene.cameras.contains_key(&i)))
                    {
                        "Zoom (1/ScaleX)".into()
                    } else {
                        c.label().into()
                    },
                    target: tg,
                    ch: Some(*c),
                    head: false,
                    fx: None,
                });
            }
            if matches!(tg, Target::Node(_)) {
                rows.push(Row { label: "Deform".into(), target: tg, ch: None, head: false, fx: None });
            }
        }
        let nreal = rows.len();
        let xr = self.xrows(&a);
        for x in &xr {
            rows.push(Row { label: x.label.clone(), target: Target::Node(usize::MAX), ch: None, head: false, fx: None });
        }
        let fxr = fx_tracks::rows(self);
        let has_fx = !fxr.is_empty();
        rows.extend(fxr.into_iter().map(|r| Row {
            label: r.label,
            target: Target::Node(usize::MAX),
            ch: None,
            head: r.name.is_none(),
            fx: r.name,
        }));
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        let rect = resp.rect;
        painter.rect_filled(rect, 0.0, theme::BAR);
        resp.context_menu(|ui| self.keys_menu(ui));
        let lw = if has_fx {
            190.0
        } else if self.x.tl_all {
            130.0
        } else {
            62.0
        };
        let (x0, ruler, row_h) = (rect.min.x + lw, 20.0, 18.0);
        let span = (rect.width() - lw - 14.0).max(20.0);
        let fit = (span / a.length.max(0.1)).max(10.0);
        let lane_h = crate::sfx::ui::LANE_H;
        let vis = ((rect.height() - ruler - row_h - lane_h - 38.0) / row_h).floor().max(1.0) as usize;
        let max_scroll = rows.len().saturating_sub(vis) as f32;
        if resp.hovered() {
            let (d, z, mp) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
            if let Some(m) = mp {
                if m.x < x0 {
                    if d.y != 0.0 && max_scroll > 0.0 {
                        self.x.tl_scroll = (self.x.tl_scroll - d.y / row_h / 2.0).clamp(0.0, max_scroll);
                    }
                } else {
                    let f = if d.x == 0.0 && d.y != 0.0 { (d.y * 0.004).exp() } else { 1.0 } * z;
                    if (f - 1.0).abs() > 1e-4 {
                        let pps0 = fit * self.x.tzoom;
                        let tm = self.x.tpan + (m.x - x0) / pps0;
                        self.x.tzoom = (self.x.tzoom * f).clamp(0.2, 80.0);
                        self.x.tpan = tm - (m.x - x0) / (fit * self.x.tzoom);
                    }
                    if d.x != 0.0 {
                        self.x.tpan -= d.x / (fit * self.x.tzoom);
                    }
                }
            }
        }
        if resp.double_clicked() && resp.interact_pointer_pos().is_some_and(|p| p.y < rect.min.y + ruler) {
            self.x.tzoom = 1.0;
            self.x.tpan = 0.0;
        }
        let pps = fit * self.x.tzoom;
        self.x.tpan = self.x.tpan.clamp(0.0, (a.length - span / pps).max(0.0));
        let tpan = self.x.tpan;
        let t2x = |t: f32| x0 + (t - tpan) * pps;
        let x2t = |x: f32| ((x - x0) / pps + tpan).clamp(0.0, a.length);
        self.x.tl_scroll = self.x.tl_scroll.clamp(0.0, max_scroll);
        {
            let hb = Rect::from_min_max(pos2(x0, rect.max.y - lane_h - 11.0), pos2(rect.max.x - 14.0, rect.max.y - lane_h - 1.0));
            let mut tp = self.x.tpan;
            if theme::scrollbar(ui, "rig_tl_h", hb, false, &mut tp, span / pps, a.length) {
                self.x.tpan = tp;
            }
            if max_scroll > 0.0 {
                let vb = Rect::from_min_max(
                    pos2(rect.max.x - 12.0, rect.min.y + ruler + row_h),
                    pos2(rect.max.x - 2.0, rect.max.y - lane_h - 13.0),
                );
                let mut ts = self.x.tl_scroll;
                if theme::scrollbar(ui, "rig_tl_v", vb, true, &mut ts, vis as f32, rows.len() as f32) {
                    self.x.tl_scroll = ts;
                }
            }
            let zr = Rect::from_min_max(pos2(rect.min.x + 2.0, hb.min.y - 26.0), pos2(x0 - 4.0, hb.min.y - 2.0));
            if zr.width() > 50.0 {
                ui.scope_builder(egui::UiBuilder::new().max_rect(zr).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                    ui.set_clip_rect(zr.intersect(ui.clip_rect()));
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.spacing_mut().button_padding = vec2(4.0, 0.0);
                    let mid = self.x.tpan + span / pps * 0.5;
                    let mut z = None;
                    if crate::theme::icon_btn(ui, "minus", "").on_hover_text("Zoom out (wheel)").clicked() {
                        z = Some(self.x.tzoom / 1.4);
                    }
                    if crate::theme::icon_btn(ui, "plus", "").on_hover_text("Zoom in (wheel)").clicked() {
                        z = Some(self.x.tzoom * 1.4);
                    }
                    if zr.width() > 86.0 && crate::theme::small(ui, "Fit").on_hover_text("Whole clip (double-click the ruler)").clicked() {
                        z = Some(1.0);
                    }
                    if let Some(z) = z {
                        self.x.tzoom = z.clamp(0.2, 80.0);
                        let np = fit * self.x.tzoom;
                        self.x.tpan = (mid - span / np * 0.5).max(0.0);
                    }
                });
            }
        }
        let kp = painter.with_clip_rect(Rect::from_min_max(pos2(x0 - 6.0, rect.min.y), rect.max).intersect(painter.clip_rect()));
        let first = self.x.tl_scroll.round() as usize;
        let step = [0.1f32, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0].into_iter().find(|s| s * pps >= 44.0).unwrap_or(120.0);
        let mut t = (tpan / step).floor() * step;
        while t <= a.length + 1e-4 {
            let x = t2x(t);
            if x > rect.max.x {
                break;
            }
            kp.line_segment([pos2(x, rect.min.y + ruler - 5.0), pos2(x, rect.max.y)], Stroke::new(1.0, theme::SEPARATOR));
            kp.text(
                pos2(x + 3.0, rect.min.y + 9.0),
                egui::Align2::LEFT_CENTER,
                if step >= 1.0 { format!("{t:.0}s") } else { format!("{t:.2}") },
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::TEXT_MUTED,
            );
            t += step;
        }
        if pps / a.fps > 5.0 {
            for f in (tpan * a.fps) as usize..=(a.length * a.fps) as usize {
                let x = t2x(f as f32 / a.fps);
                if x > rect.max.x {
                    break;
                }
                kp.line_segment([pos2(x, rect.min.y + ruler - 2.0), pos2(x, rect.min.y + ruler)], Stroke::new(1.0, theme::TEXT_MUTED));
            }
        }
        painter.rect_filled(Rect::from_min_max(pos2(t2x(a.length), rect.min.y), rect.max), 0.0, theme::a(theme::SHADOW, 90));
        let mut fx_px: Vec<(Pos2, String, i64)> = vec![];
        let mut fx_header: Option<Rect> = None;
        let mut keys_px: Vec<(Pos2, KSel)> = vec![];
        let mut xkeys_px: Vec<(Pos2, visib::XSel)> = vec![];
        let sel_set: std::collections::HashSet<KSel> = self.x.ksel.iter().copied().collect();
        let mut grp_px: Vec<(Pos2, i64, Vec<KSel>, bool)> = vec![];
        let frames = self.x.frames.clone();
        let draw_grp = |y: f32, g: Vec<(i64, Vec<KSel>)>, master: bool, out: &mut Vec<(Pos2, i64, Vec<KSel>, bool)>| {
            for (t, ks) in g {
                let p = pos2(t2x(t as f32 / 1e4), y + row_h / 2.0);
                let on = ks.iter().filter(|k| sel_set.contains(k)).count();
                let full = (master && frames.contains(&t)) || (!ks.is_empty() && on == ks.len());
                let col = if full { theme::ACCENT } else { theme::TEXT_SECONDARY };
                let st = if !full && on > 0 { Stroke::new(1.5, theme::ACCENT) } else { Stroke::new(1.0, theme::BACKGROUND) };
                kp.add(egui::Shape::convex_polygon(
                    vec![p + vec2(0.0, -6.0), p + vec2(6.0, 0.0), p + vec2(0.0, 6.0), p + vec2(-6.0, 0.0)],
                    col,
                    st,
                ));
                out.push((p, t, ks, master));
            }
        };
        {
            let y = rect.min.y + ruler;
            painter.rect_filled(Rect::from_min_size(pos2(rect.min.x, y), vec2(t2x(a.length) - rect.min.x, row_h)), 0.0, theme::CONTROL);
            painter.line_segment([pos2(rect.min.x, y + row_h), pos2(t2x(a.length), y + row_h)], Stroke::new(1.0, theme::SEPARATOR));
            painter.text(
                pos2(rect.min.x + 6.0, y + row_h / 2.0),
                egui::Align2::LEFT_CENTER,
                "All keys",
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::ACCENT,
            );
            draw_grp(y, key_groups(select_all(&a, &all_targets(&a)), &extra_times(&a)), true, &mut grp_px);
        }
        for (r, row) in rows.iter().enumerate().skip(first) {
            let y = rect.min.y + ruler + row_h + (r - first) as f32 * row_h;
            if y + row_h > rect.max.y - lane_h - 37.0 {
                break;
            }
            painter.rect_filled(
                Rect::from_min_size(pos2(rect.min.x, y), vec2(t2x(a.length) - rect.min.x, row_h)),
                0.0,
                if row.head {
                    theme::CONTROL
                } else if r % 2 == 1 {
                    theme::BAR
                } else {
                    theme::DOCK
                },
            );
            let fold = row.label.chars().next().filter(|c| *c == '\u{2}' || *c == '\u{3}');
            if let Some(c) = fold {
                theme::glyph(
                    &painter,
                    if c == '\u{2}' { "down" } else { "right" },
                    pos2(rect.min.x + 12.0, y + row_h / 2.0),
                    theme::ACCENT,
                );
            }
            painter.text(
                pos2(rect.min.x + if fold.is_some() { 22.0 } else { 6.0 }, y + row_h / 2.0),
                egui::Align2::LEFT_CENTER,
                row.label.trim_start_matches(['\u{2}', '\u{3}']),
                egui::FontId::proportional(crate::theme::text::SMALL),
                if row.head { theme::ACCENT } else { theme::TEXT_SECONDARY },
            );
            if row.target == Target::Node(usize::MAX) {
                if r >= nreal && r < nreal + xr.len() {
                    visib::draw_row(&kp, &xr[r - nreal], y, row_h, &t2x, &self.dr.xsel, &mut xkeys_px);
                } else if row.head {
                    fx_header = Some(Rect::from_min_size(pos2(rect.min.x, y), vec2(lw, row_h)));
                } else if let Some(n) = &row.fx {
                    fx_tracks::draw_row(self, &kp, y + row_h / 2.0, n, &t2x, &mut fx_px);
                }
                continue;
            }
            if row.head {
                draw_grp(y, key_groups(select_all(&a, &[row.target]), &[]), false, &mut grp_px);
                continue;
            }
            let Some(tr) = track_of(&a, row.target) else { continue };
            let mut add = |t: f32, ffd: bool, e: Ease| {
                let p = pos2(t2x(t), y + row_h / 2.0);
                let ks = KSel { target: row.target, ch: row.ch, t: tq(t) };
                let on = sel_set.contains(&ks);
                let col = if on {
                    theme::ACCENT
                } else if ffd {
                    theme::Track::Shape.colour()
                } else if e == Ease::Bezier {
                    theme::KEY_EASED
                } else if matches!(row.target, Target::Bone(_)) {
                    theme::Track::Bone.colour()
                } else {
                    theme::Track::Value.colour()
                };
                kp.add(egui::Shape::convex_polygon(
                    vec![p + vec2(0.0, -5.0), p + vec2(5.0, 0.0), p + vec2(0.0, 5.0), p + vec2(-5.0, 0.0)],
                    col,
                    Stroke::new(1.0, if on { theme::TEXT } else { theme::BACKGROUND }),
                ));
                keys_px.push((p, ks));
            };
            match row.ch {
                Some(c) => {
                    for k in tr.chan(c) {
                        add(k.t, false, k.e);
                    }
                }
                None => {
                    for k in &tr.ffd {
                        add(k.t, true, k.e);
                    }
                }
            }
        }
        let px = t2x(self.t);
        if self.mode == Mode::Setup {
            painter.rect_filled(rect, 0.0, theme::ACCENT.gamma_multiply(0.08));
            kp.line_segment([pos2(px, rect.min.y), pos2(px, rect.max.y)], Stroke::new(1.0, theme::TEXT_MUTED.gamma_multiply(0.5)));
            theme::note_plate(&painter, rect, rect.center(), "lock", "Setup  ·  rest pose  ·  Tab = Animate", theme::ACCENT);
            if resp.clicked() || resp.drag_started() {
                self.playhead_locked();
            }
            return;
        }
        kp.line_segment([pos2(px, rect.min.y), pos2(px, rect.max.y)], Stroke::new(1.5, theme::ACCENT));
        if (self.x.tzoom - 1.0).abs() > 1e-3 {
            painter.text(
                rect.right_bottom() + vec2(-8.0, -lane_h - 6.0),
                egui::Align2::RIGHT_BOTTOM,
                format!("zoom {:.0}%", self.x.tzoom * 100.0),
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::TEXT_MUTED,
            );
        }
        let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        let hit_at = |p: Pos2| {
            keys_px
                .iter()
                .filter(|(k, _)| (k.x - p.x).abs() < 8.0 && (k.y - p.y).abs() < row_h / 2.0)
                .min_by(|a, b| (a.0.x - p.x).abs().total_cmp(&(b.0.x - p.x).abs()))
                .map(|(_, s)| *s)
        };
        let hit_grp = |p: Pos2| {
            grp_px
                .iter()
                .filter(|(k, ..)| (k.x - p.x).abs() < 8.0 && (k.y - p.y).abs() < row_h / 2.0)
                .min_by(|a, b| (a.0.x - p.x).abs().total_cmp(&(b.0.x - p.x).abs()))
                .map(|(_, t, g, m)| (*t, g.clone(), *m))
        };
        let snap = |t: f32| (t * a.fps).round() / a.fps;
        if fx_tracks::dope_interact(self, ui, &resp, &fx_px, fx_header, &x2t, a.fps, shift) {
            return;
        }
        if resp.drag_started() {
            if let Some(p) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()) {
                if p.y < rect.min.y + ruler {
                    self.x.tl_drag = TlDrag::Scrub;
                    self.t = snap(x2t(p.x));
                    self.dirty = true;
                    self.refresh_pose();
                } else if let Some(xs) = self.xkey_hit(p, &xkeys_px, row_h) {
                    self.xkey_start(xs, shift);
                } else if let Some((t, g, master)) = hit_grp(p) {
                    let picked = if master { self.x.frames.contains(&t) } else { !g.is_empty() && g.iter().all(|k| sel_set.contains(k)) };
                    if !picked {
                        if !shift {
                            self.x.ksel.clear();
                            self.x.frames.clear();
                        }
                        for k in &g {
                            if !self.x.ksel.contains(k) {
                                self.x.ksel.push(*k);
                            }
                        }
                        if master {
                            self.x.frames.push(t);
                        }
                    }
                    self.x.tl_drag = TlDrag::Move { anchor: t as f32 / 1e4 };
                } else if let Some(ks) = hit_at(p) {
                    if !sel_set.contains(&ks) {
                        if shift {
                            self.x.ksel.push(ks);
                        } else {
                            self.x.ksel = vec![ks];
                            self.x.frames.clear();
                        }
                    }
                    self.x.tl_drag = TlDrag::Move { anchor: ks.t as f32 / 1e4 };
                } else {
                    if !shift {
                        self.x.frames.clear();
                    }
                    self.x.tl_drag = TlDrag::Marquee { from: p, add: shift, base: if shift { self.x.ksel.clone() } else { vec![] } };
                }
            }
        }
        if resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                match self.x.tl_drag.clone() {
                    TlDrag::Scrub => {
                        self.t = snap(x2t(p.x));
                        self.dirty = true;
                        self.refresh_pose();
                    }
                    TlDrag::Move { anchor } => {
                        let want = snap(x2t(p.x));
                        let dt = want - anchor;
                        if dt.abs() > 1e-5 {
                            let mut applied = 0.0;
                            let mut fr = std::mem::take(&mut self.x.frames);
                            self.edit_keys_quiet(|a, sel| {
                                if fr.is_empty() {
                                    applied = move_keys(a, sel, dt);
                                } else {
                                    let mn = fr.iter().chain(sel.iter().map(|k| &k.t)).copied().min().unwrap_or(0);
                                    let mx = fr.iter().chain(sel.iter().map(|k| &k.t)).copied().max().unwrap_or(0);
                                    let dq = tq(dt).max(-mn).min(tq(a.length) - mx);
                                    if dq != 0 {
                                        move_keys(a, sel, dq as f32 / 10000.0);
                                        shift_extras(a, &fr, dq);
                                        for f in &mut fr {
                                            *f += dq;
                                        }
                                    }
                                    applied = dq as f32 / 10000.0;
                                }
                            });
                            self.x.frames = fr;
                            self.x.tl_drag = TlDrag::Move { anchor: anchor + applied };
                            self.t = (anchor + applied).max(0.0);
                            self.dirty = true;
                            self.refresh_pose();
                        }
                    }
                    TlDrag::Marquee { from, .. } => {
                        painter.rect(
                            Rect::from_two_pos(from, p),
                            0.0,
                            theme::a(theme::ACCENT, 28),
                            Stroke::new(1.0, theme::ACCENT),
                            egui::StrokeKind::Inside,
                        );
                    }
                    TlDrag::None => {
                        self.xkey_drag(x2t(p.x), a.fps);
                    }
                }
            }
        }
        if resp.drag_stopped() {
            self.xkey_end();
            match std::mem::replace(&mut self.x.tl_drag, TlDrag::None) {
                TlDrag::Move { .. } => {
                    bump_rev();
                    self.commit();
                }
                TlDrag::Marquee { from, add, base } => {
                    if let Some(p) = resp.interact_pointer_pos().or(ui.input(|i| i.pointer.latest_pos())) {
                        let r = Rect::from_two_pos(from, p);
                        let mut s = if add { base } else { vec![] };
                        for (k, ks) in &keys_px {
                            if r.contains(*k) && !s.contains(ks) {
                                s.push(*ks);
                            }
                        }
                        for (k, t, g, m) in &grp_px {
                            if r.contains(*k) {
                                for ks in g {
                                    if !s.contains(ks) {
                                        s.push(*ks);
                                    }
                                }
                                if *m && !self.x.frames.contains(t) {
                                    self.x.frames.push(*t);
                                }
                            }
                        }
                        self.status = format!("{} keys selected", s.len());
                        self.x.ksel = s;
                    }
                }
                _ => {}
            }
        } else if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                if self.xkey_click(p, &xkeys_px, row_h, shift) {
                } else if let Some((t, g, master)) = hit_grp(p) {
                    let picked =
                        if master { self.x.frames.contains(&t) } else { !g.is_empty() && g.iter().all(|k| self.x.ksel.contains(k)) };
                    if shift && picked {
                        self.x.ksel.retain(|k| !g.contains(k));
                        self.x.frames.retain(|f| *f != t);
                    } else {
                        if !shift {
                            self.x.ksel.clear();
                            self.x.frames.clear();
                        }
                        for k in &g {
                            if !self.x.ksel.contains(k) {
                                self.x.ksel.push(*k);
                            }
                        }
                        if master && !self.x.frames.contains(&t) {
                            self.x.frames.push(t);
                        }
                    }
                    self.t = t as f32 / 1e4;
                    self.status = if self.x.frames.is_empty() {
                        format!("{} keys selected", self.x.ksel.len())
                    } else {
                        crate::pl(format!("{} frame(s) selected", self.x.frames.len()))
                    };
                } else if let Some(ks) = hit_at(p) {
                    if shift {
                        if let Some(i) = self.x.ksel.iter().position(|s| *s == ks) {
                            self.x.ksel.remove(i);
                        } else {
                            self.x.ksel.push(ks);
                        }
                    } else {
                        self.x.ksel = vec![ks];
                        self.x.frames.clear();
                    }
                    self.t = ks.t as f32 / 1e4;
                } else {
                    if !shift {
                        self.x.ksel.clear();
                        self.x.frames.clear();
                    }
                    self.t = snap(x2t(p.x));
                }
                self.dirty = true;
                self.refresh_pose();
            }
        }
        if self.x.tl_all && rows.len() > vis {
            painter.text(
                rect.right_top() + vec2(-8.0, 12.0),
                egui::Align2::RIGHT_CENTER,
                "scroll for more rows",
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::TEXT_MUTED,
            );
        }
        let lane = Rect::from_min_max(pos2(rect.min.x, rect.max.y - lane_h), rect.max);
        let mut evs = a.sfx.clone();
        let o = crate::sfx::ui::lane(ui, lane, &t2x, &x2t, a.length, a.fps, &mut evs, &mut self.x.sfx_lane);
        if o.changed {
            if let Some(an) = self.anim_mut() {
                an.sfx = evs;
            }
            self.dirty = true;
        }
        if o.commit {
            self.commit();
        }
    }
    pub(super) fn edit_keys_quiet(&mut self, f: impl FnOnce(&mut Anim, &mut Vec<KSel>)) {
        let mut sel = std::mem::take(&mut self.x.ksel);
        if let Some(a) = self.anim_mut() {
            f(a, &mut sel);
        }
        self.x.ksel = sel;
        bump_rev();
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/timeline/clip_order_tests.rs"]
mod clip_order_tests;
