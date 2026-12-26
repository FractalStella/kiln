//! What the keys do in Model (modelling, the UV layout, Animate) and Level, for F1 and changing them
//! (`ui::key_list`). The code that answers them, by their default keys: `viewport.rs` (`handle_keys`), `model_keys.rs`,
//! `rig.rs`, `curveedit.rs`, `uv_editor.rs` and `animate.rs`. One key does one thing per list: where the mode decides,
//! its row names both.
use super::*;
use crate::gfx::gfx3d::{GizmoMode, gizmo::mode_key};
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs};
use egui::{Key, KeyboardShortcut, Modifiers as M};

const NONE: M = M::NONE;
const CTRL: M = M::COMMAND;
const ALT: M = M::ALT;
const SHIFT: M = M::SHIFT;
const CTRL_SHIFT: M = M::COMMAND.plus(M::SHIFT);
const CTRL_ALT: M = M::COMMAND.plus(M::ALT);
const CTRL_ALT_SHIFT: M = CTRL_ALT.plus(M::SHIFT);

const fn act(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    Action::new(id, label).keys(mods, key)
}

/// `act` that needs the pointer at its place, so the command palette leaves it out.
const fn aimed(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    act(id, label, mods, key).not_in_palette()
}

const DELETE_KEYS: &[KeyboardShortcut] = &[KeyboardShortcut::new(NONE, Key::Delete), KeyboardShortcut::new(NONE, Key::Backspace)];
const BACKSPACE: &[KeyboardShortcut] = &[KeyboardShortcut::new(NONE, Key::Backspace)];
const PERIOD: &[KeyboardShortcut] = &[KeyboardShortcut::new(NONE, Key::Period)];
const CTRL_PLUS: &[KeyboardShortcut] = &[KeyboardShortcut::new(CTRL, Key::Plus)];

const MOVE: Action = act("move", "Move", NONE, mode_key(GizmoMode::Translate));
const ROTATE: Action = act("rotate", "Rotate", NONE, mode_key(GizmoMode::Rotate));
const SCALE: Action = act("scale", "Scale", NONE, mode_key(GizmoMode::Scale));

/// While the right mouse button is down in a 3D view.
pub(crate) const FLY: &[Action] = &[
    Action::new("fly_forward", "Forward").held(Key::W),
    Action::new("fly_back", "Back").held(Key::S),
    Action::new("fly_left", "Left").held(Key::A),
    Action::new("fly_right", "Right").held(Key::D),
    Action::new("fly_up", "Up").held(Key::E),
    Action::new("fly_down", "Down").held(Key::Q),
];

const WHILE_MOVING: &[Action] = &[
    Action::gesture("axis", "Along one axis", "X, Y or Z while moving"),
    Action::gesture("amount", "By an exact amount", "Type a number while moving"),
    Action::gesture("done", "Keep it", "Click or Enter"),
    Action::gesture("give_up", "Give up", "Right-click or Esc"),
];

