use super::*;
use egui::{RichText, Stroke};

const KEY_CAP_PAD: f32 = crate::theme::SPACE_L;
const SHORTCUT_GAP: f32 = crate::theme::SPACE_XS;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SelKind {
    None,
    Layer,
    Group,
    Switch,
    Camera,
    Text,
    Effect,
    Liquid,
    Fill,
    Bone,
    Multi,
}
impl SelKind {
    fn label(self) -> &'static str {
        match self {
            SelKind::None => "",
            SelKind::Layer => "Layer",
            SelKind::Group => "Group",
            SelKind::Switch => "Swap set",
            SelKind::Camera => "Camera",
            SelKind::Text => "Text",
            SelKind::Effect => "Effect layer",
            SelKind::Liquid => "Liquid",
            SelKind::Fill => "Fill",
            SelKind::Bone => "Bone",
            SelKind::Multi => "Selection",
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            SelKind::Group => "group",
            SelKind::Switch => "group",
            SelKind::Camera => "camera",
            SelKind::Text => "text",
            SelKind::Effect => "fxlayer",
            SelKind::Liquid => "liquid",
            SelKind::Fill => "assets",
            SelKind::Bone => "bone",
            SelKind::Multi => "layers",
            _ => "box",
        }
    }
}

pub fn chip(ui: &mut egui::Ui, text: &str) {
    let g = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(crate::theme::text::SMALL), theme::ACCENT);
    let (r, _) = ui.allocate_exact_size(g.size() + vec2(10.0, 6.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 3.0, crate::theme::a(crate::theme::ACCENT, 40));
    ui.painter().galley(r.min + vec2(5.0, 3.0), g, theme::ACCENT);
}

impl Rig2d {
    pub(super) fn sel_kind(&self) -> SelKind {
        if self.sel_count() > 1 {
            return SelKind::Multi;
        }
        let Some(d) = &self.doc else { return SelKind::None };
        match self.sel {
            Sel::None => SelKind::None,
            Sel::Bone(_) => SelKind::Bone,
            Sel::Node(i) if i >= d.nodes.len() => SelKind::None,
            Sel::Node(i) => {
                if d.ext.scene.cameras.contains_key(&i) {
                    SelKind::Camera
                } else if d.is_switch(i) {
                    SelKind::Switch
                } else if matches!(d.nodes[i].kind, Kind::Group { .. }) {
                    SelKind::Group
                } else if d.fx.is_effect(i) {
                    SelKind::Effect
                } else if d.ext.texts.contains_key(&i) {
                    SelKind::Text
                } else if d.ext.liquids.contains_key(&i) {
                    SelKind::Liquid
                } else if d.ext.fills.contains_key(&i) {
                    SelKind::Fill
                } else {
                    SelKind::Layer
                }
            }
        }
    }
    pub(super) fn chan_field(&mut self, ui: &mut egui::Ui, t: Target, c: Chan, speed: f32) {
        let mut v = self.cur_val(t, c);
        crate::theme::kit::prop_row(ui, chrome::chan_name(c), chrome::chan_help(c), |ui| {
            let r = ui.add(crate::theme::drag_value(&mut v).speed(speed).max_decimals(2));
            if r.changed() {
                self.set_chan(t, c, v);
            }
            if r.drag_stopped() || r.lost_focus() {
                self.commit();
            }
            if self.mode == Mode::Animate
                && theme::tool_button(ui, "key", false, "Key this value", "", "Record a key for this value at the playhead").clicked()
            {
                self.set_chan(t, c, v);
                self.commit();
            }
        });
    }

