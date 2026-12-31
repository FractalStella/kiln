//! The font picker: every font by name in its own letters, the project's own first, with a search and a way to open a file.
use crate::gfx::lettering::fonts::{self, Entry, Source, State};
use crate::theme::{self, kit, size};
use eframe::egui::{self, ColorImage, Context, Rect, Sense, TextureHandle, TextureOptions, pos2, vec2};
use std::collections::HashMap;

const LIST_W: f32 = 300.0;
const LIST_H: f32 = 420.0;
const ROW: f32 = 28.0;
/// The size of the names, in points.
const NAME: f32 = 16.0;

/// The fonts whose names have every word of `find`, under the heading they stand below.
fn found(all: Vec<Entry>, find: &str) -> Vec<Result<Entry, &'static str>> {
    let words: Vec<String> = find.split_whitespace().map(str::to_lowercase).collect();
    let mut out: Vec<Result<Entry, &'static str>> = vec![];
    let mut last = None;
    for e in all {
        let name = e.name.to_lowercase();
        if !words.iter().all(|w| name.contains(w.as_str())) {
            continue;
        }
        if last != Some(e.from) {
            last = Some(e.from);
            out.push(Err(match e.from {
                Source::Made => "From the Fonts module",
                Source::Kiln => "In Kiln",
                Source::File => "Opened files",
                Source::Computer => "On this computer",
            }));
        }
        out.push(Ok(e));
    }
    out
}

#[derive(Default)]
pub struct FontPicker {
    find: String,
    /// The last frame the list was open.
    listed: u64,
    /// The names in their own letters.
    names: HashMap<String, TextureHandle>,
}

impl FontPicker {
    /// The drop-down, which shows the font `now`; gives the one that was picked. `place` names the picker among all others.
    /// Without a `width` it is as wide as the other choices of its panel.
    pub fn show(&mut self, ui: &mut egui::Ui, place: &'static str, now: &str, width: Option<f32>) -> Option<String> {
        let mut chosen = None;
        if let Some(path) = crate::ui::files::take(place) {
            match fonts::add_file(&path) {
                Ok(id) => chosen = Some(id),
                Err(e) => crate::modules::notify(crate::modules::Level::Warn, format!("Could not open the font: {e:#}")),
            }
        }
        let state = fonts::state(now);
        let shown = match state {
            State::Missing => format!("{} (missing)", fonts::name(now)),
            State::Ready | State::Coming => fonts::name(now),
        };
        let resp = kit::ComboBox::from_id_salt(place)
            .width(width.unwrap_or(ui.spacing().combo_width))
            .truncate()
            .height(LIST_H)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .selected_text(shown)
            .show_ui(ui, |ui| chosen = self.list(ui, place, now).or(chosen.take()));
        resp.response.on_hover_text(if state == State::Missing {
            "This font is not on this computer: another one stands in for it"
        } else {
            "Font of the text: yours from the Fonts module, Kiln's, or any on this computer"
        });
        chosen
    }

    /// The open list; gives the font that was picked.
    fn list(&mut self, ui: &mut egui::Ui, place: &'static str, now: &str) -> Option<String> {
        let ctx = ui.ctx().clone();
        ui.set_width(LIST_W);
        let (mut chosen, mut entered) = (None, false);
        ui.horizontal(|ui| {
            let field = LIST_W - size::CONTROL - size::GAP_M;
            // Not `menu::find`: hundreds of fonts, under headings and drawn in their own letters, need a list that only draws
            // what is in sight.
            let search = ui.add(kit::TextEdit::search(&mut self.find, "Find a font").desired_width(field));
            // It has the keys as soon as the list opens, also while words are being typed on the canvas.
            let frame = ctx.cumulative_frame_nr();
            if std::mem::replace(&mut self.listed, frame) + 1 < frame {
                search.request_focus();
            }
            entered = theme::submitted(ui, &search);
            if theme::icon_btn(ui, "open", "Open a font file (TTF, OTF)").clicked() {
                crate::ui::files::pick(place, || crate::ui::files::Dialog::new().add_filter("Fonts", &fonts::EXTS).outside_projects());
                ui.close();
            }
        });
        let rows = found(fonts::list(), &self.find);
        if rows.is_empty() {
            theme::hint(ui, "No font has that name");
        }
        if entered && let Some(first) = rows.iter().flatten().next() {
            chosen = Some(first.id.clone());
            ui.close();
        }
        let scale = ctx.pixels_per_point();
        egui::ScrollArea::vertical().max_height(LIST_H).auto_shrink([false, true]).show_rows(ui, ROW, rows.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &rows[range] {
                let e = match row {
                    Ok(e) => e,
                    Err(heading) => {
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                        let font = egui::FontId::proportional(theme::text::SMALL);
                        ui.painter().text(
                            r.left_bottom() + vec2(size::GAP_S, -size::GAP_S),
                            egui::Align2::LEFT_BOTTOM,
                            heading,
                            font,
                            theme::TEXT_SECONDARY,
                        );
                        continue;
                    }
                };
                let picked = e.id == now;
                let (r, resp) = kit::hand_drawn_selected(ui, vec2(ui.available_width(), ROW), Sense::click(), &e.name, picked);
                theme::look::row(ui.painter(), r, theme::look::State::of(&resp, picked));
                let clip = ui.painter().with_clip_rect(r.shrink2(vec2(size::GAP_M, 0.0)));
                if let Some(t) = self.name(&ctx, &e.id, NAME * scale) {
                    let s = t.size_vec2() / scale;
                    let at = Rect::from_min_size(pos2(r.left() + size::GAP_M, r.center().y - s.y / 2.0), s);
                    clip.image(t.id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
                } else {
                    let at = pos2(r.left() + size::GAP_M, r.center().y);
                    clip.text(at, egui::Align2::LEFT_CENTER, &e.name, egui::FontId::proportional(theme::text::BODY), theme::TEXT_SECONDARY);
                    // Its name in its own letters is being drawn.
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                if resp.on_hover_text(&e.name).clicked() {
                    chosen = Some(e.id.clone());
                    ui.close();
                }
            }
        });
        if !fonts::all_found() {
            theme::hint(ui, "Looking for the fonts on this computer…");
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
        chosen
    }
    /// The name of font `id` in its own letters, in the text colour; None until it is ready.
    fn name(&mut self, ctx: &Context, id: &str, em: f32) -> Option<TextureHandle> {
        /// More than this many go at once, when a long list was looked through.
        const MOST: usize = 400;
        if let Some(t) = self.names.get(id) {
            return Some(t.clone());
        }
        let s = fonts::sample(id, em)?;
        // In the text's colour here, so the picture is drawn untinted like every other.
        let [r, g, b, _] = crate::theme::TEXT.to_array();
        let px: Vec<u8> = s.cover.iter().flat_map(|c| [r, g, b, *c]).collect();
        let image = ColorImage::from_rgba_unmultiplied([s.w, s.h], &px);
        let t = ctx.load_texture(format!("font name {id}"), image, TextureOptions::LINEAR);
        if self.names.len() >= MOST {
            self.names.clear();
        }
        self.names.insert(id.to_string(), t.clone());
        Some(t)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/font_picker/tests.rs"]
mod tests;
