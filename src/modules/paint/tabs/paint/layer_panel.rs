use super::actions::{MERGE_DOWN, with_keys};
use super::adjust::{Kind, Params};
use super::{Doc, Paint, lasso, layers};
use crate::theme::size;
use eframe::egui;

mod clip;
mod drag;
mod menu;
mod pages;
mod thumbs;
use menu::{Menu, RowFacts, row_menu};
pub(super) use pages::Under;
pub(super) use thumbs::Thumb;

/// A layer row: the tall panel row, with its preview inside the row's gaps (QA-0006).
const ROW_H: f32 = size::ROW_TALL;
const PREVIEW: f32 = size::ROW_TALL - 2.0 * size::GAP_S;
/// The blend mode dropdown beside the opacity bar.
const LAYER_MODE_W: f32 = 128.0;
/// The room the count of picked layers takes in words.
const PICKED_W: f32 = 88.0;
/// The blend modes as indices into `layers::MODES`, like modes together: plain, darkening, lightening, contrast,
/// comparing, and by hue, saturation and lightness.
const MODE_GROUPS: [&[u8]; 6] =
    [&[0, 24], &[5, 1, 8, 9, 22], &[6, 2, 7, 4, 23], &[3, 10, 11, 12, 13], &[14, 15, 16, 17], &[18, 19, 20, 21]];
/// The layer colour's strip along a preview's left edge (QA-0081).
const TINT_STRIP: f32 = 4.0;
/// What a layer row's tip says.
const PICK_TIP: &str = "Drag to move it, double-click to rename. Ctrl or Shift+click picks several layers";
/// The layer colour toggle's side and its swatch inside, the size of `theme::icon_toggle`.
const TINT_BUTTON: f32 = 24.0;
const TINT_SWATCH: f32 = 12.0;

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
    crate::theme::look::choice(p, rect, crate::theme::look::State::row(*on, resp.hovered()));
    let swatch = egui::Rect::from_center_size(rect.center(), egui::vec2(TINT_SWATCH, TINT_SWATCH));
    let fill = if *on { egui::Color32::from_rgb(tint[0], tint[1], tint[2]) } else { crate::theme::TEXT_MUTED };
    p.rect_filled(swatch, 2.0, fill);
    p.rect_stroke(swatch, 2.0, egui::Stroke::new(1.0, crate::theme::SEPARATOR), egui::StrokeKind::Inside);
    resp.on_hover_text(tip)
}

/// The mask colour: every mask entry and its preview's edit ring share it (QA-0194).
const MASK_TINT: egui::Color32 = crate::theme::GROUP_7;

/// A menu label for one layer or folder, or for `n` picked layers ("Delete layer", "Delete 3 layers").
pub(super) fn for_picks(verb: &str, n: usize, what: &str) -> String {
    if n > 1 { crate::util::text::pl(format!("{verb} {n} layer(s)")) } else { format!("{verb} {what}") }
}

/// The layers a menu entry or a key acts on: every picked layer when the row is one of two or more picks, else the
/// row alone.
pub(super) fn targets(marks: &[u32], row: u32) -> Vec<u32> {
    if marks.len() > 1 && marks.contains(&row) { marks.to_vec() } else { vec![row] }
}

/// What a button of the actions row over the list does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Act {
    Add,
    AddFolder,
    Duplicate,
    /// The picked layers, else the current one into the one below.
    Merge,
    Delete,
    Up,
    Down,
    BringBack,
    /// A mask from the selection.
    Mask,
    /// A mask that hides the whole layer.
    HidingMask,
}

/// Where it is noted that the layer's row shows its name field.
fn rename_id(uid: u32) -> egui::Id {
    egui::Id::unique(("paint_layer_name", uid))
}

/// The Delete key went down this frame, whoever took it since.
pub(super) fn delete_pressed(ctx: &egui::Context) -> bool {
    let is_delete = |e: &egui::Event| matches!(e, egui::Event::Key { key: egui::Key::Delete, pressed: true, .. });
    ctx.input(|i| i.raw.events.iter().any(is_delete))
}

/// Opens the name field in the row of the layer `uid`, the current one.
pub(super) fn rename_layer(ctx: &egui::Context, uid: u32) {
    ctx.data_mut(|m| m.insert_temp(rename_id(uid), true));
}