pub(crate) static MODEL: KeyList = KeyList::new(
    "model",
    "Model",
    Runs::InTab,
    &[
        (
            "Select",
            &[
                act("select_all", "Select all", NONE, Key::A),
                act("select_none", "Select nothing", ALT, Key::A),
                act("invert", "Invert the selection", CTRL, Key::I),
                act("box_select", "Box select", NONE, Key::B),
                act("circle_select", "Circle select", NONE, Key::C),
                aimed("linked_here", "Add the linked part under the pointer", NONE, Key::L),
                aimed("unlinked_here", "Take out the linked part under the pointer", SHIFT, Key::L),
                act("linked", "Select linked", CTRL, Key::L),
                act("grow", "Select more", CTRL, Key::Equals).also(CTRL_PLUS),
                act("shrink", "Select less", CTRL, Key::Minus),
                act("similar", "Select similar (editing)", SHIFT, Key::G),
                act("edit", "Edit the shape, or go back to objects", NONE, Key::Tab),
                Action::new("mode_wheel", "Wheel of modes").waits_for(CTRL, Key::Tab),
            ],
        ),
        (
            "Move, rotate, scale",
            &[
                MOVE,
                ROTATE,
                SCALE,
                aimed("move_freely", "Move freely with the pointer", NONE, Key::G),
                act("clear_location", "Clear the location", ALT, Key::W),
                act("clear_rotation", "Clear the rotation, or the extrude menu (editing)", ALT, Key::E),
                act("clear_scale", "Clear the scale", ALT, Key::R),
                act("snap", "Snapping on or off", SHIFT, Key::Tab),
                act("snap_menu", "Snap menu", SHIFT, Key::S),
                act("proportional", "Proportional editing", NONE, Key::O),
                act("falloff", "Shape of the falloff", SHIFT, Key::O),
                act("pivot", "Pivot point", SHIFT, Key::Period),
                act("orientation", "Orientation", NONE, Key::Comma),
                act("cursor_home", "3D cursor to the middle, everything in view", SHIFT, Key::C),
            ],
        ),
        ("While moving", WHILE_MOVING),
        (
            "Objects",
            &[
                act("add", "Add an object", SHIFT, Key::A),
                act("duplicate", "Duplicate and move", SHIFT, Key::D),
                act("duplicate_here", "Duplicate", CTRL, Key::D),
                act("duplicate_linked", "Duplicate, sharing the shape", ALT, Key::D),
                act("delete_menu", "Delete menu", NONE, Key::X),
                act("delete", "Delete", NONE, Key::Delete).also(BACKSPACE),
                act("rename", "Rename", NONE, Key::F2),
                act("hide", "Hide", NONE, Key::H),
                act("hide_others", "Hide the others", SHIFT, Key::H),
                act("show_hidden", "Show what is hidden", ALT, Key::H),
                act("join", "Join", CTRL, Key::J),
                act("parent", "Parent to the last one picked", CTRL_ALT, Key::P),
                act("parent_offset", "Parent to the last one picked, keeping the offset", CTRL_ALT_SHIFT, Key::P),
                act("clear_parent", "Clear the parent", ALT, Key::P),
                act("apply", "Apply the transform", CTRL, Key::A),
                act("mirror", "Mirror", CTRL, Key::M),
                act("repeat", "Repeat the last action", SHIFT, Key::R),
                act("adjust_last", "Adjust the last action", NONE, Key::F9),
                act("favourites", "Favourite tools", NONE, Key::Q),
            ],
        ),
        (
            "Edit the shape",
            &[
                act("extrude", "Extrude", SHIFT, Key::E),
                act("inset", "Inset faces", NONE, Key::I),
                act("bevel", "Bevel edges", CTRL, Key::B),
                act("bevel_vertices", "Bevel vertices", CTRL_SHIFT, Key::B),
                act("loop_cut", "Loop cut", CTRL, Key::R),
                act("knife", "Knife", NONE, Key::K),
                act("fill", "Make an edge or face, or frame the selection (objects)", NONE, Key::F),
                act("connect", "Connect vertices", NONE, Key::J),
                act("merge", "Merge, or move to a collection (objects)", NONE, Key::M),
                act("split", "Split", NONE, Key::Y),
                act("separate", "Separate", NONE, Key::P),
                act("rip", "Rip", NONE, Key::V),
                act("rip_fill", "Rip and fill", ALT, Key::V),
                Action::new("dissolve", "Dissolve").waits_for(CTRL, Key::X),
                act("shrink_fatten", "Shrink or fatten", ALT, Key::S),
                act("to_sphere", "To a sphere", ALT.plus(SHIFT), Key::S),
                act("crease", "Edge crease", CTRL_SHIFT, Key::E),
                act("triangulate", "Triangulate", CTRL, Key::T),
                act("quads", "Triangles to quads", ALT, Key::J),
                act("recalculate", "Recalculate the outside", SHIFT, Key::N),
                Action::new("vertex_menu", "Vertex menu").waits_for(CTRL, Key::V),
                act("edge_menu", "Edge menu", CTRL, Key::E),
                act("face_menu", "Face menu", CTRL, Key::F),
                act("normals_menu", "Normals menu", ALT, Key::N),
                act("uv_menu", "UV menu", NONE, Key::U),
                act("uv_editor", "UV layout", SHIFT, Key::U),
                act("smaller", "Smaller brush, or finer grid", NONE, Key::OpenBracket),
                act("bigger", "Bigger brush, or coarser grid", NONE, Key::CloseBracket),
                act("finer_level", "Sculpt a finer level", NONE, Key::PageUp),
                act("coarser_level", "Sculpt a coarser level", NONE, Key::PageDown),
            ],
        ),
        (
            "Tools",
            &[
                act("sculpt_tool", "Sculpt", SHIFT, Key::Q),
                act("bevel_tool", "Bevel tool", SHIFT, Key::B),
                act("merge_tool", "Merge tool", SHIFT, Key::M),
                act("separate_tool", "Separate tool", SHIFT, Key::P),
                act("mirror_tool", "Mirror tool", SHIFT, Key::X),
                act("camera", "Camera", SHIFT, Key::K),
            ],
        ),
        (
            "View",
            &[
                act("view_1", "Front view, or vertices (editing)", NONE, Key::Num1),
                act("view_2", "Turn the view down, or edges (editing)", NONE, Key::Num2),
                act("view_3", "Right view, or faces (editing)", NONE, Key::Num3),
                act("view_4", "Turn the view left", NONE, Key::Num4),
                act("view_6", "Turn the view right", NONE, Key::Num6),
                act("view_8", "Turn the view up", NONE, Key::Num8),
                act("view_7", "Top view", NONE, Key::Num7),
                act("view_9", "Opposite side", NONE, Key::Num9),
                act("view_5", "Perspective or flat", NONE, Key::Num5),
                act("view_0", "Perspective view", NONE, Key::Num0),
                act("smooth_1", "Subdivision level 1 (a mesh), or back view", CTRL, Key::Num1),
                act("smooth_2", "Subdivision level 2 (a mesh)", CTRL, Key::Num2),
                act("smooth_3", "Subdivision level 3 (a mesh), or left view", CTRL, Key::Num3),
                act("smooth_4", "Subdivision level 4 (a mesh)", CTRL, Key::Num4),
                act("smooth_5", "Subdivision level 5 (a mesh)", CTRL, Key::Num5),
                act("smooth_0", "No subdivision (a mesh)", CTRL, Key::Num0),
                act("view_bottom", "Bottom view", CTRL, Key::Num7),
                act("frame", "Frame the selection", NONE, Key::Period),
                act("frame_all", "Frame everything", NONE, Key::Home),
                act("isolate", "Only the selection", NONE, Key::Slash),
                act("quad", "One view or four", ALT, Key::Q),
                act("views", "Wheel of views", NONE, Key::Backtick),
                act("walk", "Walk around", SHIFT, Key::Backtick),
                act("shading", "Shading menu", NONE, Key::Z),
                act("wireframe", "Wireframe", SHIFT, Key::Z),
                act("xray", "See through", ALT, Key::Z),
                act("sidebar", "Side panel", NONE, Key::N),
                act("toolbar", "Tools", NONE, Key::T),
                act("panels", "Hide or show every panel", CTRL, Key::Space),
                act("file_menu", "File menu", NONE, Key::F4),
                act("render", "Render a picture", NONE, Key::F12),
            ],
        ),
        ("Fly, with the right mouse button down", FLY),
        (
            "Mouse",
            &[
                Action::gesture("orbit", "Turn round", "Middle drag"),
                Action::gesture("pan", "Pan", "Shift+middle drag"),
                Action::gesture("zoom", "Zoom", "Wheel or Ctrl+middle drag"),
                Action::gesture("pick_more", "Add or take out", "Shift+click"),
                Action::gesture("pick_loop", "Pick a loop", "Alt+click"),
                Action::gesture("pick_path", "Pick the shortest path", "Ctrl+click"),
                Action::gesture("menu", "Menu for what you edit", "Right-click"),
            ],
        ),
    ],
);

