//! Paint's modal dialogs.
use super::*;

/// A 3x3 grid of cells: the one picked is the part of the picture a crop keeps. Each cell is a small square.
fn anchor_grid(ui: &mut egui::Ui, anchor: &mut (i32, i32)) {
    const CELL: f32 = 18.0;
    const CORNER: f32 = 3.0;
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
                let fill = if on {
                    crate::theme::ACCENT
                } else if resp.hovered() {
                    crate::theme::a(crate::theme::ACCENT, 80)
                } else {
                    crate::theme::CONTROL
                };
                ui.painter().rect_filled(rect, CORNER, fill);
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
/// The Export window's sizes, for pixel art that must stay crisp where it is shown bigger.
const EXPORT_TIMES: [(u32, &str, &str); 4] = [
    (1, "1x", "The canvas's own size"),
    (2, "2x", "Twice as big, every pixel a hard square"),
    (4, "4x", "Four times as big, every pixel a hard square"),
    (8, "8x", "Eight times as big, every pixel a hard square"),
];
/// The longest side an enlarged export may have: past it the picture alone takes a gigabyte of memory.
const MAX_EXPORT_SIDE: i32 = 16384;

/// The size typed as `now` (it was `before`) with the shape of a `was` canvas: the side that changed leads.
fn same_shape(was: (i32, i32), before: (i32, i32), now: (i32, i32)) -> (i32, i32) {
    let other = |side: i32, from: i32, to: i32| ((side as f64 * to as f64 / from.max(1) as f64).round() as i32).max(1);
    if now.0 != before.0 {
        (now.0, other(now.0, was.0, was.1))
    } else if now.1 != before.1 {
        (other(now.1, was.1, was.0), now.1)
    } else {
        now
    }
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
        if crate::theme::esc(ctx) {
            return;
        }
        let mut keep = true;
        let mut next: Option<Dialog> = None;
        let max = self.max_side();
        let win = |t: &str| crate::theme::dialog_window(t.to_string(), crate::theme::MODAL_W);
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
                win("Resize canvas").show(ctx, |ui| {
                    let was = doc.as_ref().map_or((w, h), |d| (d.buf.w, d.buf.h));
                    let before = (w, h);
                    size_ui(ui, &mut w, &mut h);
                    // Cropping cuts or adds edges, so there each side stands alone.
                    if mode != ResizeMode::Crop {
                        if keep_shape {
                            (w, h) = same_shape(was, before, (w, h));
                        }
                        ui.horizontal(|ui| {
                            crate::theme::chip_toggle(ui, &mut keep_shape, "Keep shape").on_hover_text("Width and height change together");
                            for percent in RESIZE_PERCENTS {
                                let tip = format!("{percent} % of the canvas as it is now");
                                if crate::theme::quiet_button(ui, &format!("{percent} %"), &tip).clicked() {
                                    (w, h) = (was.0 * percent / 100, was.1 * percent / 100);
                                }
                            }
                        });
                    }
                    crate::theme::segmented_icons(
                        ui,
                        &mut mode,
                        &[
                            (ResizeMode::Smooth, "blend", "Scale smooth", "Scale the picture with smooth resampling"),
                            (ResizeMode::Scale, "paint", "Scale pixels", "Scale the picture keeping hard pixels (nearest)"),
                            (ResizeMode::Crop, "fit", "Crop or pad", "Keep the pixels as they are: cut the edges or add room"),
                        ],
                    );
                    if mode == ResizeMode::Crop {
                        anchor_grid(ui, &mut anchor);
                    }
                    ui.horizontal(|ui| {
                        if crate::theme::btn_icon(ui, "close", crate::theme::TEXT_SECONDARY, "Cancel").clicked() {
                            keep = false;
                        }
                        if crate::theme::primary_button(ui, "fit", "Resize", "Resize every layer to this size").clicked() {
                            keep = false;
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
                                self.reshape_canvas(d, ("fit", "Resize canvas"), Some(frame), resize);
                            }
                        }
                    });
                });
                if keep {
                    next = Some(Dialog::Resize { w, h, mode, anchor, keep_shape });
                }
            }
            Dialog::Rename { id, mut name } => {
                win("Rename canvas").show(ctx, |ui| {
                    let r = crate::theme::kit::text_edit_singleline(ui, &mut name);
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if !enter {
                        r.request_focus();
                    }
                    let mut ok = enter;
                    ui.horizontal(|ui| {
                        if crate::theme::btn_icon(ui, "close", crate::theme::TEXT_SECONDARY, "Cancel").clicked() {
                            keep = false;
                        }
                        if crate::theme::btn(ui, "Rename").clicked() {
                            ok = true;
                        }
                    });
                    if ok {
                        keep = false;
                        if !name.trim().is_empty() {
                            if let Some(t) = cx.shared.textures.iter_mut().find(|t| t.id == id) {
                                t.name = name.trim().to_string();
                            }
                        }
                    }
                });
                if keep {
                    next = Some(Dialog::Rename { id, name });
                }
            }
            Dialog::Delete { id } => {
                let nm = cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
                win("Delete canvas").show(ctx, |ui| {
                    ui.label(format!("Delete \"{nm}\"? Materials using it lose their texture."));
                    ui.horizontal(|ui| {
                        if crate::theme::btn_icon(ui, "close", crate::theme::TEXT_SECONDARY, "Cancel").clicked() {
                            keep = false;
                        }
                        if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER)).clicked() {
                            keep = false;
                            cx.shared.textures.retain(|t| t.id != id);
                            self.canvases.docs.remove(&id);
                            self.canvases.thumbs.remove(&id);
                            self.canvases.anims.remove(&id);
                            if doc.as_ref().is_some_and(|d| d.id == id) {
                                *doc = None;
                            }
                        }
                    });
                });
                if keep {
                    next = Some(Dialog::Delete { id });
                }
            }
            Dialog::Export { mut name, mut fmt, mut quality, mut colour, mut times } => {
                // Linear data (normal maps, masks) is never converted, so it has no profile to pick (QA F5).
                let linear = doc.as_ref().and_then(|d| cx.shared.texture(d.id)).is_some_and(|t| t.tags.linear);
                let frames = doc.as_ref().map_or(0, |d| d.stack.frames().len());
                // The last export was an animation and this canvas has none.
                if frames < 2 && fmt.has_frames() {
                    fmt = file_formats::ExportFmt::Png;
                }
                win("Export").show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        row_icon(ui, "pen");
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut name).hint_text("my_picture").desired_width(f32::INFINITY));
                    });
                    ui.horizontal(|ui| {
                        for f in file_formats::ExportFmt::ALL.into_iter().filter(|f| frames > 1 || !f.has_frames()) {
                            if crate::theme::icon_text_button(ui, f.glyph(), f.label(), fmt == f, f.tip()).clicked() {
                                fmt = f;
                            }
                        }
                    });
                    if fmt.has_quality() {
                        let mut q = f32::from(quality);
                        ui.add(
                            crate::theme::BarSlider::new(&mut q, 1.0..=100.0, "Quality")
                                .icon("sparkle", crate::theme::GROUP_5)
                                .suffix(" %"),
                        );
                        quality = q.round() as u8;
                    }
                    let longest = doc.as_ref().map_or(1, |d| {
                        let across = if fmt == file_formats::ExportFmt::Sheet { frames as i32 } else { 1 };
                        (d.buf.w * across).max(d.buf.h)
                    });
                    // A canvas grown since the last export may no longer fit the size kept from it.
                    if longest * times as i32 > MAX_EXPORT_SIDE {
                        times = 1;
                    }
                    if fmt.has_times() {
                        let fits = EXPORT_TIMES.into_iter().filter(|(n, ..)| longest * *n as i32 <= MAX_EXPORT_SIDE);
                        let sizes: Vec<_> = fits.collect();
                        if sizes.len() > 1 {
                            crate::theme::segmented(ui, &mut times, &sizes);
                        }
                    }
                    // Colour profile and depth (QA-0209).
                    if fmt.has_profile() && (!linear || fmt.has_deep()) {
                        ui.horizontal(|ui| {
                            if !linear {
                                row_icon(ui, "filter");
                                crate::theme::kit::ComboBox::from_id_salt("paint_export_space")
                                    .selected_text(colour.space.label())
                                    .show_ui(ui, |ui| {
                                        for s in crate::util::colour_space::Space::ALL {
                                            crate::theme::kit::selectable_value(ui, &mut colour.space, s, s.label());
                                        }
                                    });
                            }
                            if fmt.has_deep() {
                                crate::theme::chip_toggle(ui, &mut colour.deep, "16-bit");
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        if crate::theme::btn_icon(ui, "close", crate::theme::TEXT_SECONDARY, "Cancel").clicked() {
                            keep = false;
                        }
                        if crate::theme::primary_button(ui, "export", "Export", "Choose where to save the file").clicked() {
                            keep = false;
                            self.canvases.export_pick = (fmt, quality, colour, times);
                            if let Some(d) = doc.as_mut() {
                                let tags = cx.shared.texture(d.id).map(|t| t.tags).unwrap_or_default();
                                let n = name.trim();
                                self.export_as(d, if n.is_empty() { "texture" } else { n }, fmt, quality, tags, colour, times);
                            }
                        }
                    });
                });
                if keep {
                    next = Some(Dialog::Export { name, fmt, quality, colour, times });
                }
            }
            Dialog::Import { mut name, img, mut into, mut w, mut h, layered, mut smooth, tags } => {
                // Into a canvas the picture always becomes a new layer at the canvas's size, scaled to fit with its
                // shape kept; the canvas is never resized (QA F1, F2).
                let canvas = doc.as_ref().map(|d| (d.buf.w, d.buf.h));
                into &= canvas.is_some();
                win("Import").show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        row_icon(ui, "pen");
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
                            if crate::theme::btn_icon(ui, "fit", crate::theme::GROUP_6, "Source size")
                                .on_hover_text("The picture's own size, shrunk to fit if it is too big")
                                .clicked()
                            {
                                (w, h) = fit_size(img.w, img.h, max, max, false);
                            }
                            (w, h)
                        }
                    };
                    ui.label(
                        egui::RichText::new(format!("{} x {} px, placed at {tw} x {th} px", img.w, img.h)).color(crate::theme::TEXT_MUTED),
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
                    ui.horizontal(|ui| {
                        if crate::theme::btn_icon(ui, "close", crate::theme::TEXT_SECONDARY, "Cancel").clicked() {
                            keep = false;
                        }
                        if crate::theme::primary_button(ui, "import", "Import", "Bring the picture in").clicked() {
                            keep = false;
                            match (into, doc.as_mut()) {
                                (true, Some(d)) => {
                                    // An open adjustment or transform would take the new layer's pixels into its step.
                                    self.adjust_cancel(d);
                                    self.xform_commit(d);
                                    let out = fit_into(&img, d.buf.w, d.buf.h, smooth);
                                    let n = name.trim();
                                    d.stack.add(&mut d.buf, Some(out.d), Some(if n.is_empty() { "Imported" } else { n }.to_string()));
                                    Self::mark_changed(d);
                                }
                                _ => {
                                    let (w, h) = (w.clamp(new_texture::MIN_SIDE, max), h.clamp(new_texture::MIN_SIDE, max));
                                    let out = scaled(&img, w, h, smooth);
                                    let id = self.add_tex(cx, name.trim(), w, h, out.d);
                                    // The picture's print size and linear-data mark come with it (QA F6).
                                    if let Some(t) = tags {
                                        cx.shared.set_texture_tags(id, t);
                                    }
                                    if let Some(l) = layered.as_ref().filter(|_| (w, h) == (img.w, img.h))
                                        && let Ok(Some(made)) = l.0.save(&l.1)
                                    {
                                        self.canvases.kept.insert(id, made);
                                    }
                                    self.park(doc);
                                }
                            }
                        }
                    });
                });
                if keep {
                    next = Some(Dialog::Import { name, img, into, w, h, layered, smooth, tags });
                }
            }
        }
        self.dialog = next;
    }
}

/// A small icon in front of a dialog row, in place of its word.
fn row_icon(ui: &mut egui::Ui, id: &str) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
    crate::theme::glyph(ui.painter(), id, rect.center(), crate::theme::GROUP_5);
    resp.on_hover_text(match id {
        "pen" => "Name",
        _ => "Colour profile",
    });
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/dialogs/tests.rs"]
mod tests;
