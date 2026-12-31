//! The one button over the work that names the canvas in front and opens the list of them all (gallery.rs; owner
//! 2026-12-31, QA-0298, option A of mockups/canvas-picker): nothing is "open" or "put away", picking a canvas shows it.
//! Ctrl+PageUp / Ctrl+PageDown steps through them, and Artboards lays them all side by side.
use super::{Doc, Paint};
use crate::modules::*;
use crate::theme::{self, kit, size};
use eframe::egui;

impl Paint {
    pub(super) fn open_tab(&mut self, id: u32) {
        if !self.canvases.open.contains(&id) {
            self.canvases.open.push(id);
        }
    }

    /// The canvas `by` places after (or before) the one in front, wrapping round.
    pub(super) fn step_canvas(&mut self, by: i32) {
        if let Some(to) = crate::ui::open_items::step(&self.canvases.open, self.canvases.cur.as_ref(), by) {
            self.select_tex(to);
        }
    }

    /// Keeps `open` to every canvas there is, in the order they came: the board and the game pictures go through it. The
    /// checker of a new model or level is no canvas anyone made, so it is in only once it was picked.
    pub(super) fn list_canvases(&mut self, cx: &TabCtx, ids: &[u32]) {
        let cur = self.canvases.cur;
        let open = &mut self.canvases.open;
        open.retain(|id| ids.contains(id));
        for t in &cx.shared.textures {
            let made = cur == Some(t.id) || !crate::gfx::scene3d::is_starter_texture(t);
            if made && ids.contains(&t.id) && !open.contains(&t.id) {
                open.push(t.id);
            }
        }
    }

    /// The button, in the first row under the top bar.
    pub(super) fn canvas_button(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        let front = self.canvases.cur.and_then(|id| Some((id, cx.shared.texture(id)?.name.clone())));
        let thumb = front.as_ref().and_then(|(id, _)| self.canvases.thumbs.get(id)).map(|t| t.1.clone());
        let recording = front.as_ref().is_some_and(|(id, _)| self.recording(*id));
        let at = front.as_ref().and_then(|(id, _)| self.canvases.open.iter().position(|o| o == id));
        let count = self.canvases.open.len();
        let mut listed = false;
        theme::edge_bar(ui, "paint_canvas_bar", true, |ui| {
            ui.horizontal(|ui| {
                let name = front.map_or_else(|| "Canvases".to_string(), |f| f.1);
                let button = match &thumb {
                    Some(t) => {
                        let s = t.size_vec2();
                        let shown = s * (size::ICON / s.x.max(s.y).max(1.0));
                        kit::Button::new((egui::Image::new((t.id(), shown)), name.as_str()))
                    }
                    None => kit::Button::new(name.as_str()),
                };
                let button = button.right_text(kit::arrow()).min_size(egui::vec2(size::CANVAS_BUTTON_W, size::CONTROL)).truncate();
                let button = theme::at_most(ui, size::CANVAS_BUTTON_W, |ui| ui.add(button));
                let button = kit::name(ui, button, "Canvas list");
                if recording {
                    theme::corner_badge(ui.painter(), button.rect, "record", theme::DANGER);
                }
                let note = if recording { "\nRecording a timelapse" } else { "" };
                let button = button.on_hover_text(format!("{name}: all canvases, new, rename and delete{note}"));
                // Its own id: opening a canvas from the list must not close it.
                let list = crate::ui::menu::of(&button).stays_open().id(egui::Id::unique("paint_canvas_list"));
                list.show(|ui| {
                    listed = true;
                    self.gallery(ui, cx, doc);
                });
                if let Some(at) = at {
                    theme::hint(ui, &format!("{} of {count}", at + 1));
                }
            });
        });
        if !listed {
            self.gallery_closed(cx);
        }
    }
}
