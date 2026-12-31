//! The list of the file's canvases, which the canvas button opens: each with a ✕, then the blank ones and the deleted
//! ones under their headings, with a search, an order and three views.
use super::trash::Gone;
use super::{Dialog, Doc, Paint};
use crate::modules::{SharedTex, TabCtx};
use crate::theme::{self, kit, size};
use crate::ui::list_view::{self, ListMode};
use crate::ui::menu;
use eframe::egui::{self, Sense, vec2};
use serde::{Deserialize, Serialize};

const DOCK: &str = "paint.canvases";
const GAP: f32 = 6.0;
const MAX_H: f32 = 640.0;
/// Tiles beside each other.
const COLUMNS: usize = 4;
/// The room a heading takes with what is around it.
const HEADING_H: f32 = 40.0;

/// The order the canvases are listed in.
#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
enum Order {
    #[default]
    Used,
    Made,
    Name,
    Size,
}

impl Order {
    const ALL: [(Order, &'static str); 4] =
        [(Order::Used, "Last used"), (Order::Made, "Oldest first"), (Order::Name, "Name"), (Order::Size, "Largest first")];

    fn id() -> egui::Id {
        egui::Id::unique("paint_canvas_order")
    }
}

/// What the list keeps while it is open.
#[derive(Default)]
pub(super) struct Gallery {
    find: String,
    /// The canvas whose name is being typed.
    rename: Option<(u32, String)>,
    /// The list's height, set as it opens: it does not change with a search or a fold.
    height: Option<f32>,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Drawn,
    Blank,
}

struct Shown {
    id: u32,
    name: String,
    /// Size and when it was last in front.
    facts: String,
    part: Part,
}

enum Act {
    Pick(u32),
    Open(u32),
    Rename(u32),
    Duplicate(u32),
    Delete(u32),
    DeleteBlanks(Vec<u32>),
    Restore(u32),
    Forget(u32),
}

impl Paint {
    /// The list was not drawn in this frame: a name being typed is kept, and it opens afresh.
    pub(super) fn gallery_closed(&mut self, cx: &mut TabCtx) {
        if let Some((id, name)) = std::mem::take(&mut self.canvases.gallery).rename {
            rename(cx, id, &name);
        }
    }

    pub(super) fn gallery(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        let width = theme::fit_width(ui.ctx(), size::GALLERY_W);
        ui.set_width(width);
        let mut order = ui.ctx().data_mut(|d| d.get_persisted::<Order>(Order::id())).unwrap_or_default();
        let mut mode = ListMode::Tiles;
        ui.horizontal(|ui| {
            if theme::btn_icon(ui, "plus", "New canvas…").clicked() {
                self.new_dialog(cx);
                ui.close();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                mode = list_view::mode_button_or(ui, DOCK, ListMode::Tiles);
                let now = Order::ALL.iter().find(|o| o.0 == order).map_or("", |o| o.1);
                menu::pick(ui, "sort", now, false, "Order", |ui| {
                    for (o, label) in Order::ALL {
                        if menu::value(ui, &mut order, o, label).clicked() {
                            ui.ctx().data_mut(|d| d.insert_persisted(Order::id(), o));
                            menu::done(ui);
                        }
                    }
                });
                ui.add(kit::TextEdit::search(&mut self.canvases.gallery.find, "Find a canvas").desired_width(f32::INFINITY));
            });
        });
        // The canvas being drawn is out of the others: it is one of the list too.
        let front = self.with_front(doc);
        let all = self.listed(cx, order);
        *doc = front.and_then(|id| self.canvases.docs.remove(&id));
        self.trash_thumbs(ui.ctx());

        let room = theme::beside_scrollbar(ui, width, 0.0);
        let cells = match mode {
            ListMode::Tiles => {
                let w = (room - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
                list_view::Cells { cols: COLUMNS, cell: vec2(w, list_view::PICTURE_CARD_H) }
            }
            _ => list_view::cells(mode, room, GAP),
        };
        let tall = {
            let parts = [Part::Drawn, Part::Blank].map(|p| all.iter().filter(|s| s.part == p).count());
            let rows: usize = parts.iter().map(|n| n.div_ceil(cells.cols)).sum();
            let deleted = self.canvases.trash.len();
            let headings = usize::from(parts[1] > 0) + usize::from(deleted > 0);
            // Deleted starts folded: its rows scroll into the list once it is unfolded.
            rows as f32 * (cells.cell.y + GAP) + headings as f32 * HEADING_H
        };
        let height = *self.canvases.gallery.height.get_or_insert(tall.min(MAX_H));
        // No taller than the window has room for, or the menu around it would scroll too.
        let height = height.min(menu::work_area(ui.ctx()).bottom() - ui.cursor().top() - GAP).max(list_view::PICTURE_CARD_H);

        let find = self.canvases.gallery.find.trim().to_lowercase();
        let fits = |name: &str| find.is_empty() || name.to_lowercase().contains(&find);
        let mut act = None;
        // Full width, so the floating bar sits in the room `room` leaves it (menus have no content margin).
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(height).show(ui, |ui| {
            ui.set_max_width(room);
            ui.spacing_mut().item_spacing = vec2(GAP, GAP);
            let mut found = false;
            for part in [Part::Drawn, Part::Blank] {
                let list: Vec<&Shown> = all.iter().filter(|s| s.part == part && fits(&s.name)).collect();
                if list.is_empty() {
                    continue;
                }
                found = true;
                let open = part == Part::Drawn
                    || heading(ui, "Blank", list.len(), false, |ui| {
                        let label = crate::util::text::pl(format!("Delete {} blank canvas(es)", list.len()));
                        if theme::btn(ui, &label).on_hover_text("Nothing is drawn on them").clicked() {
                            act = Some(Act::DeleteBlanks(list.iter().map(|s| s.id).collect()));
                        }
                    });
                if open {
                    for row in list.chunks(cells.cols) {
                        ui.horizontal(|ui| row.iter().for_each(|s| self.gallery_cell(ui, mode, cells.cell, s, &mut act)));
                    }
                }
            }
            found |= self.deleted_rows(ui, room, &fits, &mut act);
            if !found {
                ui.label(egui::RichText::new("No canvas has that name").color(theme::TEXT_MUTED));
            }
        });
        if let Some(act) = act {
            self.gallery_act(ui, cx, doc, act);
        }
    }

    /// The project's canvases in the chosen order, each in its part of the list.
    fn listed(&self, cx: &TabCtx, order: Order) -> Vec<Shown> {
        let now = crate::util::time::unix_now();
        let used = |id: u32| self.canvases.used.get(&id).copied().unwrap_or(0);
        let mut all: Vec<&SharedTex> = cx.shared.textures.iter().filter(|t| self.canvases.own.contains(&t.id)).collect();
        match order {
            Order::Used => all.sort_by_key(|t| std::cmp::Reverse(used(t.id))),
            Order::Made => all.sort_by_key(|t| t.id),
            Order::Name => all.sort_by_key(|t| t.name.to_lowercase()),
            Order::Size => all.sort_by_key(|t| std::cmp::Reverse(u64::from(t.w) * u64::from(t.h))),
        }
        all.into_iter()
            .map(|t| {
                let mut facts = format!("{} × {}", t.w, t.h);
                if used(t.id) > 0 {
                    facts.push_str(&format!(" · {}", crate::util::time::ago(used(t.id), now)));
                }
                // The one in front is never tucked away under Blank.
                let blank = self.canvases.cur != Some(t.id) && paper(t) && self.is_blank(cx, t.id);
                let part = if blank { Part::Blank } else { Part::Drawn };
                Shown { id: t.id, name: t.name.clone(), facts, part }
            })
            .collect()
    }

    fn gallery_cell(&mut self, ui: &mut egui::Ui, mode: ListMode, cell: egui::Vec2, s: &Shown, act: &mut Option<Act>) {
        let (r, resp) = kit::hand_drawn(ui, cell, Sense::click(), &s.name);
        let look = theme::look::State::of(&resp, self.canvases.cur == Some(s.id));
        let thumb = self.canvases.thumbs.get(&s.id).map(|(_, thumb)| thumb);
        let renaming = self.canvases.gallery.rename.as_ref().is_some_and(|(id, _)| *id == s.id);
        let name = if renaming { "" } else { s.name.as_str() };
        let cross = if mode == ListMode::Tiles { 0.0 } else { size::CONTROL };
        let shown = r.with_max_x(r.right() - cross);
        let at = list_view::picture_cell(ui.painter(), mode, shown, look, thumb, name, &s.facts);
        let recording = self.recording(s.id);
        if recording {
            theme::corner_badge(ui.painter(), at.picture, "record", theme::DANGER);
        }
        if let Some((_, typed)) = self.canvases.gallery.rename.as_mut().filter(|_| renaming) {
            let id = egui::Id::unique(("paint_canvas_name", s.id));
            let field = ui.put(at.name, kit::TextEdit::singleline(typed).id(id));
            if field.lost_focus() {
                if theme::esc_pressed(ui.ctx()) {
                    self.canvases.gallery.rename = None;
                } else {
                    *act = Some(Act::Rename(s.id));
                }
            } else if !field.has_focus() {
                field.request_focus();
            }
            return;
        }
        let note = if recording { "\nRecording a timelapse" } else { "" };
        let tip = format!("{}: click to open, double-click to rename, right-click for more{note}", s.name);
        let resp = resp.on_hover_text(tip);
        if resp.double_clicked() {
            self.canvases.gallery.rename = Some((s.id, s.name.clone()));
        } else if resp.clicked() {
            *act = Some(Act::Pick(s.id));
        }
        // Gone at once, with Undo on the message and 30 days under Deleted.
        let corner = egui::Rect::from_min_size(r.right_top() - vec2(size::CONTROL, 0.0), egui::Vec2::splat(size::CONTROL));
        ui.scope_builder(egui::UiBuilder::new().max_rect(corner), |ui| {
            if theme::icon_btn(ui, "delete", &format!("Delete {}", s.name)).clicked() {
                *act = Some(Act::Delete(s.id));
            }
        });
        menu::right_click_in(ui, &resp, |ui| {
            if menu::item(ui, "open", "Open").clicked() {
                *act = Some(Act::Open(s.id));
                menu::done(ui);
            }
            if menu::item(ui, "rename", "Rename").clicked() {
                self.canvases.gallery.rename = Some((s.id, s.name.clone()));
                menu::done(ui);
            }
            if menu::item(ui, "duplicate", "Duplicate").clicked() {
                *act = Some(Act::Duplicate(s.id));
                menu::done(ui);
            }
            if menu::item(ui, "delete", "Delete").clicked() {
                *act = Some(Act::Delete(s.id));
                menu::done(ui);
            }
        });
    }

    /// The deleted canvases, newest first. Gives whether there are any.
    fn deleted_rows(&self, ui: &mut egui::Ui, room: f32, fits: &impl Fn(&str) -> bool, act: &mut Option<Act>) -> bool {
        let mut list: Vec<_> = self.canvases.trash.iter().filter(|(_, t)| fits(&t.about.name)).collect();
        if list.is_empty() {
            return false;
        }
        list.sort_by_key(|(id, t)| (std::cmp::Reverse(t.about.when), **id));
        let open = heading(ui, "Deleted", list.len(), true, |ui| {
            theme::hint(ui, "Kept for 30 days");
        });
        let now = crate::util::time::unix_now();
        for (id, t) in list.into_iter().filter(|_| open) {
            let layout = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(vec2(room, size::ROW_TALL), layout, |ui| {
                let (well, _) = ui.allocate_exact_size(vec2(size::ROW_TALL, size::ROW_TALL), Sense::hover());
                if let Some(thumb) = &t.thumb {
                    list_view::show_preview(ui.painter(), well, thumb);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::icon_btn(ui, "delete", &format!("Delete {} for good", t.about.name)).clicked() {
                        *act = Some(Act::Forget(*id));
                    }
                    if theme::btn_icon(ui, "reset", "Restore").on_hover_text("Put it back in the project and show it").clicked() {
                        *act = Some(Act::Restore(*id));
                    }
                    theme::hint(ui, &format!("Deleted {}", crate::util::time::ago(t.about.when, now)));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(&t.about.name).color(theme::TEXT)).truncate());
                    });
                });
            });
        }
        true
    }

    fn gallery_act(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: &mut Option<Doc>, act: Act) {
        match act {
            // The list stays open after a click, so a second one can still make it a double-click (rename); it closes on
            // a click outside it.
            Act::Pick(id) => self.select_tex(id),
            Act::Open(id) => {
                self.select_tex(id);
                ui.close();
            }
            Act::Rename(id) => {
                if let Some((_, name)) = self.canvases.gallery.rename.take() {
                    rename(cx, id, &name);
                }
            }
            Act::Duplicate(id) => self.duplicate_any(cx, doc, id),
            Act::Delete(id) => self.delete_listed(cx, doc, vec![id]),
            // They can be restored as any other: something may use one.
            Act::DeleteBlanks(ids) => self.delete_listed(cx, doc, ids),
            Act::Restore(id) => {
                self.restore(cx, id);
                ui.close();
            }
            Act::Forget(id) => {
                self.dialog = Some(Dialog::Forget { id });
                ui.close();
            }
        }
    }

    /// Deletes canvases from the list, which stays open.
    fn delete_listed(&mut self, cx: &mut TabCtx, doc: &mut Option<Doc>, ids: Vec<u32>) {
        let front = self.with_front(doc);
        let gone = ids.into_iter().map(|id| Gone { id, tab: self.canvases.open.iter().position(|o| *o == id) }).collect();
        self.take_out(cx, gone);
        *doc = front.and_then(|id| self.canvases.docs.remove(&id));
    }

    /// Copies a canvas with its layers, whether it is in front, loaded or only kept.
    fn duplicate_any(&mut self, cx: &mut TabCtx, doc: &Option<Doc>, id: u32) {
        let name = cx.shared.texture(id).map_or("texture".into(), |t| format!("{}_copy", t.name));
        if let Some(d) = doc.as_ref().filter(|d| d.id == id) {
            self.duplicate_canvas(cx, d, &name);
        } else if let Some(other) = self.canvases.docs.remove(&id) {
            self.duplicate_canvas(cx, &other, &name);
            self.canvases.docs.insert(id, other);
        } else if let Some((w, h, px, tags)) = cx.shared.texture(id).map(|t| (t.w as i32, t.h as i32, t.rgba.to_vec(), t.tags)) {
            let kept = self.canvases.kept.get(&id).cloned();
            let copy = self.add_tex(cx, &name, w, h, px);
            cx.shared.set_texture_tags(copy, tags);
            self.canvases.kept.extend(kept.map(|k| (copy, k)));
        }
    }

    /// Puts the canvas in front, which is out while a frame draws, with the others for a moment. Gives its number, to
    /// take it back by.
    pub(super) fn with_front(&mut self, doc: &mut Option<Doc>) -> Option<u32> {
        let d = doc.take()?;
        let id = d.id;
        self.canvases.docs.insert(id, d);
        Some(id)
    }
}

