//! Canvases with nothing on them. One made in Paint and never drawn on goes when its tab is closed, with an Undo on the
//! message; the others are only offered, in the list Delete blank canvases… (the + of the canvas tabs) shows first.
use super::links::End;
use super::{Dialog, Doc, Paint, layers};
use crate::modules::{SharedTex, TabCtx};
use eframe::egui::{self, vec2};

/// The mail an Undo on the message sends Paint.
const PUT_BACK: &str = "put_back_canvases";
/// The side of a canvas's picture in the list, and the list's tallest.
const PREVIEW: f32 = crate::theme::size::ROW_TALL;
const LIST_H: f32 = 320.0;

/// A canvas whose tab was just closed: its place among the tabs and on the board, for an Undo.
pub(super) struct Closed {
    pub(super) id: u32,
    pub(super) tab: Option<usize>,
    pub(super) place: Option<[i32; 2]>,
}

/// A canvas taken out of the project, whole, so that Undo puts back the same one.
pub(super) struct Taken {
    tex: SharedTex,
    /// Its place among the project's canvases.
    at: usize,
    was: Closed,
    doc: Option<Doc>,
    kept: Option<layers::Kept>,
    fresh: bool,
    /// It was the file's main picture (`Canvases::main`).
    main: bool,
}

/// A row of the list: a blank canvas, and whether it goes.
#[derive(Clone)]
pub(super) struct Row {
    pub(super) id: u32,
    pub(super) name: String,
    pub(super) size: (u32, u32),
    pub(super) goes: bool,
}

impl Paint {
    /// A canvas with a step in its history, or that a module which can use it has been shown, is never removed unasked.
    pub(super) fn forget_used(&mut self, cx: &TabCtx) {
        let docs = &self.canvases.docs;
        self.canvases.fresh.retain(|id| {
            !cx.shared.seen_elsewhere(*id) && cx.shared.texture(*id).is_some() && docs.get(id).is_none_or(|d| !d.stack.touched())
        });
    }

    /// Nothing is on the canvas and nothing in Paint hangs on it.
    pub(super) fn is_blank(&self, cx: &TabCtx, id: u32) -> bool {
        let Some(t) = cx.shared.texture(id) else { return false };
        let links = &self.joined.links;
        let end = End::Canvas(id);
        let joined = links.arrows.iter().any(|a| a.from == end || a.to == end) || links.roles.contains_key(&id);
        let aided = self.canvases.refs.get(&id).is_some_and(|r| !r.is_empty())
            || self.rules.guides.get(&id).is_some_and(|g| !g.is_empty())
            || self.rules.old_rulers.get(&id).is_some_and(|r| !r.is_empty());
        let moving = self.canvases.anims.contains_key(&id)
            || self.lapse.timelapse.get(&id).is_some_and(|r| r.on || !r.frames.is_empty())
            || self.live.as_ref().is_some_and(|l| l.doc == id);
        // The shared picture first: it settles most canvases without reading their layers.
        if joined || aided || moving || self.canvases.linked == Some(id) || !layers::one_colour(&t.rgba) {
            return false;
        }
        match (self.canvases.docs.get(&id), self.canvases.kept.get(&id)) {
            (Some(d), _) => d.stack.blank(&d.buf),
            (None, Some((meta, pictures))) => {
                layers::Stack::load(meta, pictures, &t.rgba, t.w as i32, t.h as i32).is_some_and(|(stack, buf)| stack.blank(&buf))
            }
            (None, None) => true,
        }
    }

    /// Removes the canvases closed in the last frame that never had anything on them. Every canvas is back in `docs`
    /// by then.
    pub(super) fn drop_closed_blanks(&mut self, cx: &mut TabCtx) {
        let gone: Vec<Closed> = std::mem::take(&mut self.canvases.closed)
            .into_iter()
            .filter(|c| {
                !self.canvases.open.contains(&c.id)
                    && self.canvases.fresh.contains(&c.id)
                    && self.canvases.main != Some(c.id)
                    && self.is_blank(cx, c.id)
            })
            .collect();
        self.take_out(cx, gone);
    }

    /// Takes the canvases out of the project and says so, with an Undo.
    fn take_out(&mut self, cx: &mut TabCtx, gone: Vec<Closed>) {
        let mut taken = vec![];
        for was in gone {
            let id = was.id;
            let Some(at) = cx.shared.textures.iter().position(|t| t.id == id) else { continue };
            taken.push(Taken {
                tex: cx.shared.textures.remove(at),
                at,
                was,
                doc: self.canvases.docs.remove(&id),
                kept: self.canvases.kept.remove(&id),
                fresh: self.canvases.fresh.remove(&id),
                main: self.canvases.main == Some(id),
            });
        }
        let said = match taken.as_slice() {
            [] => return,
            [one] => format!("Blank canvas removed: {}", one.tex.name),
            more => format!("{} blank canvases removed", more.len()),
        };
        self.canvases.taken = taken;
        crate::modules::notify_undo(said, super::actions::TAB, PUT_BACK);
    }

