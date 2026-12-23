//! What the keys do in Pose and Rooms, for F1 and changing them (`ui::key_list`). Model's own are in `gfx::scene3d::key_lists`. Answered in `tabs/pose.rs`, `tabs/rooms.rs` and `tabs/rooms/plan.rs`, by their default keys.
use crate::gfx::scene3d::gizmo::{GizmoMode, mode_key};
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs};
use egui::{Key, KeyboardShortcut, Modifiers as M};

const NONE: M = M::NONE;
const CTRL: M = M::COMMAND;
const ALT: M = M::ALT;
const SHIFT: M = M::SHIFT;

const fn act(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    Action::new(id, label).keys(mods, key)
}

/// `act` that needs the pointer or a mode at its place, so the command palette leaves it out.
const fn aimed(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    act(id, label, mods, key).not_in_palette()
}

const fn mouse(id: &'static str, label: &'static str, gesture: &'static str) -> Action {
    Action::gesture(id, label, gesture)
}

const BACKSPACE: &[KeyboardShortcut] = &[KeyboardShortcut::new(NONE, Key::Backspace)];

pub static POSE: KeyList = KeyList::new(
    "pose",
    "Pose",
    Runs::InTab,
    &[
        (
            "Edit",
            &[
                aimed("move", "Move", NONE, mode_key(GizmoMode::Translate)),
                aimed("rotate", "Turn", NONE, mode_key(GizmoMode::Rotate)),
                aimed("scale", "Size", NONE, mode_key(GizmoMode::Scale)),
                act("duplicate", "Duplicate", SHIFT, Key::D).also(&[KeyboardShortcut::new(CTRL, Key::D)]),
                act("delete", "Delete", NONE, Key::Delete).also(&[KeyboardShortcut::new(NONE, Key::X)]),
                act("turn_back", "Turn 15° back", NONE, Key::OpenBracket),
                act("turn", "Turn 15°", NONE, Key::CloseBracket),
                act("mirror", "Mirror the pose", NONE, Key::M),
            ],
        ),
        ("View", &[act("frame", "Frame the picked thing", NONE, Key::F), act("home", "Reset the camera", NONE, Key::Home)]),
        ("Fly, with the right mouse button down", crate::gfx::scene3d::key_lists::FLY),
        (
            "Mouse",
            &[
                mouse("swing", "Swing a body part", "Drag it"),
                mouse("one_part", "Swing only that part", "Shift+drag a hand or foot"),
                mouse("twist", "Twist a body part, or turn a prop", "Ctrl+drag"),
                mouse("raise", "Raise a prop", "Shift+drag it"),
                mouse("orbit", "Turn round", "Drag empty space"),
                mouse("pan", "Pan", "Middle drag"),
            ],
        ),
    ],
);

static ROOMS_PLAN: KeyList = KeyList::new(
    "rooms_plan",
    "Rooms: floor plan",
    Runs::InTab,
    &[
        (
            "Tools",
            &[
                act("select", "Select", NONE, Key::V),
                act("rect", "Square room", NONE, Key::R),
                act("shape", "Room of any shape", NONE, Key::P),
                act("door", "Door", NONE, Key::D),
                act("window", "Window", NONE, Key::W),
                act("block", "Blockout box", NONE, Key::B),
                act("link", "Connection", NONE, Key::L),
            ],
        ),
        (
            "Edit",
            &[
                act("plan_duplicate", "Duplicate", CTRL, Key::D),
                act("plan_delete", "Delete, or take back the last point", NONE, Key::Delete).also(BACKSPACE),
                mouse("close_shape", "Finish the shape", "Enter"),
            ],
        ),
    ],
);

static ROOMS_SHOT: KeyList = KeyList::new(
    "rooms",
    "Rooms: background shot",
    Runs::InTab,
    &[
        (
            "Furniture",
            &[
                act("duplicate", "Duplicate", CTRL, Key::D),
                act("delete", "Delete", NONE, Key::Delete),
                act("turn", "Turn 90°", NONE, Key::E),
                act("turn_back", "Turn 90° back", SHIFT, Key::E),
                aimed("left", "Move left", NONE, Key::ArrowLeft),
                aimed("right", "Move right", NONE, Key::ArrowRight),
                aimed("further", "Move away", NONE, Key::ArrowUp),
                aimed("nearer", "Move nearer", NONE, Key::ArrowDown),
                mouse("big_step", "Move in bigger steps", "Shift with the arrow keys"),
            ],
        ),
        (
            "Camera",
            &[
                Action::new("raise", "Raise, over the picture").held(Key::PageUp),
                Action::new("lower", "Lower, over the picture").held(Key::PageDown),
                Action::new("fly_up", "Raise, with the right mouse button down").held(Key::E),
                Action::new("fly_down", "Lower, with the right mouse button down").held(Key::Q),
                mouse("look", "Turn round the room", "Drag empty space"),
                mouse("closer", "Come closer", "Wheel"),
            ],
        ),
    ],
);

pub static ROOMS: &[&KeyList] = &[&ROOMS_PLAN, &ROOMS_SHOT];
pub static ON_PLAN: &[&KeyList] = &[&ROOMS_PLAN];
pub static ON_SHOT: &[&KeyList] = &[&ROOMS_SHOT];
