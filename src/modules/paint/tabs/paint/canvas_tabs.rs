//! The strip of open canvases (QA-0121): every canvas you are working on is a tab, so several stay at hand and a click
//! or Ctrl+PageUp / Ctrl+PageDown moves between them, like artboards in other paint programs. Closing a tab only puts
//! the canvas away; it stays in the project and in the list the + opens. One never drawn on goes (blanks.rs). Delete
//! canvas is in File; a deleted one can be restored from that list (trash.rs).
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

    /// A canvas that is put away leaves the board; `place_on_board` puts it back in its old place if that is free.
    fn forget_places(&mut self) {
        let away: Vec<u32> = self.board.board_pos.keys().filter(|t| !self.canvases.open.contains(t)).copied().collect();
        for id in away {
            self.canvases.was_at.extend(self.board.board_pos.remove(&id).map(|place| (id, place)));
        }
    }

    /// Opens the canvas closed last, in its old place among the tabs.
    pub(super) fn reopen_canvas(&mut self, cx: &mut TabCtx) {
        while let Some((id, tab)) = self.canvases.closed_tabs.pop() {
            if self.canvases.open.contains(&id) {
                continue;
            }
            // A blank one was removed as it closed.
            if self.canvases.trash.get(&id).is_some_and(|t| t.blank) {
                return self.restore(cx, id);
            }
            if cx.shared.texture(id).is_some() {
                return self.open_at(tab, id);
            }
        }
        crate::modules::notify_brief("No canvas was closed since this file opened");
    }

    /// The open canvases as tabs, in the first row under the top bar.
    pub(super) fn canvas_tabs(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        let mut open = std::mem::take(&mut self.canvases.open);
        let mut listed = false;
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
                let plus = crate::theme::icon_btn(ui, "plus", "New canvas, or open another one");
                // Its own id: the button's changes with the number of tabs, and opening a canvas from the list closed it.
                let list = crate::ui::menu::of(&plus).stays_open().id(egui::Id::unique("paint_canvas_list"));
                list.show(|ui| {
                    listed = true;
                    self.gallery(ui, cx, doc);
                });
            },
        );
        for (tab, id) in before.into_iter().enumerate().filter(|(_, id)| !open.contains(id)) {
            self.canvases.closed.push((id, tab));
            self.canvases.closed_tabs.push((id, tab));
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
        if !listed {
            self.gallery_closed(cx);
        }
    }
}
