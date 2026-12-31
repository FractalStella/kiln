//! The keys the user gave to actions (QA-0119). Each `Action` has default keys; the user may give it other keys or
//! none. The choices are Kiln-wide, kept in shortcuts.json in Kiln's data folder by tab id and action id, and every
//! place that shows or matches an action's keys (the shell's key handling, F1, the command palette, tooltips) asks
//! here, so a changed key shows everywhere at once.

use super::actions::Action;
use egui::{Key, KeyboardShortcut, ModifierNames, Modifiers};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

/// Keys Kiln itself uses in every module (docs/design.md, Shortcuts), with what they do: an action cannot take them.
pub const RESERVED: &[(Modifiers, Key, &str)] = &[
    (Modifiers::COMMAND, Key::Z, "undo"),
    (Modifiers::COMMAND, Key::Y, "redo"),
    (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z, "redo"),
    (Modifiers::COMMAND, Key::S, "save"),
    (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S, "save as"),
    (Modifiers::COMMAND, Key::O, "open"),
    (Modifiers::COMMAND, Key::C, "copy"),
    (Modifiers::COMMAND, Key::X, "cut"),
    (Modifiers::COMMAND, Key::V, "paste"),
    (Modifiers::COMMAND, Key::K, "the command palette"),
    (Modifiers::COMMAND, Key::P, "the command palette"),
    (Modifiers::NONE, Key::F3, "the command palette"),
    (Modifiers::COMMAND, Key::Tab, "the next open module"),
    (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Tab, "the module before"),
    (Modifiers::COMMAND, Key::Comma, "settings"),
    (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::M, "messages"),
    (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::D, "the developer overlay"),
    (Modifiers::COMMAND, Key::W, "close"),
    (Modifiers::COMMAND, Key::N, "new file"),
    (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::P, "the dock"),
    (Modifiers::ALT, Key::Enter, "fullscreen"),
    (Modifiers::NONE, Key::F1, "help"),
    (Modifiers::NONE, Key::Escape, "cancel"),
];

/// What the user chose, by tab id then action id: the keys as text ("Ctrl+Shift+T"), or "" for no keys.
type Choices = BTreeMap<String, BTreeMap<String, String>>;

/// None until first read from disk.
static CHOICES: Mutex<Option<Choices>> = Mutex::new(None);

// Test runs get no data folder, so they never read or change the user's shortcuts.
fn file() -> Option<std::path::PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("shortcuts.json"))
}

fn choices() -> MutexGuard<'static, Option<Choices>> {
    let mut guard = CHOICES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.is_none() {
        let read = file().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok());
        *guard = Some(read.unwrap_or_default());
    }
    guard
}

fn save(all: &Choices) {
    let result = (|| -> anyhow::Result<()> {
        use anyhow::Context;
        let Some(path) = file() else { return Ok(()) };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
        }
        let bytes = serde_json::to_vec_pretty(all).context("writing the shortcuts as JSON")?;
        crate::util::files::save_file(&path, bytes).with_context(|| format!("saving {}", path.display()))
    })();
    if let Err(e) = result {
        crate::modules::notify(crate::modules::Level::Warn, format!("Could not save the shortcuts: {e:#}"));
    }
}

/// The keys as stored and parsed: "Ctrl+Alt+Shift+T", whatever the platform.
pub fn to_text(keys: &KeyboardShortcut) -> String {
    keys.format(&ModifierNames::NAMES, false)
}

/// Reads `to_text`'s form back; None for anything else.
pub fn from_text(text: &str) -> Option<KeyboardShortcut> {
    let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let key = Key::from_name(parts.pop()?)?;
    let mut mods = Modifiers::NONE;
    for part in parts {
        mods = mods.plus(match part {
            "Ctrl" => Modifiers::COMMAND,
            "Alt" => Modifiers::ALT,
            "Shift" => Modifiers::SHIFT,
            _ => return None,
        });
    }
    Some(KeyboardShortcut::new(mods, key))
}

/// The keys as shown on screen: "Ctrl+T", "[", "Delete".
pub fn label(keys: &KeyboardShortcut) -> String {
    let key = match keys.logical_key {
        Key::Minus => "-",
        // egui has a symbol for every other punctuation key.
        Key::Quote => "'",
        Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp => keys.logical_key.name(),
        other => other.symbol_or_name(),
    };
    let mods = ModifierNames::NAMES.format(&keys.modifiers, false);
    if mods.is_empty() { key.to_string() } else { format!("{mods}+{key}") }
}

