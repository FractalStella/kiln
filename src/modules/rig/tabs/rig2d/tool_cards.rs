// The options row of the current tool, and the inspector's parts for a layer's pivot, liquid and fill.
use super::liquid2;
use super::masks::MaskMode;
use super::tools::MaskKind;
use super::*;

impl Rig2d {
    /// The controls of the options row, on one line. What to do next is in the status bar (`coach`).
    pub(super) fn tool_options(&mut self, ui: &mut egui::Ui) {
        use crate::theme::kit;
        match self.tool {
            Tool::Select if self.mode == Mode::Animate && !self.qa.simple => {
                kit::checkbox(ui, &mut self.qa.ik, "Tip follows the mouse").on_hover_text(
                    "Dragging a bone bends its chain so that the bone's tip follows the mouse (IK). Alt+drag still moves a bone",
                );
                let ik = self.qa.ik;
                crate::theme::enabled_group(ui, ik, "Turn on Tip follows the mouse first", |ui| {
                    kit::checkbox(ui, &mut self.qa.ik_full, "Whole chain").on_hover_text(
                        "Off: the bone and its parent bend (arms, legs). On: every bone up to the root follows. A locked bone stops the chain",
                    );
                });
            }
            Tool::Liquid => {
                for m in [liquid2::Mode::Pour, liquid2::Mode::Jet] {
                    kit::selectable_value(ui, &mut self.ext_ui.x2.new_mode, m, m.label())
                        .on_hover_text("New liquids start in this mode (Jet: the first point is the source, the last the target)");
                }
                let preset = &mut self.ext_ui.x2.new_preset;
                kit::ComboBox::from_id_salt("liq_new_preset").selected_text(liquid2::PRESETS[*preset]).show_ui(ui, |ui| {
                    for (i, n) in liquid2::PRESETS.iter().enumerate() {
                        kit::selectable_value(ui, preset, i, *n);
                    }
                });
            }
            Tool::Text => self.text_options(ui),
            Tool::Mask => {
                for (k, l) in [
                    (MaskKind::Polygon, "Polygon"),
                    (MaskKind::Freehand, "Freehand"),
                    (MaskKind::Ellipse, "Ellipse"),
                    (MaskKind::Brush, "Brush"),
                ] {
                    kit::selectable_value(ui, &mut self.ext_ui.mask_kind, k, l);
                }
                ui.separator();
                kit::ComboBox::from_id_salt("mask_op").selected_text(self.ext_ui.mask_op.label()).show_ui(ui, |ui| {
                    for m in MaskMode::ALL {
                        kit::selectable_value(ui, &mut self.ext_ui.mask_op, m, m.label());
                    }
                });
                ui.add(crate::theme::drag_value(&mut self.ext_ui.mask_feather).range(0.0..=300.0).prefix("feather "));
                kit::checkbox(ui, &mut self.ext_ui.mask_invert, "Invert");
                kit::checkbox(ui, &mut self.ext_ui.follow_layer, "Follow layer").on_hover_text(
                    "The mask moves with the selected layer; otherwise it stays fixed in the scene (groups always carry their masks)",
                );
                // Last, so that picking the brush moves nothing before it.
                if self.ext_ui.mask_kind == MaskKind::Brush {
                    ui.add(crate::theme::drag_value(&mut self.ext_ui.brush_r).range(2.0..=400.0).prefix("brush radius "));
                }
            }
            Tool::Mesh => self.mesh_options(ui),
            Tool::Weights => self.weights_options(ui),
            // Their one setting is where you click; the pivot's nine places are in the inspector.
            Tool::Select | Tool::Bone | Tool::Pivot | Tool::Hole => {}
        }
    }
    pub(super) fn pivot_grid(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(pv) = self.doc.as_ref().and_then(|d| d.layer(id)).map(|l| l.pivot) else { return };
        let (rect, resp) = crate::theme::kit::hand_drawn(
            ui,
            vec2(54.0, 40.0),
            egui::Sense::click(),
            "Pivot: the point the layer rotates and scales around",
        );
        let p = ui.painter();
        p.rect_stroke(rect.shrink(4.0), 1.0, Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Inside);
        let at = |x: f32, y: f32| pos2(rect.min.x + 6.0 + x * (rect.width() - 12.0), rect.max.y - 6.0 - y * (rect.height() - 12.0));
        let hov = resp.hover_pos();
        let mut pick = None;
        for y in [0.0f32, 0.5, 1.0] {
            for x in [0.0f32, 0.5, 1.0] {
                let c = at(x, y);
                let on = (pv[0] - x).abs() < 0.02 && (pv[1] - y).abs() < 0.02;
                let hot = hov.is_some_and(|h| (h - c).length() < 7.0);
                if on {
                    p.circle_filled(c, 4.0, theme::ACCENT);
                } else {
                    p.circle_stroke(c, 3.0, Stroke::new(1.2, if hot { crate::theme::TEXT } else { theme::TEXT_MUTED }));
                }
                if hot && resp.clicked() {
                    pick = Some((x, y));
                }
            }
        }
        let resp = resp.on_hover_text("Pivot: the point the layer rotates and scales around");
        let _ = resp;
        if let Some((x, y)) = pick {
            self.set_pivot(id, x, y);
        }
    }
    pub(super) fn liquid_card(&mut self, ui: &mut egui::Ui, id: Id) {
        if !self.doc.as_ref().is_some_and(|d| d.ext.liquids.contains_key(&id)) {
            return;
        }
        if !crate::theme::kit::fold(ui, "liquid", "Liquid", true) {
            return;
        }
        self.liquid2_section(ui, id);
        self.liquid_inspector(ui, id);
    }
    pub(super) fn fill_card(&mut self, ui: &mut egui::Ui, id: Id) {
        if !self.doc.as_ref().is_some_and(|d| d.ext.fills.contains_key(&id)) {
            return;
        }
        if !crate::theme::kit::fold(ui, "fill", "Tiled fill", true) {
            return;
        }
        self.fill_inspector(ui, id);
    }
    pub(super) fn liquid_inspector(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(mut lq) = self.doc.as_ref().and_then(|d| d.ext.liquids.get(&id)).cloned() else { return };
        let before = lq.clone();
        let (mut done, mut moved) = (false, false);
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, &RIG.row("Edit path", "liquid"))
                .on_hover_text("Liquid tool: drag the path points in the view")
                .clicked()
            {
                self.tool = Tool::Liquid;
            }
            if crate::forge_ui::toggle(
                ui,
                &mut self.ext_ui.liq_preview,
                "Preview",
                "Play the effect in Setup mode too (Animate / playback always shows it)",
            ) {
                self.dirty = true;
            }
            if self.ext_ui.liq_preview {
                if crate::theme::btn_any(ui, if self.ext_ui.liq_play { "Pause" } else { "Play" }).clicked() {
                    self.ext_ui.liq_play = !self.ext_ui.liq_play;
                }
            }
        });
        if self.ext_ui.liq_preview {
            let r = ui.add(crate::theme::slider(&mut self.ext_ui.liq_t, 0.0..=liquid2::preview_len(&lq)).text("Time s"));
            if r.changed() {
                self.ext_ui.liq_play = false;
                self.dirty = true;
            }
        }
        macro_rules! sl {
            ($f:expr, $r:expr, $t:expr) => {{
                let r = ui.add(crate::theme::slider(&mut $f, $r).text($t));
                moved |= r.changed();
                done |= r.drag_stopped() || r.lost_focus();
            }};
        }
        // A jet sets it with its stream, in the section above.
        if lq.v2.mode != liquid2::Mode::Jet {
            sl!(lq.thickness, 2.0..=160.0, "thickness px");
        }
        sl!(lq.amount, 0.0..=2.0, "amount of liquid");
        sl!(lq.grow, 0.0..=10.0, "grow duration s");
        crate::theme::kit::Fold::new("Advanced").id_salt(("liq_adv", id)).show(ui, |ui| {
            macro_rules! sl {
                ($f:expr, $r:expr, $t:expr) => {{
                    let r = ui.add(crate::theme::slider(&mut $f, $r).text($t));
                    moved |= r.changed();
                    done |= r.drag_stopped() || r.lost_focus();
                }};
            }
            sl!(lq.thick_var, 0.0..=1.0, "thickness variation");
            {
                let mut d = lq.drips as i32;
                let r = ui.add(crate::theme::slider(&mut d, 0..=liquid::MAX_DRIPS as i32).text("Drip count"));
                lq.drips = d as u32;
                moved |= r.changed();
                done |= r.drag_stopped() || r.lost_focus();
            }
            sl!(lq.drip_speed, 0.1..=4.0, "drip speed");
            sl!(lq.sag, 0.0..=240.0, "sag px");
            sl!(lq.wobble, 0.0..=2.0, "wobble");
            sl!(lq.loop_len, 0.0..=20.0, "loop length s (0 = free)");
            sl!(lq.fall, 0.0..=1500.0, "fall distance px");
            {
                let mut sd = lq.seed as i32;
                let r = ui.add(crate::theme::drag_value(&mut sd).range(0..=9999).prefix("seed "));
                lq.seed = sd as u32;
                moved |= r.changed();
                done |= r.lost_focus() || r.drag_stopped();
            }
        });
        if lq != before {
            let g = self.gpu.clone();
            if let Some(doc) = self.doc.as_mut() {
                doc.ext.liquids.insert(id, lq);
                doc.relayout_liquid(&g, id, false);
            }
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
        }
        if done {
            let g = self.gpu.clone();
            if let Some(doc) = self.doc.as_mut() {
                doc.relayout_liquid(&g, id, true);
            }
            self.commit();
        }
    }
    pub(super) fn fill_inspector(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(mut f) = self.doc.as_ref().and_then(|d| d.ext.fills.get(&id)).cloned() else { return };
        let before = f.clone();
        let mut done = false;
        let name = self.ext_ui.shared.iter().find(|t| t.id == f.tex).map_or("(texture missing)".to_string(), |t| t.name.clone());
        crate::theme::kit::ComboBox::from_id_salt("fill_tex").selected_text(name).show_ui(ui, |ui| {
            for t in &self.ext_ui.shared {
                crate::theme::kit::selectable_value(ui, &mut f.tex, t.id, &t.name);
            }
        });
        macro_rules! sl {
            ($f:expr, $r:expr, $t:expr) => {{
                let r = ui.add(crate::theme::slider(&mut $f, $r).text($t));
                done |= r.drag_stopped() || r.lost_focus();
            }};
        }
        sl!(f.scale, 0.05..=8.0, "scale");
        sl!(f.rot, -180.0..=180.0, "rotation");
        sl!(f.off[0], -2000.0..=2000.0, "offset x");
        sl!(f.off[1], -2000.0..=2000.0, "offset y");
        sl!(f.opacity, 0.0..=1.0, "opacity");
        ui.horizontal(|ui| {
            if crate::ui::colour::button(ui, &mut f.tint).changed() {
                done = true;
            }
            ui.label("Tint");
        });
        if f != before {
            if let Some(d) = self.doc.as_mut() {
                d.ext.fills.insert(id, f);
            }
            self.refill(id);
        }
        if done {
            self.commit();
        }
        crate::theme::note(
            ui,
            crate::theme::Tone::Gold,
            "Re-rendered on the GPU from the library texture; the result is saved with the layer.",
        );
    }
}
