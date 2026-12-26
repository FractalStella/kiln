//! Paint's Export card: this canvas as a picture, an animation or a layered file.
use super::file_formats::ExportFmt;
use super::*;
use crate::ui::export_card::{self, ExportCard, Format};

/// Sizes for pixel art that must stay crisp where it is shown bigger.
const TIMES: [(u32, &str, &str); 4] = [
    (1, "1x", "The canvas's own size"),
    (2, "2x", "Twice as big, every pixel a hard square"),
    (4, "4x", "Four times as big, every pixel a hard square"),
    (8, "8x", "Eight times as big, every pixel a hard square"),
];
/// The longest side an enlarged export may have: past it the picture alone takes a gigabyte of memory.
const MAX_SIDE: i32 = 16384;

impl Paint {
    /// Paint's main action at the right end of the shell's top bar (`Tab::bar_end`): Export.
    pub(super) fn shell_bar_end(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        self.with_doc(|p, doc| p.export_card(ui, cx, doc));
    }

    fn export_card(&mut self, ui: &mut egui::Ui, cx: &TabCtx, doc: &mut Option<Doc>) {
        // The quality or the colour profile and its depth, which a layered file goes without.
        let card =
            ExportCard::new("paint", "Save this canvas as a picture, an animation or a layered file").room(2.0 * crate::theme::ROW_H);
        let card = card.nothing_when(doc.is_none(), "Make or open a canvas first");
        let (mut picked, mut quality, mut colour, mut times) = self.canvases.export_pick;
        // The name typed for this canvas; another canvas starts from its own.
        let id = doc.as_ref().map(|d| d.id);
        let typed = self.canvases.export_name.take().filter(|(of, _)| Some(*of) == id).map(|(_, name)| name);
        let own = id.and_then(|id| cx.shared.texture(id)).map_or(String::new(), |t| t.name.clone());
        let mut name = typed.unwrap_or_else(|| own.clone());
        let mut fmt = picked;
        let pressed = card.show(ui, |ui, end| {
            let Some(d) = doc.as_ref() else { return };
            // Linear data (normal maps, masks) is never converted, so it has no profile to pick (QA F5).
            let linear = cx.shared.texture(d.id).is_some_and(|t| t.tags.linear);
            let frames = d.stack.frames().len();
            export_card::name_row(ui, &mut name, "my_picture");
            let list = ExportFmt::ALL.map(|f| {
                Format::new(f, f.label(), f.tip()).off_when(f.has_frames() && frames < 2, "This canvas has one frame: add more first")
            });
            fmt = export_card::formats(ui, &mut picked, &list);
            if fmt.has_quality() {
                let mut q = f32::from(quality);
                crate::theme::kit::prop_row(ui, "Quality", "", |ui| {
                    ui.add(crate::theme::slider(&mut q, 1.0..=100.0).integer().suffix(" %"))
                });
                quality = q.round() as u8;
            }
            let across = if fmt == ExportFmt::Sheet { frames as i32 } else { 1 };
            let longest = (d.buf.w * across).max(d.buf.h);
            // A canvas grown since the last export may no longer fit the size kept from it.
            if longest * times as i32 > MAX_SIDE {
                times = 1;
            }
            let sizes: Vec<_> = TIMES.into_iter().filter(|(n, ..)| longest * *n as i32 <= MAX_SIDE).collect();
            if fmt.has_times() && sizes.len() > 1 {
                crate::theme::kit::prop_row(ui, "Size", "", |ui| crate::theme::segmented(ui, &mut times, &sizes));
            }
            // Colour profile and depth (QA-0209).
            if fmt.has_profile() && !linear {
                crate::theme::kit::prop_row(ui, "Colours", "The colour profile written into the file", |ui| {
                    crate::theme::kit::ComboBox::from_id_salt("paint_export_space").selected_text(colour.space.label()).show_ui(ui, |ui| {
                        for s in crate::util::colour_space::Space::ALL {
                            crate::theme::kit::selectable_value(ui, &mut colour.space, s, s.label());
                        }
                    });
                });
            }
            if fmt.has_deep() {
                crate::theme::kit::switch(ui, &mut colour.deep, "16-bit", "");
            }
            end.main(format!("Export {}…", fmt.label()));
        });
        self.canvases.export_pick = (picked, quality, colour, times);
        if let Some(d) = doc.as_mut() {
            if pressed {
                let tags = cx.shared.texture(d.id).map(|t| t.tags).unwrap_or_default();
                let n = name.trim();
                self.export_as(d, if n.is_empty() { "texture" } else { n }, fmt, quality, tags, colour, times);
            }
            // Only a name the user typed is kept: the canvas may be renamed later.
            self.canvases.export_name = (name != own).then_some((d.id, name));
        }
    }
}

impl Paint {
    /// The canvas whose picture in the game is called like the file: the one in front at the first save, and that one
    /// from then on, so that a save with another canvas in front never puts its picture in the place of the first.
    pub(super) fn main_canvas(&self) -> Option<u32> {
        self.canvases.main.or(self.canvases.cur)
    }

    /// The pictures of the open canvases for the game: `hero.png` for the main one, `hero sword.png` for a canvas "sword".
    /// A closed canvas keeps the picture it has there.
    pub(super) fn game_pictures(&mut self, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        use crate::auto_export::ForgeFile;
        self.canvases.main = self.main_canvas();
        let mut names = std::collections::HashSet::new();
        let mut out = vec![];
        for id in self.canvases.open.clone() {
            // An animation not looked at since the file opened: its frames are only in the saved layers.
            if !self.canvases.docs.contains_key(&id)
                && self.canvases.kept.get(&id).is_some_and(|(meta, _)| layers::moves(meta))
                && let Some(d) = self.load_doc(cx, id)
            {
                self.canvases.kept.remove(&id);
                self.canvases.docs.insert(id, d);
            }
            let Some(texture) = cx.shared.texture(id).filter(|t| !crate::gfx::scene3d::is_starter_texture(t)) else { continue };
            let name = if self.canvases.main == Some(id) {
                stem.to_string()
            } else {
                let own = format!("{stem} {}", crate::util::text::file_name(&texture.name, "canvas"));
                // "Sword" and "sword" are one file on Windows.
                crate::util::text::numbered_name(&own, " ", |n| names.contains(&n.to_lowercase()))
            };
            names.insert(name.to_lowercase());
            // An animated canvas goes out as its sprite sheet, whichever frame shows.
            let doc = self.canvases.docs.get(&id);
            let moving = doc.and_then(|d| d.stack.animation(&d.buf));
            let (w, h, flat) = match (doc, &moving) {
                (Some(d), Some(f)) => (f.strip_w(), d.buf.h as u32, f.strip()),
                (Some(d), None) => (d.buf.w as u32, d.buf.h as u32, self.settled_flat(d)),
                (None, _) => (texture.w, texture.h, texture.rgba.to_vec()),
            };
            let tags = texture.tags;
            out.push(ForgeFile::later("sprites", format!("{name}.png"), move || {
                crate::imgfmt::png_tagged(w, h, &flat, tags).unwrap_or_default()
            }));
            out.extend(moving.map(|f| ForgeFile::new("sprites", format!("{name}.frames.json"), f.json(1).into_bytes())));
        }
        out
    }
}
