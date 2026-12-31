//! Key lists (docs/design.md, Shortcuts): what a module's keys do, in groups, listed once. The registry of every
//! module's lists is `modules::key_lists`; the F1 window (`ui::help`) shows them and changes their keys.
//!
//! A module's code answers its keys in one of three ways, see [`Runs`]. For `InTab` the code keeps looking for the
//! default keys, and [`swap_in`] hands it those when the user presses the keys they chose instead, so key code deep
//! inside a canvas or a 3D view needs no change to have changeable keys.
use super::actions::Action;
use super::keymap;
use egui::{Context, Event, Key, KeyboardShortcut, Modifiers};
use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Who answers the keys of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    /// The shell, which calls `Tab::run`.
    ByShell,
    /// The tab's own code, which looks for the default keys.
    InTab,
    /// The tab's own code, which asks `ui::keymap` for the keys in force (Forge, whose running game takes keys too).
    ByKeymap,
}

/// The keys of a tab, or of one part of it that answers other keys (Model's UV layout).
pub struct KeyList {
    /// Names the list in shortcuts.json: the tab's id, or one of its own. Never change it.
    pub id: &'static str,
    /// As F1 shows it: "Model", "UV layout".
    pub title: &'static str,
    /// Group name and its actions.
    pub groups: &'static [(&'static str, &'static [Action])],
    pub runs: Runs,
    /// Its keys with Ctrl or Alt, and the F keys, also work while a text field has the keyboard (Code).
    pub while_typing: bool,
}

impl KeyList {
    pub const fn new(id: &'static str, title: &'static str, runs: Runs, groups: &'static [(&'static str, &'static [Action])]) -> KeyList {
        KeyList { id, title, groups, runs, while_typing: false }
    }

    pub const fn while_typing(mut self) -> KeyList {
        self.while_typing = true;
        self
    }

    pub fn actions(&self) -> impl Iterator<Item = &'static Action> + use<> {
        self.groups.iter().flat_map(|(_, actions)| actions.iter())
    }

    pub fn find(&self, id: &str) -> Option<&'static Action> {
        self.actions().find(|a| a.id == id)
    }

    /// The first keys of the action `id` as shown ("Ctrl+D"), "" when it has none.
    pub fn label(&self, id: &str) -> String {
        self.find(id).and_then(|a| keymap::keys_label(self.id, a)).unwrap_or_default()
    }

    /// A tooltip with the keys of the action `id`: "Run the game (F5)".
    pub fn tip(&self, text: &str, id: &str) -> String {
        match self.find(id).and_then(|a| keymap::all_keys_label(self.id, a)) {
            Some(keys) => format!("{text} ({keys})"),
            None => text.to_string(),
        }
    }

    /// A menu label with the keys of the action `id`, drawn as key caps by the kit: "Focus mode  Ctrl+Shift+F11".
    pub fn row(&self, text: &str, id: &str) -> String {
        format!("{text}  {}", self.label(id)).trim_end().to_string()
    }

    /// The one key of a held action `id`, or of one whose modifiers mean something else (Forge's opposite views).
    pub fn key(&self, id: &str) -> Option<Key> {
        self.find(id).and_then(|a| keymap::keys(self.id, a)).map(|k| k.logical_key)
    }

    /// The keys of the action `id`, and no others held with them, were pressed. Nothing else sees the press.
    pub fn take(&self, ctx: &Context, id: &str) -> bool {
        self.all_keys(id).any(|k| keymap::take_key(ctx, k.modifiers, k.logical_key))
    }

    /// The keys that run the action `id`: the user's, or every default.
    pub fn all_keys(&self, id: &str) -> impl Iterator<Item = KeyboardShortcut> + use<> {
        self.find(id).map(|a| keymap::all_keys(self.id, a)).unwrap_or_default().into_iter()
    }

    /// The keys of the action `id` were pressed this frame. The press stays for others to see.
    pub fn pressed(&self, ctx: &Context, id: &str) -> bool {
        self.pressed_plus(ctx, id, Modifiers::NONE)
    }

    /// `pressed` with more keys held: Ctrl turns a view round.
    pub fn pressed_plus(&self, ctx: &Context, id: &str, more: Modifiers) -> bool {
        self.all_keys(id).any(|mut keys| {
            keys.modifiers = keys.modifiers.plus(more);
            was_pressed(ctx, &keys)
        })
    }
}

/// `keys` were pressed this frame, not just kept down.
pub fn was_pressed(ctx: &Context, keys: &KeyboardShortcut) -> bool {
    ctx.input(|i| i.events.iter().any(|e| press(e).is_some_and(|(k, repeat)| !repeat && same(&k, keys))))
}

