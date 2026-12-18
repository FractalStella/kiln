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
/// Alphas of a lit pinned button's fill and edge, as the grouped tool buttons draw them.
const LIT_FILL: u8 = 30;
const LIT_EDGE: u8 = 110;
/// Alpha of the column's outline while a brush tile is over it.
const DROP_ALPHA: u8 = 160;
/// Lifts a pinned button's key caps off the button's bottom edge.
const KEY_LIFT: f32 = 1.0;
/// A pinned button's tint: the paint group's colour, like the Brush button.
const PIN_TINT: egui::Color32 = crate::theme::GROUP_2;

/// A pinned button being dragged: its place in `Shelf::pins`.
#[derive(Clone, Copy)]
struct PinDrag(usize);

/// What a pinned button's menu or drag asked for this frame.
enum PinAct {
    Pick(String),
    Keys(String),
    ClearKeys(String),
    Remove(String),
    Move(usize, usize),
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
    // Not saved, it is pinned again next time; nothing else is lost.
    let _ = shelf.save();
    shelf
}

impl Paint {
    /// The pinned brushes' buttons, under the tool groups. `columns` is the rail's column count.
    pub(super) fn pinned_buttons(&mut self, ui: &mut egui::Ui, columns: usize) {
        let pins = self.brush_shelf.pins.clone();
        let shown: Vec<(usize, String, Brush)> =
            pins.iter().enumerate().filter_map(|(n, p)| self.brush_original(&p.uuid).map(|b| (n, p.keys.clone(), b))).collect();
        if shown.is_empty() {
            return;
        }
        if columns == 1 {
            ui.add_space(size::GAP_S);
        } else {
            ui.end_row();
        }
        let mut act = None;
        for (n, keys, brush) in &shown {
            let lit = self.opts.brush.uuid == brush.uuid && self.tool == Self::tool_for(&brush.uuid);
            let recording = self.pin_recording.as_deref() == Some(brush.uuid.as_str());
            let (rect, resp) = ui.allocate_exact_size(vec2(size::TOOL_BUTTON, size::TOOL_BUTTON), Sense::click_and_drag());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, &brush.name));
            let p = ui.painter();
            if lit {
                p.rect_filled(rect, size::GAP_S, crate::theme::a(crate::theme::ACCENT, LIT_FILL));
                p.rect_stroke(rect, size::GAP_S, EStroke::new(1.0, crate::theme::a(crate::theme::ACCENT, LIT_EDGE)), StrokeKind::Inside);
            } else if resp.hovered() {
                p.rect_filled(rect, size::GAP_S, crate::theme::HOVER);
            }
            super::tool_icons::paint_icon(
                p,
                super::tool_icons::Icon::of_brush(brush),
                rect.center(),
                if lit { crate::theme::ACCENT } else { PIN_TINT },
            );
            if recording {
                p.rect_stroke(rect, size::GAP_S, EStroke::new(size::SELECTED_EDGE, crate::theme::ACCENT), StrokeKind::Inside);
            }
            if let Some(k) = keymap::from_text(keys) {
                crate::theme::keycaps(
                    p,
                    rect.right_bottom() - vec2(size::GAP_S, size::GAP_S + KEY_LIFT),
                    &keymap::label(&k),
                    crate::theme::TEXT_MUTED,
                );
            }
            if resp.drag_started() {
                resp.dnd_set_drag_payload(PinDrag(*n));
            }
            if resp.dnd_hover_payload::<PinDrag>().is_some_and(|d| d.0 != *n) {
                let y = rect.top() - size::GAP_S / 2.0;
                ui.painter()
                    .line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], EStroke::new(size::SELECTED_EDGE, crate::theme::TEXT));
            }
            if let Some(d) = resp.dnd_release_payload::<PinDrag>() {
                act = Some(PinAct::Move(d.0, *n));
            }
            let label = keymap::from_text(keys).map(|k| keymap::label(&k)).unwrap_or_default();
            let resp = crate::theme::steady_tip(resp, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&brush.name).strong().color(crate::theme::TEXT));
                    let w = crate::theme::keycaps_width(ui.painter(), &label);
                    let (r, _) = ui.allocate_exact_size(vec2(w, size::CONTROL), Sense::hover());
                    crate::theme::keycaps(ui.painter(), r.right_center(), &label, crate::theme::TEXT_MUTED);
                });
            });
            if resp.clicked() {
                act = Some(PinAct::Pick(brush.uuid.clone()));
            }
            resp.context_menu(|ui| {
                if crate::theme::btn(ui, "Set keys for this brush").clicked() {
                    act = Some(PinAct::Keys(brush.uuid.clone()));
                    ui.close();
                }
                if crate::theme::enabled_group(ui, !keys.is_empty(), "This brush has no keys", |ui| crate::theme::btn(ui, "Clear its keys"))
                    .inner
                    .clicked()
                {
                    act = Some(PinAct::ClearKeys(brush.uuid.clone()));
                    ui.close();
                }
                if crate::theme::btn(ui, "Unpin brush").clicked() {
                    act = Some(PinAct::Remove(brush.uuid.clone()));
                    ui.close();
                }
            });
        }
        match act {
            Some(PinAct::Pick(uuid)) => self.pick_pinned(&uuid),
            Some(PinAct::Keys(uuid)) => self.pin_recording = Some(uuid),
            Some(PinAct::ClearKeys(uuid)) => {
                self.brush_shelf.set_pin_keys(&uuid, "");
                self.keep_shelf();
            }
            Some(PinAct::Remove(uuid)) => {
                self.brush_shelf.unpin(&uuid);
                self.keep_shelf();
            }
            Some(PinAct::Move(from, to)) => {
                self.brush_shelf.move_pin(from, to);
                self.keep_shelf();
            }
            None => {}
        }
    }

    /// Takes a brush tile dropped on the column (`zone`) and pins it; outlines the column while one is over it.
    pub(super) fn pin_drop(&mut self, ui: &mut egui::Ui, zone: ERect) {
        let ctx = ui.ctx().clone();
        let Some(drag) = egui::DragAndDrop::payload::<TileDrag>(&ctx) else { return };
        if !ctx.pointer_interact_pos().is_some_and(|p| zone.contains(p)) {
            return;
        }
        let edge = EStroke::new(size::SELECTED_EDGE, crate::theme::a(crate::theme::TEXT_SECONDARY, DROP_ALPHA));
        ui.painter().rect_stroke(zone.shrink(1.0), size::GAP_S, edge, StrokeKind::Inside);
        if ctx.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(&ctx);
            if brush_panel_tool_brush(&drag.1) {
                self.status = "That brush already has its own button in the tools".into();
                return;
            }
            self.brush_shelf.pin(&drag.1);
            self.keep_shelf();
            let name = self.brush_original(&drag.1).map_or_else(String::new, |b| b.name);
            self.status = format!("{name} is pinned to the tools. Right-click it to give it keys");
        }
    }

    /// Makes the pinned brush the current one, with the Brush tool.
    /// Picks a pinned brush (or a tool's brush, `select_tool`), keeping the brush it leaves for the Brush button.
    pub(super) fn pick_pinned(&mut self, uuid: &str) {
        if let Some(b) = self.brush_original(uuid) {
            if !self.on_pinned_brush() {
                self.before_pin = Some(self.opts.brush.uuid.clone());
            }
            self.brushes_mine.armed = None;
            self.pick_brush(b);
            self.tool = Self::tool_for(uuid);
            self.spring = None;
        }
    }

    /// Runs the keys given to pinned brushes, and records the keys of the one whose menu asked for them. Like the
    /// actions in `run_queued`, a pick applies an open transform first and waits while a live edit is open.
    pub(super) fn run_pinned(&mut self, ctx: &egui::Context, mut doc: Option<&mut Doc>) {
        if let Some(uuid) = self.pin_recording.clone() {
            crate::ui::shortcuts_window::hold_recording(ctx);
            let name = self.brush_original(&uuid).map_or_else(String::new, |b| b.name);
            self.status = format!("Press the keys for {name}. Esc cancels, Backspace removes the keys");
            if let Some((key, modifiers)) = take_key(ctx) {
                self.pin_recording = None;
                self.status.clear();
                match key {
                    Key::Escape => {}
                    Key::Backspace | Key::Delete => {
                        self.brush_shelf.set_pin_keys(&uuid, "");
                        self.keep_shelf();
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
        for pin in self.brush_shelf.pins.clone() {
            let Some(keys) = keymap::from_text(&pin.keys) else { continue };
            if !ctx.input_mut(|i| PIN_KEYS.pressed_with(Some(keys), i, typing)) {
                continue;
            }
            if let Some(kind) = self.live.as_ref().map(|l| l.kind) {
                self.status = format!("Apply or cancel {} first", kind.name());
                continue;
            }
            if let Some(d) = doc.as_deref_mut() {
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
            actions::ACTIONS.iter().find(|a| keymap::keys(actions::TAB, a).is_some_and(|k| keymap::to_text(&k) == text))
        {
            self.status = format!("{shown} already runs {}: change that key first", other.label);
        } else if self.brush_shelf.pins.iter().any(|p| p.uuid != uuid && p.keys == text) {
            self.status = format!("{shown} already picks another pinned brush");
        } else {
            self.brush_shelf.set_pin_keys(uuid, &text);
            self.keep_shelf();
            self.status = format!("{shown} picks this brush");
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

/// Whether `uuid` is a brush the tool column already has a button for (Spray, Smudge, Blur, Dither, Clone, Heal).
fn brush_panel_tool_brush(uuid: &str) -> bool {
    [kiln::SMUDGE, kiln::BLUR, kiln::SPRAY, kiln::DITHER, kiln::CLONE, kiln::HEAL].contains(&uuid)
}
