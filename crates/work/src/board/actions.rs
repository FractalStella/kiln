//! What can be done on the board with a key, from a menu or the search.
use super::menus::MODULE;
use super::view::BoardView;
use egui::{Context, Key, Modifiers};
use kiln_commands::{Action, ActionList};
use kiln_look::Icon;

const CTRL: Modifiers = Modifiers::COMMAND;
const NONE: Modifiers = Modifiers::NONE;

/// For what is picked, and for the board itself. Heard while the pointer is over the board.
pub const ACTIONS: ActionList = ActionList {
    id: "big_canvas",
    title: "Big canvas",
    groups: &[
        (
            "Canvas",
            &[
                Action::new("add", "Add…").icon(Icon::Plus).tip("Puts something new where the pointer is").key(Modifiers::SHIFT, Key::A),
                Action::new("group", "Group").icon(Icon::Group).tip("A frame around what is selected").key(CTRL, Key::G),
                Action::new("ungroup", "Ungroup")
                    .icon(Icon::Ungroup)
                    .tip("What is in it stays")
                    .key(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::G),
                Action::new("close_group", "Close or open the group").icon(Icon::Collapse).tip("A closed group is a small box"),
                Action::new("show_picked", "Zoom to selection").icon(Icon::Fit).tip("Shows everything when nothing is selected"),
            ],
        ),
        (
            "Selection",
            &[
                Action::new("select_all", "Select everything").icon(Icon::Select).key(CTRL, Key::A),
                Action::new("duplicate", "Duplicate").icon(Icon::Duplicate).tip("Copies nodes and comments").key(CTRL, Key::D),
                Action::new("rename", "Rename").icon(Icon::Rename).key(NONE, Key::F2),
                Action::new("delete", "Delete").icon(Icon::Delete).key(NONE, Key::Delete).key(NONE, Key::Backspace),
            ],
        ),
        (
            "Mouse",
            &[
                Action::gesture("move_view", "Move over the canvas", "Middle-drag, or Space and drag"),
                Action::gesture("zoom", "Zoom", "Wheel"),
                Action::gesture("box", "Select with a box", "Drag on an empty place"),
                Action::gesture("pick_more", "Select more", "Shift-click"),
                Action::gesture("wire", "Join two things", "Drag from a dot"),
                Action::gesture("reroute", "Bend a wire", "Double-click it"),
            ],
        ),
    ],
};

/// For the canvas that the user is in. Heard wherever the pointer is.
pub const ROOM: ActionList = ActionList {
    id: "big_canvas_room",
    title: "The canvas you are in",
    groups: &[(
        "Canvas",
        &[
            Action::new("full_screen", "Canvas in full screen").icon(Icon::FullScreen).tip("Lets the canvas you are in fill the work area"),
            Action::new("focus", "Focus on the canvas").icon(Icon::Focus).tip("Locks everything but the canvas you are in"),
            Action::new("back", "Leave full screen or focus").icon(Icon::LeaveFullScreen).key(Modifiers::SHIFT, Key::Escape),
        ],
    )],
};

impl BoardView {
    /// The lists whose keys it takes now. In a canvas, the keys are for what is drawn there.
    pub fn hears(&self) -> &'static [&'static ActionList] {
        if self.takes_keys { &[&ACTIONS, &ROOM] } else { &[&ROOM] }
    }

    /// Does one of its actions, in the next frame.
    pub fn run(&mut self, action: &'static str) {
        if self.alone {
            return;
        }
        if ROOM.actions().any(|own| own.id == action) {
            return match (action, self.full_screen(), self.focus()) {
                ("full_screen", None, _) => self.show_full_screen(self.open()),
                ("back" | "full_screen", Some(_), _) => self.show_full_screen(None),
                ("focus", _, None) => self.focus_on(self.open()),
                _ => self.focus_on(None),
            };
        }
        self.show_full_screen(None);
        self.asked.push(action);
    }

    /// Why one of its actions cannot be done now.
    pub fn off(&self, action: &str) -> Option<&'static str> {
        match action {
            _ if self.alone => Some("This canvas stands alone: it is in no project"),
            "full_screen" | "focus" if self.open().is_none() => Some("Click in a canvas first"),
            "back" if self.full_screen().is_none() && self.focus().is_none() => Some("No canvas is in full screen or in focus"),
            "add" | "group" | "ungroup" | "duplicate" | "rename" | "delete" if self.focus().is_some() => Some("Leave focus first"),
            "group" | "ungroup" if self.picked_module => Some(MODULE),
            "group" | "duplicate" | "delete" if self.picked.is_empty() => Some("Select something first"),
            "ungroup" | "close_group" if !self.picked.iter().any(|thing| matches!(thing, super::Thing::Group(..))) => {
                Some("Select a group first")
            }
            "rename" if self.picked.len() != 1 && self.picked_document.is_none() => Some("Select one thing first"),
            _ => None,
        }
    }
}

/// The keys of an action of the board, as a menu shows them.
pub(super) fn keys(ctx: &Context, action: &str) -> String {
    let list = if ROOM.actions().any(|own| own.id == action) { &ROOM } else { &ACTIONS };
    list.keys(ctx, action)
}
