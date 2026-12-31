//! Paint's modal dialogs.
use super::*;
use crate::ui::dialog::{self, Answer};

/// A 3x3 grid of cells: the one picked is the part of the picture a crop keeps. Each cell is a small square.
fn anchor_grid(ui: &mut egui::Ui, anchor: &mut (i32, i32)) {
    const CELL: f32 = 18.0;
    egui::Grid::new("paint_resize_anchor").spacing([crate::theme::SPACE_XS; 2]).show(ui, |ui| {
        for ay in 0..3 {
            for ax in 0..3 {
                let (rect, resp) = crate::theme::kit::hand_drawn(
                    ui,
                    egui::vec2(CELL, CELL),
                    egui::Sense::click(),
                    "Keep this part of the picture when cropping",
                );
                let on = *anchor == (ax, ay);
                crate::theme::look::tile(ui.painter(), rect, crate::theme::look::State::row(on, resp.hovered()), crate::theme::CONTROL);
                if resp.clicked() {
                    *anchor = (ax, ay);
                }
                resp.on_hover_text("Keep this part of the picture when cropping");
            }
            ui.end_row();
        }
    });
}

/// The Resize window's quick sizes, in percent of the canvas.
const RESIZE_PERCENTS: [i32; 3] = [25, 50, 200];
/// The size typed as `now` (it was `before`) with the shape of a `was` canvas: the side that changed leads. When the other
/// side would pass `max`, both stop where it reaches it, so the shape is kept.
fn same_shape(was: (i32, i32), before: (i32, i32), now: (i32, i32), max: i32) -> (i32, i32) {
    let other = |side: i32, from: i32, to: i32| ((side as f64 * to as f64 / from.max(1) as f64).round() as i32).max(1);
    let (w, h) = if now.0 != before.0 {
        (now.0, other(now.0, was.0, was.1))
    } else if now.1 != before.1 {
        (other(now.1, was.1, was.0), now.1)
    } else {
        return now;
    };
    fit_size(w, h, max, max, false)
}

/// A `w` x `h` picture scaled to fit inside `box_w` x `box_h` with its shape kept, at least one pixel a side. Without
/// `grow` it only ever shrinks.
pub(super) fn fit_size(w: i32, h: i32, box_w: i32, box_h: i32, grow: bool) -> (i32, i32) {
    let (w, h) = (w.max(1), h.max(1));
    let k = (box_w as f64 / w as f64).min(box_h as f64 / h as f64);
    let k = if grow { k } else { k.min(1.0) };
    (((w as f64 * k).round() as i32).clamp(1, box_w.max(1)), ((h as f64 * k).round() as i32).clamp(1, box_h.max(1)))
}

/// The picture at `w` x `h`: bicubic when `smooth`, else nearest-neighbour for hard pixel edges.
pub(super) fn scaled(img: &Img, w: i32, h: i32, smooth: bool) -> Img {
    if (w, h) == (img.w, img.h) {
        img.clone()
    } else if smooth {
        ops::resize_bicubic(img, w, h)
    } else {
        ops::resize_nearest(img, w, h)
    }
}

/// The picture scaled to fit a `w` x `h` canvas with its shape kept, centred on a clear layer of that size.
pub(super) fn fit_into(img: &Img, w: i32, h: i32, smooth: bool) -> Img {
    let (fw, fh) = fit_size(img.w, img.h, w, h, true);
    let pic = scaled(img, fw, fh, smooth);
    let mut out = Img::new(w, h);
    let (ox, oy, row) = ((w - fw) / 2, (h - fh) / 2, fw as usize * 4);
    for y in 0..fh {
        let at = ((y + oy) * w + ox) as usize * 4;
        out.d[at..at + row].copy_from_slice(&pic.d[y as usize * row..(y as usize + 1) * row]);
    }
    out
}

impl Paint {
    /// The largest canvas side: MAX_SIDE, or less when the graphics card cannot hold that.
    pub(super) fn max_side(&self) -> i32 {
        new_texture::MAX_SIDE.min(self.gpu.device.limits().max_texture_dimension_2d.min(i32::MAX as u32) as i32)
    }

