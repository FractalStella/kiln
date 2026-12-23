//! The settings of the chosen character: its name, its colour and the portraits of its moods.
use super::*;
use crate::theme::{self, kit, text};
use crate::ui::dialog::Dialog;

fn parse_hex(s: &str) -> [u8; 3] {
    canvas::hex_color(s).map(|c| [c.r(), c.g(), c.b()]).unwrap_or([232, 64, 12])
}

impl DialogueTab {
    pub(super) fn character_ui(&mut self, ui: &mut egui::Ui, ci: usize, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        let mut ch = false;
        let mut remove_char = false;
        let mut remove_portrait = None;
        let mut edit_portrait: Option<u32> = None;
        let cid = self.d.characters[ci].id.clone();
        {
            let c = &mut self.d.characters[ci];
            let n_portraits = c.portraits.len();
            theme::section(ui, "Character");
            ch |= kit::prop_row(ui, "Name", "", |ui| ui.add(kit::TextEdit::singleline(&mut c.name))).changed();
            kit::prop_row(ui, "Colour", "The colour of the name where they speak", |ui| {
                let mut rgb = parse_hex(&c.color);
                if crate::ui::colour::button(ui, &mut rgb).changed() {
                    c.color = crate::util::color::rgb_hex(rgb);
                    ch = true;
                }
            });
            theme::section(ui, "Portraits");
            let cols = ((ui.available_width() / 82.0) as usize).max(1);
            egui::Grid::new("dlg_portraits").num_columns(cols).spacing([6.0, 6.0]).show(ui, |ui| {
                for (i, p) in c.portraits.iter_mut().enumerate() {
                    ui.vertical(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), egui::Sense::hover());
                        ui.painter().rect_filled(r, 0.0, theme::BAR);
                        if let Some(t) = p.tex.and_then(|t| self.images.tex(&ctx, t)) {
                            ui.painter().image(t, r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
                        }
                        ui.add(kit::TextEdit::singleline(&mut p.name).desired_width(72.0)).changed().then(|| ch = true);
                        ui.vertical(|ui| {
                            if ui
                                .add_enabled(n_portraits > 1, kit::Button::new("remove").small())
                                .on_disabled_hover_text("The last one has to stay")
                                .on_hover_text(if n_portraits > 1 {
                                    "Remove this portrait"
                                } else {
                                    "A character keeps at least one portrait slot"
                                })
                                .clicked()
                            {
                                remove_portrait = Some(i);
                            }
                            if ui
                                .add_enabled(p.tex.is_some(), kit::Button::new("Paint").small())
                                .on_disabled_hover_text("This portrait has no picture yet")
                                .on_hover_text("Edit this portrait in the Paint tab")
                                .clicked()
                            {
                                edit_portrait = p.tex;
                            }
                        });
                    });
                    if (i + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        }
        if let Some(t) = edit_portrait {
            self.edit_in_paint(t, cx);
        }
        if let Some(i) = remove_portrait {
            let ps = &mut self.d.characters[ci].portraits;
            if ps.len() > 1 {
                ps.remove(i);
                ch = true;
            }
        }
        ui.horizontal_wrapped(|ui| {
            if theme::btn(ui, "Add from textures…").clicked() {
                self.pick = Some(PickTex { name: "happy".into(), sel: None });
            }
            if theme::btn(ui, "Import image…").clicked() {
                crate::ui::files::pick_many("dlg_portraits", || crate::ui::files::Dialog::new().add_filter("images", &crate::imgfmt::EXTS));
            }
            if let Some(ps) = crate::ui::files::take_many("dlg_portraits") {
                let n = self.import_images(&cid, ps, cx);
                self.status = crate::pl(format!("Imported {n} portrait(s)"));
            }
            if theme::btn(ui, "Placeholder").clicked() {
                self.placeholder(&cid, cx);
            }
            if theme::btn(ui, "Delete character").clicked() {
                remove_char = true;
            }
        });
        if remove_char {
            self.d.characters.remove(ci);
            for g in &mut self.d.graphs {
                for n in &mut g.nodes {
                    if n.speaker == cid {
                        n.speaker.clear();
                    }
                }
            }
            self.fix_refs();
            self.mark_struct();
            self.commit_now();
        } else if ch {
            self.dirty = true;
        }
        if self.pick.is_some() {
            let answer = Dialog::new("Add expression").main("Add").show(&ctx, |ui, buttons| {
                let p = self.pick.as_mut().unwrap();
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.add(kit::TextEdit::singleline(&mut p.name).desired_width(f32::INFINITY));
                });
                egui::ScrollArea::vertical().max_height(220.0).min_scrolled_height(220.0).show(ui, |ui| {
                    for (i, t) in cx.shared.textures.iter().enumerate() {
                        if kit::selectable_label(ui, p.sel == Some(i), format!("{} ({}px)", t.name, t.w)).clicked() {
                            p.sel = Some(i);
                        }
                    }
                    if cx.shared.textures.is_empty() {
                        ui.label(RichText::new("No shared textures yet - draw some in Paint, or use Import image.").color(DIM));
                    }
                });
                ui.label(RichText::new("32-128 px square pixel art works well.").size(text::SMALL).color(DIM));
                buttons.off_when(p.sel.is_none(), "Pick a picture first");
            });
            if answer == Answer::Main {
                let p = self.pick.take().unwrap();
                if let Some(t) = p.sel.and_then(|i| cx.shared.textures.get(i)) {
                    let id = self.images.add(&t.name, t.w, t.h, (*t.rgba).clone());
                    let nm = if p.name.trim().is_empty() { "expr".to_string() } else { p.name.trim().to_string() };
                    if let Some(ch) = self.d.characters.iter_mut().find(|c| c.id == cid) {
                        if let Some(e) = ch.portraits.iter_mut().find(|q| q.tex.is_none() && q.name == nm) {
                            e.tex = Some(id);
                        } else {
                            ch.portraits.push(Portrait { name: nm, tex: Some(id) });
                        }
                    }
                    self.mark_struct();
                    self.commit_now();
                }
            } else if answer == Answer::Cancel {
                self.pick = None;
            }
        }
    }
}