fn is_modifier(key: Key) -> bool {
    use Key::{AltLeft, AltRight, ControlLeft, ControlRight, ShiftLeft, ShiftRight, SuperLeft, SuperRight};
    matches!(key, ShiftLeft | ShiftRight | ControlLeft | ControlRight | AltLeft | AltRight | SuperLeft | SuperRight)
}

/// `from_text` for keys read back from disk. A modifier on its own counts only with `alone`: beta 44 saved one for every
/// combination that was recorded, and those are not the user's choice.
pub fn from_saved(text: &str, alone: bool) -> Option<KeyboardShortcut> {
    from_text(text).filter(|k| alone || !is_modifier(k.logical_key))
}

/// The user's saved choice for `action`, as text ("" for no keys).
fn choice(tab: &str, action: &Action) -> Option<String> {
    let text = choices().as_ref().and_then(|all| all.get(tab)).and_then(|t| t.get(action.id)).cloned()?;
    (action.held || from_text(&text).is_none_or(|k| !is_modifier(k.logical_key))).then_some(text)
}

/// The keys that run `action` in the tab `tab`: the user's choice, else the action's own.
pub fn keys(tab: &str, action: &Action) -> Option<KeyboardShortcut> {
    match choice(tab, action) {
        Some(text) => from_text(&text),
        None => action.keys,
    }
}

/// Every shortcut that runs `action`: the user's choice alone, else the action's own keys and the ones that do the same.
pub fn all_keys(tab: &str, action: &Action) -> Vec<KeyboardShortcut> {
    let also = if is_changed(tab, action) { &[] } else { action.also };
    keys(tab, action).into_iter().chain(also.iter().copied()).collect()
}

/// `all_keys` as shown where there is room for them (F1, tooltips): "Delete / Backspace". None when the action has no keys.
pub fn all_keys_label(tab: &str, action: &Action) -> Option<String> {
    let labels: Vec<String> = all_keys(tab, action).iter().map(label).collect();
    (!labels.is_empty()).then(|| labels.join(crate::theme::OR))
}

/// The first of the keys as shown on screen, for a menu or a button, or None when the action has no keys.
pub fn keys_label(tab: &str, action: &Action) -> Option<String> {
    keys(tab, action).map(|k| label(&k))
}

/// "Transform (Ctrl+T)", or just the label when the action has no keys.
pub fn tooltip(tab: &str, action: &Action) -> String {
    match all_keys_label(tab, action) {
        Some(k) => format!("{} ({k})", action.label),
        None => action.label.to_string(),
    }
}

/// A menu label with the keys after two spaces ("Transform  Ctrl+T"), drawn as key caps by the kit.
pub fn menu_label(tab: &str, action: &Action) -> String {
    menu_label_as(tab, action, action.label)
}

/// `menu_label` for a row that calls the action something else ("Rename 3 layers").
pub fn menu_label_as(tab: &str, action: &Action, words: &str) -> String {
    match keys_label(tab, action) {
        Some(k) => format!("{words}  {k}"),
        None => words.to_string(),
    }
}

/// True when the user changed the action's keys.
pub fn is_changed(tab: &str, action: &Action) -> bool {
    choice(tab, action).is_some()
}

/// Gives the action other keys (None: no keys) and saves. Keys equal to the default forget the choice.
pub fn set(tab: &str, action: &Action, keys: Option<KeyboardShortcut>) {
    let keys = keys.and_then(|k| from_text(&to_text(&k)));
    let mut guard = choices();
    let all = guard.get_or_insert_with(Choices::new);
    let entry = all.entry(tab.to_string()).or_default();
    if keys == action.keys {
        entry.remove(action.id);
    } else {
        entry.insert(action.id.to_string(), keys.map_or_else(String::new, |k| to_text(&k)));
    }
    if entry.is_empty() {
        all.remove(tab);
    }
    save(all);
}

/// True when the user changed the keys of anything in the tab.
pub fn any_changed(tab: &str) -> bool {
    choices().as_ref().is_some_and(|all| all.contains_key(tab))
}