/// The blend mode as the panel names it: a folder that passes its contents through has none of its own.
fn mode_shown(l: &layers::Layer) -> &'static str {
    if l.passes_through() { "Pass through" } else { l.mode_name() }
}

/// Why paint tools, locks and pixel selection don't apply to a layer of this kind.
fn paintless(kind: layers::LayerKind) -> Option<&'static str> {
    match kind {
        layers::LayerKind::Folder => Some("A folder has no pixels of its own"),
        layers::LayerKind::Correction => Some("A correction layer has no pixels of its own"),
        layers::LayerKind::Rulers => Some("A ruler layer has no pixels"),
        _ => None,
    }
}

/// Why a correction layer that is wired to a node has no settings of its own.
const FOLLOWS: &str = "This layer follows a node on the artboard: its settings are there";

/// Where the picture of a linked layer comes from.
struct Origin {
    /// The canvas to paint it on; None for what a node makes.
    canvas: Option<u32>,
    name: String,
}

impl Origin {
    /// Says whose picture it is, and so where it can be changed (QA-0288).
    fn line(&self) -> String {
        if self.canvas.is_some() { format!("Edited on {}", self.name) } else { format!("Made by {}", self.name) }
    }
}

/// The quiet line over a layer's name, its look without a click (QA-0281): the opacity, then the blend mode.
/// Ruler layers have neither. A linked layer's says first where it comes from, as a narrow dock cuts the line's end.
fn look_line(l: &layers::Layer, origin: Option<&Origin>) -> (String, egui::Color32) {
    if l.kind() == layers::LayerKind::Rulers {
        return (String::new(), crate::theme::TEXT_MUTED);
    }
    let mode = match &l.linked {
        _ if l.guide => format!("Guide · {}", mode_shown(l)),
        Some(_) if l.wired && origin.is_none() => format!("Linked · {}", mode_shown(l)),
        _ => mode_shown(l).to_string(),
    };
    let pct = (l.opacity * 100.0).round();
    let from = match origin {
        Some(o) => format!("{} · ", o.line()),
        // What it came from is gone: its last picture is an ordinary layer's now.
        None if l.linked.is_some() && !l.wired => "Was linked · ".to_string(),
        None => String::new(),
    };
    let text = format!("{from}{pct} % {mode}");
    (text, if l.mode == 0 || !l.shown { crate::theme::TEXT_MUTED } else { crate::theme::TEXT_SECONDARY })
}

impl Paint {
    /// The picked layers, top first. None on another canvas than the panel last showed: uids repeat across canvases.
    pub(super) fn picked(&self, d: &Doc) -> Vec<u32> {
        if self.layer_list.layer_marks_doc != Some(d.id) {
            return vec![];
        }
        d.stack.list.iter().rev().map(|l| l.uid).filter(|u| self.layer_list.layer_marks.contains(u)).collect()
    }

    /// Merges the picked layers, or with fewer than two the current one into the one below (QA-0278). When it can't, the
    /// status line says why.
    pub(super) fn merge_current(&mut self, d: &mut Doc) {
        let picked = self.picked(d);
        let many = picked.len() > 1;
        let why = if many { d.stack.merge_picks_why_not(&picked) } else { d.stack.merge_down_why_not(d.stack.active) };
        if let Some(why) = why {
            self.status = format!("Not merged: {why}");
            return;
        }
        self.settle(d);
        if many {
            d.stack.merge_picks(&mut d.buf, &picked);
        } else {
            d.stack.edit_mask(&mut d.buf, false);
            d.stack.merge_down(&mut d.buf);
        }
        self.layer_list.layer_marks.clear();
        Self::touch_all(d);
    }

