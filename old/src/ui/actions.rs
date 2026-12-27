//! Actions: what a tab can do, described once (docs/refactor.md, "Review the Tab
//! trait"). A module groups them in a `ui::key_list::KeyList`. From it the shell fills the
//! command palette and the F1 window, answers the keys, and buttons build their tooltip, so
//! the label, the keys and the code cannot drift apart.

use egui::{Context, InputState, Key, KeyboardShortcut, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action {
    /// Stable id the tab matches in `Tab::run`; keep it unique within the tab.
    pub id: &'static str,
    /// What it does, as shown in the palette, F1 and tooltips: "New layer".
    pub label: &'static str,
    /// Keys that run it, if any.
    pub keys: Option<KeyboardShortcut>,
    /// More default keys that do the same (Backspace beside Delete). They stop working when the user changes the keys.
    pub also: &'static [KeyboardShortcut],
    /// Keys the tab's own code waits for that never reach it, because Kiln or the system takes them first (Ctrl+Tab,
    /// Ctrl+X): the action shows no keys until the user gives it some (`ui::key_list`).
    pub waits_for: Option<KeyboardShortcut>,
    /// Works while the key is down (flying): one key, whatever Ctrl, Alt and Shift do.
    pub held: bool,
    /// A mouse gesture that does it, shown in F1 only ("Scroll", "Right-drag"):
    /// the tab handles the mouse itself.
    pub mouse: Option<&'static str>,
    /// Listed in the command palette (false for things only a key or the mouse does).
    pub in_palette: bool,
    /// Runs again while its keys are held down (brush size); otherwise once per press.
    pub repeats: bool,
}

impl Action {
    pub const fn new(id: &'static str, label: &'static str) -> Action {
        Action { id, label, keys: None, also: &[], waits_for: None, held: false, mouse: None, in_palette: true, repeats: false }
    }

    /// Keys that run the action, e.g. `.keys(Modifiers::COMMAND, Key::L)` for Ctrl+L.
    pub const fn keys(mut self, mods: Modifiers, key: Key) -> Action {
        self.keys = Some(KeyboardShortcut::new(mods, key));
        self
    }

    /// More default keys that do the same.
    pub const fn also(mut self, keys: &'static [KeyboardShortcut]) -> Action {
        self.also = keys;
        self
    }

    /// Keys the tab's code waits for but never gets.
    pub const fn waits_for(mut self, mods: Modifiers, key: Key) -> Action {
        self.waits_for = Some(KeyboardShortcut::new(mods, key));
        self
    }

    /// Works while `key` is down.
    pub const fn held(mut self, key: Key) -> Action {
        self.keys = Some(KeyboardShortcut::new(Modifiers::NONE, key));
        self.held = true;
        self.in_palette = false;
        self
    }

    /// A row of F1 that only says what the mouse does.
    pub const fn gesture(id: &'static str, label: &'static str, gesture: &'static str) -> Action {
        Action::new(id, label).mouse(gesture).not_in_palette()
    }

    /// The keys the tab's own code looks for.
    pub fn code_keys(&self) -> Option<KeyboardShortcut> {
        self.waits_for.or(self.keys)
    }

    /// A mouse gesture that also does it, for F1.
    pub const fn mouse(mut self, gesture: &'static str) -> Action {
        self.mouse = Some(gesture);
        self
    }

    /// Keeps the action out of the command palette.
    pub const fn not_in_palette(mut self) -> Action {
        self.in_palette = false;
        self
    }

    /// Runs again while its keys are held down.
    pub const fn repeats(mut self) -> Action {
        self.repeats = true;
        self
    }

    /// The keys as text for this platform ("Ctrl+L"), or None.
    pub fn keys_text(&self, ctx: &Context) -> Option<String> {
        self.keys.map(|k| ctx.format_shortcut(&k))
    }

    /// Tooltip text: "New layer (Ctrl+L)", or just the label.
    pub fn tooltip(&self, ctx: &Context) -> String {
        match self.keys_text(ctx) {
            Some(k) => format!("{} ({k})", self.label),
            None => self.label.to_string(),
        }
    }

    /// True (once) when its keys were pressed this frame; the press is consumed.
    /// Keys without Ctrl or Alt are ignored while a text field has focus, so typing
    /// "b" in a name does not pick the brush. So are the field's own keys: Ctrl+A, Backspace and Delete.
    pub fn pressed(&self, i: &mut InputState, typing: bool) -> bool {
        self.pressed_with(self.keys, i, typing)
    }

    /// `pressed` with other keys: the ones the user gave it (`ui::keymap::keys`). Shift and Alt must match exactly,
    /// so Ctrl+Shift+C does not also run the action on Ctrl+C.
    pub fn pressed_with(&self, keys: Option<KeyboardShortcut>, i: &mut InputState, typing: bool) -> bool {
        let Some(k) = keys else { return false };
        let of_the_field = match k.logical_key {
            Key::A => k.modifiers.matches_exact(Modifiers::COMMAND),
            // With Ctrl or Alt they delete a word.
            Key::Backspace | Key::Delete => true,
            _ => false,
        };
        if typing && (of_the_field || !(k.modifiers.command || k.modifiers.ctrl || k.modifiers.alt)) {
            return false;
        }
        let at = i.events.iter().position(|e| {
            matches!(e, egui::Event::Key { key, pressed: true, repeat, modifiers, .. }
                if *key == k.logical_key && modifiers.matches_exact(k.modifiers) && (self.repeats || !*repeat))
        });
        at.map(|n| i.events.remove(n)).is_some()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/actions/tests.rs"]
mod tests;
