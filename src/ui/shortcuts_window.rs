//! Changing the keys of an action (QA-0119): a row with its name and its keys as key caps; click the keys, press new
//! ones. Settings > Keys shows the rows, the F1 window (`ui::help`) only the keys; the choices live in `ui::keymap`.

use super::actions::Action;
use super::key_list::KeyList;
use super::keymap;
use crate::theme;
use egui::{Key, KeyboardShortcut};

/// Width of the column that shows an action's keys. More keys than fit take room from the name.
const KEYS_W: f32 = 150.0;
/// Width of the column with the tick boxes and the buttons, so the keys stand in one column.
const TOOLS_W: f32 = 230.0;

/// The main window's pass: every window counts its own, and a popped-out module has to agree on when recording ended.
fn main_pass(ctx: &egui::Context) -> u64 {
    ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT)
}

/// Where the last pass in which new keys were awaited is kept.
fn recording_id() -> egui::Id {
    egui::Id::unique("shortcuts_recording")
}

/// True while Settings > Keys waits for keys, on this frame or the one before: the shell then runs no action,
/// so the keys being recorded do not also act. Lapses by itself when the page is not drawn.
pub fn recording(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<u64>(recording_id())).is_some_and(|marked| marked + 1 >= main_pass(ctx))
}

/// A tab that records keys itself (Paint's pinned brushes) says so each frame, so the shell runs no action on them.
pub fn hold_recording(ctx: &egui::Context) {
    let marked = main_pass(ctx);
    ctx.data_mut(|d| d.insert_temp(recording_id(), marked));
}

/// The action whose new keys are awaited, and why the last ones were refused.
#[derive(Default)]
pub struct KeyEditor {
    /// The list's id and the action's.
    waiting: Option<(&'static str, &'static str)>,
    refused: Option<String>,
}

impl KeyEditor {
    /// Drops what was going on: another page was opened, or the keys were put back.
    pub fn stop(&mut self) {
        *self = KeyEditor::default();
    }

    /// Call each frame before the rows: takes the keys pressed for the action that waits for some.
    pub fn listen(&mut self, ctx: &egui::Context, lists: &[&'static KeyList]) {
        let Some((list, id)) = self.waiting else { return };
        match lists.iter().find(|l| l.id == list).and_then(|l| l.find(id)) {
            Some(action) => {
                hold_recording(ctx);
                self.take(ctx, list, action);
            }
            None => self.waiting = None,
        }
    }

    /// Why the last keys were refused, if they were.
    pub fn refusal(&self, ui: &mut egui::Ui) {
        if let Some(why) = &self.refused {
            ui.colored_label(theme::WARNING, format!("{why}. Press other keys."));
        }
    }

    /// One action: its name, its keys, and what changes them.
    pub fn row(&mut self, ui: &mut egui::Ui, list: &KeyList, action: &'static Action) {
        let label = keymap::all_keys_label(list.id, action).unwrap_or_default();
        let wider = keys_width(ui, &label) - KEYS_W;
        if ui.available_width() >= 2.0 * KEYS_W + TOOLS_W + wider {
            ui.horizontal(|ui| {
                name(ui, action.label, name_width(ui, TOOLS_W + wider));
                self.keys(ui, list, action, &label);
            });
        } else {
            // A narrow page: the name has a line of its own, so that nothing is pushed off the side.
            name(ui, action.label, ui.available_width());
            ui.horizontal(|ui| self.keys(ui, list, action, &label));
        }
    }

    fn keys(&mut self, ui: &mut egui::Ui, list: &KeyList, action: &'static Action, label: &str) {
        let tab = list.id;
        let keys = keymap::keys(tab, action);
        let listening = self.waiting == Some((tab, action.id));
        let size = egui::vec2(keys_width(ui, label), theme::ROW_H - theme::SPACE_XS);
        let (rect, resp) = crate::theme::kit::hand_drawn(ui, size, egui::Sense::click(), &format!("Keys of {}", action.label));
        let p = ui.painter();
        let fill = if listening {
            theme::SELECTED
        } else if resp.hovered() {
            theme::CONTROL
        } else {
            theme::DOCK
        };
        p.rect_filled(rect, theme::SPACE_XS, fill);
        let right = rect.right_center() - egui::vec2(theme::SPACE_S, 0.0);
        if listening {
            let font = egui::FontId::proportional(theme::text::SMALL);
            p.text(rect.center(), egui::Align2::CENTER_CENTER, "Press keys, Esc cancels", font, theme::ACCENT);
        } else {
            theme::keycaps(p, right, label, theme::TEXT_SECONDARY);
        }
        let tip = if listening { "Press the keys for this action. Esc cancels" } else { "Click, then press the new keys" };
        if resp.on_hover_text(tip).clicked() {
            self.waiting = if listening { None } else { Some((tab, action.id)) };
            self.refused = None;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_XS;
            // Ctrl, Alt and Shift as tick boxes beside the key, so a combination needs no recording.
            if let Some(k) = keys.filter(|_| !action.held) {
                let mut m = k.modifiers;
                let mut ticks = [m.command || m.ctrl, m.alt, m.shift];
                let before = ticks;
                for (on, name) in ticks.iter_mut().zip(["Ctrl", "Alt", "Shift"]) {
                    crate::theme::kit::checkbox(ui, on, name).on_hover_text(format!("Hold {name} with the key"));
                    ui.add_space(theme::SPACE_M);
                }
                if ticks != before {
                    m = egui::Modifiers::NONE;
                    m.command = ticks[0];
                    m.ctrl = false;
                    m.alt = ticks[1];
                    m.shift = ticks[2];
                    let new = KeyboardShortcut::new(m, k.logical_key);
                    match keymap::reserved_for(&new) {
                        Some(what) => self.refused = Some(format!("Kiln uses {} for {what} in every module", keymap::label(&new))),
                        None => {
                            self.refused = None;
                            keymap::set(tab, action, Some(new));
                        }
                    }
                }
            }
            if theme::icon_btn_if(ui, keys.is_some(), "delete", "Remove the keys").clicked() {
                keymap::set(tab, action, None);
            }
            if theme::icon_btn_if(ui, keymap::is_changed(tab, action), "reset", "Put back the default keys").clicked() {
                keymap::set(tab, action, action.keys);
            }
            if let Some(k) = keys {
                let others = keymap::clashes(tab, list.actions(), action, &k);
                if !others.is_empty() {
                    let names: Vec<&str> = others.iter().map(|a| a.label).collect();
                    let (r, hover) = ui.allocate_exact_size(egui::vec2(theme::ROW_H, theme::ROW_H), egui::Sense::hover());
                    theme::glyph(ui.painter(), "warning", r.center(), theme::WARNING);
                    hover.on_hover_text(format!("These keys also run: {}", names.join(", ")));
                }
            }
        });
    }