    pub(super) fn dialogs(&mut self, ctx: &egui::Context, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        let Some(dlg) = self.dialog.take() else { return };
        let mut next: Option<Dialog> = None;
        let max = self.max_side();
        // The graphics card's limit caps the sizes here, as in the New canvas window (QA F13).
        let size_ui = |ui: &mut egui::Ui, w: &mut i32, h: &mut i32| {
            ui.horizontal(|ui| {
                ui.label("Width");
                ui.add(crate::theme::drag_value(w).range(new_texture::MIN_SIDE..=max));
                ui.label("Height");
                ui.add(crate::theme::drag_value(h).range(new_texture::MIN_SIDE..=max));
            });
            ui.horizontal(|ui| {
                for n in [16, 32, 64, 128, 256, 512, 1024, 2048, 4096, new_texture::MAX_SIDE].into_iter().filter(|n| *n <= max) {
                    if crate::theme::small(ui, format!("{n}")).clicked() {
                        *w = n;
                        *h = n;
                    }
                }
            });
        };
        match dlg {
            Dialog::RenameLayers(form) => {
                next = self.rename_many_window(ctx, form, doc.as_mut()).map(Dialog::RenameLayers);
            }
            Dialog::Settings => {
                let form = dialog::Dialog::new("Paint settings").main("Done").cancel("");
                if form.show(ctx, |ui, _| self.settings_page(ui)).waiting() {
                    next = Some(Dialog::Settings);
                }
            }
            Dialog::CanvasSettings { mut name } => {
                let Some(d) = doc.as_ref() else { return };
                let real = cx.shared.texture(d.id).map_or(String::new(), |t| t.name.clone());
                if name.as_ref().is_none_or(|(id, _)| *id != d.id) {
                    name = Some((d.id, real.clone()));
                }
                let Some((id, mut typed)) = name else { return };
                let (mut resize, mut named) = (false, false);
                let form = dialog::Dialog::new("Canvas settings").main("Done").cancel("").wide();
                let answer = form.show(ctx, |ui, _| (resize, named) = self.canvas_settings(ui, d, cx, &mut typed));
                // The name is taken when the field is left, or with the window.
                if (named || !answer.waiting() || resize) && typed != real {
                    super::gallery::rename(cx, id, &typed);
                    typed = cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
                }
                if resize {
                    self.lapse.replay = None;
                    next = Some(Dialog::Resize { w: d.buf.w, h: d.buf.h, mode: ResizeMode::Smooth, anchor: (1, 1), keep_shape: true });
                } else if answer.waiting() {
                    next = Some(Dialog::CanvasSettings { name: Some((id, typed)) });
                } else {
                    self.lapse.replay = None;
                }
            }
            Dialog::Extract => {
                let form = dialog::Dialog::new("Extract palette").main("Extract").tip("Replace the palette with these colours");
                let answer = form.show(ctx, |ui, _| {
                    crate::theme::kit::form_row(ui, "Colours", "", |ui| {
                        ui.add(crate::theme::drag_value(&mut self.col.extract_n).range(2..=64))
                            .on_hover_text("How many of the picture's most used colours to take");
                    });
                });
                if answer.waiting() {
                    next = Some(Dialog::Extract);
                } else if answer == Answer::Main
                    && let Some(d) = doc.as_mut()
                {
                    // The picture as it shows, every layer, not only the current one.
                    let seen = Img { w: d.buf.w, h: d.buf.h, d: d.stack.flat(&d.buf) };
                    let p = crate::util::color::main_colours(&seen.d, self.col.extract_n as usize);
                    if !p.is_empty() {
                        self.found_palette(d, p);
                    }
                }
            }
            Dialog::New(mut form) => match form.window(ctx, self.col.c1, self.col.c2, cx.rs.device.limits().max_texture_dimension_2d) {
                new_texture::Outcome::Open => next = Some(Dialog::New(form)),
                // Cancel and Create close the window: `next` stays empty.
                new_texture::Outcome::Cancel => {}
                new_texture::Outcome::Create(made) => {
                    let (w, h) = (made.w, made.h);
                    let px = match made.fill {
                        new_texture::Fill::Clear => vec![0; (w * h * 4) as usize],
                        new_texture::Fill::Noise => Self::draw_noise(w, h),
                        new_texture::Fill::Colour(c) => rgba(c).iter().copied().cycle().take((w * h * 4) as usize).collect(),
                    };
                    let name = if made.name.is_empty() { "texture" } else { made.name.as_str() };
                    // A filled canvas starts as its fill in a Background layer under an empty layer to draw on, so
                    // drawing never lands in the background (QA-0053). A clear one needs no background.
                    let background = (!matches!(made.fill, new_texture::Fill::Clear)).then(|| px.clone());
                    let id = self.add_tex(cx, name, w, h, px);
                    cx.shared.set_texture_tags(id, made.tags);
                    if let (Some(fill), Some(rev)) = (background, cx.shared.texture(id).map(|t| t.rev)) {
                        let (stack, live) = layers::Stack::with_background(w, h, fill);
                        self.canvases.docs.insert(id, self.doc_from(id, rev, stack, live));
                    }
                    self.park(doc);
                }
            },
            Dialog::Resize { mut w, mut h, mut mode, mut anchor, mut keep_shape } => {
                let form = dialog::Dialog::new("Resize canvas").main("Resize").icon("fit").tip("Resize every layer to this size");
                let answer = form.show(ctx, |ui, _| {
                    let was = doc.as_ref().map_or((w, h), |d| (d.buf.w, d.buf.h));
                    let before = (w, h);
                    size_ui(ui, &mut w, &mut h);
                    // Cropping cuts or adds edges, so there each side stands alone.
                    let scales = mode != ResizeMode::Crop;
                    if scales && keep_shape {
                        (w, h) = same_shape(was, before, (w, h), max);
                    }
                    crate::theme::enabled_group(ui, scales, "Not for Crop or pad", |ui| {
                        ui.horizontal(|ui| {
                            crate::theme::kit::switch(ui, &mut keep_shape, "Keep shape", "Width and height change together");
                            for percent in RESIZE_PERCENTS {
                                let tip = format!("{percent} % of the canvas as it is now, at most {max} px a side");
                                if crate::theme::quiet_button(ui, &format!("{percent} %"), &tip).clicked() {
                                    (w, h) = fit_size(was.0 * percent / 100, was.1 * percent / 100, max, max, false);
                                }
                            }
                        });
                    });
                    crate::theme::segmented_icons(
                        ui,
                        &mut mode,
                        &[
                            (ResizeMode::Smooth, "blend", "Scale smooth", "Scale the picture with smooth resampling"),
                            (ResizeMode::Scale, "paint", "Scale pixels", "Scale the picture keeping hard pixels (nearest)"),
                            (ResizeMode::Crop, "crop", "Crop or pad", "Keep the pixels as they are: cut the edges or add room"),
                        ],
                    );
                    // Always there, so choosing "Crop or pad" moves nothing.
                    crate::theme::enabled_group(ui, mode == ResizeMode::Crop, "Only for Crop or pad", |ui| anchor_grid(ui, &mut anchor));
                });
                if answer == Answer::Main {
                    let (w, h) = (w.clamp(new_texture::MIN_SIDE, max), h.clamp(new_texture::MIN_SIDE, max));
                    if let Some(d) = doc.as_mut() {
                        let resize = move |src: &Img| match mode {
                            ResizeMode::Smooth => ops::resize_bicubic(src, w, h),
                            ResizeMode::Scale => ops::resize_nearest(src, w, h),
                            ResizeMode::Crop => ops::crop_pad(src, w, h, anchor.0, anchor.1),
                        };
                        let (ow, oh) = (d.buf.w.max(1), d.buf.h.max(1));
                        let frame = match mode {
                            ResizeMode::Crop => ((1.0, 1.0), ((w - ow) * anchor.0 / 2, (h - oh) * anchor.1 / 2)),
                            _ => ((w as f32 / ow as f32, h as f32 / oh as f32), (0, 0)),
                        };
                        self.reshape_canvas(d, ("scale", "Resize canvas"), layers::Remap::framed(frame.0, frame.1), resize);
                    }
                }
                if answer.waiting() {
                    next = Some(Dialog::Resize { w, h, mode, anchor, keep_shape });
                }
            }
            Dialog::Rename { id, mut name } => {
                let answer = dialog::ask_text(ctx, "Rename canvas", &mut name, "Name", "Rename");
                if answer == Answer::Main {
                    super::gallery::rename(cx, id, &name);
                }
                if answer.waiting() {
                    next = Some(Dialog::Rename { id, name });
                }
            }
            Dialog::Delete { id } => {
                let nm = cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
                let question =
                    format!("Delete \"{nm}\"? Materials using it lose their texture. You can restore it from the canvas list for 30 days.");
                let answer = dialog::confirm(ctx, "Delete canvas", question, "Delete");
                if answer == Answer::Main {
                    let front = self.with_front(doc);
                    let tab = self.canvases.open.iter().position(|o| *o == id);
                    self.take_out(cx, vec![super::trash::Gone { id, tab }]);
                    *doc = front.and_then(|id| self.canvases.docs.remove(&id));
                }
                if answer.waiting() {
                    next = Some(Dialog::Delete { id });
                }
            }
            Dialog::DeleteTemplate { path, name } => {
                let question = format!("Delete the template \"{name}\" for good? Nodes made from it stay on their boards.");
                let answer = dialog::Dialog::new("Delete template").main("Delete for good").icon("delete").destroys().show(ctx, |ui, _| {
                    ui.label(question);
                });
                if answer == Answer::Main
                    && let Err(e) = templates::remove(&path)
                {
                    notify(Level::Error, format!("Could not delete the template: {e:#}"));
                }
                if answer.waiting() {
                    next = Some(Dialog::DeleteTemplate { path, name });
                }
            }
            Dialog::ReplaceTemplate(t) => {
                let question = format!("You have a template called \"{}\". Replace it with this group? The old one is lost.", t.name);
                let answer =
                    dialog::Dialog::new("Replace template").main("Replace template").icon("replace").destroys().show(ctx, |ui, _| {
                        ui.label(question);
                    });
                if answer == Answer::Main {
                    self.keep_template(&t);
                }
                if answer.waiting() {
                    next = Some(Dialog::ReplaceTemplate(t));
                }
            }
            Dialog::Forget { id } => {
                let Some(name) = self.canvases.trash.get(&id).map(|t| t.about.name.clone()) else { return };
                let question = format!("Delete \"{name}\" for good? It cannot be restored.");
                let answer = dialog::Dialog::new("Delete for good").main("Delete for good").icon("delete").destroys().show(ctx, |ui, _| {
                    ui.label(question);
                });
                if answer == Answer::Main {
                    self.canvases.trash.remove(&id);
                    self.canvases.used.remove(&id);
                    self.canvases.was_at.remove(&id);
                }
                if answer.waiting() {
                    next = Some(Dialog::Forget { id });
                }
            }
            Dialog::Import { mut name, img, mut into, mut w, mut h, layered, mut smooth, tags } => {
                // Into a canvas the picture always becomes a new layer at the canvas's size, scaled to fit with its
                // shape kept; the canvas is never resized (QA F1, F2).
                let canvas = doc.as_ref().map(|d| (d.buf.w, d.buf.h));
                into &= canvas.is_some();
                let form = dialog::Dialog::new("Import").main("Import").tip("Bring the picture in").room(crate::theme::ROW_H);
                let answer = form.show(ctx, |ui, _| {
                    ui.horizontal(|ui| {
                        name_icon(ui);
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut name).hint_text("Imported").desired_width(f32::INFINITY));
                    });
                    // With no canvas open there is only one choice, so no control is shown.
                    if canvas.is_some() {
                        crate::theme::segmented_icons(
                            ui,
                            &mut into,
                            &[
                                (false, "plus", "As new canvas", "Open the picture as a canvas of its own"),
                                (
                                    true,
                                    "layers",
                                    "Layer in this canvas",
                                    "A new layer the size of this canvas, the picture scaled to fit it; the canvas keeps its size",
                                ),
                            ],
                        );
                    }
                    let (tw, th) = match canvas.filter(|_| into) {
                        Some((cw, ch)) => fit_size(img.w, img.h, cw, ch, true),
                        None => {
                            size_ui(ui, &mut w, &mut h);
                            if crate::theme::btn_icon(ui, "reset", "Source size")
                                .on_hover_text("The picture's own size, shrunk to fit if it is too big")
                                .clicked()
                            {
                                (w, h) = fit_size(img.w, img.h, max, max, false);
                            }
                            (w, h)
                        }
                    };
                    ui.label(
                        egui::RichText::new(format!("{} × {} px, placed at {tw} × {th} px", img.w, img.h)).color(crate::theme::TEXT_MUTED),
                    );
                    if (tw, th) != (img.w, img.h) {
                        crate::theme::segmented_icons(
                            ui,
                            &mut smooth,
                            &[
                                (true, "blend", "Scale smooth", "Bicubic: soft edges, for photos and paintings"),
                                (false, "paint", "Scale pixels", "Keeps hard pixel edges, for pixel art"),
                            ],
                        );
                    }
                });
                if answer == Answer::Main {
                    let named = Some(name.trim()).filter(|n| !n.is_empty()).unwrap_or("Imported");
                    match (into, doc.as_mut()) {
                        (true, Some(d)) => {
                            // An open adjustment or transform would take the new layer's pixels into its step.
                            self.settle(d);
                            let out = fit_into(&img, d.buf.w, d.buf.h, smooth);
                            d.stack.add(&mut d.buf, Some(out.d), Some(named.to_string()));
                            Self::mark_changed(d);
                        }
                        _ => {
                            let (w, h) = (w.clamp(new_texture::MIN_SIDE, max), h.clamp(new_texture::MIN_SIDE, max));
                            let out = scaled(&img, w, h, smooth);
                            let id = self.add_tex(cx, named, w, h, out.d);
                            // The picture's print size and linear-data mark come with it (QA F6).
                            if let Some(t) = tags {
                                cx.shared.set_texture_tags(id, t);
                            }
                            if let Some(l) = layered.as_ref().filter(|_| (w, h) == (img.w, img.h))
                                && let Ok(Some(made)) = l.0.save(&l.1)
                            {
                                self.keep_layers(cx, id, made);
                            }
                            self.park(doc);
                        }
                    }
                }
                if answer.waiting() {
                    next = Some(Dialog::Import { name, img, into, w, h, layered, smooth, tags });
                }
            }
        }
        self.dialog = next;
    }
}