/// The UV layout, while the pointer is over it. Keys it does not know go to `MODEL`.
pub(crate) static UV: KeyList = KeyList::new(
    "model_uv",
    "UV layout",
    Runs::InTab,
    &[(
        "With the pointer over the layout",
        &[
            aimed("uv_move", "Move", NONE, mode_key(GizmoMode::Translate)).also(&[KeyboardShortcut::new(NONE, Key::G)]),
            aimed("uv_rotate", "Rotate", NONE, mode_key(GizmoMode::Rotate)),
            aimed("uv_scale", "Scale", NONE, mode_key(GizmoMode::Scale)),
            aimed("uv_all", "Select all or nothing", NONE, Key::A),
            aimed("uv_none", "Select nothing", ALT, Key::A),
            aimed("uv_island", "Select the island under the pointer", NONE, Key::L),
            aimed("uv_more_islands", "Add the island under the pointer", SHIFT, Key::L),
            aimed("uv_pin", "Pin", NONE, Key::P),
            aimed("uv_unpin", "Unpin", ALT, Key::P),
            aimed("uv_stitch", "Stitch", NONE, Key::V),
            aimed("uv_weld", "Weld", NONE, Key::M),
        ],
    )],
);

pub(crate) static ANIMATE: KeyList = KeyList::new(
    "model_animate",
    "Animate",
    Runs::InTab,
    &[
        (
            "Playhead",
            &[
                act("play", "Play or stop", NONE, Key::Space),
                act("next_frame", "Next frame", NONE, Key::ArrowRight),
                act("prev_frame", "Previous frame", NONE, Key::ArrowLeft),
                act("to_end", "To the end", SHIFT, Key::ArrowRight),
                act("to_start", "To the start", SHIFT, Key::ArrowLeft),
                act("next_key", "Next key", NONE, Key::Period),
                act("prev_key", "Previous key", NONE, Key::Comma),
                act("next_marker", "Next marker", CTRL, Key::ArrowRight),
                act("prev_marker", "Previous marker", CTRL, Key::ArrowLeft),
            ],
        ),
        (
            "Keys and clips",
            &[
                act("insert_key", "Insert a key", NONE, Key::I),
                act("remove_keys", "Remove the keys under the playhead", ALT, Key::I),
                act("delete_keys", "Delete the picked keys", NONE, Key::Delete).also(BACKSPACE),
                act("marker", "Add a marker", NONE, Key::M),
                act("rename_clip", "Rename the clip", NONE, Key::F2),
                act("anim_select_all", "Select every object", CTRL, Key::A),
            ],
        ),
        ("Gizmo", &[MOVE, ROTATE, SCALE]),
        (
            "View",
            &[
                act("view_1", "Front view", NONE, Key::Num1),
                act("view_2", "Turn the view down", NONE, Key::Num2),
                act("view_3", "Right view", NONE, Key::Num3),
                act("view_4", "Turn the view left", NONE, Key::Num4),
                act("view_6", "Turn the view right", NONE, Key::Num6),
                act("view_8", "Turn the view up", NONE, Key::Num8),
                act("view_7", "Top view", NONE, Key::Num7),
                act("view_9", "Opposite side", NONE, Key::Num9),
                act("view_5", "Perspective or flat", NONE, Key::Num5),
                act("view_0", "Perspective view", NONE, Key::Num0),
                act("frame_all", "Frame everything", NONE, Key::Home),
                act("isolate", "Only the selection", NONE, Key::Slash),
                act("show_hidden", "Show what is hidden", ALT, Key::H),
                act("quad", "One view or four", ALT, Key::Q),
                act("walk", "Walk around", SHIFT, Key::Backtick),
                act("sidebar", "Side panel", NONE, Key::N),
                act("toolbar", "Tools", NONE, Key::T),
                act("panels", "Hide or show every panel", CTRL, Key::Space),
            ],
        ),
        ("Fly, with the right mouse button down", FLY),
    ],
);

