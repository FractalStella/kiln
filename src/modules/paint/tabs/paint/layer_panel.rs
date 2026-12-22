use super::docks::{dock_form, dock_hint};
use super::{Doc, Paint, lasso, layers, ops};
use crate::theme::size;
use eframe::egui;
use std::time::{Duration, Instant};

/// A layer row: the tall panel row, with its preview inside the row's gaps (QA-0006).
const ROW_H: f32 = size::ROW_TALL;
const PREVIEW: f32 = size::ROW_TALL - 2.0 * size::GAP_S;
/// The blend mode dropdown beside the opacity bar.
const LAYER_MODE_W: f32 = 104.0;
/// The layer colour's strip along a preview's left edge (QA-0081).
const TINT_STRIP: f32 = 4.0;
/// The layer colour toggle's side and its swatch inside, the size of `theme::icon_toggle`.
const TINT_BUTTON: f32 = 24.0;
const TINT_SWATCH: f32 = 12.0;
/// How far a layer inside a folder is pushed in, per folder (QA-0149).
const FOLDER_INDENT: f32 = crate::theme::SPACE_L;

/// Layer colour on or off (QA-0081): a swatch of the layer's colour, lit like `theme::icon_toggle` while on.
fn tint_toggle(ui: &mut egui::Ui, on: &mut bool, tint: [u8; 3]) -> egui::Response {
    let tip = "Show this layer in one colour";
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(TINT_BUTTON, TINT_BUTTON), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, tip));
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let p = ui.painter();
    if *on {
        p.rect_filled(rect, 5.0, crate::theme::a(crate::theme::ACCENT, 40));
    } else if resp.hovered() {
        p.rect_filled(rect, 5.0, crate::theme::CONTROL);
    }
    let swatch = egui::Rect::from_center_size(rect.center(), egui::vec2(TINT_SWATCH, TINT_SWATCH));
    let fill = if *on { egui::Color32::from_rgb(tint[0], tint[1], tint[2]) } else { crate::theme::TEXT_MUTED };
    p.rect_filled(swatch, 2.0, fill);
    p.rect_stroke(swatch, 2.0, egui::Stroke::new(1.0, crate::theme::SEPARATOR), egui::StrokeKind::Inside);
    resp.on_hover_text(tip)
}

/// What the right-click menu of a layer row asks for (QA-0151, QA-0182).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Menu {
    Above,
    Below,
    SolidFill,
    PatternFill,
    Rulers,
    FillSettings,
    Rasterize,
    Effects,
    ApplyEffects,
    Group,
    Duplicate,
    Rename,
    Clip,
    Lock,
    Isolate,
    SelectPixels,
    MergeDown,
    MergePicked,
    MergeVisible,
    Delete,
    Convert,
    MaskReveal,
    MaskHide,
    MaskSelection,
    MaskEdit,
    MaskToggle,
    MaskApply,
    MaskDelete,
    MaskSelect,
}

/// The layer effects colour: the menu entries and the Layer effects tab's icons share it (QA-0204).
const FX_TINT: egui::Color32 = crate::theme::GROUP_3;

/// The mask colour: every mask entry and its preview's edit ring share it (QA-0194).
const MASK_TINT: egui::Color32 = crate::theme::GROUP_7;
/// Mask previews share the layer preview cache under this bit, beside their layer's uid.
const MASK_THUMB: u32 = 1 << 31;

/// A menu label for one layer or folder, or for `n` picked layers ("Delete layer", "Delete 3 layers").
pub(super) fn for_picks(verb: &str, n: usize, what: &str) -> String {
    if n > 1 { format!("{verb} {n} layers") } else { format!("{verb} {what}") }
}

/// The layers a menu entry or a key acts on: every picked layer when the row is one of two or more picks, else the
/// row alone.
pub(super) fn targets(marks: &[u32], row: u32) -> Vec<u32> {
    if marks.len() > 1 && marks.contains(&row) { marks.to_vec() } else { vec![row] }
}

/// The rows from `from` to `to` in list order (both kept), for Shift+click; `rows` are the uids as listed.
pub(super) fn pick_range(rows: &[u32], from: u32, to: u32) -> Vec<u32> {
    let (Some(a), Some(b)) = (rows.iter().position(|u| *u == from), rows.iter().position(|u| *u == to)) else { return vec![to] };
    rows[a.min(b)..=a.max(b)].to_vec()
}

/// What a row's menu needs to know about its layer.
struct RowFacts {
    kind: layers::LayerKind,
    isolated: bool,
    effects: bool,
    clipped: bool,
    locked: bool,
    down: bool,
    below_locked: bool,
    removable: bool,
    layers: usize,
    picks: usize,
    masked: bool,
    mask_on: bool,
    on_mask: bool,
}

impl RowFacts {
    fn of(d: &Doc, k: usize, picks: usize, on_mask: bool) -> Self {
        let l = &d.stack.list[k];
        let n = d.stack.list.len();
        RowFacts {
            kind: l.kind(),
            isolated: l.isolated,
            effects: l.effects.any(),
            clipped: l.clipped,
            locked: l.lock_pixels,
            down: d.stack.can_merge_down_at(k),
            below_locked: k > 0 && d.stack.list[k - 1].lock_pixels,
            removable: d.stack.block(k).len() < n,
            layers: n,
            picks,
            masked: l.masked,
            mask_on: l.mask_on,
            on_mask,
        }
    }
}

/// The right-click menu of a layer row: new layers, group, duplicate, rename, clip, lock, select pixels, merges and
/// delete; folders add "Convert to layer". Entries name how many picked layers they act on.
fn row_menu(resp: &egui::Response, f: &RowFacts, out: &mut Option<Menu>) {
    resp.context_menu(|ui| crate::theme::fit_menu(ui, |ui| row_items(ui, f, out)));
}

