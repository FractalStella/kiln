use super::{keyops::*, *};
use crate::theme;
use crate::ui::dialog::{Answer, Dialog};

const CLIP_TIP: &str = "New, duplicate, rename or delete clips";
const CLIP_W: f32 = 120.0;
const CLIP_NARROW_W: f32 = 76.0;
/// Under this width the bar above the keys does not fit on one line with everything in it.
const NARROW_BAR: f32 = 960.0;
const CURVES_TIP: &str = "Values over time, with curve handles";
const EDIT_KEYS_TIP: &str = "Ease, copy, paste, scale, loop and delete keys (also: right-click the keys)";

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

pub struct Ext {
    pub ksel: Vec<KSel>,
    pub tl: crate::ui::timeline::Timeline,
    /// What the drag on the timeline moves.
    pub tl_held: dope::Kind,
    /// The bones and layers with a row for each of their values under their own.
    pub tl_open: std::collections::HashSet<Target>,
    pub clip: Vec<ClipKey>,
    /// A row for each animated bone and layer; otherwise only the values of the selected one.
    pub tl_all: bool,
    pub curves: bool,
    pub loop_at_playhead: bool,
    pub tscale: f32,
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
            tl: crate::ui::timeline::Timeline::new("rig_timeline"),
            tl_held: Default::default(),
            tl_open: Default::default(),
            clip: vec![],
            tl_all: true,
            curves: false,
            loop_at_playhead: false,
            tscale: 1.0,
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
    pub(super) fn target_name(&self, t: Target) -> String {
        let Some(d) = &self.doc else { return String::new() };
        match t {
            Target::Node(i) => d.nodes.get(i).map_or("?".into(), |n| n.name.clone()),
            Target::Bone(b) => d.bones.iter().find(|x| x.id == b).map_or("?".into(), |x| x.name.clone()),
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
        self.status = crate::util::text::pl(format!("{} key(s) selected", s.len()));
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
        self.status = crate::util::text::pl(format!("pasted {} key(s) at {:.2}s", ns.len() + xclip.len(), at));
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
            self.status = crate::util::text::pl(format!("copied {} key(s)", c.len() + xc.len()));
            if !c.is_empty() || !xc.is_empty() {
                self.x.clip_frames = !fr.is_empty();
                // Ctrl+V reaches the window only when the system clipboard holds text.
                if let Some(ctx) = &self.ectx {
                    ctx.copy_text(format!("Kiln keys: {}", c.len() + xc.len()));
                }
                self.x.clip = c;
                self.x.xclip = xc;
            }
        }
    }
    fn loop_cmd(&mut self, pingpong: bool) {
        let mut targets: Vec<Target> = self.x.ksel.iter().map(|k| k.target).collect();
        targets.dedup();
        if targets.is_empty() {
            targets = self.sel_target().into_iter().collect();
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
            crate::util::text::pl(format!("{} key(s) added ({})", n, if pingpong { "ping-pong loop" } else { "loop first" }))
        } else {
            "nothing to loop: select a target with keys (or show every bone and layer)".into()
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
    pub(super) fn new_clip(&mut self) {
        let Some(d) = self.doc.as_mut() else { return };
        let id = d.new_id();
        let name = d.free_clip_name();
        d.anims.push(Anim::new(id, &name));
        self.anim = Some(id);
        self.t = 0.0;
        self.unpick_all();
        self.commit();
    }
    fn clip_menu(&mut self, ui: &mut egui::Ui) {
        if crate::ui::menu::item(ui, "plus", "New clip").clicked() {
            self.new_clip();
            ui.close();
        }
        if crate::ui::menu::item_if(ui, self.anim.is_some(), "duplicate", "Duplicate clip")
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
                    self.unpick_all();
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
            if crate::ui::menu::item(ui, "delete", "Delete clip…").clicked() {
                self.x.del_clip = Some(aid);
                ui.close();
            }
        }
    }
    pub(super) fn keys_menu(&mut self, ui: &mut egui::Ui) {
        let n = self.x.ksel.len();
        let picked = match self.picked_count() {
            (count, true) => format!("{count} frame(s) selected"),
            (count, false) => format!("{count} key(s) selected"),
        };
        ui.label(egui::RichText::new(crate::pl(picked)).small().color(theme::TEXT_MUTED));
        if crate::ui::menu::item(ui, "select_all", "Select all  Ctrl+A")
            .on_hover_text(
                "All keys of the selected target; with every bone and layer shown, all of them (Ctrl+Shift+A always selects every target)",
            )
            .clicked()
        {
            self.select_all_keys(false);
            ui.close();
        }
        let any = n > 0 || !self.x.frames.is_empty();
        if crate::ui::menu::item_if(ui, any, "deselect", "Select none").on_disabled_hover_text("Select keys first").clicked() {
            self.unpick_all();
            ui.close();
        }
        if crate::ui::menu::item(ui, "select", "Select the frame at the playhead")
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
            crate::ui::menu::sub(ui, "curve", &format!("Ease: {:?}", first.unwrap_or(Ease::Linear)), |ui| {
                for x in [Ease::Linear, Ease::Smooth, Ease::In, Ease::Out, Ease::Step, Ease::Bezier] {
                    if crate::ui::menu::choice(ui, first == Some(x), &format!("{x:?}")).clicked() {
                        self.edit_keys(|a, sel| {
                            set_ease(a, sel, x);
                            true
                        });
                        ui.close();
                    }
                }
            });
        }
        if crate::ui::menu::item_if(ui, any, "copy", "Copy  Ctrl+C").on_disabled_hover_text("Select keys first").clicked() {
            self.copy_keys_cmd();
            ui.close();
        }
        if crate::ui::menu::item_if(ui, !self.x.clip.is_empty() || !self.x.xclip.is_empty(), "paste", "Paste at playhead  Ctrl+V")
            .on_disabled_hover_text("Copy keys first")
            .on_hover_text("A clipboard from one target can be pasted onto another selected bone / layer")
            .clicked()
        {
            self.paste_keys_cmd();
            ui.close();
        }
        if crate::ui::menu::item_if(ui, any, "duplicate", "Duplicate at playhead")
            .on_disabled_hover_text("Select keys first")
            .on_hover_text("Copy the selected keys and paste them at the playhead in one go")
            .clicked()
        {
            self.copy_keys_cmd();
            self.paste_keys_cmd();
            ui.close();
        }
        if crate::ui::menu::item_if(ui, any, "delete", "Delete  Del").on_disabled_hover_text("Select keys first").clicked() {
            self.delete_key();
            ui.close();
        }
        ui.separator();
        crate::theme::enabled_group(ui, any, "Select some keys first", |ui| {
            ui.horizontal(|ui| {
                ui.add(crate::theme::drag_value(&mut self.x.tscale).speed(0.01).range(0.1..=8.0).prefix("x "));
                if crate::theme::btn_any(ui, "Scale timing")
                    .on_hover_text(
                        "Scale the selected keys' times about the playhead (or the first selected key when the playhead is outside them)",
                    )
                    .clicked()
                {
                    let (f, t) = (self.x.tscale, self.t);
                    let mut frames = std::mem::take(&mut self.x.frames);
                    self.edit_keys(|a, sel| {
                        let times = || sel.iter().map(|s| s.t).chain(frames.iter().copied());
                        let lo = times().min().unwrap_or(0) as f32 / 1e4;
                        let hi = times().max().unwrap_or(0) as f32 / 1e4;
                        let piv = if t >= lo && t <= hi { t } else { lo };
                        scale_keys(a, sel, f, piv);
                        scale_extras(a, &mut frames, f, piv);
                        true
                    });
                    self.x.frames = frames;
                }
            })
        });
        ui.separator();
        if crate::ui::menu::item(ui, "loop", "Loop: ping-pong")
            .on_hover_text("Append mirrored copies of all existing keys, in reverse order, after the last key. Extends the clip.")
            .clicked()
        {
            self.loop_cmd(true);
            ui.close();
        }
        if crate::ui::menu::item(ui, "loop", "Loop: repeat the first key")
            .on_hover_text("Append a copy of the first key so the animation loops seamlessly")
            .clicked()
        {
            self.loop_cmd(false);
            ui.close();
        }
        crate::ui::menu::check(ui, &mut self.x.loop_at_playhead, "Loop at the playhead")
            .on_hover_text("For “Loop: repeat the first key”. On: the copy goes to the playhead. Off: to the end of the clip");
        if !self.qa.simple {
            fx_tracks::toolbar(self, ui);
        }
    }
    pub(super) fn select_frame(&mut self) {
        let Some(a) = self.cur_anim() else { return };
        let t = tq((self.t * a.fps).round() / a.fps);
        let g = key_groups(select_all(a, &all_targets(a)), &extra_times(a)).into_iter().find(|(x, _)| (*x - t).abs() < 5);
        let Some((ft, g)) = g else {
            self.status = "No keys at the playhead".into();
            return;
        };
        self.status = crate::util::text::pl(format!("{} key(s) selected at {:.2} s", g.len(), self.t));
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
        self.timeline_bar(ui);
        if let Some(cid) = self.x.del_clip {
            let name = self.doc.as_ref().and_then(|d| d.anims.iter().find(|a| a.id == cid)).map(|a| a.name.clone());
            match name {
                None => self.x.del_clip = None,
                Some(name) => {
                    // Undo brings it back, so Enter may answer.
                    let answer = Dialog::new(format!("Delete {name}?")).main("Delete clip").show(ui.ctx(), |ui, _| {
                        ui.label("The animation clip and all its keys are deleted. Ctrl+Z brings it back.");
                    });
                    match answer {
                        Answer::Main => {
                            if let Some(d) = self.doc.as_mut() {
                                d.anims.retain(|a| a.id != cid);
                                self.anim = d.anims.first().map(|a| a.id);
                            }
                            self.t = 0.0;
                            self.playing = false;
                            self.unpick_all();
                            self.x.del_clip = None;
                            self.dirty = true;
                            self.commit();
                        }
                        Answer::Waiting => {}
                        _ => self.x.del_clip = None,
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

    /// The clip at the left, playing in the middle, keys and options at the right. Always one line, or the rows of keys
    /// have no room: a narrow bar keeps the clip, playing and Set key, and the rest is in the options menu.
    pub(super) fn timeline_bar(&mut self, ui: &mut egui::Ui) {
        let room = ui.available_width();
        let (short, narrow) = (room < theme::size::LAPTOP, room < NARROW_BAR);
        let this = std::cell::RefCell::new(self);
        theme::bar(
            ui,
            "rig_timeline_bar",
            theme::size::BAR,
            theme::Slots {
                left: Some(Box::new(|ui| this.borrow_mut().bar_clip(ui, narrow))),
                centre: Some(Box::new(|ui| this.borrow_mut().bar_play(ui, short))),
                right: Some(Box::new(|ui| this.borrow_mut().bar_keys(ui, narrow))),
            },
        );
    }
    fn bar_clip(&mut self, ui: &mut egui::Ui, narrow: bool) {
        let anims: Vec<(u32, String)> =
            self.doc.as_ref().map(|d| d.anims.iter().map(|a| (a.id, a.name.clone())).collect()).unwrap_or_default();
        let name = self.cur_anim().map(|a| a.name.clone()).unwrap_or_else(|| "No clip".into());
        let (mut pick, mut drop) = (None, None);
        let width = if narrow { CLIP_NARROW_W } else { CLIP_W };
        // A drop-down's width is only its least: a long name is cut at the room around it.
        ui.allocate_ui(vec2(width, ui.spacing().interact_size.y), |ui| {
            theme::kit::ComboBox::from_id_salt("anim")
                .width(width)
                .truncate()
                .selected_text(name)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show_ui(ui, |ui| (pick, drop) = clip_list(ui, &anims, self.anim))
                .response
                .on_hover_text("The animation clip being edited. Open it and drag clips to reorder them");
        });
        if let Some(id) = pick {
            self.anim = Some(id);
            self.t = 0.0;
            self.unpick_all();
            self.dirty = true;
            self.refresh_pose();
        }
        if let Some((aid, slot)) = drop {
            self.drop_clip(aid, slot);
        }
        if !narrow {
            crate::ui::menu::more(ui, CLIP_TIP, |ui| self.clip_menu(ui));
        }
        if !self.qa.simple && !narrow {
            let views = [(false, "Keys", "Keys on a lane for each bone and layer"), (true, "Curves", CURVES_TIP)];
            if theme::segmented(ui, &mut self.x.curves, &views) {
                self.x.cv.fit_pending |= self.x.curves;
            }
        }
    }
    fn bar_play(&mut self, ui: &mut egui::Ui, short: bool) {
        use crate::ui::timeline::{Clip, Hints, clip_fields, play_buttons};
        let clip = self.cur_anim().map(|a| (a.length, a.fps));
        let keys: Vec<f32> = self.cur_anim().map(|a| dope::frames(a).iter().map(|(t, _)| *t as f32 / 1e4).collect()).unwrap_or_default();
        let setup = self.mode == Mode::Setup;
        let mut time = self.t;
        theme::enabled_group(ui, clip.is_some(), "Make a clip first", |ui| {
            let hints = Hints { play: "Space", ..Default::default() };
            let mut moved = play_buttons(ui, &mut time, self.playing, clip.unwrap_or((0.0, 1.0)), Some(&keys), &hints);
            let id = self.anim;
            if let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| Some(a.id) == id)) {
                let locked = setup.then_some("Setup edits the rest pose. Press Tab to animate");
                let fields = Clip { length: &mut a.length, fps: &mut a.fps, looped: &mut a.looping };
                moved = moved.and(clip_fields(ui, &mut time, fields, locked, short));
            }
            if moved.play {
                self.toggle_play();
            }
            if moved.time {
                self.set_playhead(time);
            }
            if moved.clip {
                bump_rev();
                self.dirty = true;
            }
            if moved.done {
                self.commit();
            }
        });
    }
    /// Laid out from the right end.
    fn bar_keys(&mut self, ui: &mut egui::Ui, narrow: bool) {
        if narrow {
            crate::ui::menu::more(ui, "Clips, Edit keys, zoom and timeline options", |ui| {
                self.narrow_options(ui);
                ui.separator();
                self.timeline_options(ui);
            });
        } else {
            self.zoom(ui);
            crate::ui::menu::more(ui, "Timeline options", |ui| self.timeline_options(ui));
            theme::kit::menu_button(ui, self.edit_keys_name(), |ui| self.keys_menu(ui)).response.on_hover_text(EDIT_KEYS_TIP);
        }
        let tip = "Record position, rotation and scale of the selection at the playhead";
        let set = if narrow {
            theme::tool_button(ui, "key", false, "Set key", "I", tip)
        } else {
            theme::icon_text_button(ui, "key", "Set key", false, &format!("{tip} (I)"))
        };
        if set.clicked() {
            self.key_selected();
        }
    }
    fn zoom(&mut self, ui: &mut egui::Ui) {
        let keys = !self.x.curves;
        theme::enabled_group(ui, keys, "The curves have their own zoom", |ui| crate::ui::timeline::zoom_slider(ui, &mut self.x.tl.view));
    }
    /// How many keys are picked; of whole frames, how many of those (true).
    pub(super) fn picked_count(&self) -> (usize, bool) {
        let frames = self.x.frames.len();
        if frames > 0 { (frames, true) } else { (self.x.ksel.len() + self.dr.xsel.len(), false) }
    }
    /// "Edit keys", with how many are picked: not "Keys", which is the view beside "Curves".
    fn edit_keys_name(&self) -> String {
        match self.picked_count().0 {
            0 => "Edit keys".to_string(),
            n => format!("Edit keys ({n})"),
        }
    }
    /// What a narrow bar has no room for.
    fn narrow_options(&mut self, ui: &mut egui::Ui) {
        crate::ui::menu::sub(ui, "clip", "Clip", |ui| self.clip_menu(ui)).response.on_hover_text(CLIP_TIP);
        crate::ui::menu::sub(ui, "key", &self.edit_keys_name(), |ui| self.keys_menu(ui)).response.on_hover_text(EDIT_KEYS_TIP);
        if !self.qa.simple && crate::ui::menu::check(ui, &mut self.x.curves, "Curves").on_hover_text(CURVES_TIP).changed() {
            self.x.cv.fit_pending |= self.x.curves;
        }
        theme::kit::prop_row(ui, "Zoom", "", |ui| self.zoom(ui));
    }
    fn timeline_options(&mut self, ui: &mut egui::Ui) {
        crate::ui::menu::check(ui, &mut self.x.tl_all, "Every bone and layer")
            .on_hover_text("A row for every bone and every animated layer. Off: only the values of the selected one");
        if !self.qa.simple {
            theme::kit::prop_row(ui, "Play speed", "How fast the preview plays. Exports keep the real timing", |ui| {
                theme::kit::ComboBox::from_id_salt("pb_speed").selected_text(format!("{}×", self.qa.speed)).show_ui(ui, |ui| {
                    for s in [0.1f32, 0.25, 0.5, 1.0, 1.5, 2.0] {
                        theme::kit::selectable_value(ui, &mut self.qa.speed, s, format!("{s}×"));
                    }
                });
            });
            crate::ui::menu::check(ui, &mut self.qa.rest_key, "Rest pose at frame 0").on_hover_text(
                "The first key you set after frame 0 also keys the Setup pose at frame 0, so the animation starts from the rest pose",
            );
        }
        let ghosts = "Ghost the previous (red) and next (blue) frames while posing in Animate mode";
        let mut changed = crate::ui::menu::check(ui, &mut self.onion, "Onion skin").on_hover_text(ghosts).changed();
        if self.onion {
            theme::kit::prop_row(ui, "Frames each side", "How many frames to ghost before and after this one", |ui| {
                changed |= ui.add(theme::drag_value(&mut self.onion_n).range(1..=4)).changed();
            });
            theme::kit::prop_row(ui, "Ghost opacity", "", |ui| {
                changed |= ui.add(theme::slider(&mut self.onion_a, 0.1..=0.8).percent()).changed();
            });
        }
        self.dirty |= changed;
        ui.separator();
        if crate::ui::menu::item(ui, "key", "Key the whole pose  Shift+I")
            .on_hover_text("Key every bone and every unskinned layer at the playhead")
            .clicked()
        {
            self.key_all();
            ui.close();
        }
        if crate::ui::menu::item(ui, "bone", "Bones to the Setup pose  Shift+R")
            .on_hover_text("The selected bones (all bones when none is selected) go back to their Setup pose and get a key at the playhead")
            .clicked()
        {
            self.reset_to_setup();
            ui.close();
        }
        if crate::ui::menu::item(ui, "mesh", "Mesh to the Setup shape")
            .on_hover_text(
                "The selected layers' mesh points (every deformed layer when none is selected) go back to their Setup shape and get a key at \
                 the playhead",
            )
            .clicked()
        {
            self.reset_deform();
            ui.close();
        }
        if !self.qa.simple
            && crate::ui::menu::item(ui, "delete", "Remove keys that change nothing")
                .on_hover_text("The motion stays exactly the same")
                .clicked()
        {
            self.clean_keys();
            ui.close();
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
