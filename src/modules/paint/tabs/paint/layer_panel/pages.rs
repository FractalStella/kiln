//! The Layers dock's pages for one layer: the settings of a fill or correction layer, and Layer effects.
use super::super::adjust::{self, Kind};
use super::super::adjust_form::{Picture, form};
use super::super::docks::{dock_form, dock_hint};
use super::super::{Doc, Paint, layers};
use eframe::egui;

/// The layer effects colour: the menu entries and the Layer effects tab's icons share it (QA-0204).
const FX_TINT: egui::Color32 = crate::theme::GROUP_3;

/// One whole-pixel setting of the layer effects as a bar slider with its icon (u32 or i32 fields).
fn px_bar<N: Copy + TryFrom<i64> + Into<i64>>(ui: &mut egui::Ui, v: &mut N, range: std::ops::RangeInclusive<N>, label: &str, icon: &str) {
    let mut f = Into::<i64>::into(*v) as f32;
    let (lo, hi) = (Into::<i64>::into(*range.start()) as f32, Into::<i64>::into(*range.end()) as f32);
    ui.add(crate::theme::BarSlider::new(&mut f, lo..=hi, label).icon(icon, crate::theme::GROUP_3).suffix(" px").in_row());
    if let Ok(n) = N::try_from(f.round() as i64) {
        *v = n;
    }
}

/// About how many pixels under a correction layer its histograms count: enough for their shape, and quick to compose.
const COUNTED: f32 = 262_144.0;

/// The histograms of what is under a correction layer, and what they were counted from.
pub(in super::super) struct Under {
    /// The canvas and the layer (uid).
    layer: (u32, u32),
    /// `Stack::revision` then.
    revision: u64,
    hist: [[u32; 256]; 4],
}

impl Paint {
    /// The Layer settings tab of the Layers dock, for a layer made from settings.
    pub(in super::super) fn layer_settings_page(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let l = &d.stack.list[d.stack.active];
        if l.correction.is_some() && l.linked.is_some() && l.wired {
            return dock_hint(ui, super::FOLLOWS);
        }
        match l.correction.clone() {
            Some(c) => crate::ui::dock::popout::scrolled(ui, |ui| self.correction_page(ui, d, &c)),
            None => self.fill_page(ui, d),
        }
    }

    /// The settings of the current correction layer `was` (QA-0279), as the Filter panel shows them. A slider drag is one
    /// undo step (`Stack::track`).
    fn correction_page(&mut self, ui: &mut egui::Ui, d: &mut Doc, was: &layers::Correction) {
        let kind = was.kind;
        let mut p = was.params.clone();
        p.show_as(&self.adjust);
        let hist = if matches!(kind, Kind::Levels | Kind::Curves | Kind::Threshold) { self.hist_under(ui, d) } else { [[0; 256]; 4] };
        let picture = Picture { hist, size: [d.buf.w as f32, d.buf.h as f32], brush: [self.col.c2, self.col.c1] };
        dock_form(ui, |ui| {
            ui.spacing_mut().item_spacing.y = crate::theme::size::GAP_M;
            form(ui, kind, &mut p, &picture);
            if kind != Kind::Invert
                && crate::theme::btn_icon(ui, "reset", "Reset").on_hover_text("Put these settings back to how they started").clicked()
            {
                p.reset(kind);
            }
        });
        self.adjust.show_as(&p);
        p.show_as(&was.params);
        if p != was.params
            && let Some(now) = layers::Correction::new(kind, &p)
        {
            let active = d.stack.active;
            d.stack.list[active].correction = Some(now);
            Self::touch_all(d);
        }
    }

    /// The histograms of what is under the current layer. While something is held they stay as they were: counting costs a
    /// picture of the layers.
    fn hist_under(&mut self, ui: &egui::Ui, d: &Doc) -> [[u32; 256]; 4] {
        use std::hash::Hasher;
        let k = d.stack.active;
        let layer = (d.id, d.stack.list[k].uid);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        d.stack.revision(&d.buf, &mut h);
        let revision = h.finish();
        let held = ui.input(|i| i.pointer.any_down());
        if let Some(u) = self.layer_list.under.as_ref().filter(|u| u.layer == layer && (held || u.revision == revision)) {
            return u.hist;
        }
        let step = (d.buf.w as f32 * d.buf.h as f32 / COUNTED).sqrt().ceil() as usize;
        let img = d.stack.picture_under(&d.buf, k, step);
        let hist = [0, 1, 2, 3].map(|c| adjust::histogram(&img, c));
        self.layer_list.under = Some(Under { layer, revision, hist });
        hist
    }

