//! The shortcuts window (QA-0119): every action of a tab with its keys as key caps; click the keys, press new ones.
//! Shared by every tab that lists its actions (`Tab::actions`); the choices live in `ui::keymap`.

use super::actions::Action;
use super::keymap;
use crate::theme;
use crate::ui::window;
use egui::{Key, KeyboardShortcut};
use std::sync::atomic::{AtomicU64, Ordering};

/// Width of the column that shows an action's keys.
const KEYS_W: f32 = 150.0;
/// The window's starting width and its list's tallest height.
const WINDOW_W: f32 = 640.0;
/// Room taken by the search row, the title and the window frame; the list gets the rest of the window.
const LIST_CHROME_H: f32 = 160.0;
const LIST_MIN_H: f32 = 120.0;

/// Pass number (plus one) of the last frame an editor was recording; 0 = never.
static RECORDING_PASS: AtomicU64 = AtomicU64::new(0);

/// True while a shortcuts window waits for keys, on this frame or the one before: the shell then runs no action,
/// so the keys being recorded do not also act. Lapses by itself when the window is closed or not drawn.
pub fn recording(ctx: &egui::Context) -> bool {
    let marked = RECORDING_PASS.load(Ordering::Relaxed);
    marked != 0 && marked + 1 >= ctx.cumulative_pass_nr()
}

/// A tab that records keys itself (Paint's pinned brushes) says so each frame, so the shell runs no action on them.
pub fn hold_recording(ctx: &egui::Context) {
    RECORDING_PASS.store(ctx.cumulative_pass_nr() + 1, Ordering::Relaxed);
}

/// The window's own state: kept by the tab between frames.
#[derive(Default)]
pub struct ShortcutsWindow {
    pub open: bool,
    /// The action whose new keys are awaited.
    waiting: Option<&'static str>,
    filter: String,
    /// Why the last keys were refused.
    refused: Option<String>,
}

impl ShortcutsWindow {
    /// Draws the window while `open`. `tab` is the tab's id, `title` its name ("Paint shortcuts"). Actions done with
    /// the mouse (`Action::mouse`) are listed in F1 only.
    pub fn show(&mut self, ctx: &egui::Context, title: &str, tab: &str, actions: &[Action]) {
        if !self.open {
            self.waiting = None;
            return;
        }
        if let Some(id) = self.waiting {
            RECORDING_PASS.store(ctx.cumulative_pass_nr() + 1, Ordering::Relaxed);
            if let Some(action) = actions.iter().find(|a| a.id == id) {
                self.listen(ctx, tab, action);
            }
        }
        let mut open = self.open;
        // The list grows with the window (QA-0157): the window's room, less the search row and the frame.
        let screen = ctx.content_rect();
        let list_h = (screen.height() - LIST_CHROME_H).max(LIST_MIN_H);
        window::Window::new(title)
            .id(egui::Id::unique(("shortcuts_window", tab)))
            .open(&mut open)
            .default_width((screen.width() * 0.4).clamp(WINDOW_W, 900.0))
            .min_width(WINDOW_W.min((screen.width() - 32.0).max(200.0)))
            .max_height((screen.height() - 80.0).max(LIST_MIN_H))
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                ui.horizontal(|ui| {
                    ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut self.filter)
                            .id(egui::Id::unique(("shortcuts_filter", tab)))
                            .hint_text("Find an action, e.g. brush")
                            .desired_width(KEYS_W * 2.0),
                    );
                    let changed = actions.iter().any(|a| keymap::is_changed(tab, a));
                    if theme::icon_btn_if(ui, changed, "undo", "Put back every default key").clicked() {
                        keymap::reset_tab(tab);
                        self.waiting = None;
                    }
                });
                if let Some(why) = &self.refused {
                    ui.colored_label(theme::WARNING, format!("{why}. Press other keys."));
                }
                let needle = self.filter.trim().to_lowercase();
                egui::ScrollArea::vertical().max_height(list_h).auto_shrink([false, true]).show(ui, |ui| {
                    theme::grid(("shortcuts_grid", tab)).num_columns(3).show(ui, |ui| {
                        for action in actions.iter().filter(|a| a.mouse.is_none()) {
                            if !needle.is_empty() && !action.label.to_lowercase().contains(&needle) {
                                continue;
                            }
                            self.row(ui, tab, actions, action);
                            ui.end_row();
                        }
                    });
                });
            });
        if !open {
            self.waiting = None;
            self.refused = None;
        }
        self.open = open;
    }

    fn row(&mut self, ui: &mut egui::Ui, tab: &str, actions: &[Action], action: &Action) {
        ui.label(action.label);
        let keys = keymap::keys(tab, action);
        let listening = self.waiting == Some(action.id);
        let (rect, resp) =
            crate::theme::kit::hand_drawn(ui, egui::vec2(KEYS_W, theme::ROW_H - theme::SPACE_XS), egui::Sense::click(), "Keys");
        let p = ui.painter();
        let fill = if listening {
            theme::a(theme::ACCENT, 40)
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
        } else if let Some(k) = keys {
            theme::keycaps(p, right, &keymap::label(&k), theme::TEXT_SECONDARY);
        }
        let tip = if listening { "Press the keys for this action. Esc cancels" } else { "Click, then press the new keys" };
        if resp.on_hover_text(tip).clicked() {
            self.waiting = if listening { None } else { Some(action.id) };
            self.refused = None;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_XS;
            // Ctrl, Alt and Shift as tick boxes beside the key, so a combination needs no recording.
            if let Some(k) = keys {
                let mut m = k.modifiers;
                let mut ticks = [m.command || m.ctrl, m.alt, m.shift];
                let before = ticks;
                for (on, name) in ticks.iter_mut().zip(["Ctrl", "Alt", "Shift"]) {
                    crate::theme::kit::checkbox(ui, on, name).on_hover_text(format!("Hold {name} with the key"));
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
            if theme::icon_btn_if(ui, keys.is_some(), "close", "Remove the keys").clicked() {
                keymap::set(tab, action, None);
            }
            if theme::icon_btn_if(ui, keymap::is_changed(tab, action), "undo", "Put back the default keys").clicked() {
                keymap::set(tab, action, action.keys);
            }
            if let Some(k) = keys {
                let others = keymap::clashes(tab, actions, action, &k);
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
    fn listen(&mut self, ctx: &egui::Context, tab: &str, action: &Action) {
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

#[cfg(test)]
#[path = "../../tests/unit/ui/shortcuts_window/tests.rs"]
mod tests;