/// The entries of a layer's menu, shared by the row's right-click menu and the Layer menu of the menu bar.
fn row_items(ui: &mut egui::Ui, f: &RowFacts, out: &mut Option<Menu>) {
    use crate::theme::{DANGER, GROUP_2, GROUP_5, GROUP_6, INFO, SUCCESS, TEXT_SECONDARY, enabled_group, menu_item_icon};
    use layers::LayerKind;
    let folder = f.kind == LayerKind::Folder;
    let what = if folder { "folder" } else { "layer" };
    // Set outside `item`, which holds `out` for the whole menu (this entry carries a tooltip, `item` has none).
    let mut iso = false;
    {
        let mut item = |ui: &mut egui::Ui, on: bool, why: &str, icon: &str, tint: egui::Color32, text: &str, m: Menu| {
            if enabled_group(ui, on, why, |ui| menu_item_icon(ui, icon, tint, text)).inner.clicked() {
                *out = Some(m);
                ui.close();
            }
        };
        item(ui, true, "", "plus", SUCCESS, "New layer above", Menu::Above);
        item(ui, true, "", "plus", SUCCESS, "New layer below", Menu::Below);
        item(ui, true, "", "bucket", GROUP_5, "New solid fill layer", Menu::SolidFill);
        item(ui, true, "", "grid", GROUP_5, "New pattern layer", Menu::PatternFill);
        item(ui, true, "", "measure", GROUP_6, "New ruler layer on top", Menu::Rulers);
        if f.kind == LayerKind::Fill {
            item(ui, true, "", "gear", GROUP_5, "Fill settings...", Menu::FillSettings);
            item(ui, true, "", "pencil", TEXT_SECONDARY, "Rasterize fill", Menu::Rasterize);
        }
        if f.kind == LayerKind::Text {
            item(ui, true, "", "pencil", TEXT_SECONDARY, "Rasterize text", Menu::Rasterize);
        }
        item(ui, true, "", "folder", GROUP_2, &for_picks("Group", f.picks, what), Menu::Group);
        item(ui, true, "", "duplicate", GROUP_6, &format!("Duplicate {what}"), Menu::Duplicate);
        item(ui, true, "", "text", GROUP_6, "Rename", Menu::Rename);
        ui.separator();
        // A ruler layer has no pixels: clipping, locks, pixel selection, effects and masks don't apply to it.
        let rulers = f.kind == LayerKind::Rulers;
        let clip = if f.clipped { "Unclip from the layer below" } else { "Clip to layer below" };
        if !rulers {
            item(ui, true, "", "clip", INFO, clip, Menu::Clip);
        }
        if !folder && !rulers {
            item(ui, true, "", "lock", TEXT_SECONDARY, if f.locked { "Unlock pixels" } else { "Lock pixels" }, Menu::Lock);
        } else if folder {
            let (text, tip) = if f.isolated {
                ("Pass through", "Mix the contents onto what is below")
            } else {
                ("Isolate folder", "Mix the contents on their own first")
            };
            if menu_item_icon(ui, "group", GROUP_2, text).on_hover_text(tip).clicked() {
                iso = true;
                ui.close();
            }
        }
        if !rulers {
            item(ui, !folder, "A folder has no pixels of its own", "select", GROUP_6, "Select pixels", Menu::SelectPixels);
        }
        if !rulers {
            item(ui, true, "", "fxlayer", FX_TINT, "Layer effects...", Menu::Effects);
            // A folder's effects bake with Convert to layer.
            if f.effects && !folder {
                item(ui, true, "", "check", FX_TINT, "Apply effects", Menu::ApplyEffects);
            }
        }
        if folder {
            item(ui, true, "", "layers", INFO, "Convert to layer", Menu::Convert);
        }
        ui.separator();
        // Layer mask (QA-0194), the usual mask entries.
        if rulers {
            // No mask entries: see above.
        } else if f.masked {
            let (edit, edit_icon) = if f.on_mask { ("Paint on the pixels", "brush") } else { ("Paint on the mask", "mask") };
            item(ui, true, "", edit_icon, MASK_TINT, edit, Menu::MaskEdit);
            item(ui, true, "", "eye", MASK_TINT, if f.mask_on { "Turn the mask off" } else { "Turn the mask on" }, Menu::MaskToggle);
            item(ui, true, "", "select", MASK_TINT, "Select from the mask", Menu::MaskSelect);
            item(ui, true, "", "check", MASK_TINT, "Apply mask", Menu::MaskApply);
            item(ui, true, "", "delete", DANGER, "Delete mask", Menu::MaskDelete);
        } else {
            item(ui, true, "", "mask", MASK_TINT, "Add mask: show all", Menu::MaskReveal);
            item(ui, true, "", "mask", MASK_TINT, "Add mask: hide all", Menu::MaskHide);
            item(ui, true, "", "select", MASK_TINT, "Add mask from the selection", Menu::MaskSelection);
        }
        ui.separator();
        let why = if f.below_locked { "The layer below has its pixels locked" } else { "Nothing below in this folder to merge into" };
        item(ui, f.down, why, "merge", INFO, "Merge down", Menu::MergeDown);
        item(
            ui,
            f.picks > 1,
            "Ctrl or Shift click layers to pick them",
            "merge",
            INFO,
            &for_picks("Merge", f.picks.max(2), what),
            Menu::MergePicked,
        );
        item(ui, f.layers > 1, "There is only one layer", "merge", INFO, "Merge visible", Menu::MergeVisible);
        ui.separator();
        item(
            ui,
            f.removable,
            "Something has to stay",
            "delete",
            DANGER,
            &format!("{}   Del", for_picks("Delete", f.picks, what)),
            Menu::Delete,
        );
    }
    if iso {
        *out = Some(Menu::Isolate);
    }
}

/// The layer whose row is under height `y` while a layer is dragged; above the list is the top layer, below it the
/// bottom one.
pub(super) fn drop_slot(rows: &[(usize, egui::Rect)], y: f32) -> Option<usize> {
    let first = rows.first()?;
    let last = rows.last()?;
    if y < first.1.top() {
        return Some(first.0);
    }
    if y >= last.1.bottom() {
        return Some(last.0);
    }
    rows.iter().find(|(_, r)| y < r.bottom()).map(|(k, _)| *k)
}

/// Where a dragged layer lands on the row under the pointer (QA-0149): on a folder, the upper half of its row puts it
/// over the folder and the lower half inside it; on a layer, it lands past the row in the direction it moved.
pub(super) fn drop_place(folder: bool, moving_up: bool, lower_half: bool) -> layers::Place {
    match (folder, lower_half, moving_up) {
        (true, true, _) => layers::Place::Into,
        (true, false, _) | (false, _, true) => layers::Place::Above,
        (false, _, false) => layers::Place::Below,
    }
}

