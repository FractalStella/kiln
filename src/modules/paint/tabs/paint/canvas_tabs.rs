//! The strip of open canvases (QA-0121): every canvas you are working on is a tab, so several stay at hand and a click
//! or Ctrl+PageUp / Ctrl+PageDown moves between them, like artboards in other paint programs. Closing a tab only puts
//! the canvas away; it stays in the project and in the list the + opens. One never drawn on goes (blanks.rs). Delete
//! canvas is in File.
use super::{Dialog, Doc, Paint};
use crate::modules::*;
use crate::ui::open_items::{self, Item, Picture, Strip};

impl Paint {
    pub(super) fn open_tab(&mut self, id: u32) {
        if !self.canvases.open.contains(&id) {
            self.canvases.open.push(id);
        }
    }

    /// The tab `by` places after (or before) the open one, wrapping round.
    pub(super) fn step_canvas(&mut self, by: i32) {
        if let Some(to) = open_items::step(&self.canvases.open, self.canvases.cur.as_ref(), by) {
            self.select_tex(to);
        }
    }

    /// Keeps the strip to canvases that exist and makes sure the open one has its tab.
    pub(super) fn tidy_tabs(&mut self, ids: &[u32]) {
        open_items::settle(&mut self.canvases.open, ids, self.canvases.cur.as_ref());
        self.forget_places();
    }

    /// A canvas that was put away is placed afresh when reopened, rather than over one laid there since.
    fn forget_places(&mut self) {
        let open = &self.canvases.open;
        self.board.board_pos.retain(|t, _| open.contains(t));
    }

    /// The open canvases as tabs, in the first row under the top bar.
    pub(super) fn canvas_tabs(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        let mut open = std::mem::take(&mut self.canvases.open);
        let (mut new, mut blanks) = (false, false);
        let before = open.clone();
        let looks: Vec<(u32, String, Option<egui::TextureHandle>, bool)> = open
            .iter()
            .filter_map(|id| {
                let thumb = self.canvases.thumbs.get(id).map(|t| t.1.clone());
                Some((*id, cx.shared.texture(*id)?.name.clone(), thumb, self.recording(*id)))
            })
            .collect();
        let strip = Strip { id: "paint_canvas_tabs", thing: "canvas", open: &mut open, cur: self.canvases.cur };
        let out = strip.show(
            ui,
            |id| {
                let (_, name, thumb, recording) = looks.iter().find(|l| l.0 == *id)?;
                let mut tip = format!("{name}: click to open, middle-click or × to close the tab");
                let mut picture = thumb.clone().map_or(Picture::Glyph("image"), Picture::Image);
                if *recording {
                    tip.push_str("\nRecording a timelapse");
                    picture = picture.marked(crate::theme::DANGER);
                }
                Some(Item { name: name.clone(), tip, unsaved: false, picture })
            },
            // New canvas, or one the project has already: every canvas is a click away from its tab.
            |ui| {
                crate::ui::menu::of(&crate::theme::icon_btn(ui, "plus", "New canvas, or open another one")).stays_open().show(|ui| {
                    if crate::ui::menu::item(ui, "plus", "New canvas…").clicked() {
                        new = true;
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "delete", "Delete blank canvases…").clicked() {
                        blanks = true;
                        ui.close();
                    }
                    ui.separator();
                    self.gallery(ui, cx, doc);
                });
            },
        );
        for (tab, id) in before.into_iter().enumerate().filter(|(_, id)| !open.contains(id)) {
            let place = self.board.board_pos.get(&id).copied();
            self.canvases.closed.push(super::blanks::Closed { id, tab: Some(tab), place });
            // The next frame looks at what was closed.
            ui.ctx().request_repaint();
        }
        // The gallery may have opened one meanwhile.
        let since = std::mem::replace(&mut self.canvases.open, open);
        for id in since {
            self.open_tab(id);
        }
        if let Some(id) = out.show {
            self.select_tex(id);
        }
        self.forget_places();
        if let Some(id) = out.rename {
            let name = cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
            self.dialog = Some(Dialog::Rename { id, name });
        }
        if new {
            self.new_dialog(cx);
        }
        if blanks {
            self.ask_blanks(cx, doc);
        }
    }
}
