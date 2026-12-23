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