/// A small icon in front of a dialog row, in place of the word Name.
fn name_icon(ui: &mut egui::Ui) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
    crate::theme::glyph(ui.painter(), "pen", rect.center(), crate::theme::GROUP_5);
    resp.on_hover_text("Name");
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/dialogs/tests.rs"]
mod tests;

impl Paint {
    /// Name, size and timelapse on the left; the replay and its export on the right. Gives whether Resize was pressed
    /// and whether the name field was left.
    fn canvas_settings(&mut self, ui: &mut egui::Ui, d: &Doc, cx: &TabCtx, name: &mut String) -> (bool, bool) {
        let (mut resize, mut named) = (false, false);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                // As wide as a side dock, so its rows line up as a panel's do.
                ui.set_width(crate::theme::size::DOCK_SIDE.min);
                crate::theme::section(ui, "Canvas");
                crate::theme::kit::PropRow::new("Name").show(ui, |ui| {
                    let field = crate::theme::kit::TextEdit::singleline(name).desired_width(f32::INFINITY);
                    named = ui.add(field).lost_focus();
                });
                crate::theme::kit::PropRow::new("Size").show(ui, |ui| {
                    crate::theme::kit::shown_value(ui, &format!("{} × {} px", d.buf.w, d.buf.h), false);
                });
                crate::theme::kit::PropRow::new("").show(ui, |ui| {
                    let width = ui.available_width();
                    resize = crate::theme::btn_icon_wide(ui, "scale", "Resize…", width).on_hover_text("Resize every layer").clicked();
                });
                crate::theme::section(ui, "Timelapse");
                self.timelapse_record(ui, d.id);
                self.timelapse_others(ui, d.id, cx);
            });
            // Room for both columns' section bands, which reach INSET past their column.
            ui.add_space(2.0 * crate::theme::size::INSET);
            ui.vertical(|ui| {
                crate::theme::section(ui, "Replay");
                self.timelapse_player(ui, d.id);
                self.timelapse_exports(ui, d.id, cx);
            });
        });
        (resize, named)
    }
}
