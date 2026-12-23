use super::*;
use crate::{gfx::rig2d::rig::phys, theme};

impl Rig2d {
    pub(super) fn reparent_bone(&mut self, id: u32, np: Option<u32>) -> bool {
        let Some(doc) = self.doc.as_mut() else { return false };
        let Some(b) = doc.bones.iter().find(|b| b.id == id).cloned() else { return false };
        if np == Some(id) || b.parent == np {
            return false;
        }
        if let Some(n) = np {
            if !doc.bones.iter().any(|x| x.id == n) {
                return false;
            }
            if doc.bone_descendants(id).iter().any(|(d, _)| *d == n) {
                self.status = "Cannot parent a bone to its own child".into();
                return false;
            }
        }
        let rest = doc.eval_bones(None, 0.0, None);
        let old_w = rest[&id].world;
        let old_pw = b.parent.and_then(|p| rest.get(&p)).map_or(IDENT, |p| p.world);
        let new_pw = np.and_then(|p| rest.get(&p)).map_or(IDENT, |p| p.world);
        let d = decompose(&mul(&inv(&new_pw), &old_w));
        let m = mul(&inv(&new_pw), &old_pw);
        let drot = d.rot - b.rot;
        for a in &mut doc.anims {
            let Some(tr) = a.bones.get_mut(&id) else { continue };
            if !tr.x.is_empty() || !tr.y.is_empty() {
                let mut times: Vec<f32> = tr.x.iter().chain(tr.y.iter()).map(|k| k.t).collect();
                times.sort_by(|p, q| p.total_cmp(q));
                times.dedup_by(|p, q| (*p - *q).abs() < 1e-4);
                let pts: Vec<(f32, V2)> = times
                    .iter()
                    .map(|t| {
                        let p = apply(&m, sample_keys(&tr.x, *t, b.x), sample_keys(&tr.y, *t, b.y));
                        (*t, p)
                    })
                    .collect();
                for (t, p) in pts {
                    set_key(&mut tr.x, t, p[0]);
                    set_key(&mut tr.y, t, p[1]);
                }
            }
            for k in &mut tr.rot {
                k.v += drot;
            }
        }
        if let Some(x) = doc.bones.iter_mut().find(|x| x.id == id) {
            x.parent = np;
            x.x = d.x;
            x.y = d.y;
            x.rot = d.rot;
            x.sx = d.sx;
            x.sy = d.sy;
        }
        let name = |i: Option<u32>| i.and_then(|i| doc.bones.iter().find(|x| x.id == i)).map_or("(none)".to_string(), |x| x.name.clone());
        self.status = format!("{} is now a child of {}", b.name, name(np));
        bump_rev();
        self.refresh_pose();
        self.dirty = true;
        self.commit();
        true
    }
    pub(super) fn mirror_of(&self, b: u32) -> Option<(u32, crate::gfx::rig2d::rig::scene::MirrorLink)> {
        self.doc.as_ref()?.ext.scene.mirror.iter().find_map(|l| l.other(b).map(|o| (o, l.clone())))
    }
    fn mirror_ui(&mut self, ui: &mut egui::Ui) {
        let sb = self.sel_items().1;
        if sb.len() != 2 {
            return;
        }
        let (a, b) = (sb[0], sb[1]);
        let cur = self.doc.as_ref().and_then(|d| d.ext.scene.mirror.iter().find(|l| l.other(a) == Some(b)).cloned());
        let mut changed = false;
        ui.horizontal(|ui| {
            if let Some(l) = &cur {
                if crate::theme::btn(ui, "Unlink mirror").on_hover_text("Stop mirroring these two bones").clicked() {
                    if let Some(d) = self.doc.as_mut() {
                        d.ext.scene.mirror.retain(|x| x != l);
                    }
                    changed = true;
                }
                let mut h = l.horizontal;
                if crate::forge_ui::toggle(
                    ui,
                    &mut h,
                    "horizontal axis",
                    "Off: mirror across a vertical axis (rotation and x negated). On: horizontal axis (rotation and y negated)",
                ) {
                    if let Some(x) = self.doc.as_mut().and_then(|d| d.ext.scene.mirror.iter_mut().find(|x| *x == l)) {
                        x.horizontal = h;
                    }
                    changed = true;
                }
            } else if crate::theme::btn_any(ui, "Mirror link")
                .on_hover_text("Moving or rotating either bone (setup or animate, keys included) drives the other with mirrored values")
                .clicked()
            {
                if let Some(d) = self.doc.as_mut() {
                    d.ext.scene.mirror.retain(|x| x.other(a).is_none() && x.other(b).is_none());
                    d.ext.scene.mirror.push(crate::gfx::rig2d::rig::scene::MirrorLink { a, b, horizontal: false });
                }
                changed = true;
            }
        });
        if changed {
            self.dirty = true;
            self.commit();
        }
    }
    pub(super) fn bones_list(&mut self, ui: &mut egui::Ui) {
        self.mirror_ui(ui);
        let Some(doc) = &self.doc else { return };
        let bones: Vec<(u32, String, Option<u32>, bool)> = doc
            .bones
            .iter()
            .map(|b| {
                (
                    b.id,
                    crate::gfx::rig2d::rig::display_name(&b.name).to_string(),
                    b.parent.filter(|p| doc.bones.iter().any(|x| x.id == *p)),
                    b.phys.on,
                )
            })
            .collect();
        if bones.is_empty() {
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Press B and drag in the view to draw bones.");
            return;
        }
        if bones.len() > 12 {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.multi.bone_q).hint_text("filter bones").desired_width(f32::INFINITY));
        }
        let q = self.multi.bone_q.trim().to_lowercase();
        let mut drop: Option<(u32, Option<u32>)> = None;
        let root = ui.add(
            egui::Label::new(egui::RichText::new("(root) - drop a bone here to unparent").small().color(theme::TEXT_MUTED))
                .sense(egui::Sense::hover()),
        );
        if root.dnd_hover_payload::<u32>().is_some() {
            ui.painter().rect_stroke(root.rect, 2.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Outside);
        }
        if let Some(p) = root.dnd_release_payload::<u32>() {
            drop = Some((*p, None));
        }
        {
            fn base(n: &str) -> String {
                let t = n.trim();
                let t = match t.rsplit_once(['_', '.', ' ', '-']) {
                    Some((b, d)) if !b.is_empty() && d.chars().all(|c| c.is_ascii_digit()) && !d.is_empty() => b,
                    _ => t,
                };
                t.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches(['_', '.', ' ', '-']).to_lowercase()
            }
            let mut groups: Vec<(String, Vec<(u32, String)>)> = vec![];
            for (id, name, _, _) in &bones {
                let b = base(name);
                if b.is_empty() || b == "bone" {
                    continue;
                }
                match groups.iter_mut().find(|g| g.0 == b) {
                    Some(g) => g.1.push((*id, name.clone())),
                    None => groups.push((b, vec![(*id, name.clone())])),
                }
            }
            groups.retain(|g| g.1.len() > 1);
            if !groups.is_empty() {
                theme::section(ui, "Groups");
                for (g, members) in groups {
                    let ids: Vec<u32> = members.iter().map(|m| m.0).collect();
                    let sb = self.sel_items().1;
                    let all = ids.iter().all(|i| sb.contains(i));
                    let title = {
                        let mut c = g.chars();
                        c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
                    };
                    let id = ui.make_persistent_id(("rig_bone_group", g.as_str()));
                    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false)
                        .show_header(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if ui
                                .add(
                                    crate::theme::kit::Button::new(
                                        egui::RichText::new(format!("{title}  ({})", members.len())).color(if all {
                                            theme::ACCENT
                                        } else {
                                            theme::TEXT
                                        }),
                                    )
                                    .selected(all)
                                    .frame(all),
                                )
                                .on_hover_text("Select every bone in this group")
                                .clicked()
                            {
                                self.set_items(vec![], ids.clone(), ids.first().map(|b| Sel::Bone(*b)));
                            }
                            let nodes = {
                                let n = self.sel_items().0;
                                self.layers_under(&n)
                            };
                            if ui
                                .add_enabled(!nodes.is_empty(), crate::theme::kit::Button::new("Skin").small())
                                .on_disabled_hover_text("Select layers first")
                                .on_hover_text(if nodes.is_empty() {
                                    "Select layers first, then skin them to this whole group".to_string()
                                } else {
                                    crate::pl(format!(
                                        "Skin the {} selected layer(s) to all {} bones of this group (automatic weights)",
                                        nodes.len(),
                                        members.len()
                                    ))
                                })
                                .clicked()
                            {
                                self.bind_nodes_to_bones(&nodes, ids.clone());
                            }
                        })
                        .body(|ui| {
                            for (b, n) in &members {
                                let sel = sb.contains(b);
                                if ui
                                    .add(
                                        crate::theme::kit::Button::new(egui::RichText::new(n).color(if sel {
                                            theme::ACCENT
                                        } else {
                                            theme::TEXT_SECONDARY
                                        }))
                                        .selected(sel)
                                        .frame(sel),
                                    )
                                    .clicked()
                                {
                                    self.set_items(vec![], vec![*b], Some(Sel::Bone(*b)));
                                }
                            }
                        });
                }
                ui.separator();
            }
        }
        fn walk(
            app: &mut Rig2d,
            ui: &mut egui::Ui,
            bones: &[(u32, String, Option<u32>, bool)],
            parent: Option<u32>,
            depth: usize,
            drop: &mut Option<(u32, Option<u32>)>,
            sb: &[u32],
            order: &[Sel],
        ) {
            for (id, name, p, ph) in bones {
                if *p != parent {
                    continue;
                }
                let q = ui.data(|d| d.get_temp::<String>(egui::Id::unique("rig2d_bone_q"))).unwrap_or_default();
                let hit = q.is_empty() || name.to_lowercase().contains(&q);
                if !hit {
                    walk(app, ui, bones, Some(*id), depth + 1, drop, sb, order);
                    continue;
                }
                let d = if q.is_empty() { depth } else { 0 };
                let locked = app.bone_locked(*id);
                let sel = sb.contains(id);
                let tint = if sel { theme::TEXT } else { theme::TEXT_SECONDARY };
                let nb = app.bound_count(*id);
                let hr = crate::ui::tree_list::Row::new(egui::Id::unique(("rig2d_bone_row", *id)), name)
                    // Deeper than six levels the indent stops growing and the depth is written instead.
                    .depth(d.min(6))
                    .selected(sel)
                    .ink(tint)
                    .lock(locked)
                    .show(ui, |ui, part| match part {
                        crate::ui::tree_list::Part::Picture => {
                            let (rr, _) = ui.allocate_exact_size(vec2(12.0, 18.0), egui::Sense::hover());
                            ui.painter().circle_filled(rr.center(), 5.0, super::images::bone_color(*id));
                            if sel {
                                ui.painter().circle_stroke(rr.center(), 5.5, Stroke::new(1.5, theme::TEXT));
                            }
                            chrome::inline_glyph(ui, "bone", tint);
                        }
                        crate::ui::tree_list::Part::Marks => {
                            let lay = app.layers_of_bone(*id);
                            let nb = nb.max(lay.len());
                            if nb > 0 {
                                let (rr, h) = crate::theme::kit::hand_drawn(ui, vec2(30.0, 18.0), egui::Sense::click(), "Bone layers");
                                let c = if h.hovered() { super::images::bone_color(*id) } else { theme::TEXT_MUTED };
                                theme::glyph(ui.painter(), "box", rr.center() - vec2(6.0, 0.0), c);
                                let font = egui::FontId::proportional(crate::theme::text::SMALL);
                                ui.painter().text(rr.right_center(), egui::Align2::RIGHT_CENTER, nb.to_string(), font, c);
                                let names: Vec<String> = app
                                    .doc
                                    .as_ref()
                                    .map(|d| lay.iter().take(12).map(|i| d.nodes[*i].name.clone()).collect())
                                    .unwrap_or_default();
                                let more = if lay.len() > 12 { ", …" } else { "" };
                                let tip = crate::pl(format!(
                                    "{nb} layer(s) move with this bone: {}{more}\nClick to select them.",
                                    names.join(", ")
                                ));
                                if h.on_hover_text(tip).clicked() {
                                    let last = lay.last().copied();
                                    app.set_items(lay, vec![], last.map(Sel::Node));
                                }
                            }
                            if let Some((o, _)) = app.mirror_of(*id) {
                                let (rr, h) = ui.allocate_exact_size(vec2(16.0, 18.0), egui::Sense::hover());
                                theme::glyph(ui.painter(), "mirror", rr.center(), theme::TEXT_MUTED);
                                h.on_hover_text(format!("Mirror-linked with {}", app.bone_name(o)));
                            }
                            if *ph {
                                let (rr, h) = ui.allocate_exact_size(vec2(16.0, 18.0), egui::Sense::hover());
                                theme::glyph(ui.painter(), "physics", rr.center(), theme::ACCENT);
                                h.on_hover_text("Physics on (jiggle / gravity / wind)");
                            }
                            if d > 6 {
                                ui.label(egui::RichText::new(format!("{d}")).small().color(theme::TEXT_MUTED));
                            }
                        }
                        _ => {}
                    });
                if hr.lock_clicked {
                    app.toggle_lock_row(Sel::Bone(*id));
                }
                let r = hr.row.on_hover_text(
                    "Click to select. Drag onto another bone to make it the parent; drop on '(root)' to unparent. Right-click for actions.",
                );
                if r.clicked() {
                    app.list_click(Sel::Bone(*id), order);
                }
                if r.secondary_clicked() && !sel {
                    app.sel_only(Sel::Bone(*id));
                }
                r.context_menu(|ui| app.row_menu(ui));
                r.dnd_set_drag_payload(*id);
                if let Some(dragged) = r.dnd_hover_payload::<u32>() {
                    if *dragged != *id {
                        ui.painter().rect_stroke(r.rect, 2.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
                    }
                }
                if let Some(dragged) = r.dnd_release_payload::<u32>() {
                    *drop = Some((*dragged, Some(*id)));
                }
                walk(app, ui, bones, Some(*id), depth + 1, drop, sb, order);
            }
        }
        let sb = self.sel_items().1;
        let mut order = vec![];
        fn dfs(b: &[(u32, String, Option<u32>, bool)], p: Option<u32>, o: &mut Vec<Sel>) {
            for (id, _, par, _) in b {
                if *par == p {
                    o.push(Sel::Bone(*id));
                    dfs(b, Some(*id), o);
                }
            }
        }
        dfs(&bones, None, &mut order);
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("rig2d_bone_q"), q));
        walk(self, ui, &bones, None, 0, &mut drop, &sb, &order);
        if let Some((b, np)) = drop {
            self.reparent_bone(b, np);
        }
    }
    pub(super) fn bone_section(&mut self, ui: &mut egui::Ui, b: u32) {
        let Some(doc) = &self.doc else { return };
        let Some(bone) = doc.bones.iter().find(|x| x.id == b).cloned() else { return };
        if !chrome::sec(ui, "bone", "Bone", true) {
            return;
        }
        let banned: Vec<u32> = doc.bone_descendants(b).into_iter().map(|(i, _)| i).chain(std::iter::once(b)).collect();
        let cands: Vec<(u32, String)> = doc.bones.iter().filter(|x| !banned.contains(&x.id)).map(|x| (x.id, x.name.clone())).collect();
        let cur = bone.parent.and_then(|p| doc.bones.iter().find(|x| x.id == p)).map_or("(none)".to_string(), |x| x.name.clone());
        let mut len = bone.len;
        ui.horizontal(|ui| {
            ui.add_sized([78.0, 18.0], egui::Label::new(egui::RichText::new("Length").small()));
            let r = ui.add(crate::theme::drag_value(&mut len).speed(1.0).range(1.0..=10000.0).suffix(" px"));
            if r.changed() {
                if let Some(x) = self.doc.as_mut().and_then(|d| d.bones.iter_mut().find(|x| x.id == b)) {
                    x.len = len;
                }
                bump_rev();
                self.dirty = true;
                self.refresh_pose();
            }
            if r.drag_stopped() || r.lost_focus() {
                self.commit();
            }
        });
        let mut pick: Option<Option<u32>> = None;
        ui.horizontal(|ui| {
            ui.add_sized([78.0, 18.0], egui::Label::new(egui::RichText::new("Parent").small()));
            crate::theme::kit::ComboBox::from_id_salt(("bone_parent", b)).selected_text(cur).show_ui(ui, |ui| {
                if crate::theme::kit::selectable_label(ui, bone.parent.is_none(), "(none)").clicked() {
                    pick = Some(None);
                }
                for (id, n) in &cands {
                    if crate::theme::kit::selectable_label(ui, bone.parent == Some(*id), n).clicked() {
                        pick = Some(Some(*id));
                    }
                }
            });
        });
        if let Some(np) = pick {
            self.reparent_bone(b, np);
        }
        ui.horizontal(|ui| { ui.add_space(82.0); if crate::theme::small(ui, "Pick on canvas  (R)").on_hover_text("Then click the new parent bone; click empty space for no parent. You can also drag a bone onto another in the bone list").clicked() { self.begin_reparent(); } });
        ui.horizontal(|ui| {
            if theme::icon_text_button(
                ui,
                "bone",
                "Draw child bone",
                false,
                "Bone tool: drag from this bone's tip to add a child (keep dragging for a chain)",
            )
            .clicked()
            {
                self.set_tool(Tool::Bone);
            }
        });
    }
    pub(super) fn bone_physics(&mut self, ui: &mut egui::Ui, b: u32) {
        let Some(bone) = self.doc.as_ref().and_then(|d| d.bones.iter().find(|x| x.id == b)).cloned() else { return };
        if !chrome::sec(ui, "phys", if bone.phys.on { "Physics  ·  on" } else { "Physics  ·  off" }, bone.phys.on) {
            return;
        }
        let mut ph = bone.phys.clone();
        let (mut changed, mut done) = (false, false);
        ui.horizontal(|ui| {
            let r = crate::forge_ui::toggle_resp(
                ui,
                &mut ph.on,
                "Simulate",
                "Jiggle, gravity and wind on this bone (previewed while playing / in Animate, baked into exports)",
            );
            changed |= r.changed();
            done |= r.changed();
            let r = crate::forge_ui::toggle_resp(
                ui,
                &mut ph.pin,
                "Keep animated pose",
                "This bone stays exactly on its animated pose (it can still anchor a simulated chain below it)",
            );
            changed |= r.changed();
            done |= r.changed();
        });
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Presets (this bone and its children):");
        ui.horizontal_wrapped(|ui| {
            for (name, tip) in phys::PRESETS {
                if crate::theme::btn_any(ui, *name).on_hover_text(format!("{tip} - applies to this bone and all its children")).clicked() {
                    self.apply_phys_preset(b, name);
                }
            }
            if crate::theme::btn(ui, "Clear").on_hover_text("Switch physics off for this bone and its children").clicked() {
                self.apply_phys_preset(b, "");
            }
        });
        if ph.on {
            egui::CollapsingHeader::new("Advanced").id_salt(("phys_adv", b)).show(ui, |ui| {
                macro_rules! sl {
                    ($v:expr, $r:expr, $t:expr, $tip:expr) => {{
                        let r = ui.add(crate::theme::slider(&mut $v, $r).text($t)).on_hover_text($tip);
                        changed |= r.changed();
                        done |= r.drag_stopped() || r.lost_focus();
                    }};
                }
                sl!(ph.stiffness, 1.0..=400.0, "stiffness", "Spring strength pulling the bone back to its animated pose");
                sl!(ph.damping, 0.0..=40.0, "damping", "Friction: higher settles faster");
                sl!(ph.mass, 0.1..=10.0, "mass", "Heavier bones react slower to springs and wind");
                sl!(ph.gravity, 0.0..=300.0, "gravity", "Pull strength; 0 = off");
                sl!(ph.gravity_dir, -180.0..=180.0, "gravity dir °", "-90 = down");
                sl!(
                    ph.wind_mul,
                    0.0..=3.0,
                    "global wind x",
                    "How strongly the global wind (toolbar > Wind) pushes this bone: 1 = fully, 0 = not at all"
                );
                sl!(ph.wind, 0.0..=300.0, "own wind", "This bone's own wind force, added on top of the global wind; 0 = off");
                sl!(ph.wind_dir, -180.0..=180.0, "wind dir °", "0 = to the right");
                sl!(ph.wind_speed, 0.05..=4.0, "wind speed", "Gusts per second (snapped to whole cycles per loop in looping clips)");
                sl!(ph.turbulence, 0.0..=1.0, "turbulence", "Irregularity of the gusts");
                sl!(
                    ph.chain,
                    0.0..=1.0,
                    "follow-through",
                    "0 = reacts to the parent's animated motion only, 1 = follows the parent's simulated motion (whip-like)"
                );
                let r = crate::forge_ui::toggle_resp(ui, &mut ph.limit, "rotation limits", "");
                changed |= r.changed();
                done |= r.changed();
                if ph.limit {
                    sl!(ph.lim_min, -180.0..=0.0, "min °", "Most the bone may swing backwards from its pose");
                    sl!(ph.lim_max, 0.0..=180.0, "max °", "Most the bone may swing forwards");
                }
            });
        }
        if changed {
            if let Some(x) = self.doc.as_mut().and_then(|d| d.bones.iter_mut().find(|x| x.id == b)) {
                x.phys = ph;
            }
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
        }
        if done {
            self.commit();
        }
    }
    pub(super) fn apply_phys_preset(&mut self, b: u32, name: &str) {
        let Some(doc) = self.doc.as_mut() else { return };
        let mut list = vec![(b, 0usize)];
        list.extend(doc.bone_descendants(b));
        for (id, depth) in &list {
            if let Some(x) = doc.bones.iter_mut().find(|x| x.id == *id) {
                x.phys = if name.is_empty() { Default::default() } else { phys::preset(name, *depth) };
            }
        }
        self.status = if name.is_empty() {
            "physics cleared".into()
        } else {
            crate::pl(format!("'{name}' applied to {} bone(s) - play the animation (Space) to see it", list.len()))
        };
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
}
