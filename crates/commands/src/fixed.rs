//! The keys that do the same in all of Kiln. No action can take them. The user can only give them a button of a controller or
//! a tablet besides.
use crate::action::Action;
use crate::keys::{Keys, is_recording, same, shown_all};
use egui::{Context, Event, Key, KeyboardShortcut, Modifiers};

/// The id of their list in the user's choices. No module has it.
pub const LIST: &str = "everywhere";

/// What Kiln's own keys do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fixed {
    Search,
    Home,
    Undo,
    Redo,
    Save,
    SaveAs,
    SaveAll,
    Open,
    New,
    Copy,
    Cut,
    Paste,
    Cancel,
    NextModule,
    ModuleBefore,
    NextFile,
    FileBefore,
    Close,
    OwnWindow,
    Fullscreen,
    Larger,
    Smaller,
    Settings,
    Messages,
    Help,
    Timings,
}

const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const CTRL_ALT: Modifiers = Modifiers::COMMAND.plus(Modifiers::ALT);
const NONE: Modifiers = Modifiers::NONE;

/// Each with its name, as the help says it, and its keys. The ids are in the user's choices, so they never change.
const ALL: &[(Fixed, Action)] = &[
    (Fixed::Search, Action::new("search", "Find a module, a file or a command").key(CTRL, Key::K)),
    (Fixed::Home, Action::new("home", "Home").key(Modifiers::ALT, Key::Home)),
    (Fixed::Undo, Action::new("undo", "Undo").key(CTRL, Key::Z)),
    (Fixed::Redo, Action::new("redo", "Redo").key(CTRL, Key::Y).key(CTRL_SHIFT, Key::Z)),
    (Fixed::Save, Action::new("save", "Save").key(CTRL, Key::S)),
    (Fixed::SaveAs, Action::new("save_as", "Save as").key(CTRL_SHIFT, Key::S)),
    (Fixed::SaveAll, Action::new("save_all", "Save all").key(CTRL_ALT, Key::S)),
    (Fixed::Open, Action::new("open", "Open a file").key(CTRL, Key::O)),
    (Fixed::New, Action::new("new", "New file").key(CTRL, Key::N)),
    (Fixed::Copy, Action::new("copy", "Copy").key(CTRL, Key::C)),
    (Fixed::Cut, Action::new("cut", "Cut").key(CTRL, Key::X)),
    (Fixed::Paste, Action::new("paste", "Paste").key(CTRL, Key::V)),
    (Fixed::Cancel, Action::new("cancel", "Cancel, or leave a field").key(NONE, Key::Escape)),
    (Fixed::NextModule, Action::new("next_module", "Next open module").key(CTRL, Key::Tab)),
    (Fixed::ModuleBefore, Action::new("module_before", "Module before").key(CTRL_SHIFT, Key::Tab)),
    (Fixed::NextFile, Action::new("next_file", "Next open file").key(CTRL, Key::PageDown)),
    (Fixed::FileBefore, Action::new("file_before", "File before").key(CTRL, Key::PageUp)),
    (Fixed::Close, Action::new("close", "Close").key(CTRL, Key::W)),
    (Fixed::OwnWindow, Action::new("own_window", "Move into its own window, or back").key(CTRL_SHIFT, Key::P)),
    (Fixed::Fullscreen, Action::new("fullscreen", "Fullscreen, or back").key(Modifiers::ALT, Key::Enter)),
    (Fixed::Larger, Action::new("larger", "Larger interface").key(CTRL_ALT, Key::Plus)),
    (Fixed::Smaller, Action::new("smaller", "Smaller interface").key(CTRL_ALT, Key::Minus)),
    (Fixed::Settings, Action::new("settings", "Settings").key(CTRL, Key::Comma)),
    (Fixed::Messages, Action::new("messages", "Messages").key(CTRL_SHIFT, Key::M)),
    (Fixed::Help, Action::new("help", "Help and shortcuts").key(NONE, Key::F1)),
    (Fixed::Timings, Action::new("timings", "Timings").key(CTRL_SHIFT, Key::D)),
];

/// The key with a + needs Shift on some keyboards, and on some it is the one with an =. All are the same key to the user, who
/// is only shown the first.
const ALSO_LARGER: [KeyboardShortcut; 2] =
    [KeyboardShortcut::new(CTRL_ALT, Key::Equals), KeyboardShortcut::new(CTRL_ALT.plus(Modifiers::SHIFT), Key::Plus)];

impl Fixed {
    /// What it does, and its keys. It is no action of a module.
    pub fn action(self) -> &'static Action {
        ALL.iter().find(|row| row.0 == self).map(|row| &row.1).expect("every fixed key is in the table")
    }

    /// What it does.
    pub fn name(self) -> &'static str {
        self.action().name
    }

    fn all_keys(self) -> impl Iterator<Item = KeyboardShortcut> {
        self.action().own_keys().chain(ALSO_LARGER.into_iter().filter(move |_| self == Fixed::Larger))
    }

    /// Whether it goes on while its button is down. The keyboard repeats every key by itself.
    pub(crate) fn repeats(self) -> bool {
        matches!(self, Fixed::Undo | Fixed::Redo | Fixed::Larger | Fixed::Smaller)
    }

    /// The first of its keys, as shown ("Ctrl+Z").
    pub fn keys(self) -> String {
        shown_all(&self.all_keys().take(1).collect::<Vec<_>>())
    }

    /// Whether its keys were pressed, and no others with them. Nothing else hears them then. Not for copying, cutting and
    /// pasting: egui has events of their own for those.
    pub fn pressed(self, ctx: &Context) -> bool {
        !is_recording(ctx) && self.all_keys().any(|keys| take(ctx, &keys))
    }
}

/// Takes the press of `keys`. It goes by what the press itself says was held: on a slow frame Ctrl is up again before the
/// frame begins. egui's own `consume_key` would also take Ctrl+Shift+S for Ctrl+S.
fn take(ctx: &Context, keys: &KeyboardShortcut) -> bool {
    ctx.input_mut(|i| {
        let is_it = |event: &Event| {
            matches!(event, Event::Key { key, pressed: true, modifiers, .. } if same(&KeyboardShortcut::new(*modifiers, *key), keys))
        };
        let before = i.events.len();
        i.events.retain(|event| !is_it(event));
        i.events.len() < before
    })
}

/// What Kiln itself does with `keys`, if anything.
pub fn of(keys: &KeyboardShortcut) -> Option<Fixed> {
    ALL.iter().map(|row| row.0).find(|fixed| fixed.all_keys().any(|own| same(&own, keys)))
}

/// What Kiln itself does when `button` is pressed, if anything.
pub fn of_button(keys: &Keys, button: &str) -> Option<Fixed> {
    ALL.iter().find(|(_, action)| keys.button(LIST, action).is_some_and(|own| own == button)).map(|row| row.0)
}

/// All of them, with their names and keys.
pub fn everywhere() -> impl Iterator<Item = &'static Action> {
    ALL.iter().map(|row| &row.1)
}