pub(crate) static LEVEL: KeyList = KeyList::new(
    "level",
    "Level",
    Runs::InTab,
    &[
        (
            "Build",
            &[
                act("select", "Select", NONE, Key::Q),
                act("block", "Block", NONE, Key::B),
                act("room", "Room", NONE, Key::N),
                act("opening", "Door or window", NONE, Key::D),
                act("path", "Corridor, wall or stairs", NONE, Key::C),
                act("poly", "Shape from points", SHIFT, Key::N),
                act("sculpt", "Terrain", SHIFT, Key::T),
                act("scatter", "Scatter", SHIFT, Key::S),
                act("clip", "Clip", NONE, Key::S),
                act("hollow", "Hollow", CTRL_SHIFT, Key::H),
                act("collider", "Collider", SHIFT, Key::C),
                act("fog", "Fog", SHIFT, Key::F),
                act("light", "Light, or its next kind", SHIFT, Key::L),
                act("camera", "Camera", SHIFT, Key::K),
                act("measure", "Measure", SHIFT, Key::R),
                Action::gesture("build", "Build what is drawn", "Enter"),
            ],
        ),
        (
            "Edit",
            &[
                MOVE,
                ROTATE,
                SCALE,
                aimed("move_freely", "Move freely, or snapping with another tool", NONE, Key::G),
                act("snap", "Snapping on or off", SHIFT, Key::G),
                act("soft", "Soft selection", SHIFT, Key::O),
                act("extrude", "Extrude", SHIFT, Key::E),
                act("knife", "Knife", NONE, Key::V),
                act("hole", "Hole", NONE, Key::O),
                act("inset", "Inset", NONE, Key::I),
                act("subdivide", "Subdivide", NONE, Key::U),
                act("loop_cut", "Loop cut", NONE, Key::K),
                act("bevel_tool", "Bevel", SHIFT, Key::B),
                act("bevel", "Bevel at once", CTRL, Key::B),
                act("merge", "Merge", SHIFT, Key::M),
                act("separate_tool", "Separate", SHIFT, Key::P),
                act("mirror", "Mirror", SHIFT, Key::X),
                act("pose", "Separate the faces, or pose", NONE, Key::P),
                act("bone", "Bone", NONE, Key::J),
                act("grid_finer", "Finer grid, or smaller brush", NONE, Key::OpenBracket),
                act("grid_coarser", "Coarser grid, or bigger brush", NONE, Key::CloseBracket),
            ],
        ),
        ("While moving", WHILE_MOVING),
        (
            "Objects",
            &[
                aimed("duplicate_move", "Duplicate and move", SHIFT, Key::D),
                act("duplicate", "Duplicate", CTRL, Key::D),
                act("delete", "Delete", NONE, Key::X).also(DELETE_KEYS),
                act("rename", "Rename", NONE, Key::F2),
                act("hide", "Hide", NONE, Key::H),
                act("show_hidden", "Show what is hidden", ALT, Key::H),
                act("join", "Join", CTRL, Key::J),
                act("parent", "Parent to the last one picked", CTRL_ALT, Key::P),
                act("parent_offset", "Parent to the last one picked, keeping the offset", CTRL_ALT_SHIFT, Key::P),
                act("clear_parent", "Clear the parent", ALT, Key::P),
            ],
        ),
        (
            "Select",
            &[
                act("mode", "Edit faces, or go back to objects", NONE, Key::Tab),
                act("vertices", "Vertices", NONE, Key::Num1),
                act("edges", "Edges", NONE, Key::Num2),
                act("faces", "Faces", NONE, Key::Num3),
                act("objects", "Objects", NONE, Key::Num4),
                act("select_all", "Select all", NONE, Key::A).also(&[KeyboardShortcut::new(CTRL, Key::A)]),
                act("select_none", "Select nothing", ALT, Key::A),
                act("invert", "Invert the selection", CTRL, Key::I),
                act("linked", "Select linked", NONE, Key::L),
                act("grow", "Select more", NONE, Key::Equals),
            ],
        ),
        (
            "Textures",
            &[
                act("texture_paint", "Texture faces", NONE, Key::T),
                act("texture_lock", "Keep textures in place", ALT, Key::T),
                act("copy_texture", "Copy the face's texture", CTRL_SHIFT, Key::C),
                act("paste_texture", "Paste the texture", CTRL_SHIFT, Key::V),
                act("model_paint", "Paint on the shape", NONE, Key::M),
                act("uv_editor", "UV layout", SHIFT, Key::U),
            ],
        ),
        (
            "Play and check",
            &[
                aimed("play_here", "Play from here", NONE, Key::F5),
                act("play_spawn", "Play from the start", SHIFT, Key::F5),
                act("play_game", "Play in the game", CTRL, Key::F5),
                act("check", "Look for problems", NONE, Key::F7),
            ],
        ),
        (
            "View",
            &[
                act("quad", "One view or four", ALT, Key::Q),
                act("frame", "Frame the selection", NONE, Key::F).also(PERIOD),
                act("frame_all", "Frame everything", NONE, Key::Home),
                act("isolate", "Only the selection", NONE, Key::Slash),
                act("wireframe", "Wireframe", NONE, Key::Z),
                act("view_5", "Top view or perspective", NONE, Key::Num5),
                act("view_7", "Top view", NONE, Key::Num7).also(&[KeyboardShortcut::new(CTRL, Key::Num7)]),
                act("view_9", "Front view", NONE, Key::Num9).also(&[KeyboardShortcut::new(CTRL, Key::Num1)]),
                act("view_right", "Right view", CTRL, Key::Num3),
                act("view_0", "Perspective view", NONE, Key::Num0),
            ],
        ),
        ("Fly, with the right mouse button down", FLY),
        (
            "Mouse",
            &[
                Action::gesture("look", "Look round", "Right drag"),
                Action::gesture("pan", "Pan", "Middle drag"),
                Action::gesture("zoom", "Zoom", "Wheel"),
                Action::gesture("pick_texture", "Take a face's texture", "Alt+click"),
            ],
        ),
    ],
);

