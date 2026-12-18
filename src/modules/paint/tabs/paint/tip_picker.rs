use crate::gfx::brush::model::Brush;
use crate::gfx::brush::settings::key;
use crate::gfx::brush::tips::{self, Mask};
use crate::modules::{Level, notify};
use crate::theme::{self, size};
use eframe::egui::{self, Rect, pos2, vec2};

const THUMB: f32 = 40.0;
const COLUMNS: usize = 4;
/// The computed circle that Hardness shapes; the built-in picture tips come after it.
const ROUND: &str = "Round (hardness)";

fn thumb(ctx: &egui::Context, key: &str, mask: impl FnOnce() -> Mask) -> egui::TextureId {
    let id = egui::Id::unique(("paint_tip_thumb", key));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t.id();
    }
    let m = mask().shrunk(64);
    let px: Vec<u8> = m.a.iter().flat_map(|v| [235, 228, 218, *v]).collect();
    let t = crate::ui::texture::upload(ctx, format!("paint_tip_{key}"), [m.w, m.h], &px, egui::TextureOptions::LINEAR);
    let tid = t.id();
    ctx.data_mut(|d| d.insert_temp(id, t));
    tid
}

fn tile(ui: &mut egui::Ui, tex: egui::TextureId, selected: bool, tip: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(THUMB, THUMB), egui::Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 4.0, if resp.hovered() { theme::HOVER } else { theme::BACKGROUND });
    p.image(tex, r.shrink(4.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
    if selected {
        p.rect_stroke(r, 4.0, egui::Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
    }
    resp.on_hover_text(tip)
}

/// The paper grains as thumbnails of the grain itself, so each choice shows what it looks like.
pub fn grain_picker(ui: &mut egui::Ui, kind: &mut String) {
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        for g in tips::GRAINS {
            let tex = thumb(&ctx, &format!("grain_{g}"), || tips::builtin_grain(g));
            if tile(ui, tex, kind.as_str() == *g, &format!("{g} paper")).clicked() {
                *kind = g.to_string();
            }
        }
    });
}

fn round_mask(hard: f32) -> Mask {
    let mut b = Brush::default();
    b.vals.set(key::TIP_KIND, 1.0);
    b.vals.set(key::HARDNESS, hard);
    b.tip_picture()
}

/// The tip's shape (QA-0217): a thumbnail of the current tip that opens a grid of the built-in tips and the round
/// tip, and an Import button that makes any picture the tip: a transparent picture paints where it has colour, an opaque one where it is dark.
pub fn tip_picker(ui: &mut egui::Ui, brush: &mut Brush) {
    if let Some(path) = crate::ui::files::take("paint_tip_pic") {
        match std::fs::read(&path).ok().and_then(|b| tips::import_tip(&b)) {
            Some(png) => {
                brush.pics[0].png = png;
                brush.pics[0].builtin.clear();
                brush.vals.set(key::TIP_KIND, 0.0);
            }
            None => notify(Level::Warn, "That picture could not be read (PNG, JPG, WebP, GIF, BMP)"),
        }
    }
    let ctx = ui.ctx().clone();
    let round = brush.vals.pick(key::TIP_KIND) == 1;
    let own = !brush.pics[0].png.is_empty();
    let name = if round {
        ROUND.to_string()
    } else if own {
        "Your picture".to_string()
    } else if brush.pics[0].builtin.is_empty() {
        "Round".to_string()
    } else {
        brush.pics[0].builtin.clone()
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        let cur_key = if round {
            format!("round{}", brush.vals.num(key::HARDNESS) as i32)
        } else if own {
            format!("own{}", brush.pics[0].png.len())
        } else {
            format!("tip_{name}")
        };
        let cur = thumb(&ctx, &cur_key, || brush.tip_picture());
        let open = tile(ui, cur, true, "The brush's tip shape: click to pick another");
        egui::Popup::menu(&open).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| {
            ui.spacing_mut().item_spacing = vec2(size::GAP_S, size::GAP_S);
            let mut entries: Vec<(String, Option<&str>)> = vec![(ROUND.to_string(), None)];
            entries.extend(tips::TIPS.iter().map(|t| (t.to_string(), Some(*t))));
            egui::Grid::new("paint_tip_grid").spacing(vec2(size::GAP_S, size::GAP_S)).show(ui, |ui| {
                for (i, (label, tip)) in entries.iter().enumerate() {
                    let tex = match tip {
                        None => thumb(&ctx, &format!("round{}", brush.vals.num(key::HARDNESS) as i32), || {
                            round_mask(brush.vals.num(key::HARDNESS))
                        }),
                        Some(t) => thumb(&ctx, &format!("tip_{t}"), || tips::builtin_tip(t)),
                    };
                    let chosen = match tip {
                        None => round,
                        Some(t) => !round && !own && brush.pics[0].builtin == *t,
                    };
                    if tile(ui, tex, chosen, label).clicked() {
                        match tip {
                            None => brush.vals.set(key::TIP_KIND, 1.0),
                            Some(t) => {
                                brush.vals.set(key::TIP_KIND, 0.0);
                                brush.pics[0].builtin = t.to_string();
                                brush.pics[0].png.clear();
                            }
                        }
                    }
                    if (i + 1) % COLUMNS == 0 {
                        ui.end_row();
                    }
                }
            });
        });
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(name).size(theme::text::BODY).color(theme::TEXT));
            if theme::icon_text_button(ui, "import", "Import picture", false, "Use a picture as the tip: dark or coloured parts paint")
                .clicked()
            {
                crate::ui::files::pick("paint_tip_pic", || {
                    crate::ui::files::Dialog::new()
                        .set_title("A picture for the brush tip (white or transparent = empty)")
                        .add_filter("Pictures", &crate::imgfmt::EXTS)
                });
            }
        });
    });
    ui.add_space(2.0);
}