impl Paint {
    pub(super) fn layer_panel(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let mut changed = false;
        let mut act: Option<u8> = None;
        let mut new_reference: Option<usize> = None;
        let mut switch = None;
        let mut menu: Option<(Menu, usize)> = None;
        let mut solo: Option<usize> = None;
        let mut mask_view: Option<usize> = None;
        let d_len = d.stack.list.len();
        if self.layer_list.layer_marks_doc != self.canvases.cur {
            self.layer_list.layer_marks.clear();
            self.layer_list.layer_marks_doc = self.canvases.cur;
        }
        let mut moved: Option<(usize, usize, layers::Place)> = None;
        if d.stack.can_remove() && crate::theme::delete_here(ui) {
            act = Some(3);
        }
        self.layer_controls(ui, d, &mut changed, &mut new_reference);
        // One reference layer at a time: switching one on switches the others off.
        if let Some(on) = new_reference {
            for (k, other) in d.stack.list.iter_mut().enumerate() {
                if k != on {
                    other.reference = false;
                }
            }
        }
        // The picked-layers strip: there from two layers on, so the list never jumps when a pick starts; a lone layer
        // has nothing to pick.
        if d_len > 1 || !self.layer_list.layer_marks.is_empty() {
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), size::CONTROL),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let small = |t: &str| egui::RichText::new(t).size(crate::theme::text::SMALL);
                    let n = self.layer_list.layer_marks.len();
                    if n > 1 {
                        ui.label(small(&format!("{n} layers picked")).color(crate::theme::TEXT_SECONDARY));
                    } else {
                        ui.label(small("Ctrl or Shift click to pick layers").color(crate::theme::TEXT_MUTED));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if n > 0 && crate::theme::icon_btn(ui, "close", "Clear the picks").clicked() {
                            self.layer_list.layer_marks.clear();
                        }
                        if n > 1 {
                            ui.label(small("Ctrl or Shift click").color(crate::theme::TEXT_MUTED));
                        }
                    });
                },
            );
        }
        let marks: Vec<u32> = d.stack.list.iter().rev().map(|l| l.uid).filter(|u| self.layer_list.layer_marks.contains(u)).collect();
        let listed: Vec<u32> = (0..d_len).rev().filter(|k| !d.stack.folded_away(*k)).map(|k| d.stack.list[k].uid).collect();
        let list_h = (ui.available_height() - size::FOOTER).max(ROW_H);
        let scroll = egui::ScrollArea::vertical().id_salt("paint_layer_list").max_height(list_h);
        scroll.auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let active = d.stack.active;
            let active_uid = d.stack.list[active].uid;
            let ctx = ui.ctx().clone();
            self.prune_thumbs(d);
            let mut rows: Vec<(usize, egui::Rect)> = vec![];
            for k in (0..d.stack.list.len()).rev() {
                if d.stack.folded_away(k) {
                    continue;
                }
                let indent = d.stack.depth(k) as f32 * FOLDER_INDENT;
                let on_mask = k == active && d.stack.editing_mask();
                let (uid, version) = {
                    let l = &d.stack.list[k];
                    let pixels = if k == active && !on_mask { Some(&d.buf) } else { l.buf.as_ref() };
                    (l.uid, pixels.map_or(0, |b| b.version))
                };
                let preview = if d.stack.list[k].folder { None } else { self.layer_preview(&ctx, d, k, uid, version) };
                let mask_preview = self.mask_preview(&ctx, d, k, uid);
                let picks = targets(&marks, uid).len();
                let facts = RowFacts::of(d, k, picks, on_mask);
                let marked = self.layer_list.layer_marks.contains(&uid);
                let mut row_pick = None;
                let mut mask_click: Option<Menu> = None;
                let l = &mut d.stack.list[k];
                ui.push_id(l.uid, |ui| {
                    let slot = crate::theme::selected_row_slot(ui);
                    // Registered before the row's own widgets, so buttons keep their clicks and the name field its
                    // text selection; a click anywhere else picks the layer, a drag picks it up (QA-0137).
                    let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), ROW_H));
                    let grab = ui.interact(row, egui::Id::unique(("paint_layer_grab", l.uid)), egui::Sense::click_and_drag());
                    if k == active {
                        crate::theme::selected_row_paint(ui, slot, row);
                    } else if marked {
                        ui.painter().set(slot, egui::Shape::rect_filled(row, size::GAP_S, crate::theme::SELECTED));
                    } else if grab.hovered() {
                        ui.painter().set(slot, egui::Shape::rect_filled(row, size::GAP_S, crate::theme::HOVER));
                    }
                    row_menu(&grab, &facts, &mut row_pick);
                    if grab.drag_started() {
                        self.layer_list.layer_drag = Some(l.uid);
                    }
                    if grab.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    }
                    rows.push((k, row.with_min_x(row.min.x + indent)));
                    let edit_id = egui::Id::unique(("paint_layer_name", l.uid));
                    if grab.double_clicked() && k == active {
                        ui.data_mut(|d| d.insert_temp(edit_id, true));
                    }
                    let mut thumb_clicked = false;
                    ui.horizontal(|ui| {
                        ui.set_min_height(ROW_H);
                        ui.spacing_mut().item_spacing.x = size::GAP_S;
                        ui.add_space(size::GAP_S + indent);
                        let mut shown = l.shown;
                        let tip = if shown {
                            "Shown: click to hide this layer, Alt+click to show it alone"
                        } else {
                            "Hidden: click to show this layer, Alt+click to show it alone"
                        };
                        let eye = crate::theme::icon_toggle(ui, &mut shown, "eye", tip);
                        if eye.clicked() && ui.input(|i| i.modifiers.alt) {
                            solo = Some(k);
                        } else if eye.changed() {
                            l.shown = shown;
                            changed = true;
                        }
                        if l.folder {
                            let (glyph, tip) = if l.open { ("down", "Collapse this folder") } else { ("right", "Expand this folder") };
                            if crate::theme::icon_btn(ui, glyph, tip).clicked() {
                                l.open = !l.open;
                                changed = true;
                            }
                            let tip = if l.isolated {
                                "Isolated: the contents mix on their own first. Click to let them pass through onto what is below"
                            } else if l.passes_through() {
                                "Pass through: the contents mix onto what is below. Click to isolate them"
                            } else {
                                "Pass through is on, but a blend mode, colour or clipping isolates this folder. Click to isolate it"
                            };
                            if crate::theme::icon_toggle(ui, &mut l.isolated, "group", tip).changed() {
                                changed = true;
                            }
                        }
                        let (rect, thumb) =
                            crate::theme::kit::hand_drawn(ui, egui::vec2(PREVIEW, PREVIEW), egui::Sense::click(), "Layer preview");
                        thumb_clicked = thumb.clicked();
                        if l.folder {
                            let kind = layers::LayerKind::Folder;
                            crate::theme::glyph(ui.painter(), kind.icon(), rect.center(), kind.colour());
                        } else {
                            crate::app::wallpaper::solid(ui, rect, crate::app::wallpaper::Solid::Thumbnail);
                            crate::ui::canvas2d::checker_with(ui.painter(), rect, PREVIEW / 6.0, crate::theme::CONTROL, crate::theme::DOCK);
                        }
                        if let Some(t) = &preview {
                            let fit = t.size_vec2() * (PREVIEW / t.size_vec2().max_elem().max(1.0));
                            let at = egui::Rect::from_center_size(rect.center(), fit);
                            ui.painter().image(
                                t.id(),
                                at,
                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                crate::theme::NO_TINT,
                            );
                        }
                        if !l.folder {
                            // The kind of layer, in a badge at the thumbnail's corner: text, fill or picture (paint).
                            let kind = l.kind();
                            let badge = crate::theme::corner_badge(ui.painter(), rect, kind.icon(), kind.colour());
                            ui.interact(badge, egui::Id::unique("layer_kind").with(k), egui::Sense::hover()).on_hover_text(kind.label());
                        }
                        if l.tint_on {
                            let strip = egui::Rect::from_min_size(rect.left_top(), egui::vec2(TINT_STRIP, rect.height()));
                            ui.painter().rect_filled(strip, 0.0, egui::Color32::from_rgb(l.tint[0], l.tint[1], l.tint[2]));
                        }
                        if !l.folder {
                            let ring = if k == active { crate::theme::TEXT_SECONDARY } else { crate::theme::SEPARATOR };
                            ui.painter().rect_stroke(rect, 2.0, egui::Stroke::new(1.0, ring), egui::StrokeKind::Inside);
                        }
                        // The mask's preview (QA-0194): click paints on it, Shift+click turns it off or on, Alt+click
                        // shows it alone on the canvas, Ctrl+click selects from it.
                        if let Some(t) = &mask_preview {
                            let (mrect, mresp) = crate::theme::kit::hand_drawn(ui, egui::vec2(PREVIEW, PREVIEW), egui::Sense::click(), tip);
                            let p = ui.painter();
                            p.rect_filled(mrect, 2.0, crate::theme::CONTROL);
                            let fit = t.size_vec2() * (PREVIEW / t.size_vec2().max_elem().max(1.0));
                            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                            p.image(t.id(), egui::Rect::from_center_size(mrect.center(), fit), uv, crate::theme::NO_TINT);
                            if !l.mask_on {
                                let cross = egui::Stroke::new(2.0, crate::theme::DANGER);
                                p.line_segment([mrect.left_top(), mrect.right_bottom()], cross);
                                p.line_segment([mrect.right_top(), mrect.left_bottom()], cross);
                            }
                            let (ring, width) = if on_mask { (MASK_TINT, 2.0) } else { (crate::theme::SEPARATOR, 1.0) };
                            p.rect_stroke(mrect, 2.0, egui::Stroke::new(width, ring), egui::StrokeKind::Inside);
                            if on_mask {
                                let plain = egui::Stroke::new(1.0, crate::theme::SEPARATOR);
                                ui.painter().rect_stroke(rect, 2.0, plain, egui::StrokeKind::Inside);
                            }
                            if mresp.clicked() {
                                let m = ui.input(|i| i.modifiers);
                                mask_click = Some(if m.shift {
                                    Menu::MaskToggle
                                } else if m.command {
                                    Menu::MaskSelect
                                } else if m.alt {
                                    Menu::MaskHide
                                } else {
                                    Menu::MaskEdit
                                });
                            }
                            let tip = if on_mask { "Painting on this mask" } else { "Layer mask: click to paint on it" };
                            mresp.on_hover_text(tip);
                        }
                        let renaming = k == active && ui.data(|d| d.get_temp::<bool>(edit_id)).unwrap_or(false);
                        // The marks a layer carries, at the row's right end: clipped, locks, reference.
                        let badges: Vec<(&str, &str)> = [
                            (l.clipped, "clip", "Clipped to the layer below"),
                            (l.keep_alpha, "lock", "Alpha lock"),
                            (l.lock_pixels, "pencil", "Pixels locked"),
                            (l.lock_pos, "anchor", "Position locked"),
                            (l.reference, "onion", "Reference layer"),
                        ]
                        .into_iter()
                        .filter(|b| b.0)
                        .map(|b| (b.1, b.2))
                        .collect();
                        let badge_w = badges.len() as f32 * (size::ICON + size::GAP_S) + size::INSET;
                        let name_w = (ui.available_width() - badge_w).max(40.0);
                        if renaming {
                            // Finite width: an infinite one made the highlighted row wider than the dock (QA-0141).
                            let name = ui.add(crate::theme::kit::TextEdit::singleline(&mut l.name).id(edit_id).desired_width(name_w));
                            if name.lost_focus() {
                                ui.data_mut(|d| d.insert_temp(edit_id, false));
                            } else {
                                name.request_focus();
                            }
                            row_menu(&name, &facts, &mut row_pick);
                        } else {
                            // Leaving the rename (the row stops being active, or undo) must not reopen it later.
                            ui.data_mut(|d| d.remove::<bool>(edit_id));
                            let ink = if l.shown { crate::theme::TEXT } else { crate::theme::TEXT_MUTED };
                            // Left-aligned after the thumbnail, as every other list (add_sized would centre it).
                            let label = egui::Label::new(egui::RichText::new(l.name.as_str()).size(crate::theme::text::PANEL).color(ink))
                                .truncate()
                                .selectable(false)
                                .sense(egui::Sense::hover());
                            ui.allocate_ui_with_layout(egui::vec2(name_w, ROW_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_min_size(egui::vec2(name_w, ROW_H));
                                ui.add(label);
                            });
                        }
                        for (glyph, tip) in badges {
                            let (r, resp) = ui.allocate_exact_size(egui::vec2(size::ICON, size::ICON), egui::Sense::hover());
                            crate::theme::glyph(ui.painter(), glyph, r.center(), crate::theme::TEXT_MUTED);
                            resp.on_hover_text(tip);
                        }
                    });
                    // A click on the thumbnail counts as a click on the row. Ctrl+click on a layer's thumbnail selects
                    // its pixels; Ctrl+click on the row marks it for several-layer actions.
                    if grab.clicked() || thumb_clicked {
                        let m = ui.input(|i| i.modifiers);
                        if thumb_clicked && m.command && !l.folder {
                            row_pick = Some(Menu::SelectPixels);
                        } else if m.shift {
                            self.layer_list.layer_marks = pick_range(&listed, active_uid, l.uid).into_iter().collect();
                        } else if m.command {
                            if self.layer_list.layer_marks.is_empty() {
                                self.layer_list.layer_marks.insert(active_uid);
                            }
                            if !self.layer_list.layer_marks.remove(&l.uid) {
                                self.layer_list.layer_marks.insert(l.uid);
                            }
                        } else {
                            self.layer_list.layer_marks.clear();
                            if k != active {
                                switch = Some(k);
                            } else if thumb_clicked && on_mask {
                                // A click on the layer's own preview goes back to painting its pixels.
                                row_pick = Some(Menu::MaskEdit);
                            }
                        }
                    }
                });
                if let Some(m) = mask_click {
                    // Alt+click comes as MaskHide: show the mask alone. A plain click on the mask painted on stays.
                    if m == Menu::MaskHide {
                        mask_view = Some(k);
                    } else if !(m == Menu::MaskEdit && on_mask) {
                        row_pick = Some(m);
                    }
                }
                if let Some(m) = row_pick {
                    menu = Some((m, k));
                }
            }
            if let Some(uid) = self.layer_list.layer_drag {
                let from = d.stack.list.iter().position(|l| l.uid == uid);
                let pointer = crate::ui::pointer::Pointer::of(&ctx).pos;
                let to = pointer.and_then(|p| drop_slot(&rows, p.y));
                let mut place = None;
                if let (Some(from), Some(to), Some(p)) = (from, to, pointer)
                    && from != to
                    && let Some(&(_, r)) = rows.iter().find(|(k, _)| *k == to)
                {
                    let folder = d.stack.list[to].folder;
                    let here = drop_place(folder, to > from, p.y > r.center().y);
                    let line = egui::Stroke::new(2.0, crate::theme::ACCENT);
                    match here {
                        layers::Place::Into => {
                            ui.painter().rect_stroke(r, 2.0, line, egui::StrokeKind::Inside);
                        }
                        layers::Place::Above => {
                            ui.painter().hline(r.x_range(), r.top(), line);
                        }
                        layers::Place::Below => {
                            ui.painter().hline(r.x_range(), r.bottom(), line);
                        }
                    }
                    place = Some(here);
                }
                if let Some(p) = pointer {
                    let list = ui.clip_rect();
                    let edge = ROW_H * 0.5;
                    let push = if p.y < list.top() + edge {
                        8.0
                    } else if p.y > list.bottom() - edge {
                        -8.0
                    } else {
                        0.0
                    };
                    if push != 0.0 {
                        ui.scroll_with_delta(egui::vec2(0.0, push));
                    }
                }
                if !ctx.input(|i| i.pointer.any_down()) {
                    self.layer_list.layer_drag = None;
                    // Only a release seen this frame moves the layer: one that happened while the list was hidden
                    // drops the drag instead of moving the layer to wherever the pointer is now.
                    if let (Some(from), Some(to), Some(place)) = (from, to, place)
                        && ctx.input(|i| i.pointer.any_released())
                    {
                        moved = Some((from, to, place));
                    }
                } else {
                    ctx.request_repaint();
                }
            }
        });
        self.layer_footer(ui, d, &mut act);
        ui.add_space(size::GAP_S);
        let before = d.stack.list.len();
        self.layer_list.layer_marks.retain(|uid| d.stack.list.iter().any(|l| l.uid == *uid));
        if let Some(k) = mask_view.filter(|k| *k < d.stack.list.len()) {
            // Alt+click on a mask's preview: paint on it with the canvas showing only the mask, or back to the picture.
            let showing = d.stack.mask_view && k == d.stack.active && d.stack.editing_mask();
            d.stack.switch(&mut d.buf, k);
            if !showing && d.stack.edit_mask(&mut d.buf, true) {
                d.stack.mask_view = true;
            }
            changed = true;
        }
        if let Some((what, k)) = menu
            && k < d.stack.list.len()
        {
            self.layer_menu(ui.ctx(), d, what, k, &marks);
            changed = true;
        }
        if let Some(k) = solo {
            d.stack.solo(k);
            changed = true;
        }
        if let Some(k) = switch {
            d.stack.switch(&mut d.buf, k);
            changed = true;
        }
        if act.is_some_and(|a| a < 8) || moved.is_some() {
            d.stack.edit_mask(&mut d.buf, false);
        }
        if let Some((from, to, place)) = moved {
            d.stack.move_block(&mut d.buf, from, to, place);
            changed = true;
        }
        match act {
            Some(0) => d.stack.add(&mut d.buf, None, None),
            Some(1) => d.stack.duplicate(&mut d.buf),
            Some(2) => d.stack.merge_down(&mut d.buf),
            Some(3) => {
                let uid = d.stack.list[d.stack.active].uid;
                let gone = targets(&marks, uid);
                d.stack.remove_many(&mut d.buf, &gone);
                self.layer_list.layer_marks.clear();
            }
            Some(4) => d.stack.shift(&mut d.buf, true),
            Some(5) => d.stack.shift(&mut d.buf, false),
            Some(6) => d.stack.restore(&mut d.buf),
            Some(7) => d.stack.add_folder(&mut d.buf),
            Some(8) => self.add_mask_from_selection(d),
            Some(9) => {
                let n = d.buf.px.len() / 4;
                d.stack.add_mask(&mut d.buf, Some(vec![0; n]));
            }
            _ => {}
        }
        if changed || act.is_some() || d.stack.list.len() != before {
            Self::touch_all(d);
        }
    }

    /// The whole canvas is redrawn from the stack and the change is counted for the undo step.
    fn touch_all(d: &mut Doc) {
        // No version bump: the pixels did not change, and a new version made the layer's effects again (B13).
        d.buf.dirty = Some(d.buf.full());
        Self::mark_changed(d);
    }

    /// The current layer's controls over the list: blend mode, opacity, then clip, the locks, reference and colour.
    fn layer_controls(&mut self, ui: &mut egui::Ui, d: &mut Doc, changed: &mut bool, new_reference: &mut Option<usize>) {
        let active = d.stack.active;
        let l = &mut d.stack.list[active];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            crate::theme::kit::ComboBox::from_id_salt("paint_layer_mode")
                .width(LAYER_MODE_W)
                .selected_text(layers::MODES[l.mode as usize % layers::MODES.len()])
                .show_ui(ui, |ui| {
                    for (k, name) in layers::MODES.iter().enumerate() {
                        *changed |= crate::theme::kit::selectable_value(ui, &mut l.mode, k as u8, *name).changed();
                    }
                })
                .response
                .on_hover_text("Blend mode: how this layer mixes with the ones below");
            // The mockup's bar field ("Opacity 100"), filling the rest of the row so it never runs past the dock.
            let mut pct = l.opacity * 100.0;
            let bar = crate::theme::BarSlider::new(&mut pct, 0.0..=100.0, "Opacity").thin().suffix(" %");
            if ui.add_sized([ui.available_width(), size::ROW], bar).on_hover_text("How see-through this layer is").changed() {
                l.opacity = pct / 100.0;
                *changed = true;
            }
        });
        // Wraps: with the alpha lock and the layer colour the row is wider than a narrow dock. Three groups, each in
        // its colour with a gap between: how the layer shows (clip, reference), its locks, its colour.
        ui.horizontal_wrapped(|ui| {
            use crate::theme::{GROUP_2, GROUP_6, icon_toggle_tinted};
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            *changed |= icon_toggle_tinted(
                ui,
                &mut l.clipped,
                "clip",
                GROUP_6,
                "Clip to the layer below: only shows where the one below has paint",
            )
            .changed();
            if !l.folder {
                let was = l.reference;
                if icon_toggle_tinted(
                    ui,
                    &mut l.reference,
                    "onion",
                    GROUP_6,
                    "Reference layer: Fill, the magic wand and Colour range look at this layer's colours, not the current layer's. One at a time",
                )
                .changed()
                {
                    *changed = true;
                    *new_reference = (!was).then_some(active);
                }
                ui.add_space(size::GAP_M);
                *changed |=
                    icon_toggle_tinted(ui, &mut l.keep_alpha, "lock", GROUP_2, "Alpha lock: paint only where this layer already has paint")
                        .changed();
                *changed |=
                    icon_toggle_tinted(ui, &mut l.lock_pixels, "pencil", GROUP_2, "Lock pixels: no paint tool or fill changes this layer")
                        .changed();
                *changed |= icon_toggle_tinted(
                    ui,
                    &mut l.lock_pos,
                    "anchor",
                    GROUP_2,
                    "Lock position: Move and the transform leave this layer where it is",
                )
                .changed();
            }
            ui.add_space(size::GAP_M);
            *changed |= tint_toggle(ui, &mut l.tint_on, l.tint).changed();
            if l.tint_on {
                let mut c = l.tint.map(|v| v as f32 / 255.0);
                if crate::theme::color_rgb(ui, &mut c).on_hover_text("This layer's colour").changed() {
                    l.tint = c.map(|v| (v * 255.0).round() as u8);
                    *changed = true;
                }
            }
        });
    }

    /// The footer under the list: create actions on the left in their colours, Delete in red at the right.
    fn layer_footer(&mut self, ui: &mut egui::Ui, d: &Doc, act: &mut Option<u8>) {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), size::FOOTER),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                // GAP_S: with folders, merge and Bring back the bar is wider than a narrow dock.
                ui.spacing_mut().item_spacing.x = size::GAP_S;
                let what = if d.stack.list[d.stack.active].folder { "folder" } else { "layer" };
                let can_merge = d.stack.can_merge_down();
                let (can_up, can_down) = (d.stack.shift_target(true).is_some(), d.stack.shift_target(false).is_some());
                let up_tip = if can_up { format!("Move this {what} up") } else { "Move up: already at the top".into() };
                let down_tip = if can_down { format!("Move this {what} down") } else { "Move down: already at the bottom".into() };
                let merge_tip =
                    if can_merge { "Merge down into the layer below" } else { "Merge down: needs a layer right below, in the same folder" };
                let buttons: [(u8, bool, &str, egui::Color32, String); 6] = [
                    (0, true, "plus", crate::theme::SUCCESS, "New layer".into()),
                    (7, true, "folder", crate::theme::GROUP_2, "New folder".into()),
                    (1, true, "duplicate", crate::theme::GROUP_6, format!("Duplicate this {what}")),
                    (2, can_merge, "merge", crate::theme::INFO, merge_tip.into()),
                    (4, can_up, "up", crate::theme::TEXT_SECONDARY, up_tip),
                    (5, can_down, "down", crate::theme::TEXT_SECONDARY, down_tip),
                ];
                for (code, on, icon, tint, tip) in buttons {
                    if crate::theme::icon_btn_tinted(ui, on, icon, tint, &tip).clicked() {
                        *act = Some(code);
                    }
                }
                // Add mask (QA-0194): from the selection when there is one, Alt+click hides all.
                let masked = d.stack.list[d.stack.active].masked;
                let mask_tip = if masked { "Add mask: this layer has one" } else { "Add a layer mask (Alt+click: hide all)" };
                if crate::theme::icon_btn_tinted(ui, !masked, "mask", MASK_TINT, mask_tip).clicked() {
                    *act = Some(if ui.input(|i| i.modifiers.alt) { 9 } else { 8 });
                }
                if !d.stack.removed.is_empty()
                    && crate::theme::icon_btn_tinted(ui, true, "undo", crate::theme::GROUP_6, "Bring back the last removed layers")
                        .clicked()
                {
                    *act = Some(6);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_delete = d.stack.can_remove();
                    let n =
                        targets(&self.layer_list.layer_marks.iter().copied().collect::<Vec<_>>(), d.stack.list[d.stack.active].uid).len();
                    let tip = if can_delete {
                        format!("{} (Delete)", for_picks("Delete", n, &format!("this {what}")))
                    } else {
                        "Delete: something has to stay".into()
                    };
                    if crate::theme::icon_btn_tinted(ui, can_delete, "delete", crate::theme::DANGER, &tip).clicked() {
                        *act = Some(3);
                    }
                });
            },
        );
    }

    /// Does what the layer menu of row `k` asked; `marks` are the picked layers, top first.
    /// The menu bar's Layer menu: the current layer's own menu (the same entries as its right-click menu).
    pub(super) fn layer_bar_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let k = d.stack.active;
        if k >= d.stack.list.len() {
            return;
        }
        let marks: Vec<u32> = d.stack.list.iter().rev().map(|l| l.uid).filter(|u| self.layer_list.layer_marks.contains(u)).collect();
        let picks = targets(&marks, d.stack.list[k].uid).len();
        let facts = RowFacts::of(d, k, picks, d.stack.editing_mask());
        let mut pick = None;
        crate::theme::menu_text(ui, "layers", "Layer", |ui| crate::theme::fit_menu(ui, |ui| row_items(ui, &facts, &mut pick)));
        if let Some(what) = pick {
            self.layer_menu(ui.ctx(), d, what, k, &marks);
            Self::touch_all(d);
        }
    }

    fn layer_menu(&mut self, ctx: &egui::Context, d: &mut Doc, what: Menu, k: usize, marks: &[u32]) {
        let uid = d.stack.list[k].uid;
        let picked = targets(marks, uid);
        let mut clear = true;
        match what {
            Menu::Above
            | Menu::Below
            | Menu::SolidFill
            | Menu::PatternFill
            | Menu::Rulers
            | Menu::FillSettings
            | Menu::Rasterize
            | Menu::Effects
            | Menu::ApplyEffects
            | Menu::Duplicate
            | Menu::Rename
            | Menu::MergeDown
            | Menu::Convert => {
                d.stack.switch(&mut d.buf, k);
                match what {
                    Menu::Above => d.stack.add(&mut d.buf, None, None),
                    Menu::Below => d.stack.add_below(&mut d.buf),
                    Menu::SolidFill => d.stack.add_fill(&mut d.buf, layers::Fill::solid(self.paint_colour(1))),
                    Menu::PatternFill => {
                        let pattern = layers::Fill::pattern(layers::FillKind::Checker, self.paint_colour(1), self.paint_colour(2));
                        d.stack.add_fill(&mut d.buf, pattern)
                    }
                    // At the top, and current, so the rulers and symmetry made next go to it.
                    Menu::Rulers => {
                        let at = d.stack.add_ruler_layer(&d.buf, layers::RulerLayer::default());
                        d.stack.switch(&mut d.buf, at);
                    }
                    Menu::FillSettings => {
                        self.show_panel("fill");
                        clear = false;
                    }
                    Menu::Rasterize => d.stack.rasterize(),
                    Menu::Effects => {
                        self.docks.effects_for = Some(uid);
                        self.show_panel("effects");
                        clear = false;
                    }
                    Menu::ApplyEffects => d.stack.apply_effects(&mut d.buf),
                    Menu::Duplicate => d.stack.duplicate(&mut d.buf),
                    Menu::MergeDown => d.stack.merge_down(&mut d.buf),
                    Menu::Convert => d.stack.convert_to_layer(&mut d.buf),
                    _ => {
                        ctx.data_mut(|m| m.insert_temp(egui::Id::unique(("paint_layer_name", uid)), true));
                        clear = false;
                    }
                }
            }
            Menu::MaskReveal | Menu::MaskHide | Menu::MaskSelection | Menu::MaskEdit | Menu::MaskApply | Menu::MaskDelete => {
                if what == Menu::MaskSelection {
                    d.stack.switch(&mut d.buf, k);
                    self.add_mask_from_selection(d);
                } else {
                    let on_mask = k == d.stack.active && d.stack.editing_mask();
                    d.stack.switch(&mut d.buf, k);
                    match what {
                        Menu::MaskReveal => d.stack.add_mask(&mut d.buf, None),
                        Menu::MaskHide => {
                            let n = d.buf.px.len() / 4;
                            d.stack.add_mask(&mut d.buf, Some(vec![0; n]));
                        }
                        Menu::MaskEdit => {
                            if !on_mask {
                                d.stack.edit_mask(&mut d.buf, true);
                            }
                        }
                        Menu::MaskApply => d.stack.apply_mask(&mut d.buf),
                        _ => d.stack.delete_mask(&mut d.buf),
                    }
                }
            }
            Menu::MaskToggle => d.stack.list[k].mask_on = !d.stack.list[k].mask_on,
            Menu::MaskSelect => {
                if let Some(m) = d.stack.mask_px(k, &d.buf) {
                    let values = m.px.chunks_exact(4).map(layers::mask_value).collect();
                    self.reshape(lasso::Shape::from_values(values, m.w, m.h));
                }
                clear = false;
            }
            Menu::Group => {
                d.stack.edit_mask(&mut d.buf, false);
                d.stack.group(&mut d.buf, &picked)
            }
            Menu::Clip => d.stack.list[k].clipped = !d.stack.list[k].clipped,
            Menu::Lock => d.stack.list[k].lock_pixels = !d.stack.list[k].lock_pixels,
            Menu::Isolate => d.stack.list[k].isolated = !d.stack.list[k].isolated,
            Menu::SelectPixels => {
                let px = d.stack.pixels(k, &d.buf);
                let shape = lasso::Shape::from_alpha(&px.px, px.w, px.h);
                self.reshape(shape);
                clear = false;
            }
            Menu::MergePicked => {
                let at: Vec<usize> = (0..d.stack.list.len()).filter(|i| picked.contains(&d.stack.list[*i].uid)).collect();
                d.stack.merge_many(&mut d.buf, &at);
            }
            Menu::MergeVisible => d.stack.merge_visible(&mut d.buf),
            Menu::Delete => {
                d.stack.edit_mask(&mut d.buf, false);
                d.stack.remove_many(&mut d.buf, &picked)
            }
        }
        if clear {
            self.layer_list.layer_marks.clear();
        }
    }

    /// The Fill layer tab (QA-0201) of the Layers dock for the current fill layer: its kind, colours and cell size.
    /// Changes make the layer's pixels again.
    pub(super) fn fill_page(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let active = d.stack.active;
        let Some(mut fill) = d.stack.list[active].fill else {
            dock_hint(ui, "Pick a fill layer, then Fill settings in its menu.");
            return;
        };
        let (brush, second) = (self.paint_colour(1), self.paint_colour(2));
        let (mut raster, before) = (false, fill);
        dock_form(ui, |ui| {
            crate::theme::kit::ComboBox::from_id_salt("paint_fill_kind").selected_text(fill.kind.name()).show_ui(ui, |ui| {
                for kind in layers::FILL_KINDS {
                    crate::theme::kit::selectable_value(ui, &mut fill.kind, kind, kind.name());
                }
            });
            let mut cell = fill.cell as f32;
            ui.add(crate::theme::BarSlider::new(&mut cell, 1.0..=512.0, "Cell").icon("grid", crate::theme::GROUP_5).suffix(" px").thin());
            fill.cell = cell.round() as u32;
            if crate::theme::btn_icon(ui, "brush", crate::theme::GROUP_5, "Use brush colours").clicked() {
                fill.ink = brush;
                fill.paper = second;
            }
            if crate::theme::btn_icon(ui, "pencil", crate::theme::TEXT_SECONDARY, "Rasterize")
                .on_hover_text("Keep the pixels, drop the settings: paint tools work on it")
                .clicked()
            {
                raster = true;
            }
        });
        // One undo step per press: a slider drag changes the fill every frame.
        let held_id = egui::Id::unique("paint_fill_held");
        let held = ui.input(|i| i.pointer.any_down());
        let was_held = ui.data(|m| m.get_temp::<bool>(held_id).unwrap_or(false));
        if raster {
            d.stack.rasterize();
        } else if fill != before {
            d.stack.refill(&mut d.buf, fill, !was_held);
            Self::mark_changed(d);
        }
        ui.data_mut(|m| m.insert_temp(held_id, held && (was_held || fill != before)));
    }

    /// The Layer effects tab (QA-0204) of the Layers dock for the current layer: outline, drop shadow and glow,
    /// each with its switch, colour and sizes.
    /// Layer effects held in `fx_drag` reach their layer once nothing is held, also when the Layer effects tab is
    /// no longer drawn (B13).
    pub(super) fn fx_drag_settle(&mut self, ctx: &egui::Context, doc: &mut Option<Doc>) {
        if self.layer_list.fx_drag.is_none() || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let Some((id, uid, fx)) = self.layer_list.fx_drag.take() else { return };
        if let Some(d) = doc.as_mut().filter(|d| d.id == id)
            && let Some(l) = d.stack.list.iter_mut().find(|l| l.uid == uid)
        {
            l.effects = fx;
            Self::touch_all(d);
        }
    }
    pub(super) fn effects_page(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        use layers::{FX_MAX_OFFSET, FX_MAX_SIZE};
        let active = d.stack.active;
        let l = &d.stack.list[active];
        let folder = l.folder;
        let before = l.effects;
        let mut fx = self.layer_list.fx_drag.filter(|(id, uid, _)| *id == d.id && *uid == l.uid).map_or(before, |(_, _, fx)| fx);
        let mut apply = false;
        let colour = |ui: &mut egui::Ui, c: &mut [u8; 4]| {
            let mut f = c.map(|v| v as f32 / 255.0);
            if crate::theme::color_rgba(ui, &mut f).changed() {
                *c = f.map(|v| (v * 255.0).round() as u8);
            }
        };
        let head = |ui: &mut egui::Ui, on: &mut bool, icon: &str, name: &str, c: &mut [u8; 4]| {
            ui.horizontal(|ui| {
                crate::theme::icon_toggle(ui, on, icon, &format!("{name} on or off"));
                ui.label(egui::RichText::new(name).color(if *on { FX_TINT } else { crate::theme::TEXT_MUTED }));
                colour(ui, c);
            });
        };
        dock_form(ui, |ui| {
            // An effect that is off shows only its switch: its settings fold away until it is on.
            head(ui, &mut fx.outline.on, "edge", "Outline", &mut fx.outline.rings[0].colour);
            if fx.outline.on {
                // Nested rings (QA-0262): the first under the header, each next one around it with its own colour.
                let mut remove = None;
                // The first ring's colour is the header's; its row is named only once there are more.
                let several = fx.outline.used().len() > 1;
                for (i, ring) in fx.outline.used_mut().iter_mut().enumerate() {
                    if i == 0 && several {
                        ui.label(egui::RichText::new("Ring 1").color(FX_TINT));
                    }
                    if i > 0 {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("Ring {}", i + 1)).color(FX_TINT));
                            colour(ui, &mut ring.colour);
                            if crate::theme::icon_btn(ui, "close", &format!("Remove ring {}", i + 1)).clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                    px_bar(ui, &mut ring.size, 1..=FX_MAX_SIZE, "Size", "scale");
                }
                if let Some(i) = remove {
                    fx.outline.remove_ring(i);
                }
                let full = fx.outline.used().len() >= layers::FX_MAX_RINGS;
                let tip = format!("At most {} rings", layers::FX_MAX_RINGS);
                let tip = if full { tip } else { "Add an outline ring around the others".to_string() };
                if crate::theme::icon_btn_tinted(ui, !full, "plus", FX_TINT, &tip).clicked() {
                    fx.outline.add_ring();
                }
            }
            crate::theme::hairline(ui);
            head(ui, &mut fx.shadow.on, "light", "Drop shadow", &mut fx.shadow.colour);
            if fx.shadow.on {
                px_bar(ui, &mut fx.shadow.dx, -FX_MAX_OFFSET..=FX_MAX_OFFSET, "X", "move");
                px_bar(ui, &mut fx.shadow.dy, -FX_MAX_OFFSET..=FX_MAX_OFFSET, "Y", "move");
                px_bar(ui, &mut fx.shadow.blur, 0..=FX_MAX_SIZE, "Blur", "liquid");
            }
            crate::theme::hairline(ui);
            head(ui, &mut fx.glow.on, "sparkle", "Glow", &mut fx.glow.colour);
            if fx.glow.on {
                px_bar(ui, &mut fx.glow.size, 1..=FX_MAX_SIZE, "Size", "scale");
            }
            // A folder has no Apply effects, as in its row menu: it bakes with Convert to layer.
            if !folder {
                crate::theme::hairline(ui);
                if crate::theme::enabled_group(ui, fx.any(), "No effect is on", |ui| {
                    crate::theme::btn_icon(ui, "check", FX_TINT, "Apply effects")
                })
                .inner
                .clicked()
                {
                    apply = true;
                }
            }
        });
        // While a slider or colour is held the settings wait in `fx_drag`; they reach the layer on release (B13).
        let held = ui.ctx().input(|i| i.pointer.any_down());
        let changed = fx != before && !held;
        self.layer_list.fx_drag = (fx != before && held).then_some((d.id, d.stack.list[active].uid, fx));
        if changed {
            d.stack.list[active].effects = fx;
        }
        if apply {
            d.stack.apply_effects(&mut d.buf);
        }
        if changed || apply {
            Self::touch_all(d);
        }
    }

    /// A mask for the current layer from the selection, which then goes;
    /// with no selection the mask shows everything.
    fn add_mask_from_selection(&mut self, d: &mut Doc) {
        let (w, h) = (d.buf.w, d.buf.h);
        let shape = self.active_shape().or_else(|| self.pick.sel.and_then(lasso::Shape::from_rect));
        let values = shape.map(|s| s.values(w, h));
        if values.is_some() {
            self.deselect();
        }
        d.stack.add_mask(&mut d.buf, values);
    }

    /// The mask's preview, remade when the mask changes; None for a layer with no mask.
    fn mask_preview(&mut self, ctx: &egui::Context, d: &Doc, k: usize, uid: u32) -> Option<egui::TextureHandle> {
        let mask = d.stack.mask_px(k, &d.buf)?;
        let key = (d.id, uid | MASK_THUMB);
        if let Some(t) = self.fresh_thumb(ctx, key, mask.version) {
            return Some(t);
        }
        // Sample first, then turn into grey: the whole mask is never walked.
        let (tw, th, small) = ops::thumb(mask.w as usize, mask.h as usize, &mask.px, PREVIEW as usize * 2);
        let values: Vec<u8> = small.chunks_exact(4).map(layers::mask_value).collect();
        let px = layers::values_to_mask(&values);
        let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
        let t = ctx.load_texture(format!("paint_mask_{}_{uid}", d.id), img, egui::TextureOptions::LINEAR);
        self.layer_list.layer_thumbs.insert(key, Thumb { version: mask.version, made: Instant::now(), tex: t.clone() });
        Some(t)
    }

    /// The layer's preview, remade when its pixels change (the version counts every stroke).
    fn layer_preview(&mut self, ctx: &egui::Context, d: &Doc, k: usize, uid: u32, version: u64) -> Option<egui::TextureHandle> {
        let key = (d.id, uid);
        if let Some(t) = self.fresh_thumb(ctx, key, version) {
            return Some(t);
        }
        let pixels = if k == d.stack.active && !d.stack.editing_mask() { Some(&d.buf) } else { d.stack.list[k].buf.as_ref() }?;
        let (tw, th, px) = ops::thumb(pixels.w as usize, pixels.h as usize, &pixels.px, PREVIEW as usize * 2);
        let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
        let t = ctx.load_texture(format!("paint_layer_{}_{uid}", d.id), img, egui::TextureOptions::LINEAR);
        self.layer_list.layer_thumbs.insert(key, Thumb { version, made: Instant::now(), tex: t.clone() });
        Some(t)
    }

    /// The cached preview when it shows `version`, or when it was made under `THUMB_EVERY` ago: a stroke bumps the
    /// version every dab, and remaking the preview (plus its texture upload) per frame slowed painting (B1). A
    /// repaint is asked for so the last change still shows once the stroke stops.
    fn fresh_thumb(&self, ctx: &egui::Context, key: (u32, u32), version: u64) -> Option<egui::TextureHandle> {
        let t = self.layer_list.layer_thumbs.get(&key)?;
        match thumb_wait(t.version, t.made.elapsed(), version) {
            ThumbWait::Ready => Some(t.tex.clone()),
            ThumbWait::Later(left) => {
                ctx.request_repaint_after(left);
                Some(t.tex.clone())
            }
            ThumbWait::Remake => None,
        }
    }

    /// Drops previews of other canvases and of layers that are gone (uids repeat across canvases, B19).
    fn prune_thumbs(&mut self, d: &Doc) {
        let uids: std::collections::HashSet<u32> = d.stack.list.iter().map(|l| l.uid).collect();
        self.layer_list.layer_thumbs.retain(|(doc, uid), _| *doc == d.id && uids.contains(&(uid & !MASK_THUMB)));
    }
}

