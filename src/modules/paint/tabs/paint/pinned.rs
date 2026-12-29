//! Brushes pinned to the tool column (owner request, 2026-12-17): drag a brush tile from the Brushes dock onto the
//! column and it gets a button under the tools; the button picks the brush, drags to reorder, and its menu gives it
//! keys of its own or takes it off. The list is `library::Shelf::pins`, shared by every Paint canvas.
use super::brush_library::TileDrag;
use super::*;
use crate::gfx::brush::{kiln, model::Brush};
use crate::theme::size;
use crate::ui::{actions::Action, keymap};
use egui::{Key, KeyboardShortcut, StrokeKind};

/// Stands in for every pinned brush when its keys are matched (`Action::pressed_with`).
const PIN_KEYS: Action = Action::new("pinned_brush", "Pinned brush");
/// Alpha of the column's outline while a brush tile is over it.
const DROP_ALPHA: u8 = 160;

/// A pinned button being dragged: its place in `Shelf::pins`.
#[derive(Clone, Copy)]
struct PinDrag(usize);

/// What a pinned button's menu or drag asked for this frame.
enum PinAct {
    Pick(String),
    Keys(String),
    ClearKeys(String),
    Move(usize, usize),
    Row(String, BrushRow),
}

/// The menu rows a brush has wherever it stands: on its tile and on its pinned button.
#[derive(Clone, Copy)]
pub(super) enum BrushRow {
    Copy,
    EditCopy,
    Quick,
    Pin,
    Unpin,
}

/// The two ways to copy a brush, in every brush menu and in the current brush's.
pub(super) fn copy_rows(ui: &mut egui::Ui) -> Option<BrushRow> {
    if crate::ui::menu::item(ui, "duplicate", "Duplicate brush").on_hover_text("A copy of your own in Mine").clicked() {
        return Some(BrushRow::Copy);
    }
    let tip = "A copy of your own in Mine, opened in the Brushes module";
    if crate::ui::menu::item(ui, "edit", "Edit a copy in Brushes").on_hover_text(tip).clicked() {
        return Some(BrushRow::EditCopy);
    }
    None
}

/// Draws a brush's shared menu rows and closes the menu on a pick.
pub(super) fn brush_rows(ui: &mut egui::Ui, pinned: bool) -> Option<BrushRow> {
    let mut picked = None;
    if let Some(row) = copy_rows(ui) {
        picked = Some(row);
    }
    ui.separator();
    if crate::ui::menu::item(ui, "plus", "Add to Quick access").clicked() {
        picked = Some(BrushRow::Quick);
    }
    let (icon, text, row) =
        if pinned { ("unpin", "Unpin brush", BrushRow::Unpin) } else { ("pin", "Pin brush to the tools", BrushRow::Pin) };
    if crate::ui::menu::item(ui, icon, text).clicked() {
        picked = Some(row);
    }
    if picked.is_some() {
        ui.close();
    }
    picked
}

/// The brushes that were tool buttons (card 225), with the keys those tools had. Pinned once, in this order.
const TOOL_PINS: [(&str, Option<Key>); 6] = [
    (kiln::SPRAY, Some(Key::S)),
    (kiln::DITHER, None),
    (kiln::SMUDGE, Some(Key::K)),
    (kiln::BLUR, Some(Key::N)),
    (kiln::CLONE, Some(Key::C)),
    (kiln::HEAL, Some(Key::Y)),
];

/// `shelf` with the former tool brushes pinned, the first time Paint sees it (`Shelf::tool_pins`). A key another pin
/// already has is left off.
pub(super) fn with_tool_pins(mut shelf: crate::gfx::brush::library::Shelf) -> crate::gfx::brush::library::Shelf {
    if shelf.tool_pins {
        return shelf;
    }
    let pinned = shelf.change(|shelf| {
        for (uuid, key) in TOOL_PINS {
            let keys = key.map(|k| keymap::to_text(&KeyboardShortcut::new(egui::Modifiers::NONE, k))).unwrap_or_default();
            let taken = !keys.is_empty() && shelf.pins.iter().any(|p| p.keys == keys);
            if !shelf.is_pinned(uuid) {
                shelf.pin(uuid);
                if !taken {
                    shelf.set_pin_keys(uuid, &keys);
                }
            }
        }
        shelf.tool_pins = true;
    });
    // Not saved, they are pinned again next time; the painter hears why.
    if let Err(e) = pinned {
        crate::modules::notify(crate::modules::Level::Warn, format!("Paint could not save the pinned brushes: {e:#}"));
    }
    shelf
}

/// The back of a pinned or Quick access button: lit like the grouped tool buttons, or the hover fill.
pub(super) fn button_back(p: &egui::Painter, rect: ERect, lit: bool, hovered: bool) {
    crate::theme::look::choice(p, rect, crate::theme::look::State::row(lit, hovered));
}

