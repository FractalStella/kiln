//! A brush's pictures as thumbnails (QA-0217): the tip, the grain and the second tip, each a tile that opens a grid
//! of the built-in pictures, with an Import button; and the canvas paper's grains.

use crate::gfx::brush::model::Brush;
use crate::gfx::brush::settings::key;
use crate::gfx::brush::tipfiles;
use crate::gfx::brush::tips::{self, Mask};
use crate::modules::{Level, notify};
use crate::theme::{self, size};
use eframe::egui::{self, Rect, pos2, vec2};

const THUMB: f32 = 40.0;
const COLUMNS: usize = 4;
/// The computed circle that Hardness shapes; the built-in picture tips come after it.
const ROUND: &str = "Round (hardness)";
/// The tip slot, the only one with the computed round tip.
const TIP: u8 = 0;
/// The grain slot: its built-ins are grains, the others' are tips.
const GRAIN: u8 = 1;

fn thumb(ctx: &egui::Context, key: &str, mask: impl FnOnce() -> Mask) -> egui::TextureId {
    let id = egui::Id::unique(("brush_pic_thumb", key));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t.id();
    }
    let m = mask().shrunk(64);
    let px = inked(&m);
    let t = crate::ui::texture::upload(ctx, format!("brush_pic_{key}"), [m.w, m.h], &px, egui::TextureOptions::LINEAR);
    let tid = t.id();
    ctx.data_mut(|d| d.insert_temp(id, t));
    tid
}

/// A mask as the brush pictures show it: light ink on clear.
pub(super) fn inked(m: &Mask) -> Vec<u8> {
    m.a.iter().flat_map(|v| [235, 228, 218, *v]).collect()
}