/// Puts back the default keys of every action of the tab, and saves.
pub fn reset_tab(tab: &str) {
    let mut guard = choices();
    let all = guard.get_or_insert_with(Choices::new);
    if all.remove(tab).is_some() {
        save(all);
    }
}

/// What Kiln uses `keys` for in every module, if it does ("save").
pub fn reserved_for(keys: &KeyboardShortcut) -> Option<&'static str> {
    // Compared as text: a pressed Ctrl sets both `ctrl` and `command`, a written one only `command`.
    let text = to_text(keys);
    RESERVED.iter().find(|(m, k, _)| to_text(&KeyboardShortcut::new(*m, *k)) == text).map(|(.., what)| *what)
}

/// Takes the press that a key recorder waits for. Ctrl, Alt and Shift send presses of their own, before the key they
/// are held with: unless `alone` (a key that is held down), those are passed over, or every combination would be
/// recorded as its first modifier.
pub fn take_recorded(ctx: &egui::Context, alone: bool) -> Option<(Key, Modifiers)> {
    ctx.input_mut(|i| {
        let wanted =
            |e: &egui::Event| matches!(e, egui::Event::Key { key, pressed: true, repeat: false, .. } if alone || !is_modifier(*key));
        let at = i.events.iter().position(wanted)?;
        match i.events.remove(at) {
            egui::Event::Key { key, modifiers, .. } => Some((key, modifiers)),
            _ => None,
        }
    })
}

/// Takes a press of `key` with exactly `mods`, by the modifiers of the press itself: on a slow frame Ctrl is up again
/// before the frame begins, so `InputState::modifiers` misses a quick Ctrl+N. Not egui's `consume_key` either: that one
/// ignores an extra Shift or Alt, so Ctrl+S would also take Ctrl+Shift+S.
pub fn take_key(ctx: &egui::Context, mods: Modifiers, key: Key) -> bool {
    ctx.input_mut(|i| {
        let before = i.events.len();
        i.events.retain(
            |e| !matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. } if *k == key && modifiers.matches_exact(mods)),
        );
        i.events.len() < before
    })
}

/// Takes the undo and redo keys, for a tab that answers them with `Tab::undo_step`: `Some(true)` is redo. A text field
/// that is being written in keeps them.
pub fn undo_pressed(ctx: &egui::Context) -> Option<bool> {
    if ctx.text_edit_focused() { None } else { take_undo(ctx, |_| true) }
}

/// The same from a text field too, for a tab that has more to undo than its text: only what `wants` (redo or not) says
/// yes to is taken, the rest is left for the field.
pub fn take_undo(ctx: &egui::Context, wants: impl Fn(bool) -> bool) -> Option<bool> {
    let take = |what: &str| RESERVED.iter().any(|r| r.2 == what && take_key(ctx, r.0, r.1));
    [true, false].into_iter().find(|&redo| wants(redo) && take(if redo { "redo" } else { "undo" }))
}

/// Takes the fullscreen key and does it. Each window of Kiln asks once a frame.
pub fn answer_fullscreen(ctx: &egui::Context) {
    if ctx.input_mut(|i| RESERVED.iter().any(|r| r.2 == "fullscreen" && i.consume_key(r.0, r.1))) {
        super::egui_util::toggle_fullscreen(ctx);
    }
}

/// The first keys Kiln gives `what` ("undo") in every module, as shown ("Ctrl+Z"), so a tip never spells them by hand.
pub fn reserved_label(what: &str) -> Option<String> {
    RESERVED.iter().find(|r| r.2 == what).map(|(m, k, _)| label(&KeyboardShortcut::new(*m, *k)))
}

/// The other actions of the same list that `keys` also runs. A held key and a pressed one do not get in each other's way.
pub fn clashes<'a>(tab: &str, actions: impl Iterator<Item = &'a Action>, action: &Action, keys: &KeyboardShortcut) -> Vec<&'a Action> {
    let text = to_text(keys);
    actions
        .filter(|other| other.id != action.id && other.held == action.held && self::keys(tab, other).is_some_and(|k| to_text(&k) == text))
        .collect()
}

#[cfg(test)]
#[path = "../../tests/unit/ui/keymap/tests.rs"]
mod tests;
