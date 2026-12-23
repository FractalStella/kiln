use super::layers::{self, Driver, Marker, Slot, Strip};
use super::*;

#[derive(Default)]
pub struct Extras {
    pub curves: bool,
    pub graph: super::graph::GraphState,
    pub key_menu: Option<egui::Pos2>,
    pub paths: bool,
    pub onion: bool,
    pub before: u32,
    pub after: u32,
    pub every: u32,
    pub marker_name: Option<(usize, String)>,
    pub marker_drag: Option<usize>,
    drawn: Option<(GhostKey, Arc<Ghosts>)>,
}

#[derive(PartialEq, Clone)]
struct GhostKey {
    gens: (u64, u64),
    rev: u64,
    clip: u32,
    time: u32,
    sel: Vec<ObjId>,
    set: (bool, bool, u32, u32, u32),
}

#[derive(Default)]
struct Ghosts {
    paths: Vec<(Vec<Vec3>, Vec<Vec3>)>,
    onion: Vec<(Vec<[Vec3; 2]>, Color32)>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Insert {
    Location,
    Rotation,
    Scale,
    LocRot,
    All,
    Shapes,
}
impl Insert {
    pub const MENU: [(Insert, &'static str, egui::Key); 6] = [
        (Insert::All, "Everything", egui::Key::A),
        (Insert::Location, "Location", egui::Key::L),
        (Insert::Rotation, "Rotation", egui::Key::R),
        (Insert::Scale, "Scale", egui::Key::S),
        (Insert::LocRot, "Location and rotation", egui::Key::B),
        (Insert::Shapes, "Shape keys", egui::Key::K),
    ];
}

impl Animator {
    pub(super) fn insert_keys(&mut self, s: &mut BuildScene, what: Insert) {
        let ids = self.sel.objs.clone();
        if ids.is_empty() {
            crate::modules::notify_brief("select an object first");
            return;
        }
        if what == Insert::All {
            self.key_objects(s, &ids);
            return;
        }
        self.ensure_anim(s);
        let mut n = 0;
        for id in ids {
            let Some(po) = self.posed.as_ref().and_then(|p| p.obj(id)).cloned() else { continue };
            let chans: Vec<Chan> = match what {
                Insert::Location => vec![Chan::Pos],
                Insert::Rotation => vec![Chan::Rot],
                Insert::Scale => vec![Chan::Scl],
                Insert::LocRot => vec![Chan::Pos, Chan::Rot],
                Insert::Shapes => po.morphs.iter().map(|m| Chan::Morph(m.name.clone())).collect(),
                Insert::All => vec![],
            };
            if chans.is_empty() {
                continue;
            }
            for c in chans {
                let v = trs_of(&po, &c);
                self.key_chan(s, id, &c, v);
            }
            n += 1;
        }
        if n > 0 {
            self.touch(s);
            self.commit(s);
            crate::modules::notify_brief(crate::pl(format!("keyed {n} object(s)")));
        } else {
            crate::modules::notify_brief("Nothing of that kind to key here");
        }
    }

    pub(super) fn remove_keys_here(&mut self, s: &mut BuildScene) {
        let ids = self.sel.objs.clone();
        let at = ms(self.time);
        let mut n = 0;
        if let Some(a) = self.anim_mut(s) {
            for id in ids {
                if let Some(t) = a.tracks.get_mut(&id) {
                    for c in t.chans() {
                        let k = t.chan_mut(&c);
                        let had = k.len();
                        k.retain(|k| ms(k.t) != at);
                        n += had - k.len();
                    }
                }
            }
            a.prune();
        }
        if n > 0 {
            self.selkeys.clear();
            self.touch(s);
            self.commit(s);
        }
        crate::modules::notify_brief(if n > 0 {
            crate::pl(format!("removed {n} key(s)"))
        } else {
            "No keys under the playhead for the selection".to_string()
        });
    }

