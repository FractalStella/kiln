// Editing text layers in the Rig 2D tab; the text itself is gfx/rig2d/text.rs.
use super::*;
pub(super) use crate::gfx::rig2d::text::*;

impl Rig2d {
    pub(super) fn rebuild_text(&mut self, id: Id) {
        let (g, sharp) = (self.gpu.clone(), self.sharp);
        let Some(doc) = self.doc.as_mut() else { return };
        if doc.apply_text(&g, id, sharp, true) {
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
        }
    }
    pub(super) fn add_text(&mut self, at: V2, td: TextDef) {
        let g = self.gpu.clone();
        let (w, h, px, c) = render(&td);
        let sel = self.sel;
        let Some(doc) = self.doc.as_ref() else { return };
        let parent = match sel {
            Sel::Node(i) if i < doc.nodes.len() => {
                if matches!(doc.nodes[i].kind, Kind::Group { .. }) {
                    Some(i)
                } else {
                    doc.nodes[i].parent
                }
            }
            _ => None,
        };
        let pw = parent.and_then(|p| self.pose.as_ref().and_then(|ps| ps.nodes.get(p)).map(|n| n.world)).unwrap_or(IDENT);
        let l = apply(&inv(&pw), at[0], at[1]);
        let name = layer_name(&td);
        let mut node =
            self.blank_layer(&name, parent, Xf { x: l[0], y: l[1], ..Default::default() }, w, h, GpuTex::rgba8(&g, w, h, &px), Some(&px));
        if let Kind::Layer(ld) = &mut node.kind {
            ld.pivot = [c[0] / w as f32, 1.0 - c[1] / h as f32];
        }
        let doc = self.doc.as_mut().unwrap();
        let id = doc.nodes.len();
        doc.nodes.push(node);
        match parent {
            Some(p) => {
                if let Kind::Group { children } = &mut doc.nodes[p].kind {
                    children.push(id)
                }
            }
            None => doc.roots.push(id),
        }
        doc.update_src(id);
        doc.ext.text_drawn.insert(id, td.clone());
        doc.ext.texts.insert(id, td);
        self.sel_only(Sel::Node(id));
        self.text_edit = Some(id);
        self.status = "Text added: type in the box, drag the white dot to aim the tail. Styles in the bar above / the inspector.".into();
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn text_tail_world(&self, id: Id) -> Option<V2> {
        let td = self.doc.as_ref()?.ext.texts.get(&id)?;
        if !td.bubble.has_tail() {
            return None;
        }
        let m = self.pose.as_ref()?.nodes.get(id)?.world;
        Some(apply(&m, td.tail[0], td.tail[1]))
    }
    fn text_editor_open(&self) -> bool {
        let Sel::Node(id) = self.sel else { return false };
        (self.text_edit == Some(id) || self.tool == Tool::Text) && self.doc.as_ref().is_some_and(|d| d.ext.texts.contains_key(&id))
    }
    pub(super) fn text_interact(&mut self, ui: &egui::Ui, resp: &egui::Response, origin: Pos2) -> bool {
        if self.tool == Tool::Text && resp.clicked() && self.text_editor_open() {
            if let Some(p) = resp.interact_pointer_pos() {
                let hit = self.pick(self.s2w(origin, p)).filter(|i| self.doc.as_ref().is_some_and(|d| d.ext.texts.contains_key(i)));
                if hit.is_none() {
                    self.text_edit = None;
                    self.text_drag = false;
                    self.sel_only(Sel::None);
                    self.status = "Text editor closed. Click again to place a new bubble.".into();
                    return true;
                }
            }
        }
        let Sel::Node(id) = self.sel else {
            self.text_edit = None;
            return false;
        };
        if !self.doc.as_ref().is_some_and(|d| d.ext.texts.contains_key(&id)) {
            self.text_edit = None;
            return false;
        }
        if resp.double_clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                if self.pick(self.s2w(origin, p)) == Some(id) {
                    self.text_edit = Some(id);
                    self.text_focus = true;
                    return true;
                }
            }
        }
        if let Some(tp) = self.text_tail_world(id) {
            if resp.drag_started()
                && ui.input(|i| i.pointer.press_origin()).is_some_and(|p| (self.w2s(origin, tp) - p).length() < 12.0)
                && !self.clean
            {
                self.text_drag = true;
            }
            if self.text_drag {
                if resp.dragged() {
                    if let (Some(p), Some(m)) =
                        (resp.interact_pointer_pos(), self.pose.as_ref().and_then(|ps| ps.nodes.get(id)).map(|n| n.world))
                    {
                        let w = self.s2w(origin, p);
                        let l = apply(&inv(&m), w[0], w[1]);
                        if let Some(td) = self.doc.as_mut().and_then(|d| d.ext.texts.get_mut(&id)) {
                            td.tail = l;
                        }
                        self.rebuild_text(id);
                    }
                }
                if resp.drag_stopped() {
                    self.text_drag = false;
                    self.commit();
                }
                return true;
            }
        }
        false
    }
    pub(super) fn text_overlay(&mut self, ui: &egui::Ui, painter: &egui::Painter, origin: Pos2) {
        let Sel::Node(id) = self.sel else { return };
        let Some(td) = self.doc.as_ref().and_then(|d| d.ext.texts.get(&id)).cloned() else { return };
        if let Some(tp) = self.text_tail_world(id) {
            let s = self.w2s(origin, tp);
            painter.circle_filled(s, 6.0, crate::theme::TEXT);
            painter.circle_stroke(s, 6.0, Stroke::new(1.5, crate::theme::BACKGROUND));
        }
        if self.text_edit != Some(id) && self.tool != Tool::Text {
            return;
        }
        let Some(m) = self.pose.as_ref().and_then(|ps| ps.nodes.get(id)).map(|n| n.world) else { return };
        let pts: Vec<Pos2> = match self.layer_world.iter().find(|(i, _)| *i == id) {
            Some((_, v)) if !v.is_empty() => v.iter().map(|q| self.w2s(origin, *q)).collect(),
            _ => vec![self.w2s(origin, [m[4], m[5]])],
        };
        let (x0, x1, y1) = pts.iter().fold((f32::MAX, f32::MIN, f32::MIN), |a, p| (a.0.min(p.x), a.1.max(p.x), a.2.max(p.y)));
        let clip = painter.clip_rect();
        let at = pos2(
            ((x0 + x1) / 2.0 - 140.0).clamp(clip.min.x + 4.0, (clip.max.x - 290.0).max(clip.min.x + 4.0)),
            (y1 + 12.0).min(clip.max.y - 110.0).max(clip.min.y + 4.0),
        );
        let mut txt = td.text.clone();
        let mut changed = false;
        let mut done = false;
        egui::Area::new(egui::Id::unique(("rig2d_textedit", id))).fixed_pos(at).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let r = ui.add(
                    crate::theme::kit::TextEdit::multiline(&mut txt)
                        .desired_width(260.0)
                        .desired_rows(2)
                        .hint_text("Type here (Enter = new line)"),
                );
                if self.text_focus {
                    r.request_focus();
                    self.text_focus = false;
                }
                changed = r.changed();
                done = r.lost_focus();
                ui.horizontal(|ui| {
                    for b in Bubble::ALL {
                        if crate::theme::kit::selectable_label(ui, td.bubble == b, b.label()).clicked() {
                            if let Some(t) = self.doc.as_mut().and_then(|d| d.ext.texts.get_mut(&id)) {
                                t.bubble = b;
                            }
                            changed = true;
                            done = true;
                        }
                    }
                });
            });
        });
        if changed {
            if let Some(d) = self.doc.as_mut() {
                if let Some(t) = d.ext.texts.get_mut(&id) {
                    t.text = txt.clone();
                    let nm = layer_name(t);
                    d.nodes[id].name = nm;
                }
            }
            self.rebuild_text(id);
        }
        if done {
            self.commit();
        }
    }
    pub(super) fn text_options_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Text");
            ui.label("click to place:");
            for p in PRESETS {
                if crate::theme::kit::selectable_label(ui, self.text_preset == p, p).clicked() {
                    self.text_preset = p.to_string();
                }
            }
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Gold,
                "then type in the box. Select an existing text and click its words to edit them.",
            );
        });
    }
    pub(super) fn text_inspector(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(t0) = self.doc.as_ref().and_then(|d| d.ext.texts.get(&id)).cloned() else { return };
        let mut t = t0.clone();
        let mut done = false;
        if !crate::theme::kit::fold(ui, "text", "Text & bubble", true) {
            return;
        }
        let r = ui.add(crate::theme::kit::TextEdit::multiline(&mut t.text).desired_rows(2).desired_width(f32::INFINITY));
        done |= r.lost_focus();
        ui.horizontal_wrapped(|ui| {
            ui.label("style");
            for p in PRESETS {
                if crate::theme::small(ui, p).on_hover_text("Apply this look (keeps your words and tail)").clicked() {
                    let keep = (t.text.clone(), t.tail);
                    t = preset(p);
                    t.text = keep.0;
                    t.tail = keep.1;
                    done = true;
                }
            }
        });
        crate::theme::kit::ComboBox::from_label("bubble").selected_text(t.bubble.label()).show_ui(ui, |ui| {
            for b in Bubble::ALL {
                if crate::theme::kit::selectable_value(ui, &mut t.bubble, b, b.label()).clicked() {
                    done = true;
                }
            }
        });
        let mut q = self.font_query.clone();
        ui.horizontal(|ui| {
            ui.label("font");
            crate::theme::kit::ComboBox::from_id_salt(("tfont", id)).selected_text(font_name(&t.font)).width(170.0).height(320.0).show_ui(
                ui,
                |ui| {
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut q).hint_text("search fonts"));
                    for (n, k) in font_list().iter().filter(|f| q.is_empty() || f.0.to_lowercase().contains(&q.to_lowercase())).take(200) {
                        if crate::theme::kit::selectable_label(ui, t.font == *k, n).clicked() {
                            t.font = k.clone();
                            done = true;
                        }
                    }
                },
            );
        });
        self.font_query = q;
        let col = |ui: &mut egui::Ui, c: &mut [u8; 3], l: &str| -> bool {
            ui.label(l);
            crate::theme::kit::color_edit_button_srgb(ui, c).changed()
        };
        macro_rules! sl {
            ($f:expr, $r:expr, $l:expr) => {{
                let r = ui.add(crate::theme::slider(&mut $f, $r).text($l));
                done |= r.drag_stopped() || r.lost_focus();
            }};
        }
        ui.horizontal(|ui| {
            done |= col(ui, &mut t.color, "letters");
            done |= col(ui, &mut t.outline_color, "letter outline");
        });
        sl!(t.size, 8.0..=300.0, "size");
        sl!(t.outline, 0.0..=16.0, "letter outline px");
        sl!(t.italic, -0.4..=0.4, "slant");
        sl!(t.wrap, 0.0..=2000.0, "wrap width (0 = none)");
        sl!(t.line, 0.7..=2.0, "line spacing");
        if t.bubble != Bubble::Plain {
            ui.horizontal(|ui| {
                done |= col(ui, &mut t.fill, "bubble");
                done |= col(ui, &mut t.border, "border");
            });
            sl!(t.border_w, 0.0..=16.0, "border px");
            sl!(t.pad, 0.0..=120.0, "padding");
            if t.bubble == Bubble::Shout {
                sl!(t.spikes, 4.0..=40.0, "spikes");
            }
            if t.bubble.has_tail() && t.bubble != Bubble::Thought {
                sl!(t.tail_w, 0.05..=0.9, "tail width");
            }
        }
        if t != t0 {
            let rename = t.text != t0.text || t.bubble != t0.bubble;
            if let Some(d) = self.doc.as_mut() {
                let first = t0.text.lines().next().unwrap_or("");
                let auto = [layer_name(&t0), format!("Text: {first}"), format!("{}: {first}", t0.bubble.label())];
                if rename && d.nodes.get(id).is_some_and(|n| auto.contains(&n.name)) {
                    d.nodes[id].name = layer_name(&t);
                }
                if let Some(x) = d.ext.texts.get_mut(&id) {
                    *x = t;
                }
            }
            self.rebuild_text(id);
        }
        if done {
            self.commit();
        }
    }
}