fn tile(ui: &mut egui::Ui, tex: egui::TextureId, selected: bool, tip: &str) -> egui::Response {
    let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(THUMB, THUMB), egui::Sense::click(), tip);
    let p = ui.painter();
    p.rect_filled(r, size::GAP_S, if resp.hovered() { theme::HOVER } else { theme::BACKGROUND });
    p.image(tex, r.shrink(4.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
    if selected {
        p.rect_stroke(r, size::GAP_S, egui::Stroke::new(theme::BORDER_WIDTH, theme::ACCENT), egui::StrokeKind::Inside);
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

/// Picture `slot` of `brush` is the file `png` as it is.
fn set_pic(brush: &mut Brush, slot: u8, png: Vec<u8>) {
    let pic = &mut brush.pics[slot as usize];
    pic.png = png;
    pic.frames.clear();
    pic.builtin.clear();
}

/// Picture `slot` of `brush` is `frames` (the tip, or the second tip, takes the first of several).
fn set_mask(brush: &mut Brush, slot: u8, frames: &[Mask]) {
    if slot == TIP {
        tipfiles::use_as_tip(brush, frames);
    } else if let Some(m) = frames.first() {
        set_pic(brush, slot, m.tip_png());
    }
}

/// What the picture `slot` paints with now, and the cache key of its thumbnail.
fn current(brush: &Brush, slot: u8) -> (String, String) {
    let pic = &brush.pics[slot as usize];
    if slot == TIP && brush.vals.pick(key::TIP_KIND) == 1 {
        (ROUND.to_string(), format!("round{}", brush.vals.num(key::HARDNESS) as i32))
    } else if !pic.png.is_empty() {
        ("Your picture".to_string(), format!("own{slot}_{}", pic.png.len()))
    } else {
        let name = if pic.builtin.is_empty() { "Round".to_string() } else { pic.builtin.clone() };
        let kind = if slot == GRAIN { "grain" } else { "tip" };
        (name.clone(), format!("{kind}_{name}"))
    }
}

/// Picture `slot` of `brush` (0 the tip, 1 the grain, 2 the second tip): a thumbnail of the current picture that opens
/// a grid of the built-ins (and, for the tip, the computed round tip), and an Import button that makes any picture the
/// stamp: a transparent picture paints where it has colour, an opaque one where it is dark. Other tip colours keep the picture's colours. `owner` keeps the file
/// picker's answer for the editor that asked (Paint's drop-down and the Brushes module may both show one).
pub fn picture(ui: &mut egui::Ui, brush: &mut Brush, slot: u8, owner: &str) {
    let pick_key = format!("{owner}_pic_{slot}");
    if let Some(path) = crate::ui::files::take(&pick_key) {
        // The tip is cleaned up into a stamp (a .gih keeps its frames); a grain keeps the picture as it is.
        let read = std::fs::read(&path).ok();
        // A colour tip mode keeps the picture's own colours; an animation (.gih) keeps its frames as masks.
        let coloured = slot == TIP && brush.vals.pick(key::TIP_MODE) > 0;
        let still = if coloured { read.as_deref().and_then(tips::import_tip_coloured) } else { None };
        let ok = match (read, still) {
            (_, Some(png)) => {
                set_pic(brush, slot, png);
                brush.vals.set(key::TIP_KIND, 0.0);
                true
            }
            (Some(bytes), None) if slot == GRAIN => Mask::from_png(&bytes).map(|_| set_pic(brush, slot, bytes)).is_some(),
            (Some(bytes), None) => tipfiles::read_tip(&bytes).map(|frames| set_mask(brush, slot, &frames)).is_some(),
            (None, None) => false,
        };
        if !ok {
            notify(Level::Warn, "That file could not be read as a picture or brush tip");
        }
    }
    let ctx = ui.ctx().clone();
    let round = slot == TIP && brush.vals.pick(key::TIP_KIND) == 1;
    let own = !brush.pics[slot as usize].png.is_empty();
    let (name, cur_key) = current(brush, slot);
    let what = match slot {
        TIP => "tip",
        GRAIN => "grain",
        _ => "second tip",
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        let cur = thumb(&ctx, &cur_key, || if slot == TIP { brush.tip_picture() } else { brush.mask(slot) });
        let open = tile(ui, cur, false, &format!("The {what}: click to pick another"));
        crate::ui::menu::of(&open).show(|ui| {
            ui.spacing_mut().item_spacing = vec2(size::GAP_S, size::GAP_S);
            let builtins = if slot == GRAIN { tips::GRAINS } else { tips::TIPS };
            let mut entries: Vec<(String, Option<&str>)> = if slot == TIP { vec![(ROUND.to_string(), None)] } else { Vec::new() };
            entries.extend(builtins.iter().map(|t| (t.to_string(), Some(*t))));
            egui::Grid::new(("brush_pic_grid", slot)).spacing(vec2(size::GAP_S, size::GAP_S)).show(ui, |ui| {
                for (i, (label, pic)) in entries.iter().enumerate() {
                    let tex = match pic {
                        None => thumb(&ctx, &format!("round{}", brush.vals.num(key::HARDNESS) as i32), || {
                            round_mask(brush.vals.num(key::HARDNESS))
                        }),
                        Some(g) if slot == GRAIN => thumb(&ctx, &format!("grain_{g}"), || tips::builtin_grain(g)),
                        Some(t) => thumb(&ctx, &format!("tip_{t}"), || tips::builtin_tip(t)),
                    };
                    let chosen = match pic {
                        None => round,
                        Some(t) => !round && !own && brush.pics[slot as usize].builtin == *t,
                    };
                    if tile(ui, tex, chosen, label).clicked() {
                        match pic {
                            None => brush.vals.set(key::TIP_KIND, 1.0),
                            Some(t) => {
                                if slot == TIP {
                                    brush.vals.set(key::TIP_KIND, 0.0);
                                }
                                let p = &mut brush.pics[slot as usize];
                                p.builtin = t.to_string();
                                p.png.clear();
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
            if theme::icon_text_button(
                ui,
                "import",
                "Import picture",
                false,
                &format!("Use a picture as the {what}: dark or coloured parts paint"),
            )
            .clicked()
            {
                crate::ui::files::pick(&pick_key, move || {
                    let mut exts = crate::imgfmt::EXTS.to_vec();
                    if slot != GRAIN {
                        exts.extend(["gbr", "gih"]);
                    }
                    crate::ui::files::Dialog::new()
                        .set_title("A picture for the brush (white or transparent = empty)")
                        .add_filter("Pictures and brush tips", &exts)
                });
            }
            if slot != GRAIN {
                tip_makers(ui, brush, slot, what);
            }
        });
    });
    ui.add_space(theme::SPACE_XS);
}

/// The picture on the clipboard, and typed words, as the tip (QA: Krita's "from clipboard" and text tips). A tip from
/// the selection is in Paint's Edit menu.
fn tip_makers(ui: &mut egui::Ui, brush: &mut Brush, slot: u8, what: &str) {
    ui.horizontal_wrapped(|ui| {
        if theme::icon_text_button(ui, "paste", "Tip from clipboard", false, &format!("Use the picture on the clipboard as the {what}"))
            .clicked()
        {
            let from = crate::platform::clipboard::paste_image().and_then(|(w, h, px)| Mask::from_rgba(w, h, &px));
            match from {
                Some(m) => set_mask(brush, slot, &[m]),
                None => notify(Level::Warn, "There is no picture on the clipboard"),
            }
        }
        let open = theme::icon_text_button(ui, "text", "Tip from text", false, &format!("Type words to use as the {what}"));
        crate::ui::menu::of(&open).stays_open().show(|ui| {
            let id = ui.scope_id().with(("brush_tip_text", slot));
            let mut words = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
            ui.add(theme::kit::TextEdit::singleline(&mut words).hint_text("Words or one letter").desired_width(160.0));
            let made = tipfiles::text_mask(&words);
            if crate::ui::menu::item_if(ui, made.is_some(), "", &format!("Use as {what}"))
                .on_disabled_hover_text("Type something first")
                .clicked()
            {
                if let Some(m) = made {
                    set_mask(brush, slot, &[m]);
                }
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(id, words));
        });
    });
}