/// The key `wanted` went down this frame, whoever took it since.
pub fn went_down(ctx: &Context, wanted: Key) -> bool {
    ctx.input(|i| i.raw.events.iter().any(|e| press(e).is_some_and(|(k, _)| k.logical_key == wanted)))
}

/// The keys of a press, and whether the key was already down.
fn press(event: &Event) -> Option<(KeyboardShortcut, bool)> {
    match event {
        Event::Key { key, pressed: true, repeat, modifiers, .. } => Some((KeyboardShortcut::new(*modifiers, *key), *repeat)),
        _ => None,
    }
}

/// The same keys: a pressed Ctrl sets both `ctrl` and `command`, a written one only `command`.
fn same(a: &KeyboardShortcut, b: &KeyboardShortcut) -> bool {
    a.logical_key == b.logical_key && modifiers(a.modifiers) == modifiers(b.modifiers)
}

fn modifiers(m: Modifiers) -> (bool, bool, bool) {
    (m.command || m.ctrl, m.alt, m.shift)
}

/// Written modifiers as a keyboard sends them.
fn as_pressed(m: Modifiers) -> Modifiers {
    let ctrl = m.command || m.ctrl;
    Modifiers { ctrl, command: ctrl, ..m }
}

/// What the tab's code gets to see for a press.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Heard {
    AsPressed,
    Instead(KeyboardShortcut),
    Nothing,
}

/// The first list that knows the keys decides. Keys the user gave to an action count before another's default.
fn heard(lists: &[&KeyList], pressed: &KeyboardShortcut) -> Heard {
    for list in lists.iter().filter(|l| l.runs == Runs::InTab) {
        let keyed = || list.actions().filter(|a| !a.held).filter_map(|a| a.code_keys().map(|code| (a, code)));
        let changed = || keyed().filter(|(a, _)| keymap::is_changed(list.id, a));
        if let Some((_, code)) = changed().find(|(a, _)| keymap::keys(list.id, a).is_some_and(|k| same(&k, pressed))) {
            return Heard::Instead(code);
        }
        let own = |(a, code): &(&Action, KeyboardShortcut)| same(code, pressed) || a.also.iter().any(|k| same(k, pressed));
        if keyed().filter(|(a, _)| !keymap::is_changed(list.id, a)).any(|k| own(&k)) {
            return Heard::AsPressed;
        }
        if changed().any(|k| own(&k)) {
            return Heard::Nothing;
        }
    }
    Heard::AsPressed
}

/// What `swap_in` changed in the input, to put back when the tab is drawn.
#[must_use = "call `put_back` after drawing the tab"]
#[derive(Default)]
pub struct Swapped {
    modifiers: Option<Modifiers>,
    keys_down: Option<HashSet<Key>>,
}

impl Swapped {
    pub fn put_back(self, ctx: &Context) {
        if self.modifiers.is_none() && self.keys_down.is_none() {
            return;
        }
        ctx.input_mut(|i| {
            if let Some(m) = self.modifiers {
                i.modifiers = m;
            }
            if let Some(keys) = self.keys_down {
                i.keys_down = keys;
            }
        });
    }
}

/// Before drawing a tab whose lists are `lists`: turns the keys the user chose into the ones the tab's code looks for.
/// While new keys are being recorded nothing is changed or hidden: the recorder is the tab itself (Settings > Keys, a
/// pinned brush in Paint), so it needs the press as it was made. The shell runs no action then.
pub fn swap_in(ctx: &Context, lists: &'static [&'static KeyList]) -> Swapped {
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = lists;
    let mut out = Swapped::default();
    if super::shortcuts_window::recording(ctx) {
        return out;
    }
    // Another tab may be drawn first, in its own window: the action waits for its own.
    let asked = ASKED.lock().unwrap_or_else(|e| e.into_inner()).take_if(|(id, ..)| lists.iter().any(|l| l.id == *id));
    if let Some((_, keys, when)) = asked
        && when.elapsed() < ASKED_FOR
    {
        out.modifiers = Some(ctx.input_mut(|i| {
            let modifiers = as_pressed(keys.modifiers);
            let press = Event::Key { key: keys.logical_key, physical_key: None, pressed: true, repeat: false, modifiers };
            i.raw.events.push(press.clone());
            i.events.push(press);
            std::mem::replace(&mut i.modifiers, modifiers)
        }));
        return out;
    }
    if !lists.iter().any(|l| l.runs == Runs::InTab && keymap::any_changed(l.id)) || crate::modules::raw_keys_focused(ctx) {
        return out;
    }
    let typing = ctx.text_edit_focused();
    let swap = |events: &mut Vec<Event>| -> Option<Modifiers> {
        let mut held = None;
        events.retain_mut(|e| {
            let Event::Key { key, modifiers, .. } = e else { return true };
            let pressed = KeyboardShortcut::new(*modifiers, *key);
            if typing && !(works_in_text(&pressed) && lists.iter().any(|l| l.while_typing)) {
                return true;
            }
            match heard(lists, &pressed) {
                Heard::AsPressed => true,
                Heard::Nothing => false,
                Heard::Instead(code) => {
                    *key = code.logical_key;
                    *modifiers = as_pressed(code.modifiers);
                    held = Some(*modifiers);
                    true
                }
            }
        });
        held
    };
    ctx.input_mut(|i| {
        swap(&mut i.raw.events);
        if let Some(m) = swap(&mut i.events) {
            out.modifiers = Some(std::mem::replace(&mut i.modifiers, m));
        }
        if !typing {
            let down = down_for_code(lists, &i.keys_down);
            if down != i.keys_down {
                out.keys_down = Some(std::mem::replace(&mut i.keys_down, down));
            }
        }
    });
    out
}