    pub(super) fn layer_panel(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let mut changed = false;
        let mut act: Option<Act> = None;
        let mut new_reference: Option<usize> = None;
        let mut switch = None;
        let mut menu: Option<(Menu, usize)> = None;
        let mut solo: Option<usize> = None;
        let mut mask_view: Option<usize> = None;
        let mut go_to = None;
        let d_len = d.stack.list.len();
        if self.layer_list.layer_marks_doc != self.canvases.cur {
            self.layer_list.layer_marks.clear();
            self.layer_list.layer_marks_doc = self.canvases.cur;
        }
        let mut moved: Option<drag::Drop> = None;
        self.layer_list.under_pointer = ui.rect_contains_pointer(ui.max_rect());
        // The shell gives Delete to "Erase selected area" before this panel sees it, so that action asks for it here.
        let asked = std::mem::take(&mut self.layer_list.delete_wanted);
        if d.stack.can_remove() && (asked || crate::theme::delete_here(ui)) {
            act = Some(Act::Delete);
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
        self.layer_actions(ui, d, &mut act);
        let marks = self.picked(d);
        let listed: Vec<u32> = (0..d_len).rev().filter(|k| !d.stack.folded_away(*k)).map(|k| d.stack.list[k].uid).collect();
        let list_h = ui.available_height().max(ROW_H);
        let scroll = egui::ScrollArea::vertical().id_salt("paint_layer_list").max_height(list_h);
        scroll.auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let active = d.stack.active;
            let active_uid = d.stack.list[active].uid;
            let refused = d.stack.why_not(layers::Edit::Paint);
            let ctx = ui.ctx().clone();
            self.prune_thumbs(d);
            let mut rows: Vec<drag::Listed> = vec![];
            for k in (0..d.stack.list.len()).rev() {
                if d.stack.folded_away(k) {
                    continue;
                }
                let depth = d.stack.depth(k);
                let inset = clip::inset(&d.stack, k);
                let base = d.stack.clip_base_of(k).map(|b| d.stack.list[b].name.clone());
                let on_mask = k == active && d.stack.editing_mask();
                let (uid, version) = {
                    let l = &d.stack.list[k];
                    let pixels = if k == active && !on_mask { Some(&d.buf) } else { l.buf.as_ref() };
                    (l.uid, pixels.map_or(0, |b| b.version))
                };
                let preview = if d.stack.list[k].folder || d.stack.list[k].correction.is_some() {
                    None
                } else {
                    self.layer_preview(&ctx, d, k, uid, version)
                };
                let mask_preview = self.mask_preview(&ctx, d, k, uid);
                let facts = RowFacts::of(d, k, &targets(&marks, uid), on_mask);
                let marked = self.layer_list.layer_marks.contains(&uid);
                let mut row_pick = None;
                let mut mask_click: Option<Menu> = None;
                let l = &mut d.stack.list[k];
                let origin = l.linked.as_ref().filter(|_| l.wired).and_then(|k| {
                    let canvas = self.joined.links.source_of(k.from, k.out).map(|(canvas, _)| canvas);
                    Some(Origin { canvas, name: self.joined.fed.from.get(&(d.id, uid))?.clone() })
                });
                ui.push_id(l.uid, |ui| {
                    use crate::ui::tree_list::{Part, Row};
                    let edit_id = rename_id(l.uid);
                    let renaming = k == active && ui.data(|d| d.get_temp::<bool>(edit_id)).unwrap_or(false);
                    if !renaming {
                        // Leaving the rename (the row stops being active, or undo) must not reopen it later.
                        ui.data_mut(|d| d.remove::<bool>(edit_id));
                    }
                    let name = l.name.clone();
                    let ink = if l.shown { crate::theme::TEXT } else { crate::theme::TEXT_MUTED };
                    let fold = l.folder.then_some(l.open);
                    let fold_tip = if l.open { "Collapse this folder" } else { "Expand this folder" };
                    let (look, look_ink) = look_line(l, origin.as_ref());
                    let mut row = Row::new(egui::Id::unique(("paint_layer_grab", l.uid)), &name)
                        .depth(depth)
                        .inset(inset)
                        .above(&look, look_ink)
                        .height(ROW_H)
                        .selected(k == active)
                        .marked(marked)
                        .ink(ink)
                        .renaming(renaming);
                    if fold.is_some() {
                        row = row.fold(fold, fold_tip);
                    }
                    let mut thumb_clicked = false;
                    let shown_row = row.show(ui, |ui, part| match part {
                        Part::Eye => {
                            let tip = if l.shown {
                                "Shown: click to hide this layer, Alt+click to show it alone"
                            } else {
                                "Hidden: click to show this layer, Alt+click to show it alone"
                            };
                            if crate::theme::eye_toggle(ui, l.shown, tip).clicked() {
                                if ui.input(|i| i.modifiers.alt) {
                                    solo = Some(k);
                                } else {
                                    l.shown = !l.shown;
                                    changed = true;
                                }
                            }
                        }
                        Part::Picture => {
                            // The edit marker: the brush on the layer paint goes to, a tick on the other picked ones.
                            // Its orange is an exception to docs/design.md rule 5: the owner picked it (mockup A).
                            let (slot, mark) = ui.allocate_exact_size(egui::vec2(size::ICON, PREVIEW), egui::Sense::hover());
                            if k == active {
                                let ink = if refused.is_some() { crate::theme::TEXT_MUTED } else { crate::theme::ACCENT };
                                crate::theme::glyph(ui.painter(), "brush", slot.center(), ink);
                                crate::theme::kit::name(ui, mark, "Paint goes to this layer")
                                    .on_hover_text(refused.unwrap_or("Paint goes to this layer"));
                            } else if marked {
                                crate::theme::glyph(ui.painter(), "check", slot.center(), crate::theme::TEXT_MUTED);
                                crate::theme::kit::name(ui, mark, "Picked").on_hover_text("Picked");
                            }
                            if l.folder {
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
                            } else if let Some(c) = &l.correction {
                                // No picture of its own: what it does stands for it.
                                crate::theme::glyph(ui.painter(), c.kind.icon(), rect.center(), l.kind().colour());
                                ui.interact(rect, egui::Id::unique("layer_kind").with(k), egui::Sense::hover()).on_hover_text(format!(
                                    "{}: {}",
                                    l.kind().label(),
                                    c.kind.name()
                                ));
                            } else {
                                crate::app::wallpaper::solid(ui, rect, crate::app::wallpaper::Solid::Thumbnail);
                                crate::ui::canvas2d::checker_with(
                                    ui.painter(),
                                    rect,
                                    PREVIEW / 6.0,
                                    crate::theme::CONTROL,
                                    crate::theme::DOCK,
                                );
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
                            if !l.folder && l.correction.is_none() {
                                // The kind of layer, in a badge at the thumbnail's corner: text, fill or picture (paint).
                                let kind = l.kind();
                                let badge = crate::theme::corner_badge(ui.painter(), rect, kind.icon(), kind.colour());
                                ui.interact(badge, egui::Id::unique("layer_kind").with(k), egui::Sense::hover())
                                    .on_hover_text(kind.label());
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
                                let (mrect, mresp) =
                                    crate::theme::kit::hand_drawn(ui, egui::vec2(PREVIEW, PREVIEW), egui::Sense::click(), "Layer mask");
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
                        }
                        Part::Name => {
                            let width = ui.available_width();
                            let name = ui.add(crate::theme::kit::TextEdit::singleline(&mut l.name).id(edit_id).desired_width(width));
                            if name.lost_focus() {
                                ui.data_mut(|d| d.insert_temp(edit_id, false));
                            } else {
                                name.request_focus();
                            }
                            row_menu(&name, &facts, &mut row_pick);
                        }
                        Part::Marks => {
                            // The marks a layer carries, at the row's right end: clipped, locks, reference.
                            let quiet = crate::theme::TEXT_MUTED;
                            let clip_ink = if base.is_some() { quiet } else { crate::theme::WARNING };
                            let badges = [
                                (l.clipped, "clip", clip::tip(base.as_deref()), clip_ink),
                                (l.keep_alpha, "lock", "Alpha lock".into(), quiet),
                                (l.lock_pixels, "pixels", "Pixels locked".into(), quiet),
                                (l.lock_pos, "anchor", "Position locked".into(), quiet),
                                (l.reference, "onion", "Reference layer".into(), quiet),
                                (l.gives, "nodes", "Has its own dot on the artboard".into(), quiet),
                            ];
                            // Laid out from the right end, so the last mark goes first.
                            for (_, glyph, tip, ink) in badges.into_iter().rev().filter(|b| b.0) {
                                let (r, resp) = ui.allocate_exact_size(egui::vec2(size::ICON, size::ICON), egui::Sense::hover());
                                crate::theme::glyph(ui.painter(), glyph, r.center(), ink);
                                resp.on_hover_text(tip);
                            }
                            if let Some((from, o)) = origin.as_ref().and_then(|o| Some((o.canvas?, o))) {
                                let tip = format!("{}: click to go there", o.line());
                                if crate::theme::icon_btn(ui, "link", &tip).clicked() {
                                    go_to = Some(from);
                                }
                            }
                        }
                    });
                    if shown_row.fold_clicked {
                        l.open = !l.open;
                        changed = true;
                    }
                    let grab = crate::theme::steady_tip(shown_row.row, |ui| {
                        // Whole here, as a narrow dock cuts the row's two lines.
                        ui.label(if look.is_empty() { l.name.clone() } else { format!("{}: {look}", l.name) });
                        ui.label(egui::RichText::new(PICK_TIP).color(crate::theme::TEXT_MUTED));
                    });
                    row_menu(&grab, &facts, &mut row_pick);
                    if grab.drag_started() {
                        self.layer_list.layer_drag = Some(l.uid);
                    }
                    if grab.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    }
                    let level = grab.rect.left() + depth as f32 * crate::ui::tree_list::INDENT + inset;
                    // A clipped layer's own step is no level: dropped beside it, layers land in line with its base.
                    let level = if l.clipped { level - clip::GUTTER } else { level };
                    rows.push(drag::Listed { k, rect: grab.rect, level });
                    if grab.double_clicked() && k == active {
                        ui.data_mut(|d| d.insert_temp(edit_id, true));
                    }
                    // A click on the thumbnail counts as a click on the row. Ctrl+click on a layer's thumbnail selects
                    // its pixels; Ctrl+click on the row marks it for several-layer actions.
                    if grab.clicked() || thumb_clicked {
                        let m = ui.input(|i| i.modifiers);
                        if thumb_clicked && m.command && l.has_pixels() {
                            row_pick = Some(Menu::SelectPixels);
                        } else if m.shift {
                            self.layer_list.layer_marks =
                                crate::util::list::range_between(&listed, active_uid, l.uid).into_iter().collect();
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
            // Under the drag's marks, which fade the dragged rows and say where they land.
            clip::lines(ui, &d.stack, &rows);
            moved = self.drag_layers(ui, d, &rows, &marks);
        });
        if let Some(from) = go_to {
            self.select_tex(from);
        }
        let before = d.stack.list.len();
        self.layer_list.layer_marks.retain(|uid| d.stack.list.iter().any(|l| l.uid == *uid));
        if mask_view.is_some() || switch.is_some() || act.is_some() || moved.is_some() {
            // A transform or adjustment still open becomes its own undo step (or goes) before the layers change under it.
            self.settle(d);
        }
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
        if act.is_some_and(|a| !matches!(a, Act::Mask | Act::HidingMask)) || moved.is_some() {
            d.stack.edit_mask(&mut d.buf, false);
        }
        if let Some((uids, to)) = moved {
            d.stack.move_many(&mut d.buf, &uids, to.to, to.place);
            changed = true;
        }
        match act {
            Some(Act::Add) => d.stack.add(&mut d.buf, None, None),
            Some(Act::Duplicate) => d.stack.duplicate(&mut d.buf),
            Some(Act::Merge) => self.merge_current(d),
            Some(Act::Delete) => {
                let uid = d.stack.list[d.stack.active].uid;
                let gone = targets(&marks, uid);
                d.stack.remove_many(&mut d.buf, &gone);
                self.layer_list.layer_marks.clear();
            }
            Some(Act::Up) => d.stack.shift(&mut d.buf, true),
            Some(Act::Down) => d.stack.shift(&mut d.buf, false),
            Some(Act::BringBack) => d.stack.restore(&mut d.buf),
            Some(Act::AddFolder) => d.stack.add_folder(&mut d.buf),
            Some(Act::Mask) => self.add_mask_from_selection(d),
            Some(Act::HidingMask) => {
                let n = d.buf.px.len() / 4;
                d.stack.add_mask(&mut d.buf, Some(vec![0; n]));
            }
            None => {}
        }
        if changed || act.is_some() || d.stack.list.len() != before {
            Self::touch_all(d);
        }
    }

    /// The whole canvas is redrawn from the stack and the change is counted for the undo step.
    pub(super) fn touch_all(d: &mut Doc) {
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
            ui.spacing_mut().combo_width = LAYER_MODE_W;
            crate::ui::menu::drop_down(ui, mode_shown(l), |ui| {
                for (n, group) in MODE_GROUPS.iter().enumerate() {
                    if n > 0 {
                        ui.separator();
                    }
                    for &mode in *group {
                        let row = crate::ui::menu::value(ui, &mut l.mode, mode, layers::MODES[mode as usize]);
                        *changed |= row.changed();
                        if row.clicked() {
                            ui.close();
                        }
                    }
                }
            })
            .on_hover_text("Blend mode: how this layer mixes with the ones below");
            // The mockup's bar field ("Opacity 100"), filling the rest of the row so it never runs past the dock.
            let mut pct = l.opacity * 100.0;
            let bar = crate::theme::BarSlider::new(&mut pct, 0.0..=100.0, "Opacity").suffix(" %");
            if ui.add_sized([ui.available_width(), size::ROW], bar).on_hover_text("How see-through this layer is").changed() {
                l.opacity = pct / 100.0;
                *changed = true;
            }
        });
        // Wraps: with the alpha lock and the layer colour the row is wider than a narrow dock. Three groups, each in
        // its colour with a line between: how the layer shows (clip, its dot), its locks, reference and colour.
        ui.horizontal_wrapped(|ui| {
            use crate::theme::icon_toggle;
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            *changed |= icon_toggle(ui, &mut l.clipped, "clip", "Clip to the layer below: only shows where the one below has paint")
            .changed();
            let pictureless = matches!(l.kind(), layers::LayerKind::Correction | layers::LayerKind::Rulers);
            *changed |= crate::theme::enabled_group(ui, !pictureless, "This layer has no picture to pass on", |ui| {
                icon_toggle(ui, &mut l.gives, "nodes", "Dot on the artboard: wire this layer on without the rest of the canvas")
            })
            .inner
            .changed();
            // Greyed, not gone, where the layer has no paint to look at or to lock, so the row stays put.
            let why = paintless(l.kind()).filter(|_| l.rulers.is_none());
            let icon_toggle = |ui: &mut egui::Ui, on: &mut bool, icon: &str, tip: &str| match why {
                Some(why) => crate::theme::icon_btn_if(ui, false, icon, why),
                None => icon_toggle(ui, on, icon, tip),
            };
            ui.separator();
            *changed |=
                icon_toggle(ui, &mut l.keep_alpha, "lock", "Alpha lock: paint only where this layer already has paint")
                    .changed();
            *changed |=
                icon_toggle(ui, &mut l.lock_pixels, "pixels", "Lock pixels: no paint tool or fill changes this layer")
                    .changed();
            *changed |= icon_toggle(ui, &mut l.lock_pos, "anchor", "Lock position: Move and the transform leave this layer where it is")
            .changed();
            ui.separator();
            let was = l.reference;
            if icon_toggle(ui, &mut l.reference, "onion", "Reference layer: Fill, the magic wand and Colour range look at this layer's colours, not the current layer's. One at a time")
            .changed()
            {
                *changed = true;
                *new_reference = (!was).then_some(active);
            }
            let no_tint = why.filter(|_| l.correction.is_some());
            let tint = crate::theme::enabled_group(ui, no_tint.is_none(), no_tint.unwrap_or_default(), |ui| {
                tint_toggle(ui, &mut l.tint_on, l.tint)
            });
            *changed |= tint.inner.changed();
            if l.tint_on && l.correction.is_none() {
                if crate::ui::colour::button(ui, &mut l.tint).on_hover_text("This layer's colour").changed() {
                    *changed = true;
                }
            }
            let n = self.layer_list.layer_marks.len();
            if n > 0 {
                ui.add_space(size::GAP_M);
                // The number alone where the words would wrap and push the list down.
                let room = ui.available_size_before_wrap().x;
                let text = if room < PICKED_W { n.to_string() } else { format!("{n} picked") };
                let clear = crate::theme::icon_text_button(ui, "close", &text, false, "Picked layers: click to clear the picks");
                if clear.clicked() {
                    self.layer_list.layer_marks.clear();
                }
            }
        });
    }

    /// The actions over the list, Delete in red at the right. Not the panel frame's footer: the owner picked this
    /// arrangement (mockup A, 2026-12-30).
    fn layer_actions(&mut self, ui: &mut egui::Ui, d: &Doc, act: &mut Option<Act>) {
        crate::theme::footer(ui, |ui| {
            let what = if d.stack.list[d.stack.active].folder { "folder" } else { "layer" };
            let picks = self.layer_list.layer_marks.len();
            let merge = if picks > 1 { d.stack.merge_picks_why_not(&self.picked(d)) } else { d.stack.merge_down_why_not(d.stack.active) };
            let (can_up, can_down) = (d.stack.shift_target(true).is_some(), d.stack.shift_target(false).is_some());
            let up_tip = if can_up { format!("Move this {what} up") } else { "Move up: already at the top".into() };
            let down_tip = if can_down { format!("Move this {what} down") } else { "Move down: already at the bottom".into() };
            let merge_tip = match merge {
                Some(why) => format!("Merge: {why}"),
                None if picks > 1 => with_keys(&for_picks("Merge", picks, what), &MERGE_DOWN),
                None => with_keys("Merge down into the layer below", &MERGE_DOWN),
            };
            let buttons: [(Act, bool, &str, String); 4] = [
                (Act::Add, true, "plus", "New layer".into()),
                (Act::AddFolder, true, "folder", "New folder".into()),
                (Act::Duplicate, true, "duplicate", format!("Duplicate this {what}")),
                (Act::Merge, merge.is_none(), "merge", merge_tip),
            ];
            for (what, on, icon, tip) in buttons {
                if crate::theme::icon_btn_if(ui, on, icon, &tip).clicked() {
                    *act = Some(what);
                }
            }
            // Add mask (QA-0194): from the selection when there is one, Alt+click hides all.
            let masked = d.stack.list[d.stack.active].masked();
            let mask_tip = if masked { "Add mask: this layer has one" } else { "Add a layer mask (Alt+click: hide all)" };
            if crate::theme::icon_btn_if(ui, !masked, "mask", mask_tip).clicked() {
                *act = Some(if ui.input(|i| i.modifiers.alt) { Act::HidingMask } else { Act::Mask });
            }
            for (what, on, icon, tip) in [(Act::Up, can_up, "up", up_tip), (Act::Down, can_down, "down", down_tip)] {
                if crate::theme::icon_btn_if(ui, on, icon, &tip).clicked() {
                    *act = Some(what);
                }
            }
            if !d.stack.removed.is_empty() && crate::theme::icon_btn(ui, "reset", "Bring back the last removed layers").clicked() {
                *act = Some(Act::BringBack);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can_delete = d.stack.can_remove();
                let n = targets(&self.layer_list.layer_marks.iter().copied().collect::<Vec<_>>(), d.stack.list[d.stack.active].uid).len();
                let tip = if can_delete {
                    format!("{} (Delete)", for_picks("Delete", n, &format!("this {what}")))
                } else {
                    "Delete: something has to stay".into()
                };
                if crate::theme::icon_btn_if(ui, can_delete, "delete", &tip).clicked() {
                    *act = Some(Act::Delete);
                }
            });
        });
    }

    /// The selection, a plain box too.
    fn selected_shape(&self) -> Option<lasso::Shape> {
        self.active_shape().or_else(|| self.pick.sel.and_then(lasso::Shape::from_rect))
    }

    /// A new correction layer over the current one, only on the selection when there is one, with its settings open.
    fn add_correction(&mut self, d: &mut Doc, kind: Kind) {
        let Some(correction) = layers::Correction::new(kind, &Params::default()) else { return };
        d.stack.add_correction(&mut d.buf, correction);
        if self.selected_shape().is_some() {
            self.add_mask_from_selection(d);
        }
        if kind != Kind::Invert {
            self.show_panel("fill");
        }
    }

    /// A mask for the current layer from the selection, which then goes;
    /// with no selection the mask shows everything.
    fn add_mask_from_selection(&mut self, d: &mut Doc) {
        let (w, h) = (d.buf.w, d.buf.h);
        let shape = self.selected_shape();
        let values = shape.map(|s| s.values(w, h));
        if values.is_some() {
            self.deselect();
        }
        d.stack.add_mask(&mut d.buf, values);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/layer_panel/tests.rs"]
mod tests;