/// The outline of an area that takes a dragged brush or tool (the tool column, Quick access) while one is over it,
/// half its stroke inside its edge.
pub(super) fn drop_outline(p: &egui::Painter, zone: ERect) {
    let edge = EStroke::new(size::SELECTED_EDGE, crate::theme::a(crate::theme::TEXT_SECONDARY, DROP_ALPHA));
    p.rect_stroke(zone.shrink(size::SELECTED_EDGE / 2.0), size::GAP_S, edge, StrokeKind::Inside);
}

impl Paint {
    /// The pinned brushes' buttons, under the tool groups. `columns` is the rail's column count.
    pub(super) fn pinned_buttons(&mut self, ui: &mut egui::Ui, columns: usize) {
        self.brushes.brush_shelf.refresh();
        let pins = self.brushes.brush_shelf.pins.clone();
        let shown: Vec<(usize, String, Brush)> =
            pins.iter().enumerate().filter_map(|(n, p)| self.brush_original(&p.uuid).map(|b| (n, p.keys.clone(), b))).collect();
        if shown.is_empty() {
            return;
        }
        if columns == 1 {
            ui.add_space(size::GAP_S);
        }
        let mut act = None;
        for (n, keys, brush) in &shown {
            let lit = self.brush_lit(&brush.uuid);
            let recording = self.brushes.pin_recording.as_deref() == Some(brush.uuid.as_str());
            let (rect, resp) = ui.allocate_exact_size(vec2(size::TOOL_BUTTON, size::TOOL_BUTTON), Sense::click_and_drag());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, &brush.name));
            let p = ui.painter();
            button_back(p, rect, lit, resp.hovered());
            super::tool_icons::paint_icon(
                p,
                super::tool_icons::Icon::of_brush(brush),
                rect.center(),
                if lit { crate::theme::ACCENT } else { crate::theme::TOOL },
            );
            if recording {
                p.rect_stroke(rect, size::GAP_S, EStroke::new(size::SELECTED_EDGE, crate::theme::ACCENT), StrokeKind::Inside);
            }
            if resp.drag_started() {
                resp.dnd_set_drag_payload(PinDrag(*n));
            }
            if resp.dnd_hover_payload::<PinDrag>().is_some_and(|d| d.0 != *n) {
                crate::theme::drop_line(ui.painter(), rect, crate::theme::DropEdge::Above);
            }
            if let Some(d) = resp.dnd_release_payload::<PinDrag>() {
                act = Some(PinAct::Move(d.0, *n));
            }
            let label = keymap::from_text(keys).map(|k| keymap::label(&k)).unwrap_or_default();
            // What it does, as a tool button's tip says (Clone stamp: how to set the source).
            let resp = crate::theme::steady_tip(resp, |ui| crate::ui::tip::card(ui, &brush.name, &label, &brush.note));
            if resp.clicked() {
                act = Some(PinAct::Pick(brush.uuid.clone()));
            }
            crate::ui::menu::right_click(&resp, |ui| {
                if crate::ui::menu::item(ui, "key", "Set keys for this brush").clicked() {
                    act = Some(PinAct::Keys(brush.uuid.clone()));
                    ui.close();
                }
                if crate::theme::enabled_group(ui, !keys.is_empty(), "This brush has no keys", |ui| {
                    crate::ui::menu::item(ui, "clear", "Clear its keys")
                })
                .inner
                .clicked()
                {
                    act = Some(PinAct::ClearKeys(brush.uuid.clone()));
                    ui.close();
                }
                if let Some(row) = brush_rows(ui, true) {
                    act = Some(PinAct::Row(brush.uuid.clone(), row));
                }
            });
        }
        match act {
            Some(PinAct::Pick(uuid)) => self.pick_pinned(&uuid),
            Some(PinAct::Keys(uuid)) => self.brushes.pin_recording = Some(uuid),
            Some(PinAct::Row(uuid, row)) => self.run_brush_row(uuid, row),
            Some(PinAct::ClearKeys(uuid)) => {
                self.change_shelf(|s| s.set_pin_keys(&uuid, ""));
            }
            Some(PinAct::Move(from, to)) => {
                self.change_shelf(|s| s.move_pin(from, to));
            }
            None => {}
        }
    }

    /// Takes a brush tile dropped on the column (`zone`) and pins it; outlines the column while one is over it.
    pub(super) fn pin_drop(&mut self, ui: &mut egui::Ui, zone: ERect) {
        let ctx = ui.ctx().clone();
        let Some(drag) = egui::DragAndDrop::payload::<TileDrag>(&ctx) else { return };
        if !crate::ui::pointer::Pointer::of(&ctx).pos.is_some_and(|p| zone.contains(p)) {
            return;
        }
        drop_outline(ui.painter(), zone);
        if ctx.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(&ctx);
            self.pin_brush(&drag.1);
        }
    }

    /// Does what a brush's shared menu row says.
    pub(super) fn run_brush_row(&mut self, uuid: String, row: BrushRow) {
        match row {
            BrushRow::Copy => {
                self.copy_brush(&uuid);
            }
            BrushRow::EditCopy => {
                if let Some(copy) = self.copy_brush(&uuid) {
                    crate::gfx::brush::library::send_to_editor(&copy);
                    crate::modules::request_tab("brushes");
                }
            }
            BrushRow::Quick => self.quick_add(super::quick::Entry::Brush(uuid)),
            BrushRow::Pin => self.pin_brush(&uuid),
            BrushRow::Unpin => self.change_shelf(|s| s.unpin(&uuid)),
        }
    }

    /// Pins a brush to the tool column and says where its keys are set.
    pub(super) fn pin_brush(&mut self, uuid: &str) {
        self.change_shelf(|s| s.pin(uuid));
        let name = self.brush_original(uuid).map_or_else(String::new, |b| b.name);
        self.note(format!("{name} is pinned to the tools. Right-click its button there to give it keys"));
    }

    /// Picks a pinned brush, keeping the brush it leaves for the Brush button.
    pub(super) fn pick_pinned(&mut self, uuid: &str) {
        let Some(b) = self.brush_original(uuid) else { return };
        let from_unpinned = !self.on_pinned_brush();
        let mine = &self.brushes.brushes_mine;
        self.kit.pick_pinned(b, from_unpinned, &|id| super::brush_panel::stored(mine, id));
        self.tool = Tool::Brush;
        self.spring = None;
    }

    /// Runs the keys given to pinned brushes, and records the keys of the one whose menu asked for them. Like the
    /// actions in `run_queued`, a pick applies an open transform first and waits while a live edit is open.
    pub(super) fn run_pinned(&mut self, ctx: &egui::Context, mut doc: Option<&mut Doc>) {
        if let Some(uuid) = self.brushes.pin_recording.clone() {
            crate::ui::shortcuts_window::hold_recording(ctx);
            let name = self.brush_original(&uuid).map_or_else(String::new, |b| b.name);
            self.note(format!("Press the keys for {name}. Esc cancels, Backspace removes the keys"));
            if let Some((key, modifiers)) = take_key(ctx) {
                self.brushes.pin_recording = None;
                self.status.clear();
                match key {
                    Key::Escape => {}
                    Key::Backspace | Key::Delete => {
                        self.change_shelf(|s| s.set_pin_keys(&uuid, ""));
                    }
                    _ => self.give_pin_keys(&uuid, KeyboardShortcut::new(modifiers, key)),
                }
            }
            return;
        }
        if self.dialog.is_some() {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        for pin in self.brushes.brush_shelf.pins.clone() {
            let Some(keys) = keymap::from_text(&pin.keys) else { continue };
            if !ctx.input_mut(|i| PIN_KEYS.pressed_with(Some(keys), i, typing)) {
                continue;
            }
            if let Some(kind) = self.live.as_ref().map(|l| l.kind) {
                self.status = format!("Apply or cancel {} first", kind.name());
                continue;
            }
            if let Some(d) = doc.as_deref_mut() {
                self.finish_drag(d);
                self.xform_commit(d);
            }
            self.pick_pinned(&pin.uuid);
        }
    }

    /// Gives the pinned brush `keys`, unless Kiln or another action or pinned brush already uses them.
    fn give_pin_keys(&mut self, uuid: &str, keys: KeyboardShortcut) {
        let text = keymap::to_text(&keys);
        let shown = keymap::label(&keys);
        if let Some(what) = keymap::reserved_for(&keys) {
            self.status = format!("Kiln uses {shown} for {what} in every module");
        } else if let Some(other) =
            actions::KEYS.actions().find(|a| keymap::keys(actions::TAB, a).is_some_and(|k| keymap::to_text(&k) == text))
        {
            self.status = format!("{shown} already runs {}: change that key first", other.label);
        } else if self.brushes.brush_shelf.pins.iter().any(|p| p.uuid != uuid && p.keys == text) {
            self.status = format!("{shown} already picks another pinned brush");
        } else {
            self.change_shelf(|s| s.set_pin_keys(uuid, &text));
            self.note(format!("{shown} picks this brush"));
        }
    }
}

/// The next key press of this frame, taken out of the input so nothing else sees it.
fn take_key(ctx: &egui::Context) -> Option<(Key, egui::Modifiers)> {
    ctx.input_mut(|i| {
        let at = i.events.iter().position(|e| matches!(e, egui::Event::Key { pressed: true, repeat: false, .. }))?;
        match i.events.remove(at) {
            egui::Event::Key { key, modifiers, .. } => Some((key, modifiers)),
            _ => None,
        }
    })
}