    pub(super) fn inspector(&mut self, ui: &mut egui::Ui) {
        let kind = self.sel_kind();
        match kind {
            SelKind::Multi => self.multi_inspector(ui),
            SelKind::None => self.empty_inspector(ui),
            SelKind::Bone => {
                if let Sel::Bone(b) = self.sel {
                    self.bone_inspector(ui, b)
                }
            }
            _ => {
                if let Sel::Node(id) = self.sel {
                    self.node_inspector(ui, id, kind)
                }
            }
        }
    }
    fn empty_inspector(&mut self, ui: &mut egui::Ui) {
        let Some(d) = &self.doc else {
            ui.add_space(6.0);
            ui.vertical_centered(|ui| crate::forge_ui::empty(ui, "open", "Nothing open", "A layer's settings show here."));
            return;
        };
        let (mut layers, mut groups) = (0, 0);
        for i in 0..d.nodes.len() {
            if !d.is_live(i) {
                continue;
            }
            match d.nodes[i].kind {
                Kind::Layer(_) => layers += 1,
                Kind::Group { .. } => groups += 1,
            }
        }
        let (w, h, nb, na) = (d.width, d.height, d.bones.len(), d.anims.len());
        crate::theme::kit::group(ui, |ui| {
            ui.horizontal(|ui| {
                chrome::inline_glyph(ui, "layers", theme::ACCENT);
                chip(ui, "Document");
                ui.add(egui::Label::new(RichText::new(format!("{w} × {h} px")).strong().color(theme::TEXT)).truncate());
            });
            ui.add(
                egui::Label::new(
                    RichText::new(
                        [(layers, "layer"), (groups, "group"), (nb, "bone"), (na, "clip")]
                            .map(|(n, w)| format!("{n} {w}{}", if n == 1 { "" } else { "s" }))
                            .join(" · "),
                    )
                    .color(theme::TEXT_SECONDARY),
                )
                .wrap(),
            );
        });
        crate::forge_ui::empty(ui, "select", "Nothing selected", "Click a layer or bone on the canvas or in the lists.");
        theme::section(ui, "Shortcuts");
        ui.add_space(4.0);
        {
            let tools: &[(&str, &str)] = if self.qa.simple {
                &[("Q B M O", "select, bone, mesh, pivot")]
            } else {
                &[("Q B M W O", "select, bone, mesh, weights, pivot"), ("L K J T", "liquid, mask, hole, text")]
            };
            let mut shortcut_rows = Vec::new();
            for (k, t) in tools.iter().copied().chain([
                ("1-9", "pick a swap-set option"),
                ("Tab", "Setup / Animate"),
                ("Space", "play / stop"),
                ("I / Shift+I", "key the selection / key all"),
                ("R", "set a bone's parent (click it)"),
                ("Drag bone", "rotate (Alt = move)"),
                ("Ctrl+G / D", "group / duplicate"),
                ("Del", "delete"),
                ("H", "hide helpers"),
                ("F", "fit to window"),
                ("Alt+drag origin", "move the pivot"),
                ("F1", "all shortcuts"),
            ]) {
                shortcut_rows.push((k, t));
            }
            let font = egui::FontId::monospace(crate::theme::text::BODY);
            let widest = shortcut_rows
                .iter()
                .map(|(k, _)| ui.painter().layout_no_wrap(k.to_string(), font.clone(), theme::TEXT).size().x)
                .fold(0.0, f32::max);
            let keys = widest + KEY_CAP_PAD;
            for (k, t) in shortcut_rows {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(keys, 0.0), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        ui.set_min_width(keys);
                        crate::theme::kit::shown_value(ui, k, true)
                    });
                    ui.add(egui::Label::new(RichText::new(t).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)).wrap());
                });
                ui.add_space(SHORTCUT_GAP);
            }
        }
    }

    fn header_card(&mut self, ui: &mut egui::Ui, id: Id, kind: SelKind) {
        let Some(d) = &self.doc else { return };
        let name = d.nodes[id].name.clone();
        let own_lock = d.ext.locked.contains(&id);
        let layer_blend = d.layer(id).map(|l| l.blend);
        let gp0 = d.ext.groups.get(&id).copied().unwrap_or_default();
        let visible = self.own_visible(id);
        let keyed = self.has_vis_keys(id);
        crate::theme::kit::group(ui, |ui| {
            ui.horizontal(|ui| {
                chrome::inline_glyph(ui, kind.glyph(), theme::ACCENT);
                chip(ui, kind.label());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::lock_toggle(ui, own_lock).clicked() {
                        self.set_locks(&[id], &[], !own_lock);
                    }
                    let r = theme::eye_toggle(ui, visible);
                    if keyed && self.mode == Mode::Animate {
                        ui.painter().rect_filled(
                            Rect::from_center_size(r.rect.right_bottom() - vec2(3.0, 3.0), vec2(5.0, 5.0)),
                            0.0,
                            theme::ACCENT,
                        );
                    }
                    if r.on_hover_text(if self.mode == Mode::Animate {
                        "Show / hide: records a step key at the playhead"
                    } else {
                        "Show / hide (also in exports)"
                    })
                    .clicked()
                    {
                        self.set_visible(id, !visible);
                    }
                    let mut nm = name.clone();
                    let r = ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut nm)
                            .id(egui::Id::unique("rig_name"))
                            .desired_width(ui.available_width())
                            .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold())),
                    );
                    if r.changed() {
                        if let Some(d) = self.doc.as_mut() {
                            d.nodes[id].name = nm;
                        }
                    }
                    if r.lost_focus() {
                        self.commit();
                    }
                });
            });
            self.swap_option_row(ui, id);
            if kind == SelKind::Camera {
                return;
            }
            self.opacity_slider(ui, &[id]);
            if let Some(b0) = layer_blend.filter(|_| kind != SelKind::Effect && !self.qa.simple) {
                let mut b = b0;
                crate::theme::kit::prop_row(
                    ui,
                    "Blend",
                    "How the layer mixes with what is below it. Shows in the preview, sprite sheets, GIF and video; .glb uses Normal.",
                    |ui| {
                        crate::theme::kit::ComboBox::from_id_salt(("blend", id)).selected_text(b.label()).show_ui(ui, |ui| {
                            for x in Blend::ALL {
                                crate::theme::kit::selectable_value(ui, &mut b, x, x.label());
                            }
                        });
                    },
                );
                if b != b0 {
                    if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) {
                        l.blend = b;
                    }
                    bump_rev();
                    self.dirty = true;
                    self.commit();
                }
            }
            if matches!(kind, SelKind::Group | SelKind::Switch) && !self.qa.simple {
                let mut gp = gp0;
                let mut b = gp.blend();
                crate::theme::kit::prop_row(ui, "Blend", "", |ui| {
                    crate::theme::enabled_group(ui, gp.isolated, "Turn Isolate on to give the group a blend mode", |ui| {
                        crate::theme::kit::ComboBox::from_id_salt(("gblend", id)).selected_text(b.label()).show_ui(ui, |ui| {
                            for x in Blend::ALL {
                                crate::theme::kit::selectable_value(ui, &mut b, x, x.label());
                            }
                        });
                    });
                    crate::forge_ui::toggle(
                        ui,
                        &mut gp.isolated,
                        "Isolate",
                        "On: the children are combined first, then the group's opacity and blend mode apply to the result (Photoshop / Clip Studio folders). Off: children draw straight onto what is below (pass through).",
                    );
                });
                gp.blend = b.index();
                if gp != gp0 {
                    if let Some(d) = self.doc.as_mut() {
                        if gp == GroupProps::default() {
                            d.ext.groups.remove(&id);
                        } else {
                            d.ext.groups.insert(id, gp);
                        }
                    }
                    bump_rev();
                    self.dirty = true;
                    self.commit();
                }
            }
        });
    }

    fn node_inspector(&mut self, ui: &mut egui::Ui, id: Id, kind: SelKind) {
        if self.doc.as_ref().is_none_or(|d| id >= d.nodes.len()) {
            return;
        }
        self.header_card(ui, id, kind);
        match kind {
            SelKind::Text => self.text_inspector(ui, id),
            SelKind::Camera => self.camera_inspector(ui, id),
            SelKind::Liquid => self.liquid_card(ui, id),
            SelKind::Fill => self.fill_card(ui, id),
            SelKind::Switch => self.swap_set_card(ui, id),
            SelKind::Effect => {
                if crate::theme::kit::fold(ui, "fxstack", "Effect stack", true) {
                    fx_layers::effect_inspector(self, ui, id);
                }
            }
            _ => {}
        }
        let is_layer = self.doc.as_ref().is_some_and(|d| d.layer(id).is_some());
        self.transform_section(ui, id, is_layer && kind != SelKind::Effect);
        if kind != SelKind::Effect {
            self.rig_section(ui, id);
        }
        if is_layer && !matches!(kind, SelKind::Effect | SelKind::Text) {
            self.mesh_section(ui, id);
        }
        if self.qa.simple {
            return;
        }
        if is_layer && kind != SelKind::Effect {
            self.effects_section(ui, id);
        }
        if kind != SelKind::Camera {
            self.mask_section(ui, id, is_layer);
        }
        if kind == SelKind::Text {
            crate::theme::kit::Fold::new(RichText::new("Advanced: mesh").color(theme::TEXT_SECONDARY))
                .id_salt(("text_mesh", id))
                .show(ui, |ui| self.mesh_section(ui, id));
        }
        if !matches!(kind, SelKind::Effect | SelKind::Camera) && self.has_bend(id) && crate::theme::kit::fold(ui, "hole", "Hole", true) {
            self.bend_inspector(ui, id);
        }
    }
    fn has_bend(&self, id: Id) -> bool {
        let Some(d) = &self.doc else { return false };
        d.ext.bends.iter().any(|b| {
            Some(b.id) == self.ext_ui.x2.sel_bend
                || bend::in_subtree(d, id, b.target)
                || b.portal.as_ref().and_then(|p| p.body).is_some_and(|x| bend::in_subtree(d, id, x))
        })
    }
    fn transform_section(&mut self, ui: &mut egui::Ui, id: Id, pivot: bool) {
        if !crate::theme::kit::fold(ui, "xf", "Transform", false) {
            return;
        }
        let t = Target::Node(id);
        for c in [Chan::X, Chan::Y, Chan::Rot, Chan::Sx, Chan::Sy] {
            self.chan_field(ui, t, c, if matches!(c, Chan::Sx | Chan::Sy) { 0.02 } else { 1.0 });
        }
        if self.doc.as_ref().is_some_and(|d| d.ext.scene.cameras.contains_key(&id)) {
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Scale is 1 / zoom for a camera.");
        }
        ui.horizontal(|ui| {
            if pivot {
                ui.add_sized([78.0, 18.0], egui::Label::new(RichText::new("Pivot").small())).on_hover_text(
                    "The point it rotates and scales around. Or Alt+drag the origin cross on the canvas, or the Pivot tool (O).",
                );
                self.pivot_grid(ui, id);
            }
            if theme::tool_button(
                ui,
                "key",
                false,
                "Key all",
                "I",
                "Record position, rotation and scale at the playhead (switches to Animate)",
            )
            .clicked()
            {
                self.key_selected();
            }
        });
    }
    fn effects_section(&mut self, ui: &mut egui::Ui, id: Id) {
        let n_fx0 = self.doc.as_ref().and_then(|d| d.layer(id)).map_or(0, |l| l.fx.len());
        let has_stack = self.doc.as_ref().is_some_and(|d| d.fx.layer_stacks.contains_key(&id));
        let n = n_fx0 + has_stack as usize;
        if !crate::theme::kit::fold(ui, "lfx", &if n > 0 { format!("Effects  ·  {n}") } else { "Effects".to_string() }, n > 0) {
            return;
        }
        let mut shader_added = false;
        crate::theme::kit::menu_button(ui, "+ Add effect", |ui| {
            for g in FX_GROUPS {
                ui.label(RichText::new(g).small().weak());
                for d in FX.iter().filter(|d| d.group == g) {
                    if crate::theme::btn_any(ui, d.label).on_hover_text(d.desc).clicked() {
                        let fid = self.doc.as_mut().map(|x| x.new_id()).unwrap_or(0);
                        if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) {
                            l.fx.push(Fx::new(fid, d.id));
                        }
                        bump_rev();
                        self.dirty = true;
                        self.commit();
                        ui.close();
                    }
                }
            }
            ui.separator();
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Shader effects (sweat, glow, rays...)");
            let mut tmp = self
                .doc
                .as_ref()
                .and_then(|d| d.fx.layer_stacks.get(&id).cloned())
                .unwrap_or_else(|| crate::screenfx::FxStack::new("Layer effects"));
            if crate::screenfx::ui::add_menu(ui, &mut tmp).is_some() {
                if let Some(d) = self.doc.as_mut() {
                    d.fx.layer_stacks.insert(id, tmp);
                }
                shader_added = true;
            }
        });
        if shader_added {
            bump_rev();
            self.dirty = true;
            self.commit();
        }
        if n_fx0 > 0 && !self.show_anim() {
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Effects play while the animation plays (Space) or in Animate mode.");
        }
        let mut remove: Option<usize> = None;
        let mut changed = false;
        let mut committed = false;
        for i in 0..n_fx0 {
            let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) else { break };
            let fx = &mut l.fx[i];
            let Some(def) = fx_def(&fx.ty) else { continue };
            crate::theme::group_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    let on = crate::forge_ui::toggle_resp(ui, &mut fx.on, "", "");
                    changed |= on.changed();
                    committed |= on.changed();
                    ui.label(RichText::new(def.label).strong().color(theme::ACCENT)).on_hover_text(def.desc);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::tool_button(ui, "delete", false, "Remove effect", "", "").clicked() {
                            remove = Some(i);
                        }
                    });
                });
                for p in def.params {
                    let mut v = fx.param(p.key);
                    if !p.choice.is_empty() {
                        let mut ix = v as usize;
                        crate::theme::kit::ComboBox::from_id_salt((id, i, p.key))
                            .selected_text(p.choice[ix.min(p.choice.len() - 1)])
                            .show_ui(ui, |ui| {
                                for (k, c) in p.choice.iter().enumerate() {
                                    if crate::theme::kit::selectable_value(ui, &mut ix, k, *c).changed() {
                                        committed = true;
                                    }
                                }
                            });
                        if ix as f32 != v {
                            fx.p.insert(p.key.into(), ix as f32);
                            changed = true;
                        }
                    } else {
                        let r = ui.add(crate::theme::slider(&mut v, p.min..=p.max).text(p.label));
                        if r.changed() {
                            fx.p.insert(p.key.into(), v);
                            changed = true;
                        }
                        if r.drag_stopped() || r.lost_focus() {
                            committed = true;
                        }
                    }
                }
                if fx.ty == "tint" {
                    let mut c = Color32::from_rgb((fx.color[0] * 255.0) as u8, (fx.color[1] * 255.0) as u8, (fx.color[2] * 255.0) as u8);
                    if crate::theme::kit::color_edit_button_srgba(ui, &mut c).changed() {
                        fx.color = [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0];
                        changed = true;
                        committed = true;
                    }
                }
                let r1 = ui.add(crate::theme::slider(&mut fx.amount, 0.0..=3.0).text("amount"));
                crate::theme::kit::Fold::new("Timing").id_salt(("fxtime", id, i)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let r2 =
                            ui.add(crate::theme::drag_value(&mut fx.start).speed(0.05).range(0.0..=600.0).prefix("from ").suffix(" s"));
                        let r3 = ui.add(crate::theme::drag_value(&mut fx.end).speed(0.05).range(0.0..=600.0).prefix("to ").suffix(" s"));
                        changed |= r2.changed() || r3.changed();
                        committed |= r2.lost_focus() || r3.lost_focus() || r2.drag_stopped() || r3.drag_stopped();
                    });
                });
                changed |= r1.changed();
                committed |= r1.drag_stopped() || r1.lost_focus();
            });
        }
        if let Some(i) = remove {
            if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) {
                l.fx.remove(i);
            }
            changed = true;
            committed = true;
        }
        if changed {
            bump_rev();
            self.dirty = true;
        }
        if committed {
            self.commit();
        }
        fx_layers::layer_shader_section(self, ui, id);
    }

    fn bone_inspector(&mut self, ui: &mut egui::Ui, b: u32) {
        let Some(bone) = self.doc.as_ref().and_then(|d| d.bones.iter().find(|x| x.id == b)).cloned() else { return };
        let locked = self.bone_locked(b);
        crate::theme::kit::group(ui, |ui| {
            ui.horizontal(|ui| {
                chrome::inline_glyph(ui, "bone", theme::ACCENT);
                chip(ui, "Bone");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::lock_toggle(ui, locked).clicked() {
                        self.set_locks(&[], &[b], !locked);
                    }
                    let mut nm = bone.name.clone();
                    let r = ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut nm)
                            .id(egui::Id::unique("rig_name"))
                            .desired_width(ui.available_width())
                            .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold())),
                    );
                    if r.changed() {
                        if let Some(x) = self.doc.as_mut().and_then(|d| d.bones.iter_mut().find(|x| x.id == b)) {
                            x.name = nm;
                        }
                    }
                    if r.lost_focus() {
                        self.commit();
                    }
                });
            });
            if let Some((o, _)) = self.mirror_of(b) {
                ui.label(RichText::new(format!("Mirror-linked with {}", self.bone_name(o))).small().color(theme::TEXT_MUTED));
            }
        });
        if crate::theme::kit::fold(ui, "bxf", "Transform", false) {
            let t = Target::Bone(b);
            for c in [Chan::X, Chan::Y, Chan::Rot, Chan::Sx, Chan::Sy] {
                self.chan_field(ui, t, c, if matches!(c, Chan::Sx | Chan::Sy) { 0.02 } else { 1.0 });
            }
        }
        self.bone_section(ui, b);
        self.bone_layers_ui(ui, b);
        if !self.qa.simple {
            self.bone_physics(ui, b);
        }
    }
}
