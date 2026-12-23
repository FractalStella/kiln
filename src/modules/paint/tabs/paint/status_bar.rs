//! Paint's status bar, zoom pill and palette row, laid out as the redesign mockup (docs/design/paint-ui/redesign/Main.png):
//! facts about the canvas along the bottom, the zoom and view turn on a pill over the canvas, the palette in the Colour dock.
use super::*;

/// The gap between facts in the status bar.
const FACT_GAP: f32 = 20.0;
/// The palette's Presets list button.
const PRESETS_W: f32 = 78.0;
/// How long a status message stays before it fades.
const STATUS_SHOWN_SECS: f64 = 5.0;

/// The height the zoom pill takes at the canvas's bottom edge (its buttons, padding and gap), which Fit leaves free.
pub(super) const PILL_ROOM: f32 = crate::theme::size::TOOL_BUTTON + 2.0 * crate::theme::size::GAP_S + crate::theme::size::GAP_M;

impl Paint {
    /// The bottom bar: size, colour format, the pixel under the pointer and the current layer; messages at the right.
    /// `here` is the colour seen under the pointer (`Doc::seen`), with its place.
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui, doc: Option<&Doc>, here: Option<((i32, i32), [u8; 4])>) {
        let fact = |ui: &mut egui::Ui, text: String| {
            ui.label(egui::RichText::new(text).size(crate::theme::text::SMALL).color(crate::theme::TEXT_SECONDARY));
        };
        let left = move |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = FACT_GAP;
            let Some(d) = doc else { return };
            fact(ui, format!("{} × {} px", d.buf.w, d.buf.h));
            // Every Paint canvas is 8-bit RGBA in sRGB until Paint gains other formats (docs/modules/Paint.md).
            fact(ui, "RGBA 8-bit · sRGB".into());
            match here {
                // The colour you see (every layer and its opacity), not just the current layer's pixel.
                Some(((x, y), p)) => {
                    let alpha = if p[3] < 255 { format!(" a{}", p[3]) } else { String::new() };
                    fact(ui, format!("x {x} y {y}  {}{alpha}", ops::rgb2hex([p[0], p[1], p[2]])));
                }
                None => fact(ui, "x – y –".into()),
            }
            if let Some(l) = d.stack.list.get(d.stack.active) {
                fact(ui, format!("Layer: {}", l.name));
            }
        };
        // A message fades after a few seconds, so an old one never sits in the bar.
        let now = ui.input(|i| i.time);
        let seen_id = egui::Id::unique("paint_status_seen");
        let (seen, since) = ui.data(|d| d.get_temp::<(String, f64)>(seen_id)).unwrap_or_default();
        let since = if seen == self.status { since } else { now };
        ui.data_mut(|d| d.insert_temp(seen_id, (self.status.clone(), since)));
        if !self.status.is_empty() && now - since >= STATUS_SHOWN_SECS {
            self.status.clear();
        }
        if !self.status.is_empty() {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(STATUS_SHOWN_SECS - (now - since)));
        }
        let status = self.status.clone();
        let colour = if self.status == self.status_note { crate::theme::TEXT_SECONDARY } else { crate::theme::WARNING };
        let right = move |ui: &mut egui::Ui| {
            ui.label(egui::RichText::new(status).size(crate::theme::text::SMALL).color(colour));
        };
        let right = (!self.status.is_empty()).then(|| Box::new(right) as crate::theme::bars::Slot);
        let slots = crate::theme::Slots { left: Some(Box::new(left)), centre: None, right };
        crate::theme::bar(ui, "paint_status_bar", crate::theme::size::STATUS, slots);
    }

    /// The pill under the canvas: zoom out, the zoom typed or picked, fit, turn the view and its angle, flip.
    pub(super) fn zoom_pill(&mut self, ctx: &egui::Context, doc: Option<&Doc>) {
        use crate::theme::size;
        if doc.is_none() || self.view.canvas_rect.width() < 200.0 {
            return;
        }
        let at = pos2(self.view.canvas_rect.center().x, self.view.canvas_rect.bottom() - size::GAP_M);
        egui::Area::new(egui::Id::unique("paint_zoom_pill"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(at)
            .constrain_to(self.view.canvas_rect)
            .show(ctx, |ui| {
                crate::theme::bar_card()
                    .outer_margin(egui::Margin::ZERO)
                    .inner_margin(egui::Margin::same(size::GAP_S as i8))
                    .corner_radius(egui::CornerRadius::same((size::TOOL_BUTTON / 2.0) as u8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = size::GAP_S;
                            // One row height for every item, so icons, the field and the angle share a centre line.
                            ui.set_min_height(size::CONTROL);
                            // The same actions the keys run, so the pill zooms by the same steps.
                            if crate::theme::icon_btn(ui, "minus", &actions::tip(&actions::ZOOM_OUT)).clicked() {
                                self.queued.push(actions::ZOOM_OUT.id);
                            }
                            // The zoom is typed here or picked from the presets (QA-0174); Ctrl+0 fits, Ctrl+1 is 100 %.
                            let mut percent = (self.view.zoom * 100.0).round();
                            let field =
                                crate::theme::drag_value(&mut percent).range(2.0..=12800.0).suffix(" %").speed(1.0).fixed_decimals(0);
                            let r = ui.add_sized([56.0, size::CONTROL], field).on_hover_text("Zoom: drag or type; right-click for presets");
                            if r.changed() {
                                self.set_zoom_at_centre(percent / 100.0);
                            }
                            if crate::theme::icon_btn(ui, "plus", &actions::tip(&actions::ZOOM_IN)).clicked() {
                                self.queued.push(actions::ZOOM_IN.id);
                            }
                            crate::ui::menu::right_click(&r, |ui| {
                                // The same actions the keys run, so the behaviour lives in one place.
                                if crate::ui::menu::item(ui, "fit", "Fit in view").clicked() {
                                    self.queued.push(actions::FIT.id);
                                    ui.close();
                                }
                                if crate::ui::menu::item(ui, "", "100%").clicked() {
                                    self.queued.push(actions::ACTUAL_SIZE.id);
                                    ui.close();
                                }
                                if crate::ui::menu::item(ui, "", "200%").clicked() {
                                    self.set_zoom_at_centre(2.0);
                                    ui.close();
                                }
                            });
                            if crate::theme::icon_btn(ui, "fit", &format!("Fit in view ({})", actions::keys(&actions::FIT))).clicked() {
                                self.view.fit_pending = true;
                            }
                            // The turned view's angle (QA-0175): a click turns the view on, the reset button (shown while it is
                            // turned) and a right-click turn it upright again.
                            let turn = crate::theme::icon_btn(ui, "rotate", "Rotate view; right-click to turn it upright");
                            if turn.clicked() {
                                self.rotate_view(ROTATE_STEP);
                            }
                            if turn.secondary_clicked() {
                                self.view.rot = 0.0;
                            }
                            let degrees = self.view.rot.to_degrees().round().rem_euclid(360.0);
                            let label = egui::RichText::new(format!("{degrees}°"))
                                .size(crate::theme::text::SMALL)
                                .color(crate::theme::TEXT_SECONDARY);
                            ui.add_sized([size::TOOL_BUTTON, size::CONTROL], egui::Label::new(label));
                            // Always drawn, greyed while upright, so the buttons to its right stay put.
                            if crate::theme::icon_btn_tinted(
                                ui,
                                self.view.rot != 0.0,
                                "undo",
                                crate::theme::GROUP_5,
                                &actions::tip(&actions::ROTATE_RESET),
                            )
                            .clicked()
                            {
                                self.view.rot = 0.0;
                            }
                            if crate::theme::tool_button(
                                ui,
                                "mirror",
                                self.view.flip_view,
                                "Flip view",
                                &actions::keys(&actions::FLIP),
                                FLIP_TIP,
                            )
                            .clicked()
                            {
                                self.view.flip_view = !self.view.flip_view;
                            }
                        });
                    });
            });
    }

    /// The Colour dock's Palette section: a section header with Add, Presets and More at its right, then the swatches
    /// sized so whole swatches fill each row (it was the Swatches tab). Drawn inside the dock's inset.
    pub(super) fn palette_section(&mut self, ui: &mut egui::Ui, mut doc: Option<&mut Doc>) {
        let locked = doc.as_ref().is_some_and(|d| d.stack.colours.is_some());
        crate::theme::section_row(ui, egui::Sense::hover(), |ui| {
            crate::theme::section_title(ui, "Palette");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = crate::theme::size::GAP_S;
                self.palette_more(ui, doc.as_deref_mut());
                crate::theme::kit::ComboBox::from_id_salt("palpreset").selected_text("Presets").width(PRESETS_W).show_ui(ui, |ui| {
                    for (name, cols) in ops::palette_presets() {
                        if crate::theme::kit::selectable_label(ui, false, name).clicked() {
                            self.replace_palette(doc.as_deref_mut(), cols.iter().filter_map(|h| ops::hex2rgb(h)).collect());
                        }
                    }
                });
                // A locked canvas's palette changes are steps of its own history.
                if let Some(n) = self.col.palette_before.as_ref().map(Vec::len).filter(|_| !locked) {
                    let tip = format!("Undo the last palette change: back to {n} colours (press again to redo)");
                    if crate::theme::icon_btn(ui, "undo", &tip).clicked()
                        && let Some(before) = self.col.palette_before.take()
                    {
                        self.col.palette_before = Some(std::mem::replace(&mut self.col.palette, before));
                    }
                }
                if crate::theme::enabled_group(ui, !self.col.clear[0], "A transparent colour cannot go in the palette", |ui| {
                    crate::theme::icon_btn(ui, "plus", "Add the brush colour to the palette")
                })
                .inner
                .clicked()
                {
                    let mut new = self.palette_shown(doc.as_deref());
                    if !new.contains(&self.col.c1) {
                        new.push(self.col.c1);
                        if locked {
                            self.replace_palette(doc.as_deref_mut(), new);
                        } else {
                            self.col.palette = new;
                        }
                    }
                }
            });
        });
        let s = colour_panel::palette_swatch_size(ui.available_width());
        if let Some(d) = doc.as_deref_mut() {
            self.locked_row(ui, d);
        }
        self.palette_swatches(ui, s, doc);
    }

    fn palette_swatches(&mut self, ui: &mut egui::Ui, size: f32, mut doc: Option<&mut Doc>) {
        let pal = self.palette_shown(doc.as_deref());
        let locked = doc.as_ref().is_some_and(|d| d.stack.colours.is_some());
        if pal.is_empty() {
            ui.label(egui::RichText::new("Empty palette").color(crate::theme::TEXT_MUTED));
        } else {
            ui.horizontal_wrapped(|ui| {
                let (p, rem) = Self::swatches(ui, &pal, true, true, size);
                if let Some((n, c)) = p {
                    let change = locked && n == 1 && ui.input(|i| i.modifiers.command);
                    match (doc.as_deref_mut().filter(|_| change), pal.iter().position(|x| *x == c)) {
                        (Some(d), Some(k)) => self.recolour(d, k),
                        _ => self.set_color(n, c),
                    }
                }
                if let Some(i) = rem {
                    if locked {
                        let mut new = pal.clone();
                        new.remove(i);
                        self.replace_palette(doc.as_deref_mut(), new);
                    } else {
                        self.col.palette.remove(i);
                    }
                }
            });
        }
        if let Some(p) = crate::ui::files::take("paint_pal") {
            match std::fs::read_to_string(&p) {
                Ok(t) => {
                    let v = parse_palette(&t);
                    if v.is_empty() {
                        self.status = "No colors found".into();
                    } else {
                        self.replace_palette(doc, v);
                    }
                }
                Err(e) => self.status = format!("Palette: {e}"),
            }
        }
    }

    fn palette_more(&mut self, ui: &mut egui::Ui, mut doc: Option<&mut Doc>) {
        crate::ui::menu::more(ui, "Palette", |ui| {
            if crate::ui::menu::item(ui, "import", "Import palette…").clicked() {
                crate::ui::files::pick("paint_pal", || {
                    crate::ui::files::Dialog::new().add_filter("Palette", &["hex", "gpl", "txt", "pal"])
                });
                ui.close();
            }
            if crate::ui::menu::item(ui, "export", "Export palette…").clicked() {
                let t: String = self.palette_shown(doc.as_deref()).iter().map(|c| format!("{}\n", &ops::rgb2hex(*c)[1..])).collect();
                crate::ui::files::save_bytes(|| crate::ui::files::Dialog::new().set_file_name("palette.hex"), t.into_bytes());
                ui.close();
            }
            if crate::ui::menu::item(ui, "delete", "Clear palette").clicked() {
                self.replace_palette(doc.as_deref_mut(), vec![]);
                ui.close();
            }
            if let Some(d) = doc.as_deref_mut() {
                ui.separator();
                self.lock_menu(ui, d);
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.add(crate::theme::drag_value(&mut self.col.extract_n).range(2..=64).prefix("Colours "));
                if crate::theme::enabled_group(ui, doc.is_some(), "Open a canvas first", |ui| crate::theme::btn(ui, "Extract from canvas"))
                    .inner
                    .clicked()
                {
                    if let Some(d) = doc {
                        // The picture as it shows, every layer, not only the current one.
                        let seen = Img { w: d.buf.w, h: d.buf.h, d: d.stack.flat(&d.buf) };
                        let p = ops::extract_palette(&seen, self.col.extract_n as usize);
                        if !p.is_empty() {
                            self.replace_palette(Some(d), p);
                        }
                    }
                    ui.close();
                }
            });
        });
    }
}
