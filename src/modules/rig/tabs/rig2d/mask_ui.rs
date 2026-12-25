// The masks of a layer in the inspector, and the reveal wipe made of one.
use super::masks::{self, Follow, MaskDef, MaskMode, Shape};
use super::tools::MaskKind;
use super::*;

impl Rig2d {
    pub(super) fn mask_section(&mut self, ui: &mut egui::Ui, id: Id, is_layer: bool) {
        let (n, clip) = {
            let d = self.doc.as_ref().unwrap();
            (d.ext.masks_of(id).count(), d.layer(id).and_then(|l| l.clip))
        };
        let title = if n + clip.is_some() as usize == 0 {
            "Masks & clipping".to_string()
        } else {
            format!("Masks & clipping  ·  {}", n + clip.is_some() as usize)
        };
        if !crate::theme::kit::fold(ui, "masks", &title, n > 0 || clip.is_some()) {
            return;
        }
        crate::theme::kit::menu_button(ui, "+ Add mask", |ui| {
            if crate::ui::menu::item(ui, "mask", "Draw a mask  K")
                .on_hover_text("Mask tool: polygon, freehand, ellipse or brush shapes that show / hide parts of it")
                .clicked()
            {
                self.tool = Tool::Mask;
                ui.close();
            }
            if crate::ui::menu::item(ui, "hole", "Hide beyond an opening")
                .on_hover_text("Draw the region where it must disappear (e.g. behind a front lip layer) so it seems to slide in / out")
                .clicked()
            {
                self.tool = Tool::Mask;
                self.ext_ui.mask_op = MaskMode::Subtract;
                self.ext_ui.mask_kind = MaskKind::Polygon;
                self.ext_ui.tpl_name = Some("Opening (hidden beyond)".into());
                self.status = "Hide beyond an opening: click the outline of the region where it must be hidden".into();
                ui.close();
            }
            if crate::ui::menu::item(ui, "camview", "Reveal wipe")
                .on_hover_text(
                    "A soft-edged wipe that uncovers it over 1 s, driven by a 'Wipe control' group (edit its keys in the timeline)",
                )
                .clicked()
            {
                self.make_wipe(id);
                ui.close();
            }
        });
        if is_layer {
            let d = self.doc.as_ref().unwrap();
            let others: Vec<(Id, String)> = d
                .nodes
                .iter()
                .enumerate()
                .filter(|(i, n)| *i != id && matches!(n.kind, Kind::Layer(_)) && d.is_live(*i))
                .map(|(i, n)| (i, n.name.clone()))
                .collect();
            let cur = d.layer(id).and_then(|l| l.clip);
            let mut pick = cur;
            ui.horizontal(|ui| {
                ui.label("Clip to")
                    .on_hover_text("Only draw where this other layer has pixels (like a clipping layer in Photoshop / Clip Studio)");
                crate::theme::kit::ComboBox::from_id_salt("clip_to")
                    .selected_text(
                        cur.and_then(|c| others.iter().find(|o| o.0 == c).map(|o| o.1.clone())).unwrap_or_else(|| "nothing".into()),
                    )
                    .show_ui(ui, |ui| {
                        crate::theme::kit::selectable_value(ui, &mut pick, None, "nothing");
                        for (i, n) in &others {
                            crate::theme::kit::selectable_value(ui, &mut pick, Some(*i), n);
                        }
                    });
            });
            if pick != cur {
                if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) {
                    l.clip = pick;
                }
                self.dirty = true;
                self.commit();
            }
        }
        let list: Vec<MaskDef> = self.doc.as_ref().unwrap().ext.masks_of(id).cloned().collect();
        if list.is_empty() {
            crate::theme::empty_note(
                ui,
                "empty",
                "No masks",
                "Masks are vector shapes that never change the pixels; a group's masks cut everything inside it.",
            );
        }
        let nodes: Vec<(Id, String)> = {
            let d = self.doc.as_ref().unwrap();
            d.nodes.iter().enumerate().filter(|(i, _)| d.is_live(*i)).map(|(i, n)| (i, n.name.clone())).collect()
        };
        let bones: Vec<(u32, String)> = self.doc.as_ref().unwrap().bones.iter().map(|b| (b.id, b.name.clone())).collect();
        let (mut del, mut changed, mut commit) = (None, false, false);
        let mut new_follow: Option<(u32, Follow)> = None;
        for mut m in list {
            let before = m.clone();
            let sel = self.ext_ui.sel_mask == Some(m.id);
            crate::theme::group_frame().fill(if sel { crate::theme::DOCK } else { Color32::TRANSPARENT }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if crate::forge_ui::toggle(ui, &mut m.enabled, "", "") {
                        commit = true;
                    }
                    if crate::theme::kit::selectable_label(ui, sel, &m.name).clicked() {
                        self.ext_ui.sel_mask = Some(m.id);
                    }
                    if crate::theme::icon_btn(ui, "close", "").on_hover_text("Delete this mask").clicked() {
                        del = Some(m.id);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    crate::theme::kit::ComboBox::from_id_salt(("mm", m.id)).selected_text(m.mode.label()).show_ui(ui, |ui| {
                        for k in MaskMode::ALL {
                            if crate::theme::kit::selectable_value(ui, &mut m.mode, k, k.label()).changed() {
                                commit = true;
                            }
                        }
                    });
                    if crate::forge_ui::toggle(ui, &mut m.invert, "Invert", "") {
                        commit = true;
                    }
                    let r = ui.add(crate::theme::drag_value(&mut m.feather).range(0.0..=400.0).prefix("feather "));
                    if r.drag_stopped() || r.lost_focus() {
                        commit = true;
                    }
                    if let Shape::Brush { radius, .. } = &mut m.shape {
                        let r = ui.add(crate::theme::drag_value(radius).range(1.0..=500.0).prefix("radius "));
                        if r.drag_stopped() || r.lost_focus() {
                            commit = true;
                        }
                    }
                });
                let cur = match m.follow {
                    Follow::None => "scene (fixed)".to_string(),
                    Follow::Node(n) => format!("node: {}", nodes.iter().find(|x| x.0 == n).map_or("?", |x| x.1.as_str())),
                    Follow::Bone(b) => format!("bone: {}", bones.iter().find(|x| x.0 == b).map_or("?", |x| x.1.as_str())),
                };
                ui.horizontal(|ui| {
                    ui.label("Moves with");
                    crate::theme::kit::ComboBox::from_id_salt(("mf", m.id)).selected_text(cur).show_ui(ui, |ui| {
                        if crate::theme::kit::selectable_label(ui, m.follow == Follow::None, "scene (fixed)").clicked() {
                            new_follow = Some((m.id, Follow::None));
                        }
                        if crate::theme::kit::selectable_label(ui, m.follow == Follow::Node(id), "this layer / group").clicked() {
                            new_follow = Some((m.id, Follow::Node(id)));
                        }
                        for (n, nm) in &nodes {
                            if *n != id
                                && crate::theme::kit::selectable_label(ui, m.follow == Follow::Node(*n), format!("node: {nm}")).clicked()
                            {
                                new_follow = Some((m.id, Follow::Node(*n)));
                            }
                        }
                        for (b, bn) in &bones {
                            if crate::theme::kit::selectable_label(ui, m.follow == Follow::Bone(*b), format!("bone: {bn}")).clicked() {
                                new_follow = Some((m.id, Follow::Bone(*b)));
                            }
                        }
                    });
                });
            });
            if m != before {
                changed = true;
                if let Some(d) = self.doc.as_mut() {
                    if let Some(x) = d.ext.masks.iter_mut().find(|x| x.id == m.id) {
                        *x = m;
                    }
                }
            }
        }
        if let Some((mid, f)) = new_follow {
            let w = self.follow_world(f);
            let pose = self.pose.take();
            if let (Some(d), Some(pose)) = (self.doc.as_mut(), &pose) {
                if let Some(x) = d.ext.masks.iter_mut().find(|x| x.id == mid) {
                    let mat = x.matrix(pose);
                    remap_points(&mut x.shape, &mat);
                    x.follow = f;
                    x.follow_ref = w;
                }
            }
            self.pose = pose;
            changed = true;
            commit = true;
        }
        if let Some(mid) = del {
            if let Some(d) = self.doc.as_mut() {
                d.ext.masks.retain(|m| m.id != mid);
            }
            if self.ext_ui.sel_mask == Some(mid) {
                self.ext_ui.sel_mask = None;
            }
            changed = true;
            commit = true;
        }
        if changed {
            self.dirty = true;
        }
        if commit {
            self.commit();
        }
    }
    pub(super) fn make_wipe(&mut self, id: Id) {
        let verts = self.subtree_verts(id);
        if verts.is_empty() {
            self.status = "Nothing to wipe: select a visible layer or group".into();
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for v in &verts {
            x0 = x0.min(v[0]);
            x1 = x1.max(v[0]);
            y0 = y0.min(v[1]);
            y1 = y1.max(v[1]);
        }
        let wd = (x1 - x0).max(10.0);
        let feather = (wd * 0.04).max(4.0);
        let pad = feather * 2.0 + 20.0;
        let aid = self.ensure_anim();
        let len = self.anim.and_then(|a| self.doc.as_ref()?.anims.iter().find(|x| x.id == a)).map_or(1.0, |a| a.length).min(1.0);
        let Some(doc) = self.doc.as_mut() else { return };
        let name = format!("Wipe control {}", doc.ext.masks.len() + 1);
        let cid = doc.add(Node::group(name), None, Spot::Top);
        let mid = doc.ext.next_mask_id();
        let mut m = MaskDef::new(
            mid,
            id,
            "Reveal wipe",
            Shape::Polygon(vec![
                [x0 - wd * 2.0 - pad, y0 - pad],
                [x0 - feather, y0 - pad],
                [x0 - feather, y1 + pad],
                [x0 - wd * 2.0 - pad, y1 + pad],
            ]),
        );
        m.feather = feather;
        m.follow = Follow::Node(cid);
        m.follow_ref = IDENT;
        doc.ext.masks.push(m);
        if let Some(a) = aid.and_then(|a| doc.anims.iter_mut().find(|x| x.id == a)) {
            let tr = a.nodes.entry(cid).or_default();
            set_key(&mut tr.x, 0.0, 0.0);
            set_key(&mut tr.x, len, wd + feather * 2.0 + 4.0);
        }
        self.ext_ui.sel_mask = Some(mid);
        bump_rev();
        self.refresh_pose();
        self.dirty = true;
        self.commit();
        self.status = "Reveal wipe added: select the 'Wipe control' group and edit its X keys in Animate mode to retime it".into();
    }
}
fn remap_points(shape: &mut Shape, m: &Aff) {
    let f = |p: &mut V2| {
        *p = apply(m, p[0], p[1]);
    };
    match shape {
        Shape::Polygon(p) => p.iter_mut().for_each(f),
        Shape::Ellipse { c, rx, ry, rot } => {
            let (s, co) = rot.to_radians().sin_cos();
            let (a, b) = (apply(m, c[0] + *rx * co, c[1] + *rx * s), apply(m, c[0] - *ry * s, c[1] + *ry * co));
            *c = apply(m, c[0], c[1]);
            *rx = (a[0] - c[0]).hypot(a[1] - c[1]);
            *ry = (b[0] - c[0]).hypot(b[1] - c[1]);
            *rot = (a[1] - c[1]).atan2(a[0] - c[0]).to_degrees();
        }
        Shape::Brush { strokes, .. } => strokes.iter_mut().flatten().for_each(f),
    }
}