/// One cached layer or mask preview.
pub(super) struct Thumb {
    version: u64,
    made: Instant,
    tex: egui::TextureHandle,
}

/// The shortest time between two remakes of a changing preview.
const THUMB_EVERY: Duration = Duration::from_millis(250);

#[derive(Debug, PartialEq)]
enum ThumbWait {
    /// The cached preview shows the current pixels.
    Ready,
    /// It is out of date but was made too recently: keep it, look again after this long.
    Later(Duration),
    /// Remake it now.
    Remake,
}

/// Whether a preview made `age` ago for `cached` pixels can stand for `version`.
fn thumb_wait(cached: u64, age: Duration, version: u64) -> ThumbWait {
    if cached == version {
        ThumbWait::Ready
    } else if age < THUMB_EVERY {
        ThumbWait::Later(THUMB_EVERY - age)
    } else {
        ThumbWait::Remake
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/layer_panel/tests.rs"]
mod tests;

/// One whole-pixel setting of the layer effects as a bar slider with its icon (u32 or i32 fields).
fn px_bar<N: Copy + TryFrom<i64> + Into<i64>>(ui: &mut egui::Ui, v: &mut N, range: std::ops::RangeInclusive<N>, label: &str, icon: &str) {
    let mut f = Into::<i64>::into(*v) as f32;
    let (lo, hi) = (Into::<i64>::into(*range.start()) as f32, Into::<i64>::into(*range.end()) as f32);
    ui.add(crate::theme::BarSlider::new(&mut f, lo..=hi, label).icon(icon, crate::theme::GROUP_3).suffix(" px").thin());
    if let Ok(n) = N::try_from(f.round() as i64) {
        *v = n;
    }
}