/// Ctrl or Alt combinations and the F keys: they do not type anything.
fn works_in_text(keys: &KeyboardShortcut) -> bool {
    let m = keys.modifiers;
    m.command || m.ctrl || m.alt || crate::theme::is_function_key(keys.logical_key.name())
}

/// The keys held, with the ones the user chose for held actions turned into the ones the code looks for.
fn down_for_code(lists: &[&KeyList], down: &HashSet<Key>) -> HashSet<Key> {
    let changed: Vec<(Key, Option<Key>)> = lists
        .iter()
        .filter(|l| l.runs == Runs::InTab)
        .flat_map(|l| l.actions().filter(|a| a.held && keymap::is_changed(l.id, a)).map(|a| (l.id, a)))
        .filter_map(|(id, a)| Some((a.code_keys()?.logical_key, keymap::keys(id, a).map(|k| k.logical_key))))
        .collect();
    let mut out = down.clone();
    for (code, _) in &changed {
        out.remove(code);
    }
    out.extend(changed.iter().filter(|(_, own)| own.is_some_and(|k| down.contains(&k))).map(|(code, _)| *code));
    out
}

/// The lists of the tab drawn last, for `shown`.
static NOW: Mutex<&'static [&'static KeyList]> = Mutex::new(&[]);

/// An action picked in the command palette, until its tab is drawn: the list's id and the keys its code looks for.
static ASKED: Mutex<Option<(&'static str, KeyboardShortcut, Instant)>> = Mutex::new(None);

/// A tab that could not take the action (it was moving something) must not run it later, out of the blue.
const ASKED_FOR: Duration = Duration::from_secs(1);

/// Runs an action of an `InTab` list as if its keys were pressed, the next time its tab is drawn.
pub fn ask(ctx: &Context, list: &KeyList, action: &Action) {
    // The palette's search field had the keyboard: a tab ignores its keys while one has it.
    if let Some(id) = ctx.memory(|m| m.focused()) {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
    ctx.request_repaint();
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = action.code_keys().map(|k| (list.id, k, Instant::now()));
}

/// Keys written in a menu row of an `InTab` tab ("Ctrl+D", "Del"), when the user changed them: the keys to show instead,
/// "" for none.
pub fn shown(written: &str) -> Option<String> {
    if !lists_in_tab().any(|l| keymap::any_changed(l.id)) {
        return None;
    }
    let (list, action) = with_keys(written)?;
    keymap::is_changed(list.id, action).then(|| keymap::keys_label(list.id, action).unwrap_or_default())
}

fn lists_in_tab() -> impl Iterator<Item = &'static KeyList> {
    let lists = *NOW.lock().unwrap_or_else(|e| e.into_inner());
    lists.iter().copied().filter(|l| l.runs == Runs::InTab)
}

/// The action of the open tab whose own first keys are `written`.
fn with_keys(written: &str) -> Option<(&'static KeyList, &'static Action)> {
    if written.is_empty() {
        return None;
    }
    let names: Vec<&str> = crate::theme::key_names(written).into_iter().map(|k| if k == "Del" { "Delete" } else { k }).collect();
    let keys = keymap::from_text(&names.join("+"))?;
    // Keys the shell takes first are the shell's own in a hint ("Close  Ctrl+W").
    lists_in_tab().find_map(|l| Some((l, l.actions().find(|a| a.waits_for.is_none() && a.keys.is_some_and(|k| same(&k, &keys)))?)))
}

/// A tooltip that ends in keys ("Quarter turn (R)") with the user's keys, and every other shortcut of that action.
pub fn shown_tip(tip: &str) -> String {
    let own = || {
        let (text, keys) = tip.strip_suffix(')')?.rsplit_once(" (")?;
        let (list, action) = with_keys(keys)?;
        Some(list.tip(text, action.id))
    };
    own().unwrap_or_else(|| tip.to_string())
}

#[cfg(test)]
#[path = "../../tests/unit/ui/key_list/tests.rs"]
mod tests;
