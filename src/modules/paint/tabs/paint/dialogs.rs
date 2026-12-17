//! Paint's modal dialogs.
use super::*;

/// A 3x3 grid of cells: the one picked is the part of the picture a crop keeps. Each cell is a small square.
fn anchor_grid(ui: &mut egui::Ui, anchor: &mut (i32, i32)) {
    const CELL: f32 = 18.0;
    const CORNER: f32 = 3.0;
    egui::Grid::new("paint_resize_anchor").spacing([crate::theme::SPACE_XS; 2]).show(ui, |ui| {
        for ay in 0..3 {
            for ax in 0..3 {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(CELL, CELL), egui::Sense::click());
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

impl Paint {
    pub(super) fn dialogs(&mut self, ctx: &egui::Context, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        let Some(dlg) = self.dialog.take() else { return };
        if crate::theme::esc(ctx) {
            return;
        }
        let mut keep = true;
        let mut next: Option<Dialog> = None;
        let win =
            |t: &str| egui::Window::new(t.to_string()).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]);
        let size_ui = |ui: &mut egui::Ui, w: &mut i32, h: &mut i32| {
            ui.horizontal(|ui| {
                ui.label("Width");
                ui.add(crate::theme::drag_value(w).range(new_texture::MIN_SIDE..=new_texture::MAX_SIDE));
                ui.label("Height");
                ui.add(crate::theme::drag_value(h).range(new_texture::MIN_SIDE..=new_texture::MAX_SIDE));
            });
            ui.horizontal(|ui| {
                for n in [16, 32, 64, 128, 256, 512, 1024, 2048, 4096, new_texture::MAX_SIDE] {
                    if crate::theme::small(ui, format!("{n}")).clicked() {
                        *w = n;
                        *h = n;
                    }
                }
            });
        };
        match dlg {
            Dialog::New(mut form) => match form.window(ctx, self.c1, self.c2, cx.rs.device.limits().max_texture_dimension_2d) {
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
                        self.docs.insert(id, self.doc_from(id, rev, stack, live));
                    }
                    self.park(doc);
                }
            },
            Dialog::Resize { mut w, mut h, mut mode, mut anchor } => {
                win("Resize canvas").show(ctx, |ui| {
                    size_ui(ui, &mut w, &mut h);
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
                        if crate::theme::btn(ui, "Resize").clicked() {
                            keep = false;
                            if let Some(d) = doc.as_mut() {
                                let resize = |src: &Img| match mode {
                                    ResizeMode::Smooth => ops::resize_bicubic(src, w, h),
                                    ResizeMode::Scale => ops::resize_nearest(src, w, h),
                                    ResizeMode::Crop => ops::crop_pad(src, w, h, anchor.0, anchor.1),
                                };
                                for b in d.stack.stored_bufs() {
                                    let out = resize(&b.crop(b.full()));
                                    b.replace_all(out.w, out.h, out.d);
                                }
                                let out = resize(&d.buf.crop(d.buf.full()));
                                d.buf.replace_all(out.w, out.h, out.d);
                                d.stack.wrote();
                                self.sel = None;
                                self.fit_pending = true;
                                Self::mark_changed(d);
                            }
                        }
                    });
                });
                if keep {
                    next = Some(Dialog::Resize { w, h, mode, anchor });
                }
            }
            Dialog::Rename { id, mut name } => {
                win("Rename canvas").show(ctx, |ui| {
                    let r = ui.text_edit_singleline(&mut name);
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
                            self.docs.remove(&id);
                            self.thumbs.remove(&id);
                            self.anims.remove(&id);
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
            Dialog::Export { mut name, mut fmt, mut quality, mut colour } => {
                win("Export").show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        row_icon(ui, "pen");
                        ui.add(egui::TextEdit::singleline(&mut name).hint_text("my_picture").desired_width(f32::INFINITY));
                    });
                    ui.horizontal(|ui| {
                        for f in file_formats::ExportFmt::ALL {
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
                    // Colour profile and depth (QA-0209).
                    if fmt.has_profile() {
                        ui.horizontal(|ui| {
                            row_icon(ui, "filter");
                            egui::ComboBox::from_id_salt("paint_export_space").selected_text(colour.space.label()).show_ui(ui, |ui| {
                                for s in crate::util::colour_space::Space::ALL {
                                    ui.selectable_value(&mut colour.space, s, s.label());
                                }
                            });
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
                            self.export_pick = (fmt, quality, colour);
                            if let Some(d) = doc.as_ref() {
                                let tags = cx.shared.texture(d.id).map(|t| t.tags).unwrap_or_default();
                                let n = name.trim();
                                self.export_as(d, if n.is_empty() { "texture" } else { n }, fmt, quality, tags, colour);
                            }
                        }
                    });
                });
                if keep {
                    next = Some(Dialog::Export { name, fmt, quality, colour });
                }
            }
            Dialog::Import { mut name, img, mut into, mut w, mut h, layered } => {
                win("Import").show(ctx, |ui| {
                    ui.label(format!("Source {}x{} - scaled with nearest-neighbour.", img.w, img.h));
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        ui.text_edit_singleline(&mut name);
                    });
                    ui.horizontal(|ui| {
                        if crate::theme::icon_text_button(ui, "plus", "As new canvas", !into, "Open the picture as a canvas of its own")
                            .clicked()
                        {
                            into = false;
                        }
                        if crate::theme::enabled_group(ui, doc.is_some(), "No canvas is open", |ui| {
                            crate::theme::icon_text_button(
                                ui,
                                "layers",
                                "Into current canvas",
                                into,
                                "Add the picture as a layer of this canvas",
                            )
                        })
                        .inner
                        .clicked()
                        {
                            into = true;
                        }
                    });
                    size_ui(ui, &mut w, &mut h);
                    if crate::theme::btn_icon(ui, "fit", crate::theme::GROUP_6, "Source size").clicked() {
                        w = img.w.clamp(new_texture::MIN_SIDE, new_texture::MAX_SIDE);
                        h = img.h.clamp(new_texture::MIN_SIDE, new_texture::MAX_SIDE);
                    }
                    ui.horizontal(|ui| {
                        if crate::theme::btn_icon(ui, "close", crate::theme::TEXT_SECONDARY, "Cancel").clicked() {
                            keep = false;
                        }
                        if crate::theme::btn(ui, "Import").clicked() {
                            keep = false;
                            let (w, h) = (
                                w.clamp(new_texture::MIN_SIDE, new_texture::MAX_SIDE),
                                h.clamp(new_texture::MIN_SIDE, new_texture::MAX_SIDE),
                            );
                            let out = if (w, h) == (img.w, img.h) { img.clone() } else { ops::resize_nearest(&img, w, h) };
                            match (into, doc.as_mut()) {
                                (true, Some(d)) => {
                                    if (w, h) == (d.buf.w, d.buf.h) {
                                        // A new layer with the picture in the transform box, to place and size (QA-0158).
                                        d.stack.add(&mut d.buf, None, Some(name.trim().to_string()));
                                        self.place_import(d, out);
                                    } else {
                                        d.buf.replace_all(w, h, out.d);
                                        d.stack.wrote();
                                        d.stack.same_size(w, h);
                                        self.sel = None;
                                        self.fit_pending = true;
                                    }
                                    Self::mark_changed(d);
                                }
                                _ => {
                                    let id = self.add_tex(cx, name.trim(), w, h, out.d);
                                    if let Some(l) = layered.as_ref().filter(|_| (w, h) == (img.w, img.h))
                                        && let Some(made) = l.0.save(&l.1)
                                    {
                                        self.kept.insert(id, made);
                                    }
                                    self.park(doc);
                                }
                            }
                        }
                    });
                });
                if keep {
                    next = Some(Dialog::Import { name, img, into, w, h, layered });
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
