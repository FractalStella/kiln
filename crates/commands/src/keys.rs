//! Which keys run an action: its own, or those the user gave it. The choices are the same for all of Kiln and stay in one
//! file of the settings.
use crate::action::{Action, ActionList};
use egui::{Context, Id, Key, KeyboardShortcut, ModifierNames, Modifiers, ViewportId};
use kiln_look::keys::OR;
use kiln_settings::folders::Folders;
use kiln_settings::kept::{Kept, Loaded};
use std::collections::BTreeMap;
use std::io::Result;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// The file in the folder of the settings.
const FILE: &str = "shortcuts.json";

/// The keys by the id of the list and that of the action, as text ("Ctrl+Shift+T"), or "" for none.
type Choices = BTreeMap<String, BTreeMap<String, String>>;

/// The keys the user chose.
#[derive(Debug)]
pub struct Keys(Place);

#[derive(Debug)]
enum Place {
    File(Kept<Choices>),
    /// Forgotten when Kiln closes: for a test, or when there is no folder for the settings.
    Memory(Mutex<Arc<Choices>>),
}

impl Default for Keys {
    /// Without any choice, and without a file.
    fn default() -> Self {
        Keys(Place::Memory(Mutex::default()))
    }
}

impl Keys {
    /// Reads the user's choices.
    pub fn open(folders: &Folders) -> Result<Loaded<Keys>> {
        let Loaded { value, damaged } = Kept::open(folders.settings.join(FILE))?;
        Ok(Loaded { value: Keys(Place::File(value)), damaged })
    }

    /// Makes them the ones that all windows, menus and tips use.
    pub fn share(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Id::NULL, Arc::new(self)));
    }

    /// The ones in use.
    pub fn of(ctx: &Context) -> Arc<Keys> {
        ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Keys>>(Id::NULL).clone())
    }

    /// Reads the file again, after an import. Gives where the old file is when it was damaged.
    pub fn look_again(&self) -> Result<Option<PathBuf>> {
        match &self.0 {
            Place::File(kept) => kept.look_again(),
            Place::Memory(_) => Ok(None),
        }
    }

    fn choices(&self) -> Arc<Choices> {
        match &self.0 {
            Place::File(kept) => kept.get(),
            Place::Memory(kept) => kept.lock().unwrap_or_else(PoisonError::into_inner).clone(),
        }
    }

    fn change(&self, change: impl FnOnce(&mut Choices)) -> Result<()> {
        match &self.0 {
            Place::File(kept) => kept.change(change)?,
            Place::Memory(kept) => change(Arc::make_mut(&mut kept.lock().unwrap_or_else(PoisonError::into_inner))),
        }
        Ok(())
    }

    /// What the user chose for an action: nothing, no keys, or some. Text that says no keys counts as nothing.
    fn chosen(&self, list: &str, action: &Action) -> Option<Option<KeyboardShortcut>> {
        let choices = self.choices();
        let text = choices.get(list)?.get(action.id)?;
        if text.is_empty() { Some(None) } else { from_text(text).map(Some) }
    }

    /// Every shortcut that runs an action of the list `list`.
    pub fn all(&self, list: &str, action: &Action) -> Vec<KeyboardShortcut> {
        match self.chosen(list, action) {
            Some(keys) => keys.into_iter().collect(),
            None => action.own_keys().collect(),
        }
    }

    /// Whether the user changed the keys of an action.
    pub fn is_changed(&self, list: &str, action: &Action) -> bool {
        self.chosen(list, action).is_some()
    }

    /// Whether the user changed any keys of a list.
    pub fn any_changed(&self, list: &ActionList) -> bool {
        list.actions().any(|action| self.is_changed(list.id, action))
    }

    /// Gives an action other keys, or none. Its own keys, when it has only one shortcut, are no choice.
    pub fn give(&self, list: &str, action: &Action, keys: Option<KeyboardShortcut>) -> Result<()> {
        let own: Vec<_> = action.own_keys().collect();
        let is_own = match (&own[..], &keys) {
            ([], None) => true,
            ([one], Some(keys)) => same(one, keys),
            _ => false,
        };
        if is_own {
            return self.put_back(list, action);
        }
        let text = keys.as_ref().map(to_text).unwrap_or_default();
        self.change(|all| drop(all.entry(list.to_owned()).or_default().insert(action.id.to_owned(), text)))
    }

    /// Gives an action its own keys again.
    pub fn put_back(&self, list: &str, action: &Action) -> Result<()> {
        self.change(|all| {
            let Some(of_list) = all.get_mut(list) else { return };
            of_list.remove(action.id);
            if of_list.is_empty() {
                all.remove(list);
            }
        })
    }

    /// Gives every action of these lists its own keys again.
    pub fn put_all_back<'a>(&self, lists: impl IntoIterator<Item = &'a ActionList>) -> Result<()> {
        self.change(|all| {
            for list in lists {
                all.remove(list.id);
            }
        })
    }

    /// The other actions of the list that `keys` also runs. A key that is held and one that is pressed do not get in each
    /// other's way.
    pub fn clashes(&self, list: &ActionList, action: &Action, keys: &KeyboardShortcut) -> Vec<&'static Action> {
        let runs = |other: &&Action| self.all(list.id, other).iter().any(|own| same(own, keys));
        list.actions().filter(|other| other.id != action.id && other.held == action.held).filter(runs).collect()
    }
}

