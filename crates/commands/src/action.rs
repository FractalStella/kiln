//! What a module can do, described once.
use crate::keys::{Keys, shown, shown_button};
use egui::{Context, Key, KeyboardShortcut, Modifiers};
use kiln_controls::Button;
use kiln_controls::menu::Item;
use kiln_look::Icon;

/// How many shortcuts an action can have by itself.
const MOST_KEYS: usize = 4;

/// Something a module can do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Action {
    /// Names it in the user's choices and in the module's code. It is the only one with this id in the module, and it
    /// never changes.
    pub id: &'static str,
    /// What it does, as shown everywhere: "New layer".
    pub name: &'static str,
    /// The icon it has everywhere.
    pub icon: Option<Icon>,
    /// More about it, for its tooltip.
    pub tip: &'static str,
    /// Its own keys. Menus show the first ones.
    own: [Option<KeyboardShortcut>; MOST_KEYS],
    /// It goes on while its key is down (flying), whatever Ctrl, Alt and Shift do.
    pub held: bool,
    /// Runs again and again while its keys are down (a larger brush).
    pub repeats: bool,
    /// Runs as soon as Space is pressed. Others wait until it is let go: see [`crate::hear`].
    pub at_once: bool,
    /// What the mouse does for it, for the help ("Right-drag"). The module reads the mouse itself.
    pub mouse: Option<&'static str>,
    /// The search finds it.
    pub in_search: bool,
}

impl Action {
    pub const fn new(id: &'static str, name: &'static str) -> Self {
        Action {
            id,
            name,
            icon: None,
            tip: "",
            own: [None; MOST_KEYS],
            held: false,
            repeats: false,
            at_once: false,
            mouse: None,
            in_search: true,
        }
    }

    /// Only the mouse does it: a line of the help.
    pub const fn gesture(id: &'static str, name: &'static str, gesture: &'static str) -> Self {
        Action::new(id, name).mouse(gesture).not_in_search()
    }

    pub const fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub const fn tip(mut self, tip: &'static str) -> Self {
        self.tip = tip;
        self
    }

    /// Keys that run it: `.key(Modifiers::COMMAND, Key::D)` for Ctrl+D. Called again, it adds others that do the same.
    pub const fn key(mut self, modifiers: Modifiers, key: Key) -> Self {
        let mut i = 0;
        while self.own[i].is_some() {
            i += 1;
        }
        self.own[i] = Some(KeyboardShortcut::new(modifiers, key));
        self
    }

    /// It goes on while `key` is down.
    pub const fn held(self, key: Key) -> Self {
        let mut held = self.key(Modifiers::NONE, key).not_in_search();
        held.held = true;
        held
    }

    pub const fn repeats(mut self) -> Self {
        self.repeats = true;
        self
    }

    pub const fn at_once(mut self) -> Self {
        self.at_once = true;
        self
    }

    pub const fn mouse(mut self, gesture: &'static str) -> Self {
        self.mouse = Some(gesture);
        self
    }

    pub const fn not_in_search(mut self) -> Self {
        self.in_search = false;
        self
    }

    /// The keys it has when the user chose no others.
    pub fn own_keys(&self) -> impl Iterator<Item = KeyboardShortcut> + use<> {
        self.own.into_iter().flatten()
    }

    /// Whether it can have keys. What only the mouse does has none.
    pub fn takes_keys(&self) -> bool {
        self.mouse.is_none() || self.own[0].is_some()
    }
}

/// The actions of a module, or of a part of it that hears other keys.
#[derive(Debug)]
pub struct ActionList {
    /// Names it in the user's choices. It never changes.
    pub id: &'static str,
    /// What the help calls it: "Model", "UV layout".
    pub title: &'static str,
    /// The name of each group, and its actions.
    pub groups: &'static [(&'static str, &'static [Action])],
}

impl ActionList {
    pub fn actions(&self) -> impl Iterator<Item = &'static Action> + use<> {
        self.groups.iter().flat_map(|(_, actions)| actions.iter())
    }

    /// The action `id`. A wrong id is a mistake in the module, which its first test shows.
    pub fn get(&self, id: &str) -> &'static Action {
        self.actions().find(|action| action.id == id).unwrap_or_else(|| panic!("{} has no action {id}", self.title))
    }

    /// The keys to show where there is room for one shortcut ("Ctrl+D"): its button when it has no keys, "" for none.
    pub fn keys(&self, ctx: &Context, id: &str) -> String {
        let (keys, action) = (Keys::of(ctx), self.get(id));
        let first = keys.all(self.id, action).first().map(shown);
        first.or_else(|| keys.button(self.id, action).map(|button| shown_button(&button))).unwrap_or_default()
    }

    /// The row of a menu for an action.
    pub fn as_item(&self, ctx: &Context, id: &str) -> Item<'static> {
        let action = self.get(id);
        let mut item = Item::new(action.name).keys(self.keys(ctx, id)).tip(action.tip);
        if let Some(icon) = action.icon {
            item = item.icon(icon);
        }
        item
    }

    /// The button of an action: its icon, or its name when it has none.
    pub fn as_button(&self, ctx: &Context, id: &str) -> Button<'static> {
        let action = self.get(id);
        let button = action.icon.map_or_else(|| Button::new(action.name), |icon| Button::icon(icon, action.name));
        button.keys(self.keys(ctx, id)).tip(action.tip)
    }
}