    /// Undo on the message: the canvases removed last come back where they were.
    pub(super) fn take_mail(&mut self, cx: &mut TabCtx) {
        if crate::modules::mailbox::take(super::actions::TAB).iter().any(|(kind, _)| kind == PUT_BACK) {
            self.put_back(cx);
        }
    }

    pub(super) fn put_back(&mut self, cx: &mut TabCtx) {
        let mut tabs = vec![];
        // The last one taken first, so that each place is what it was when the canvas went.
        for t in std::mem::take(&mut self.canvases.taken).into_iter().rev() {
            let id = t.tex.id;
            if cx.shared.texture(id).is_some() {
                continue;
            }
            let at = t.at.min(cx.shared.textures.len());
            cx.shared.textures.insert(at, t.tex);
            self.canvases.docs.extend(t.doc.map(|d| (id, d)));
            self.canvases.kept.extend(t.kept.map(|k| (id, k)));
            if t.fresh {
                self.canvases.fresh.insert(id);
            }
            if t.main {
                self.canvases.main = Some(id);
            }
            tabs.extend(t.was.tab.map(|tab| (tab, id)));
            self.board.board_pos.extend(t.was.place.map(|p| (id, p)));
        }
        // The places of the tabs are all from before the first one went: from the left, each is right again.
        tabs.sort_unstable();
        for (tab, id) in &tabs {
            self.canvases.open.insert((*tab).min(self.canvases.open.len()), *id);
        }
        if let Some((_, id)) = tabs.last() {
            self.select_tex(*id);
        }
    }

    /// Opens the list of the project's blank canvases, or says that there are none.
    pub(super) fn ask_blanks(&mut self, cx: &TabCtx, doc: &mut Option<Doc>) {
        let front = self.with_front(doc);
        let rows: Vec<Row> = cx
            .shared
            .textures
            .iter()
            .filter(|t| self.is_blank(cx, t.id))
            .map(|t| {
                // Paper goes unless the user says no. One filled with a colour may be a texture somebody made.
                let paper = t.rgba.get(..4).is_none_or(|p| p[3] == 0 || p == [255; 4]);
                Row { id: t.id, name: t.name.clone(), size: (t.w, t.h), goes: paper }
            })
            .collect();
        *doc = front.and_then(|id| self.canvases.docs.remove(&id));
        if rows.is_empty() {
            crate::modules::notify_brief("No blank canvases in this project");
        } else {
            self.dialog = Some(Dialog::Blanks(rows));
        }
    }

    /// The rows of the list: a tick, the picture, the name and the size.
    pub(super) fn blank_rows(&self, ui: &mut egui::Ui, rows: &mut [Row]) {
        ui.label("Each is one plain colour. Whatever uses one loses its picture.");
        ui.add_space(crate::theme::SPACE_S);
        egui::ScrollArea::vertical().auto_shrink([false, true]).max_height(LIST_H).show(ui, |ui| {
            let width = crate::theme::beside_scrollbar(ui, ui.available_width(), 0.0);
            for row in rows {
                ui.allocate_ui_with_layout(vec2(width, PREVIEW), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let (well, _) = ui.allocate_exact_size(vec2(PREVIEW, PREVIEW), egui::Sense::hover());
                    if let Some((_, thumb)) = self.canvases.thumbs.get(&row.id) {
                        crate::ui::list_view::show_preview(ui.painter(), well, thumb);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let size = format!("{} × {}", row.size.0, row.size.1);
                        ui.label(egui::RichText::new(size).size(crate::theme::text::SMALL).color(crate::theme::TEXT_SECONDARY));
                        // The name has what the size leaves it.
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                            crate::theme::kit::checkbox(ui, &mut row.goes, row.name.as_str());
                        });
                    });
                });
            }
        });
    }

    /// Deletes the ticked rows. One that was drawn on since the list opened stays.
    pub(super) fn delete_blanks(&mut self, cx: &mut TabCtx, doc: &mut Option<Doc>, rows: &[Row]) {
        let front = self.with_front(doc);
        let gone = rows
            .iter()
            .filter(|r| r.goes && self.is_blank(cx, r.id))
            .map(|r| Closed {
                id: r.id,
                tab: self.canvases.open.iter().position(|o| *o == r.id),
                place: self.board.board_pos.get(&r.id).copied(),
            })
            .collect();
        self.take_out(cx, gone);
        *doc = front.and_then(|id| self.canvases.docs.remove(&id));
    }

    /// Puts the canvas in front, which is out while a frame draws, with the others for a moment. Gives its number, to
    /// take it back by.
    fn with_front(&mut self, doc: &mut Option<Doc>) -> Option<u32> {
        let d = doc.take()?;
        let id = d.id;
        self.canvases.docs.insert(id, d);
        Some(id)
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/blanks/tests.rs"]
mod tests;