static MODEL_NOW: &[&KeyList] = &[&MODEL];
static MODEL_UV_NOW: &[&KeyList] = &[&UV, &MODEL];
static ANIMATE_NOW: &[&KeyList] = &[&ANIMATE];
static LEVEL_NOW: &[&KeyList] = &[&LEVEL];
static LEVEL_UV_NOW: &[&KeyList] = &[&UV, &LEVEL];

impl BuildTab {
    /// The lists that answer keys now. None while something is being moved, drawn or picked from a menu: there the
    /// letters stand for axes, options and menu rows.
    pub(super) fn lists_now(&self, ctx: &egui::Context) -> &'static [&'static KeyList] {
        if self.animating {
            return if self.anim.as_ref().is_some_and(|a| a.takes_letters()) { &[] } else { ANIMATE_NOW };
        }
        let busy = self.grab
            || self.modal.is_some()
            || self.gdrag.is_some()
            || self.mk.keyed
            || self.mk.menu.is_some()
            || self.mk.circle.is_some()
            || self.curve_ui.moving()
            || self.uv.modal.is_some()
            || self.lv.play.is_some();
        if busy {
            return &[];
        }
        let in_uv = ctx.input(|i| i.pointer.latest_pos()).is_some_and(|p| self.uv.canvas.contains(p));
        match (self.kind, in_uv) {
            (Kind::Model, false) => MODEL_NOW,
            (Kind::Model, true) => MODEL_UV_NOW,
            (_, false) => LEVEL_NOW,
            (_, true) => LEVEL_UV_NOW,
        }
    }
}