    /// The Layer settings tab (QA-0201) for the current fill layer: its kind, colours and cell size.
    /// Changes make the layer's pixels again.
    fn fill_page(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let active = d.stack.active;
        let Some(mut fill) = d.stack.list[active].fill else {
            dock_hint(ui, "Pick a fill layer, then Fill settings in its menu.");
            return;
        };
        let (brush, second) = (self.paint_colour(1), self.paint_colour(2));
        let (mut raster, before) = (false, fill);
        dock_form(ui, |ui| {
            crate::theme::kit::ComboBox::from_id_salt("paint_fill_kind").selected_text(fill.kind.name()).show_ui(ui, |ui| {
                for kind in layers::FILL_KINDS {
                    crate::theme::kit::selectable_value(ui, &mut fill.kind, kind, kind.name());
                }
            });
            let mut cell = fill.cell as f32;
            ui.add(crate::theme::BarSlider::new(&mut cell, 1.0..=512.0, "Cell").icon("grid", crate::theme::GROUP_5).suffix(" px").in_row());
            fill.cell = cell.round() as u32;
            if crate::theme::btn_icon(ui, "brush", "Use brush colours").clicked() {
                fill.ink = brush;
                fill.paper = second;
            }
            if crate::theme::btn_icon(ui, "pixels", "Rasterize")
                .on_hover_text("Keep the pixels, drop the settings: paint tools work on it")
                .clicked()
            {
                raster = true;
            }
        });
        // One undo step per press: a slider drag changes the fill every frame.
        let held_id = egui::Id::unique("paint_fill_held");
        let held = ui.input(|i| i.pointer.any_down());
        let was_held = ui.data(|m| m.get_temp::<bool>(held_id).unwrap_or(false));
        if raster {
            d.stack.rasterize();
        } else if fill != before {
            d.stack.refill(&mut d.buf, fill, !was_held);
            Self::mark_changed(d);
        }
        ui.data_mut(|m| m.insert_temp(held_id, held && (was_held || fill != before)));
    }

