//! The keys that do the same in all of Kiln. No action can take them.
use crate::keys::{is_recording, same, shown_all};
use egui::{Context, Event, Key, KeyboardShortcut, Modifiers};

/// What Kiln's own keys do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fixed {
    Search,
    Undo,
    Redo,
    Save,
    SaveAs,
    Open,
    New,
    Copy,
    Cut,
    Paste,
    Cancel,
    NextModule,
    ModuleBefore,
    Close,
    OwnWindow,
    Fullscreen,
    Settings,
    Messages,
    Help,
    Timings,
}

const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const NONE: Modifiers = Modifiers::NONE;

/// What it does, as the help says it, and its keys.
type Row = (Fixed, &'static str, &'static [(Modifiers, Key)]);

const ALL: &[Row] = &[
    (Fixed::Search, "Find a module, a file or a command", &[(CTRL, Key::K), (CTRL, Key::P), (NONE, Key::F3)]),
    (Fixed::Undo, "Undo", &[(CTRL, Key::Z)]),
    (Fixed::Redo, "Redo", &[(CTRL, Key::Y), (CTRL_SHIFT, Key::Z)]),
    (Fixed::Save, "Save", &[(CTRL, Key::S)]),
    (Fixed::SaveAs, "Save as", &[(CTRL_SHIFT, Key::S)]),
    (Fixed::Open, "Open a file", &[(CTRL, Key::O)]),
    (Fixed::New, "New file", &[(CTRL, Key::N)]),
    (Fixed::Copy, "Copy", &[(CTRL, Key::C)]),
    (Fixed::Cut, "Cut", &[(CTRL, Key::X)]),
    (Fixed::Paste, "Paste", &[(CTRL, Key::V)]),
    (Fixed::Cancel, "Cancel, or leave a field", &[(NONE, Key::Escape)]),
    (Fixed::NextModule, "Next open module", &[(CTRL, Key::Tab)]),
    (Fixed::ModuleBefore, "Module before", &[(CTRL_SHIFT, Key::Tab)]),
    (Fixed::Close, "Close the module", &[(CTRL, Key::W)]),
    (Fixed::OwnWindow, "Move the module into its own window, or back", &[(CTRL_SHIFT, Key::P)]),
    (Fixed::Fullscreen, "Fullscreen, or back", &[(Modifiers::ALT, Key::Enter)]),
    (Fixed::Settings, "Settings", &[(CTRL, Key::Comma)]),
    (Fixed::Messages, "Messages", &[(CTRL_SHIFT, Key::M)]),
    (Fixed::Help, "Help and shortcuts", &[(NONE, Key::F1)]),
    (Fixed::Timings, "Timings and counters", &[(CTRL_SHIFT, Key::D)]),
];

/// Keys that also do the same everywhere, but that a module may use for something else. The help shows them.
const ALSO: &[(&str, &str)] = &[("Home", "Alt+Left"), ("Larger interface", "Ctrl+Num +"), ("Smaller interface", "Ctrl+-")];

impl Fixed {
    fn row(self) -> &'static Row {
        ALL.iter().find(|row| row.0 == self).expect("every fixed key is in the table")
    }

    /// What it does.
    pub fn name(self) -> &'static str {
        self.row().1
    }

    fn all_keys(self) -> impl Iterator<Item = KeyboardShortcut> {
        self.row().2.iter().map(|(modifiers, key)| KeyboardShortcut::new(*modifiers, *key))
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

/// What the help lists as the same everywhere: what it does, and its keys.
pub fn everywhere() -> impl Iterator<Item = (&'static str, String)> {
    let kept = ALL.iter().map(|row| (row.1, shown_all(&row.0.all_keys().collect::<Vec<_>>())));
    kept.chain(ALSO.iter().map(|(name, keys)| (*name, (*keys).to_owned())))
}