/// White or clear: one filled with another colour may be a texture somebody made.
fn paper(t: &SharedTex) -> bool {
    t.rgba.get(..4).is_none_or(|p| p[3] == 0 || p == [255; 4])
}

/// Gives a canvas its new name: with a number after it when another one is called so, as the list tells them apart by it.
pub(super) fn rename(cx: &mut TabCtx, id: u32, typed: &str) {
    let typed = typed.trim();
    if typed.is_empty() {
        return;
    }
    let name = crate::util::text::numbered_name(typed, "_", |n| cx.shared.textures.iter().any(|t| t.id != id && t.name == n));
    cx.shared.rename_texture(id, &name);
}

/// The heading of a part of the list: it folds the part, and `add` draws at its right end. Gives whether it is open.
fn heading(ui: &mut egui::Ui, title: &str, count: usize, folded: bool, add: impl FnOnce(&mut egui::Ui)) -> bool {
    let id = egui::Id::unique(("paint_canvas_part", title));
    let mut open = !ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(folded);
    theme::section_row(ui, Sense::hover(), |ui| {
        let words = egui::RichText::new(format!("{title}  {count}"))
            .font(egui::FontId::new(theme::text::BODY, theme::semibold()))
            .color(theme::TEXT);
        let head = theme::disclosure(ui, open, words);
        if head.clicked() {
            open = !open;
            if open {
                // The list keeps its height, so what comes out may be below its edge.
                head.scroll_to_me(Some(egui::Align::TOP));
            }
            ui.ctx().data_mut(|d| d.insert_temp(id, !open));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
    open
}