    /// Layer effects held in `fx_drag` reach their layer once nothing is held, also when the Layer effects tab is
    /// no longer drawn (B13).
    pub(in super::super) fn fx_drag_settle(&mut self, ctx: &egui::Context, doc: &mut Option<Doc>) {
        if self.layer_list.fx_drag.is_none() || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let Some((id, uid, fx)) = self.layer_list.fx_drag.take() else { return };
        if let Some(d) = doc.as_mut().filter(|d| d.id == id)
            && let Some(l) = d.stack.list.iter_mut().find(|l| l.uid == uid)
        {
            l.effects = fx;
            Self::touch_all(d);
        }
    }
    /// The Layer effects tab (QA-0204) of the Layers dock for the current layer: outline, drop shadow and glow,
    /// each with its switch, colour and sizes, and the wiggle.
    pub(in super::super) fn effects_page(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        use crate::gfx::brush::settings::{WIGGLE_MAX, WIGGLE_SIZES};
        use layers::{FX_MAX_OFFSET, FX_MAX_SIZE};
        let active = d.stack.active;
        let wiggle_still = self.wiggle_still(d);
        let l = &d.stack.list[active];
        let (folder, clipped, may_wiggle) = (l.folder, l.clipped, l.may_wiggle());
        let before = l.effects;
        let mut fx = self.layer_list.fx_drag.filter(|(id, uid, _)| *id == d.id && *uid == l.uid).map_or(before, |(_, _, fx)| fx);
        let mut apply = false;
        let colour = |ui: &mut egui::Ui, c: &mut [u8; 4]| {
            let mut f = c.map(|v| v as f32 / 255.0);
            if crate::ui::colour::button(ui, &mut f).changed() {
                *c = f.map(|v| (v * 255.0).round() as u8);
            }
        };
        let head = |ui: &mut egui::Ui, on: &mut bool, icon: &str, name: &str, c: Option<&mut [u8; 4]>| {
            ui.horizontal(|ui| {
                crate::theme::icon_toggle(ui, on, icon, &format!("{name} on or off"));
                ui.label(egui::RichText::new(name).color(if *on { FX_TINT } else { crate::theme::TEXT_MUTED }));
                if let Some(c) = c {
                    colour(ui, c);
                }
            });
        };
        dock_form(ui, |ui| {
            // An effect that is off shows only its switch: its settings fold away until it is on.
            head(ui, &mut fx.outline.on, "edge", "Outline", Some(&mut fx.outline.rings[0].colour));
            if fx.outline.on {
                // Nested rings (QA-0262): the first under the header, each next one around it with its own colour.
                let mut remove = None;
                // The first ring's colour is the header's; its row is named only once there are more.
                let several = fx.outline.used().len() > 1;
                for (i, ring) in fx.outline.used_mut().iter_mut().enumerate() {
                    if i == 0 && several {
                        ui.label(egui::RichText::new("Ring 1").color(FX_TINT));
                    }
                    if i > 0 {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("Ring {}", i + 1)).color(FX_TINT));
                            colour(ui, &mut ring.colour);
                            if crate::theme::icon_btn(ui, "delete", &format!("Remove ring {}", i + 1)).clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                    px_bar(ui, &mut ring.size, 1..=FX_MAX_SIZE, "Size", "scale");
                }
                if let Some(i) = remove {
                    fx.outline.remove_ring(i);
                }
                let full = fx.outline.used().len() >= layers::FX_MAX_RINGS;
                let tip = format!("At most {} rings", layers::FX_MAX_RINGS);
                let tip = if full { tip } else { "Add an outline ring around the others".to_string() };
                if crate::theme::icon_btn_if(ui, !full, "plus", &tip).clicked() {
                    fx.outline.add_ring();
                }
            }
            crate::theme::hairline(ui);
            head(ui, &mut fx.shadow.on, "light", "Drop shadow", Some(&mut fx.shadow.colour));
            if fx.shadow.on {
                px_bar(ui, &mut fx.shadow.dx, -FX_MAX_OFFSET..=FX_MAX_OFFSET, "X", "move");
                px_bar(ui, &mut fx.shadow.dy, -FX_MAX_OFFSET..=FX_MAX_OFFSET, "Y", "move");
                px_bar(ui, &mut fx.shadow.blur, 0..=FX_MAX_SIZE, "Blur", "liquid");
            }
            crate::theme::hairline(ui);
            head(ui, &mut fx.glow.on, "sparkle", "Glow", Some(&mut fx.glow.colour));
            if fx.glow.on {
                px_bar(ui, &mut fx.glow.size, 1..=FX_MAX_SIZE, "Size", "scale");
            }
            if may_wiggle {
                crate::theme::hairline(ui);
                crate::theme::enabled_group(ui, !clipped, "A clipped layer moves with the layer it is clipped to", |ui| {
                    head(ui, &mut fx.wiggle.on, "wind", "Wiggle", None);
                });
                if fx.wiggle.on && !clipped {
                    px_bar(ui, &mut fx.wiggle.amount, 1..=WIGGLE_MAX, "Amount", "move");
                    px_bar(ui, &mut fx.wiggle.size, WIGGLE_SIZES, "Wavelength", "scale");
                    if let Some(why) = wiggle_still {
                        ui.label(egui::RichText::new(why).size(crate::theme::text::SMALL).color(crate::theme::TEXT_MUTED));
                    }
                }
            }
            // A folder has no Apply effects, as in its row menu: it bakes with Convert to layer.
            if !folder {
                crate::theme::hairline(ui);
                if crate::theme::enabled_group(ui, fx.any(), "No outline, drop shadow or glow is on", |ui| {
                    crate::theme::btn_icon(ui, "apply", "Apply effects")
                })
                .inner
                .clicked()
                {
                    apply = true;
                }
            }
        });
        // While a slider or colour is held the settings wait in `fx_drag`; they reach the layer on release (B13).
        let held = ui.ctx().input(|i| i.pointer.any_down());
        let changed = fx != before && !held;
        self.layer_list.fx_drag = (fx != before && held).then_some((d.id, d.stack.list[active].uid, fx));
        if changed {
            d.stack.list[active].effects = fx;
        }
        if apply {
            d.stack.apply_effects(&mut d.buf);
        }
        if changed || apply {
            Self::touch_all(d);
        }
    }
}
