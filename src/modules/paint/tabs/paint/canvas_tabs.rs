//! The strip of open canvases (QA-0121): every canvas you are working on is a tab, so several stay at hand and a click
//! or Ctrl+PageUp / Ctrl+PageDown moves between them, like artboards in other paint programs. Closing a tab only puts
//! the canvas away; it stays in the project and in the Canvases list. Delete canvas is in More.
use super::{Dialog, Paint};
use crate::modules::*;
use egui::pos2;

use crate::theme::SPACE_XS;

impl Paint {
    pub(super) fn open_tab(&mut self, id: u32) {
        if !self.canvases.open.contains(&id) {
            self.canvases.open.push(id);
        }
    }

    /// Puts a canvas away from the strip. The last tab cannot be closed (Paint always shows a canvas when it has one).
    pub(super) fn close_tab(&mut self, id: u32) {
        let Some(at) = self.canvases.open.iter().position(|t| *t == id) else { return };
        if self.canvases.open.len() <= 1 {
            return;
        }
        self.canvases.open.remove(at);
        // Reopened later, it is placed afresh rather than over a canvas laid there since.
        self.board.board_pos.remove(&id);
        if self.canvases.cur == Some(id) {
            let next = self.canvases.open[at.min(self.canvases.open.len() - 1)];
            self.select_tex(next);
        }
    }

    /// Closes every tab but `keep`'s; like `close_tab`, the closed canvases are placed afresh when reopened.
    pub(super) fn close_other_tabs(&mut self, keep: u32) {
        self.canvases.open.retain(|t| *t == keep);
        self.board.board_pos.retain(|t, _| *t == keep);
        self.select_tex(keep);
    }

    /// The tab `by` places after (or before) the open one, wrapping round.
    pub(super) fn step_canvas(&mut self, by: i32) {
        let n = self.canvases.open.len() as i32;
        let Some(at) = self.canvases.cur.and_then(|c| self.canvases.open.iter().position(|t| *t == c)) else { return };
        if n > 1 {
            let to = self.canvases.open[(at as i32 + by).rem_euclid(n) as usize];
            self.select_tex(to);
        }
    }

    /// Keeps the strip to canvases that exist and makes sure the open one has its tab.
    pub(super) fn tidy_tabs(&mut self, ids: &[u32]) {
        self.canvases.open.retain(|t| ids.contains(t));
        self.board.board_pos.retain(|t, _| ids.contains(t));
        if let Some(c) = self.canvases.cur {
            self.open_tab(c);
        }
    }

    pub(super) fn tab_strip(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let mut pick: Option<u32> = None;
        let mut close: Option<u32> = None;
        let mut others: Option<u32> = None;
        let mut rename: Option<u32> = None;
        let mut new = false;
        let single = self.canvases.open.len() <= 1;
        egui::ScrollArea::horizontal().id_salt("paint_tab_scroll").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = crate::theme::size::GAP_S;
                for &id in &self.canvases.open {
                    let Some(t) = cx.shared.texture(id) else { continue };
                    let name = t.name.clone();
                    let tab = crate::ui::tabs::Document {
                        name: &name,
                        open: self.canvases.cur == Some(id),
                        unsaved: false,
                        close: (!single).then_some("Close canvas"),
                    };
                    let thumb = self.canvases.thumbs.get(&id);
                    let out = crate::ui::tabs::document(ui, &tab, |p, tr| {
                        p.rect_filled(tr, SPACE_XS, crate::theme::BACKGROUND);
                        if let Some((_, th)) = thumb {
                            let s = th.size_vec2();
                            let ir = egui::Rect::from_center_size(tr.center(), s * (tr.width() / s.x.max(s.y)));
                            p.image(th.id(), ir, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                        }
                    });
                    let resp = out.tab.on_hover_text(format!("{name}: click to open, middle-click or × to close the tab"));
                    if out.closed {
                        close = Some(id);
                    } else if resp.clicked() {
                        pick = Some(id);
                    }
                    resp.context_menu(|ui| {
                        if crate::theme::menu_item_icon(ui, "text", crate::theme::GROUP_6, "Rename…").clicked() {
                            rename = Some(id);
                            ui.close();
                        }
                        crate::theme::enabled_group(ui, !single, "This is the only open canvas", |ui| {
                            if crate::theme::menu_item_icon(ui, "close", crate::theme::TEXT_SECONDARY, "Close tab").clicked() {
                                close = Some(id);
                                ui.close();
                            }
                            if crate::theme::menu_item_icon(ui, "duplicate", crate::theme::TEXT_SECONDARY, "Close other tabs").clicked() {
                                others = Some(id);
                                ui.close();
                            }
                        });
                    });
                }
                if crate::theme::icon_btn(ui, "plus", "A new canvas, opened in its own tab").clicked() {
                    new = true;
                }
            });
        });
        if let Some(id) = pick {
            self.select_tex(id);
        }
        if let Some(id) = close {
            self.close_tab(id);
        }
        if let Some(keep) = others {
            self.close_other_tabs(keep);
        }
        if let Some(id) = rename {
            let name = cx.shared.texture(id).map_or(String::new(), |t| t.name.clone());
            self.dialog = Some(Dialog::Rename { id, name });
        }
        if new {
            self.new_dialog(cx);
        }
    }
}
