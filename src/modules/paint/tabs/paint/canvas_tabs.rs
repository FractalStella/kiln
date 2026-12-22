//! The strip of open canvases (QA-0121): every canvas you are working on is a tab, so several stay at hand and a click
//! or Ctrl+PageUp / Ctrl+PageDown moves between them, like artboards in other paint programs. Closing a tab only puts
//! the canvas away; it stays in the project and in the Canvases list. Delete canvas is in More.
use super::{Dialog, Paint};
use crate::modules::*;
use egui::{Sense, pos2, vec2};

/// A canvas tab: a control with a little room for its underline.
const TAB_H: f32 = crate::theme::size::CONTROL + 2.0 * SPACE_XS;
const TAB_MAX_NAME: f32 = 140.0;
const CLOSE: f32 = crate::theme::size::ICON;
/// The canvas thumbnail at the start of a tab, centred in its height.
const THUMB: f32 = crate::theme::size::ICON + SPACE_XS;
/// Room at each end of a tab and between its parts.
const PAD: f32 = crate::theme::size::GAP_S;
use crate::theme::{SPACE_S, SPACE_XS};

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
        // The tabs share the menu bar row (mockup Main): they take what they need, up to half the row, then scroll.
        let most = (ui.available_width() * 0.5).max(160.0);
        // A scroll area sits at the top of its row: the gap above it puts the tabs on the bar's centre line.
        let pad = ((ui.available_height() - TAB_H) / 2.0).max(0.0);
        let row = ui;
        let mut child = row
            .new_child(egui::UiBuilder::new().max_rect(row.available_rect_before_wrap()).layout(egui::Layout::top_down(egui::Align::Min)));
        let ui = &mut child;
        ui.add_space(pad);
        egui::ScrollArea::horizontal().id_salt("paint_tab_scroll").max_width(most).auto_shrink([true, true]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = PAD;
                for &id in &self.canvases.open {
                    let Some(t) = cx.shared.texture(id) else { continue };
                    let name = t.name.clone();
                    let sel = self.canvases.cur == Some(id);
                    let ng = ui.painter().layout_no_wrap(
                        name.clone(),
                        egui::FontId::new(
                            crate::theme::text::PANEL,
                            if sel { crate::theme::semibold() } else { egui::FontFamily::Proportional },
                        ),
                        if sel { crate::theme::TEXT } else { crate::theme::TEXT_SECONDARY },
                    );
                    let nw = ng.size().x.min(TAB_MAX_NAME);
                    let tab_w = PAD + THUMB + PAD + nw + if single { 2.0 * PAD } else { PAD + CLOSE + PAD };
                    let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(tab_w, TAB_H), Sense::click(), "Canvas tab");
                    let close_r = egui::Rect::from_center_size(pos2(r.right() - CLOSE / 2.0 - PAD, r.center().y), vec2(CLOSE, CLOSE));
                    let close_resp = (!single).then(|| {
                        crate::theme::kit::name(
                            ui,
                            ui.interact(close_r, egui::Id::unique(("paint_tab_close", id)), Sense::click()),
                            "Close canvas",
                        )
                    });
                    let p = ui.painter();
                    let fill = if sel {
                        crate::theme::SELECTED
                    } else if ui.rect_contains_pointer(r) {
                        crate::theme::CONTROL
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    p.rect_filled(r, SPACE_S, fill);
                    if sel {
                        let u = crate::theme::size::TAB_UNDERLINE;
                        let bar = egui::Rect::from_min_size(r.left_bottom() + vec2(PAD, -u), vec2(r.width() - 2.0 * PAD, u));
                        p.rect_filled(bar, u / 2.0, crate::theme::ACCENT);
                    }
                    let tr = egui::Rect::from_min_size(pos2(r.min.x + PAD, r.center().y - THUMB / 2.0), vec2(THUMB, THUMB));
                    p.rect_filled(tr, SPACE_XS, crate::theme::FIELD);
                    if let Some((_, th)) = self.canvases.thumbs.get(&id) {
                        let s = th.size_vec2();
                        let ir = egui::Rect::from_center_size(tr.center(), s * (THUMB / s.x.max(s.y)));
                        p.image(th.id(), ir, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                    }
                    let tx = tr.right() + PAD;
                    p.with_clip_rect(egui::Rect::from_min_size(pos2(tx, r.min.y), vec2(nw + PAD, r.height()))).galley(
                        pos2(tx, r.center().y - ng.size().y / 2.0),
                        ng,
                        crate::theme::TEXT,
                    );
                    if let Some(c) = &close_resp {
                        if c.hovered() {
                            p.rect_filled(close_r, SPACE_S, crate::theme::SELECTED);
                        }
                        crate::theme::glyph(
                            p,
                            "close",
                            close_r.center(),
                            if c.hovered() { crate::theme::TEXT } else { crate::theme::TEXT_MUTED },
                        );
                    }
                    let resp = resp.on_hover_text(format!("{name}: click to open, middle-click or × to close the tab"));
                    if close_resp.as_ref().is_some_and(|c| c.clicked()) || (!single && resp.middle_clicked()) {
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
        let tabs = child.min_rect();
        row.advance_cursor_after_rect(egui::Rect::from_min_max(pos2(tabs.left(), tabs.top() + pad), tabs.max));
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