/// Whether two shortcuts are the same keys. A keyboard sends Ctrl as both `ctrl` and `command`, written ones have only the
/// second.
pub fn same(a: &KeyboardShortcut, b: &KeyboardShortcut) -> bool {
    let held = |m: Modifiers| (m.command || m.ctrl, m.alt, m.shift);
    a.logical_key == b.logical_key && held(a.modifiers) == held(b.modifiers)
}

/// The keys as kept in the file: "Ctrl+Alt+Shift+T" on every system.
fn to_text(keys: &KeyboardShortcut) -> String {
    let held = [(keys.modifiers.command || keys.modifiers.ctrl, "Ctrl+"), (keys.modifiers.alt, "Alt+"), (keys.modifiers.shift, "Shift+")];
    held.iter().filter(|(on, _)| *on).map(|(_, name)| *name).chain([keys.logical_key.name()]).collect()
}

/// Reads what [`to_text`] wrote.
fn from_text(text: &str) -> Option<KeyboardShortcut> {
    let mut parts = text.split('+').rev();
    let key = Key::from_name(parts.next()?)?;
    let mut modifiers = Modifiers::NONE;
    for part in parts {
        modifiers = modifiers.plus(match part {
            "Ctrl" => Modifiers::COMMAND,
            "Alt" => Modifiers::ALT,
            "Shift" => Modifiers::SHIFT,
            _ => return None,
        });
    }
    Some(KeyboardShortcut::new(modifiers, key))
}

/// The keys as shown on the screen: "Ctrl+T", "[", "Delete".
pub fn shown(keys: &KeyboardShortcut) -> String {
    let key = match keys.logical_key {
        Key::Minus => "-",
        Key::Quote => "'",
        // For the arrows egui's symbol is one that Kiln's fonts have no picture of.
        Key::ArrowDown => "Down",
        Key::ArrowLeft => "Left",
        Key::ArrowRight => "Right",
        Key::ArrowUp => "Up",
        other => other.symbol_or_name(),
    };
    let held = ModifierNames::NAMES.format(&keys.modifiers, false);
    if held.is_empty() { key.to_owned() } else { format!("{held}+{key}") }
}

/// Several shortcuts that do the same: "Delete / Backspace".
pub fn shown_all(keys: &[KeyboardShortcut]) -> String {
    keys.iter().map(shown).collect::<Vec<_>>().join(OR)
}

fn recording_id() -> Id {
    Id::unique("kiln_keys_recording")
}

/// The frames of the main window: each window counts its own, and all have to agree on when the waiting ended.
fn main_frame(ctx: &Context) -> u64 {
    ctx.cumulative_frame_nr_for(ViewportId::ROOT)
}

/// Whether something waits for new keys, in this frame or the one before. No key does anything else then.
pub fn is_recording(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<u64>(recording_id())).is_some_and(|at| at + 1 >= main_frame(ctx))
}

/// What waits for new keys says so in each frame. It ends by itself when that is no longer drawn.
pub fn record(ctx: &Context) {
    let now = main_frame(ctx);
    ctx.data_mut(|d| d.insert_temp(recording_id(), now));
}