    pub(super) fn key_menu(&mut self, ctx: &egui::Context, s: &mut BuildScene) {
        let Some(at) = self.ex.key_menu else { return };
        let mut chosen = None;
        let mut close = false;
        let area = egui::Area::new(egui::Id::unique("anim_key_menu")).order(egui::Order::Foreground).fixed_pos(at).constrain(true).show(
            ctx,
            |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(210.0);
                    ui.label(egui::RichText::new("Insert key").strong());
                    for (what, label, key) in Insert::MENU {
                        if ui.add_sized([200.0, 20.0], crate::theme::kit::Button::new(label).shortcut_text(key.name())).clicked() {
                            chosen = Some(what);
                        }
                    }
                });
            },
        );
        ctx.input(|i| {
            for (what, _, key) in Insert::MENU {
                if i.key_pressed(key) {
                    chosen = Some(what);
                }
            }
            if i.key_pressed(egui::Key::Enter) {
                chosen = Some(Insert::All);
            }
            if i.key_pressed(egui::Key::Escape)
                || (i.pointer.any_pressed() && i.pointer.latest_pos().is_some_and(|p| !area.response.rect.contains(p)))
            {
                close = true;
            }
        });
        if let Some(w) = chosen {
            self.ex.key_menu = None;
            self.insert_keys(s, w);
        } else if close {
            self.ex.key_menu = None;
        }
    }

    pub(super) fn add_marker(&mut self, s: &mut BuildScene) {
        self.ensure_anim(s);
        let t = self.time;
        if let Some(a) = self.anim_mut(s) {
            if a.markers.iter().any(|m| (m.t - t).abs() < 0.5 / a.fps.max(1.0)) {
                crate::modules::notify_brief("There is already a marker here");
                return;
            }
            let name = format!("marker {}", a.markers.len() + 1);
            a.markers.push(Marker { t, name });
            a.markers.sort_by(|a, b| a.t.total_cmp(&b.t));
        }
        self.touch(s);
        self.commit(s);
    }

    pub(super) fn jump_marker(&mut self, s: &BuildScene, forward: bool) {
        let t = self.time;
        let Some(a) = self.anim(s) else { return };
        let next = if forward {
            a.markers.iter().map(|m| m.t).find(|x| *x > t + 1e-4)
        } else {
            a.markers.iter().rev().map(|m| m.t).find(|x| *x < t - 1e-4)
        };
        if let Some(n) = next {
            self.time = n;
            self.playing = false;
        }
    }

    pub(super) fn marker_flags(
        &mut self,
        ui: &mut egui::Ui,
        real: &mut BuildScene,
        header: Rect,
        t2x: &dyn Fn(f32) -> f32,
        x2t: &dyn Fn(f32) -> f32,
    ) -> bool {
        let Some(a) = self.anim(real).cloned() else { return false };
        let painter = ui.painter_at(header);
        let ctx = ui.ctx().clone();
        let mut over = false;
        let mut remove = None;
        let mut rename = None;
        for (i, m) in a.markers.iter().enumerate() {
            let x = t2x(m.t);
            if x < header.left() - 4.0 || x > header.right() + 4.0 {
                continue;
            }
            let hit = Rect::from_min_size(pos2(x - 5.0, header.bottom() - 11.0), vec2(10.0, 11.0));
            let r = ui.interact(hit, egui::Id::unique(("anim_marker", a.id, i)), egui::Sense::click_and_drag());
            over |= r.hovered() || r.dragged();
            painter.add(egui::Shape::convex_polygon(
                vec![pos2(x - 5.0, header.bottom() - 10.0), pos2(x + 5.0, header.bottom() - 10.0), pos2(x, header.bottom())],
                if r.hovered() { crate::theme::TEXT } else { crate::theme::DECORATION },
                Stroke::NONE,
            ));
            let room = a.markers.get(i + 1).map_or(120.0, |n| (t2x(n.t) - x - 10.0).max(0.0));
            if room > 24.0 {
                painter.with_clip_rect(Rect::from_min_size(pos2(x + 6.0, header.bottom() - 12.0), vec2(room, 12.0))).text(
                    pos2(x + 6.0, header.bottom() - 11.0),
                    egui::Align2::LEFT_TOP,
                    &m.name,
                    egui::FontId::proportional(crate::theme::text::SMALL),
                    crate::theme::DECORATION,
                );
            }
            if r.clicked() {
                self.time = m.t;
                self.playing = false;
            }
            if r.double_clicked() {
                self.ex.marker_name = Some((i, m.name.clone()));
            }
            if r.drag_started() {
                self.ex.marker_drag = Some(i);
            }
            if r.dragged() && self.ex.marker_drag == Some(i) {
                if let Some(p) = ctx.input(|i| i.pointer.latest_pos()) {
                    let to = a.snap(x2t(p.x));
                    if let Some(an) = self.anim_mut(real) {
                        if let Some(m) = an.markers.get_mut(i) {
                            m.t = to;
                        }
                    }
                }
            }
            if r.drag_stopped() {
                self.ex.marker_drag = None;
                if let Some(an) = self.anim_mut(real) {
                    an.markers.sort_by(|a, b| a.t.total_cmp(&b.t));
                }
                self.touch(real);
                self.commit(real);
            }
            r.clone().on_hover_text(format!("{}  ·  {:.2} s\nDrag to move, double-click to rename, right-click for more", m.name, m.t));
            r.context_menu(|ui| {
                if crate::theme::btn(ui, "Rename").clicked() {
                    rename = Some((i, m.name.clone()));
                    ui.close();
                }
                if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete marker").color(crate::theme::DANGER)).clicked() {
                    remove = Some(i);
                    ui.close();
                }
            });
        }
        if let Some(r) = rename {
            self.ex.marker_name = Some(r);
        }
        if let Some(i) = remove {
            if let Some(an) = self.anim_mut(real) {
                if i < an.markers.len() {
                    an.markers.remove(i);
                }
            }
            self.touch(real);
            self.commit(real);
        }
        if let Some((i, mut name)) = self.ex.marker_name.take() {
            let mut keep = true;
            let mut save = false;
            egui::Window::new("Marker name").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(
                &ctx,
                |ui| {
                    crate::theme::dialog_look(ui);
                    let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut name).desired_width(220.0));
                    r.request_focus();
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        save = true;
                        keep = false;
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        keep = false;
                    }
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "OK").clicked() {
                            save = true;
                            keep = false;
                        }
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            keep = false;
                        }
                    });
                },
            );
            if save && !name.trim().is_empty() {
                if let Some(an) = self.anim_mut(real) {
                    if let Some(m) = an.markers.get_mut(i) {
                        m.name = name.trim().to_string();
                    }
                }
                self.touch(real);
                self.commit(real);
            }
            if keep {
                self.ex.marker_name = Some((i, name));
            }
        }
        over || self.ex.marker_drag.is_some()
    }

    pub(super) fn show_menu(&mut self, ui: &mut egui::Ui) {
        crate::theme::kit::menu_button(ui, "Show", |ui| {
            ui.set_min_width(240.0);
            crate::theme::kit::checkbox(ui, &mut self.ex.paths, "Motion paths")
                .on_hover_text("The path each selected object or bone tip travels through the clip. Dots are keys");
            crate::theme::kit::checkbox(ui, &mut self.ex.onion, "Onion skin")
                .on_hover_text("Faint outlines of the selection a few frames before and after");
            if self.ex.every == 0 {
                self.ex.before = 2;
                self.ex.after = 2;
                self.ex.every = 4;
            }
            crate::theme::enabled_group(ui, self.ex.onion, "Turn onion skin on first", |ui| {
                for (label, v, max) in [
                    ("Ghosts before", &mut self.ex.before, 8u32),
                    ("Ghosts after", &mut self.ex.after, 8),
                    ("Frames apart", &mut self.ex.every, 30),
                ] {
                    ui.horizontal(|ui| {
                        ui.add_sized([100.0, 18.0], egui::Label::new(label));
                        ui.add(crate::theme::kit::DragValue::new(v).range(if max == 30 { 1 } else { 0 }..=max).speed(0.1));
                    });
                }
            });
            ui.separator();
            if crate::theme::btn(ui, "Add a marker at the playhead").clicked() {
                self.ex.key_menu = None;
                ui.close();
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("anim_add_marker"), true));
            }
        });
    }

    pub(super) fn draw_ghosts(&mut self, painter: &egui::Painter, rect: Rect, real: &BuildScene) {
        if (!self.ex.paths && !self.ex.onion) || self.sel.objs.is_empty() {
            return;
        }
        let Some(a) = self.anim(real) else { return };
        let live = self.playing || self.gdrag.is_some();
        let key = GhostKey {
            gens: (real.sgen, real.xgen),
            rev: self.rev,
            clip: a.id,
            time: if self.ex.onion { self.time.to_bits() } else { 0 },
            sel: self.sel.objs.clone(),
            set: (self.ex.paths, self.ex.onion, self.ex.before, self.ex.after, self.ex.every),
        };
        let fresh = self.ex.drawn.as_ref().is_some_and(|(k, _)| *k == key);
        if !fresh && !(live && self.ex.drawn.is_some()) {
            let mut g = Ghosts::default();
            if self.ex.paths {
                for &id in self.sel.objs.iter().take(8) {
                    let tip = real.obj(id).is_some_and(|o| o.kind == ObjKind::Bone);
                    let (line, keys) = layers::motion_path(real, a, id, tip);
                    g.paths.push((line, keys.into_iter().map(|k| k.0).collect()));
                }
            }
            if self.ex.onion {
                let step = self.ex.every.max(1) as f32 / a.fps.max(1.0);
                let budget = 3000 / (self.ex.before + self.ex.after).max(1) as usize;
                for (count, sign, colour) in [(self.ex.before, -1.0f32, [90u8, 160, 255]), (self.ex.after, 1.0, [120, 220, 110])] {
                    for n in 1..=count {
                        let mut t = self.time + sign * n as f32 * step;
                        if a.looped && a.length > 1e-4 {
                            t = t.rem_euclid(a.length);
                        } else if !(0.0..=a.length).contains(&t) {
                            continue;
                        }
                        let p = crate::gfx::scene3d::posed_at(real, a.id, t);
                        let fade = (170.0 * (1.0 - (n - 1) as f32 / (count as f32 + 0.5))) as u8;
                        g.onion.push((
                            layers::outline(&p, &self.sel.objs, budget),
                            Color32::from_rgba_unmultiplied(colour[0], colour[1], colour[2], fade),
                        ));
                    }
                }
            }
            self.ex.drawn = Some((key, Arc::new(g)));
        }
        let Some((_, g)) = &self.ex.drawn else { return };
        let size = Vec2::new(rect.width(), rect.height());
        let on_screen = |p: Vec3| {
            let (s, _, ok) = self.cam.project(p, size);
            ok.then(|| rect.min + vec2(s.x, s.y))
        };
        for (lines, colour) in &g.onion {
            for [a, b] in lines {
                if let (Some(a), Some(b)) = (on_screen(*a), on_screen(*b)) {
                    painter.line_segment([a, b], Stroke::new(1.0, *colour));
                }
            }
        }
        for (line, dots) in &g.paths {
            for w in line.windows(2) {
                if let (Some(a), Some(b)) = (on_screen(w[0]), on_screen(w[1])) {
                    painter.line_segment([a, b], Stroke::new(1.6, crate::theme::GROUP_3));
                }
            }
            for (i, p) in line.iter().enumerate() {
                if i % 4 == 0 {
                    if let Some(p) = on_screen(*p) {
                        painter.circle_filled(p, 1.6, crate::theme::TEXT);
                    }
                }
            }
            for p in dots {
                if let Some(p) = on_screen(*p) {
                    painter.rect_filled(Rect::from_center_size(p, vec2(6.0, 6.0)), 1.0, crate::theme::ACCENT);
                }
            }
        }
    }

    pub(super) fn layers_ui(&mut self, ui: &mut egui::Ui, real: &mut BuildScene) {
        let Some(a) = self.anim(real).cloned() else { return };
        let title = if a.strips.is_empty() { "Layers".to_string() } else { format!("Layers ({})", a.strips.len()) };
        egui::CollapsingHeader::new(title).id_salt("anim_layers").show(ui, |ui| {
            ui.small("Stack other clips inside this one. Lower rows go on top. This clip's own keys win over all of them");
            let choices: Vec<(u32, String, f32)> = real
                .anims
                .iter()
                .filter(|c| c.id != a.id && !layers::uses(real, c.id, a.id, 0))
                .map(|c| (c.id, c.name.clone(), c.length))
                .collect();
            let mut list = a.strips.clone();
            let before = list.clone();
            let mut remove = None;
            let mut raise = None;
            for (n, s) in list.iter_mut().enumerate() {
                ui.push_id(n, |ui| {
                    ui.separator();
                    let name = real.anims.iter().find(|c| c.id == s.clip).map_or("(missing clip)".to_string(), |c| c.name.clone());
                    ui.horizontal(|ui| {
                        let mut on = !s.muted;
                        if crate::theme::kit::checkbox(ui, &mut on, "").on_hover_text("Play this layer").changed() {
                            s.muted = !on;
                        }
                        ui.add_sized([110.0, 18.0], egui::Label::new(egui::RichText::new(name).strong()).truncate());
                        if n > 0 && crate::theme::kit::small_button(ui, "up").clicked() {
                            raise = Some(n);
                        }
                        if crate::theme::kit::small_button(ui, "remove").clicked() {
                            remove = Some(n);
                        }
                    });
                    let row = |ui: &mut egui::Ui, l: &str, w: crate::theme::kit::DragValue<'_>| {
                        ui.horizontal(|ui| {
                            ui.add_sized([70.0, 18.0], egui::Label::new(l));
                            ui.add(w);
                        });
                    };
                    row(ui, "Starts at", crate::theme::kit::DragValue::new(&mut s.start).range(0.0..=600.0).speed(0.02).suffix(" s"));
                    row(ui, "Speed", crate::theme::kit::DragValue::new(&mut s.speed).range(0.05..=20.0).speed(0.01).suffix("×"));
                    row(ui, "Repeats", crate::theme::kit::DragValue::new(&mut s.repeat).range(0.05..=100.0).speed(0.02));
                    ui.add(crate::theme::kit::Slider::new(&mut s.weight, 0.0..=1.0).text("weight"));
                    row(ui, "Fade in", crate::theme::kit::DragValue::new(&mut s.fade_in).range(0.0..=60.0).speed(0.01).suffix(" s"));
                    row(ui, "Fade out", crate::theme::kit::DragValue::new(&mut s.fade_out).range(0.0..=60.0).speed(0.01).suffix(" s"));
                    ui.horizontal(|ui| {
                        if crate::theme::kit::selectable_label(ui, !s.additive, "Replace")
                            .on_hover_text("This clip's pose takes over")
                            .clicked()
                        {
                            s.additive = false;
                        }
                        if crate::theme::kit::selectable_label(ui, s.additive, "Add")
                            .on_hover_text("Only its movement is added on top, like breathing over a walk")
                            .clicked()
                        {
                            s.additive = true;
                        }
                        crate::theme::kit::checkbox(ui, &mut s.hold, "Hold the end");
                    });
                });
            }
            if let Some(n) = remove {
                list.remove(n);
            }
            if let Some(n) = raise {
                list.swap(n, n - 1);
            }
            let mut add = None;
            crate::theme::kit::ComboBox::from_id_salt("anim_add_layer").selected_text("Add a clip as a layer…").show_ui(ui, |ui| {
                for (id, name, length) in &choices {
                    if crate::theme::kit::selectable_label(ui, false, name).clicked() {
                        add = Some((*id, *length));
                    }
                }
            });
            if choices.is_empty() {
                ui.small("Make another clip first");
            }
            let mut longest = None;
            if let Some((id, length)) = add {
                list.push(Strip { clip: id, start: self.time, ..Default::default() });
                longest = Some(self.time + length);
            }
            if list != before {
                if let Some(an) = self.anim_mut(real) {
                    an.strips = list;
                    if let Some(end) = longest {
                        an.length = an.length.max(end);
                    }
                }
                self.touch(real);
                self.pending_commit = true;
            }
        });
    }

    pub(super) fn drivers_ui(&mut self, ui: &mut egui::Ui, real: &mut BuildScene, id: ObjId) {
        let mine: Vec<usize> = real.drivers.iter().enumerate().filter(|(_, d)| d.target == id).map(|(i, _)| i).collect();
        let title = if mine.is_empty() { "Drivers".to_string() } else { format!("Drivers ({})", mine.len()) };
        egui::CollapsingHeader::new(title).id_salt("anim_drivers").show(ui, |ui| {
            ui.small("Make one value follow another. x is the source value (rotation in degrees)");
            let objects: Vec<(ObjId, String)> = real.objects.iter().map(|o| (o.id, o.name.clone())).collect();
            let slots = |s: &BuildScene, o: ObjId| -> Vec<Slot> {
                let mut v: Vec<Slot> = (0..3).map(Slot::Pos).chain((0..3).map(Slot::Rot)).chain((0..3).map(Slot::Scl)).collect();
                if let Some(o) = s.obj(o) {
                    v.extend(o.morphs.iter().map(|m| Slot::Morph(m.name.clone())));
                }
                v
            };
            let mine_slots = slots(real, id);
            let mut changed = false;
            let mut remove = None;
            for &i in &mine {
                let mut d: Driver = real.drivers[i].clone();
                let before = d.clone();
                let source_slots = slots(real, d.source);
                ui.push_id(i, |ui| {
                    ui.separator();
                    ui.horizontal(|ui| {
                        crate::theme::kit::checkbox(ui, &mut d.on, "");
                        crate::theme::kit::ComboBox::from_id_salt("drv_slot").selected_text(d.slot.label()).width(120.0).show_ui(
                            ui,
                            |ui| {
                                for s in &mine_slots {
                                    crate::theme::kit::selectable_value(ui, &mut d.slot, s.clone(), s.label());
                                }
                            },
                        );
                        if crate::theme::kit::small_button(ui, "remove").clicked() {
                            remove = Some(i);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.add_sized([44.0, 18.0], egui::Label::new("from"));
                        let now = objects.iter().find(|o| o.0 == d.source).map_or("?", |o| o.1.as_str());
                        crate::theme::kit::ComboBox::from_id_salt("drv_src").selected_text(now).width(110.0).height(240.0).show_ui(
                            ui,
                            |ui| {
                                for (o, n) in &objects {
                                    crate::theme::kit::selectable_value(ui, &mut d.source, *o, n);
                                }
                            },
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.add_sized([44.0, 18.0], egui::Label::new("value"));
                        crate::theme::kit::ComboBox::from_id_salt("drv_from").selected_text(d.from.label()).width(110.0).show_ui(
                            ui,
                            |ui| {
                                for s in &source_slots {
                                    crate::theme::kit::selectable_value(ui, &mut d.from, s.clone(), s.label());
                                }
                            },
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.add_sized([44.0, 18.0], egui::Label::new("="));
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut d.formula).desired_width(150.0))
                            .on_hover_text("x*2   -x   clamp(x/90, 0, 1)   map(x, 0, 90, 0, 1)   sin(x)   min(x, 5)");
                    });
                    let x = d.from.read(real, d.source);
                    match x.and_then(|x| layers::formula(&d.formula, x).map(|v| (x, v))) {
                        Some((x, v)) => {
                            ui.small(format!("x = {x:.3}  gives  {v:.3}"));
                        }
                        None => {
                            ui.colored_label(crate::theme::DANGER, "That formula cannot be worked out");
                        }
                    }
                    if d.source == d.target && d.slot == d.from {
                        ui.colored_label(crate::theme::DANGER, "A value cannot drive itself");
                    }
                });
                if d != before {
                    real.drivers[i] = d;
                    changed = true;
                }
            }
            if let Some(i) = remove {
                real.drivers.remove(i);
                changed = true;
            }
            let source = self.sel.objs.iter().copied().find(|o| *o != id);
            if crate::theme::btn(ui, "Add a driver").on_hover_text("Select the source object too (Shift+click) to start from it").clicked()
            {
                let source = source.unwrap_or(id);
                let slot = real.obj(id).and_then(|o| o.morphs.first()).map_or(Slot::Pos(1), |m| Slot::Morph(m.name.clone()));
                let formula = if matches!(slot, Slot::Morph(_)) { "clamp(x/90, 0, 1)" } else { "x" };
                real.drivers.push(Driver { target: id, slot, source, from: Slot::Rot(2), formula: formula.into(), on: source != id });
                changed = true;
            }
            if changed {
                crate::gfx::scene3d::constraints::solve(real);
                self.touch(real);
                self.pose_key = None;
                self.pending_commit = true;
            }
        });
    }
}