    /// Takes the next key press as the new keys of `action`.
    fn take(&mut self, ctx: &egui::Context, tab: &str, action: &Action) {
        let pressed = ctx.input_mut(|i| {
            let at = i.events.iter().position(|e| matches!(e, egui::Event::Key { pressed: true, repeat: false, .. }))?;
            match i.events.remove(at) {
                egui::Event::Key { key, modifiers, .. } => Some((key, modifiers)),
                _ => None,
            }
        });
        let Some((key, modifiers)) = pressed else { return };
        self.waiting = None;
        if key == Key::Escape {
            return;
        }
        let modifiers = if action.held { egui::Modifiers::NONE } else { modifiers };
        let keys = KeyboardShortcut::new(modifiers, key);
        match keymap::reserved_for(&keys) {
            Some(what) => self.refused = Some(format!("Kiln uses {} for {what} in every module", keymap::label(&keys))),
            None => {
                self.refused = None;
                keymap::set(tab, action, Some(keys));
            }
        }
    }
}

/// A name in the first column, cut when it is too long.
fn name(ui: &mut egui::Ui, text: &str, width: f32) {
    let size = egui::vec2(width, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        ui.add(egui::Label::new(text).truncate());
    });
}

/// A row that only shows keys; empty for none.
pub fn fixed_row(ui: &mut egui::Ui, what: &str, keys: &str) {
    // Nothing stands after these keys, so the name keeps the tools' room.
    let width = keys_width(ui, keys);
    told_row(ui, what, width - KEYS_W, |ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, theme::ROW_H - theme::SPACE_XS), egui::Sense::hover());
        let right = rect.right_center() - egui::vec2(theme::SPACE_S, 0.0);
        if !keys.is_empty() {
            theme::keycaps(ui.painter(), right, keys, theme::TEXT_SECONDARY);
        }
    });
}

/// A row for what the mouse does, in words.
pub fn mouse_row(ui: &mut egui::Ui, what: &str, gesture: &str) {
    told_row(ui, what, 0.0, |ui| {
        ui.add(egui::Label::new(egui::RichText::new(gesture).color(theme::TEXT_SECONDARY)).wrap());
    });
}

fn told_row(ui: &mut egui::Ui, what: &str, after: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        name(ui, what, name_width(ui, after));
        add(ui);
    });
}

/// The width of the keys: a column, wider for an action with many.
fn keys_width(ui: &egui::Ui, keys: &str) -> f32 {
    KEYS_W.max(theme::keycaps_width(ui.painter(), keys) + 2.0 * theme::SPACE_S)
}

/// What is left for the name, with `after` kept free behind the keys.
fn name_width(ui: &egui::Ui, after: f32) -> f32 {
    (ui.available_width() - KEYS_W - after - 2.0 * ui.spacing().item_spacing.x).max(KEYS_W)
}

#[cfg(test)]
#[path = "../../tests/unit/ui/shortcuts_window/tests.rs"]
mod tests;
