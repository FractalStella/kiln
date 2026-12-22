// Markdown drawn in egui (Notes, Mind, Scribe); parsing is formats/md.rs.
use crate::formats::md::{Block, spans};
use crate::theme;
use eframe::egui::{self, Color32};

#[derive(Clone, Copy)]
pub struct Look {
    pub size: f32,
    pub ink: Color32,
    pub soft: Color32,
    pub accent: Color32,
    pub panel: Color32,
}
fn job(text: &str, size: f32, strong: bool, slanted: bool, k: &Look, width: f32) -> egui::text::LayoutJob {
    let mut j = egui::text::LayoutJob::default();
    j.wrap.max_width = width;
    for (t, f) in spans(text) {
        let family = if f & 4 != 0 {
            egui::FontFamily::Monospace
        } else if strong || f & 1 != 0 {
            theme::semibold()
        } else {
            egui::FontFamily::Proportional
        };
        j.append(
            &t,
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::new(size, family),
                color: k.ink,
                italics: slanted || f & 2 != 0,
                background: if f & 4 != 0 { k.panel } else { Color32::TRANSPARENT },
                ..Default::default()
            },
        );
    }
    j
}
const HEAD: [f32; 6] = [2.0, 1.55, 1.25, 1.1, 1.0, 1.0];
pub fn show(ui: &mut egui::Ui, blocks: &[Block], k: &Look) {
    show_rich(ui, blocks, k, &mut |_| None);
}
pub fn show_rich(
    ui: &mut egui::Ui,
    blocks: &[Block],
    k: &Look,
    picture: &mut dyn FnMut(&str) -> Option<egui::TextureHandle>,
) -> Option<usize> {
    let (mut clicked, mut tasks, mut tables) = (None, 0usize, 0usize);
    let s = k.size;
    // Its own left-to-right column: inside `ui.columns` egui would justify every line.
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(s * 0.4, 0.0);
        for b in blocks {
            match b {
                Block::Heading(l, t) => {
                    let hs = s * HEAD[(*l as usize).clamp(1, 6) - 1];
                    ui.add_space(hs * 0.3);
                    let w = ui.available_width();
                    ui.label(job(t, hs, true, false, k, w));
                    ui.add_space(hs * 0.25);
                }
                Block::Para(t) => {
                    let w = ui.available_width();
                    ui.label(job(t, s, false, false, k, w));
                    ui.add_space(s * 0.6);
                }
                Block::Bullet(ind, t) => {
                    ui.horizontal_top(|ui| {
                        ui.add_space(s * (0.3 + 1.3 * *ind as f32));
                        ui.label(egui::RichText::new("•").size(s).color(k.accent));
                        let w = ui.available_width();
                        ui.label(job(t, s, false, false, k, w));
                    });
                    ui.add_space(s * 0.3);
                }
                Block::Numbered(ind, n, t) => {
                    ui.horizontal_top(|ui| {
                        ui.add_space(s * (0.3 + 1.3 * *ind as f32));
                        ui.label(egui::RichText::new(format!("{n}.")).size(s).color(k.accent));
                        let w = ui.available_width();
                        ui.label(job(t, s, false, false, k, w));
                    });
                    ui.add_space(s * 0.3);
                }
                Block::Quote(t) => {
                    egui::Frame::new().fill(k.panel).inner_margin(egui::Margin::symmetric((s * 0.8) as i8, (s * 0.4) as i8)).show(
                        ui,
                        |ui| {
                            let w = ui.available_width();
                            ui.label(job(t, s, false, true, k, w));
                        },
                    );
                    ui.add_space(s * 0.6);
                }
                Block::Code(t) => {
                    egui::Frame::new().fill(k.panel).corner_radius(4.0).inner_margin(egui::Margin::same((s * 0.6) as i8)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(egui::RichText::new(t).monospace().size(s * 0.9).color(k.ink));
                    });
                    ui.add_space(s * 0.6);
                }
                Block::Task(ind, done, t) => {
                    let nth = tasks;
                    tasks += 1;
                    ui.horizontal_top(|ui| {
                        ui.add_space(s * (0.3 + 1.3 * *ind as f32));
                        let mut on = *done;
                        if crate::theme::kit::checkbox(ui, &mut on, "").changed() {
                            clicked = Some(nth);
                        }
                        let w = ui.available_width();
                        let mut j = job(t, s, false, false, k, w);
                        if *done {
                            for f in &mut j.sections {
                                f.format.strikethrough = egui::Stroke::new(1.0, k.ink.gamma_multiply(0.6));
                                f.format.color = k.ink.gamma_multiply(0.6);
                            }
                        }
                        ui.label(j);
                    });
                    ui.add_space(s * 0.3);
                }
                Block::Table(rows) => {
                    tables += 1;
                    let cols = rows.first().map_or(0, Vec::len).max(1);
                    let w = ((ui.available_width() - 16.0) / cols as f32 - 14.0).clamp(40.0, 320.0);
                    egui::Frame::new().stroke(egui::Stroke::new(1.0, k.soft)).corner_radius(4.0).inner_margin(egui::Margin::same(6)).show(
                        ui,
                        |ui| {
                            egui::ScrollArea::horizontal().id_salt(("md_table_scroll", tables)).show(ui, |ui| {
                                egui::Grid::new(("md_table", tables)).striped(true).spacing(egui::vec2(14.0, 6.0)).max_col_width(w).show(
                                    ui,
                                    |ui| {
                                        for (r, row) in rows.iter().enumerate() {
                                            for c in row {
                                                ui.label(job(c, s, r == 0, false, k, w));
                                            }
                                            ui.end_row();
                                        }
                                    },
                                );
                            });
                        },
                    );
                    ui.add_space(s * 0.6);
                }
                Block::Image(alt, src) => {
                    match picture(src) {
                        Some(t) => {
                            let sz = t.size_vec2();
                            let w = ui.available_width().min(sz.x);
                            ui.add(egui::Image::new(&t).fit_to_exact_size(egui::vec2(w, w * sz.y / sz.x.max(1.0))).corner_radius(4.0))
                                .on_hover_text(alt.as_str());
                        }
                        None => {
                            ui.label(egui::RichText::new(format!("[picture: {alt}]")).size(s * 0.9).color(k.ink.gamma_multiply(0.6)));
                        }
                    }
                    ui.add_space(s * 0.6);
                }
                Block::Rule => {
                    ui.add_space(s * 0.4);
                    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 0.0, k.soft);
                    ui.add_space(s * 0.8);
                }
            }
        }
    });
    clicked
}
