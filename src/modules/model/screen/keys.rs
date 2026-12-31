//! Everything the Model screen can do, by name: the keys (Blender's), the menus made of them, and which action of `act`
//! each one stands for. `Modelling::run_named` does them.
use super::select::Pick;
use crate::{
    gfx::gfx3d::mesh::{
        edit::{
            Delete,
            bevel::{Bevel, What},
        },
        shapes::Shape,
        uv::{arrange::LineUp, pack::Pack, project::Around},
    },
    modules::model::{
        act::{
            self,
            mesh::{Hold, Mark, MergeTo, MeshTool},
            objects::{ObjectTool, OriginTo, Side},
            uv::UvTool,
        },
        doc::work::Mode,
    },
    ui::{
        actions::Action,
        key_list::{KeyList, Runs},
    },
};
use eframe::egui::{Key, KeyboardShortcut, Modifiers as M};
use glam::Vec3;

/// Until the new Model takes the place of the old one (docs/status/tasks.md).
pub const TAB: &str = "modelling";

mod sculpt;
pub use sculpt::{IN_SCULPT, SCULPT, SCULPT_MENUS, sculpt_hint};

const NONE: M = M::NONE;
const CTRL: M = M::COMMAND;
const ALT: M = M::ALT;
const SHIFT: M = M::SHIFT;
const CTRL_SHIFT: M = M::COMMAND.plus(M::SHIFT);
const CTRL_ALT: M = M::COMMAND.plus(M::ALT);
const CTRL_PLUS: &[KeyboardShortcut] = &[KeyboardShortcut::new(CTRL, Key::Plus)];

const fn key(id: &'static str, label: &'static str, mods: M, key: Key) -> Action {
    Action::new(id, label).keys(mods, key)
}
const fn plain(id: &'static str, label: &'static str) -> Action {
    Action::new(id, label)
}
const fn mouse(id: &'static str, label: &'static str, gesture: &'static str) -> Action {
    Action::gesture(id, label, gesture)
}

/// In both modes.
pub static BOTH: KeyList = KeyList::new(
    TAB,
    "Model",
    Runs::ByShell,
    &[
        (
            "Move, rotate, scale",
            &[
                key("move", "Move", NONE, Key::G),
                key("rotate", "Rotate", NONE, Key::R),
                key("scale", "Scale", NONE, Key::S),
                key("snap", "Snapping", SHIFT, Key::Tab),
                key("soft", "Soft falloff", NONE, Key::O),
                key("orientation", "Orientation", NONE, Key::Comma),
                key("pivot", "Pivot", NONE, Key::Period),
            ],
        ),
        (
            "While moving",
            &[
                mouse("axis", "Along one axis, then along its own", "X, Y or Z"),
                mouse("across", "Across one axis", "Shift+X, Y or Z"),
                mouse("amount", "By an exact amount", "Type a number"),
                mouse("fine", "Slowly", "Hold Shift"),
                mouse("snap_now", "Snapping the other way round", "Hold Ctrl"),
                mouse("size", "Falloff, segments, cuts or brush", "Scroll"),
                mouse("keep", "Keep it", "Click or Enter"),
                mouse("give_up", "Give up", "Right-click or Esc"),
            ],
        ),
        (
            "Select",
            &[
                key("all", "Select all", NONE, Key::A),
                key("nothing", "Select none", ALT, Key::A),
                key("invert", "Invert", CTRL, Key::I),
                key("box", "Box select", NONE, Key::B),
                key("brush", "Brush select", NONE, Key::C),
                key("linked", "Select linked", CTRL, Key::L),
                key("more", "Select more", CTRL, Key::Equals).also(CTRL_PLUS),
                key("less", "Select less", CTRL, Key::Minus),
                mouse("add_to", "Add, or take out again", "Shift+click"),
            ],
        ),
        (
            "View",
            &[
                key("mode", "Object or Edit mode", NONE, Key::Tab),
                plain("uv_area", "Show or hide the UV map"),
                plain("texture_area", "Paint the materials, or go back"),
                plain("sculpt_area", "Sculpt the mesh, or go back"),
                key("frame", "Frame selected", SHIFT, Key::F),
                key("frame_all", "Frame all", NONE, Key::Home),
                key("isolate", "Isolate the selected objects, or show all", NONE, Key::Slash),
                key("top", "Top", NONE, Key::Num7),
                key("other_side", "The other side", NONE, Key::Num9),
                key("flat", "Perspective or orthographic", NONE, Key::Num5),
                key("look", "Shading", NONE, Key::Z),
                key("xray", "X-ray", ALT, Key::Z),
                key("panels", "Show or hide the panels", NONE, Key::N),
                mouse("orbit", "Turn", "Middle or right drag"),
                mouse("pan", "Move the view", "Shift+middle drag"),
                mouse("zoom", "Zoom", "Scroll"),
            ],
        ),
        (
            "Actions",
            &[
                key("repeat", "Repeat the last action", SHIFT, Key::R),
                key("cursor_home", "3D cursor to the middle", SHIFT, Key::C),
                plain("cursor_here", "3D cursor to the selection"),
                key("add", "Add", SHIFT, Key::A),
                plain("plane", "Plane"),
                plain("cube", "Cube"),
                plain("circle", "Circle"),
                plain("uv_sphere", "UV sphere"),
                plain("icosphere", "Icosphere"),
                plain("cylinder", "Cylinder"),
                plain("cone", "Cone"),
                plain("torus", "Torus"),
                plain("grid", "Grid"),
                plain("one_edge", "Single edge"),
                plain("one_vertex", "Single vertex"),
            ],
        ),
    ],
);

pub static OBJECT: KeyList = KeyList::new(
    "modelling_object",
    "Model, Object mode",
    Runs::ByShell,
    &[
        ("View", &[key("front", "Front", NONE, Key::Num1), key("side", "Side", NONE, Key::Num3)]),
        (
            "Objects",
            &[
                plain("empty", "Empty"),
                plain("picture_front", "Front reference picture…"),
                plain("picture_side", "Side reference picture…"),
                plain("picture_top", "Top reference picture…"),
                plain("folder", "New folder"),
                plain("import", "Import a file…"),
                key("duplicate", "Duplicate", SHIFT, Key::D),
                key("link_copy", "Link copy", ALT, Key::D),
                plain("own_mesh", "Make its own mesh"),
                key("delete", "Delete", NONE, Key::X)
                    .also(&[KeyboardShortcut::new(NONE, Key::Delete), KeyboardShortcut::new(NONE, Key::Backspace)]),
                key("rename", "Rename", NONE, Key::F2),
                key("hide", "Hide", NONE, Key::H),
                key("hide_others", "Hide others", SHIFT, Key::H),
                key("reveal", "Show hidden", ALT, Key::H),
                key("join", "Join", CTRL, Key::J),
                // Ctrl+P is Kiln's search.
                key("parent", "Parent to active", CTRL_ALT, Key::P),
                key("unparent", "Clear parent", ALT, Key::P),
                plain("shade_smooth", "Shade smooth"),
                plain("shade_flat", "Shade flat"),
                plain("drop", "Drop to the ground"),
            ],
        ),
        (
            "Origin",
            &[
                plain("origin_middle", "Origin to the middle"),
                plain("origin_bottom", "Origin to the bottom"),
                plain("origin_cursor", "Origin to the 3D cursor"),
                plain("origin_world", "Origin to the world's middle"),
            ],
        ),
        (
            "Align",
            &[
                plain("align_x", "Align along X"),
                plain("align_y", "Align along Y"),
                plain("align_z", "Align along Z"),
                plain("align_low", "Align the undersides"),
                plain("align_high", "Align the tops"),
            ],
        ),
        (
            "Apply",
            &[
                key("apply", "Apply", CTRL, Key::A),
                plain("apply_at", "Apply position"),
                plain("apply_turn", "Apply rotation"),
                plain("apply_scale", "Apply scale"),
                plain("apply_turn_scale", "Apply rotation and scale"),
                plain("apply_all", "Apply all"),
                key("clear_at", "Clear position", ALT, Key::G),
                key("clear_turn", "Clear rotation", ALT, Key::R),
                key("clear_scale", "Clear scale", ALT, Key::S),
            ],
        ),
    ],
);

pub static EDIT: KeyList = KeyList::new(
    "modelling_edit",
    "Model, Edit mode",
    Runs::ByShell,
    &[
        // 1 and 3 pick vertices and faces here.
        ("View", &[plain("front", "Front"), plain("side", "Side")]),
        (
            "Select",
            &[
                key("points", "Vertices", NONE, Key::Num1),
                key("edges", "Edges", NONE, Key::Num2),
                key("faces", "Faces", NONE, Key::Num3),
                plain("loops", "Edge loops"),
                plain("rings", "Edge rings"),
                key("linked_here", "Linked under the mouse", NONE, Key::L).not_in_palette(),
                mouse("loop_here", "Edge loop", "Alt+click"),
                mouse("ring_here", "Edge ring", "Ctrl+Alt+click"),
                mouse("way_here", "Shortest way from the last one", "Ctrl+click"),
            ],
        ),
        (
            "Mesh",
            &[
                key("extrude", "Extrude", NONE, Key::E),
                plain("extrude_each", "Extrude one by one"),
                key("duplicate", "Duplicate", SHIFT, Key::D),
                key("split", "Split", NONE, Key::Y),
                key("separate", "Separate", NONE, Key::P),
                key("delete", "Delete", NONE, Key::X).also(&[KeyboardShortcut::new(NONE, Key::Delete)]),
                plain("delete_points", "Delete vertices"),
                plain("delete_edges", "Delete edges"),
                plain("delete_faces", "Delete faces"),
                plain("delete_only_faces", "Delete only the faces"),
                key("dissolve", "Dissolve", CTRL, Key::Delete).also(&[KeyboardShortcut::new(CTRL, Key::Backspace)]),
                key("merge", "Merge", NONE, Key::M),
                plain("merge_middle", "Merge at the middle"),
                plain("merge_pieces", "Merge each piece"),
                plain("merge_last", "Merge at the last one"),
                plain("merge_cursor", "Merge at the 3D cursor"),
                plain("merge_near", "Merge by distance"),
                key("knife", "Knife", NONE, Key::K),
                key("hide", "Hide", NONE, Key::H),
                key("hide_others", "Hide others", SHIFT, Key::H),
                key("reveal", "Show hidden", ALT, Key::H),
            ],
        ),
        (
            "Vertices",
            &[
                key("bevel_points", "Bevel vertices", CTRL_SHIFT, Key::B),
                key("connect", "Connect", NONE, Key::J),
                plain("smooth", "Smooth vertices"),
            ],
        ),
        (
            "Edges",
            &[
                key("bevel", "Bevel", CTRL, Key::B),
                key("loop_cut", "Loop cut", CTRL, Key::R),
                plain("slide", "Slide"),
                plain("subdivide", "Subdivide"),
                plain("bridge", "Bridge"),
                key("crease", "Crease", SHIFT, Key::E),
                plain("bevel_weight", "Bevel weight"),
                plain("sharp", "Mark sharp"),
                plain("not_sharp", "Clear sharp"),
                plain("seam", "Mark seam"),
                plain("not_seam", "Clear seam"),
            ],
        ),
        (
            "Faces",
            &[
                key("inset", "Inset", NONE, Key::I),
                key("fill", "Fill", NONE, Key::F),
                plain("poke", "Poke"),
                key("triangulate", "Triangulate", CTRL, Key::T),
                key("quads", "Triangles to quads", ALT, Key::J),
                key("unwrap", "Unwrap", NONE, Key::U),
                key("face_out", "Face outside", SHIFT, Key::N),
                plain("flip", "Flip"),
                plain("shade_smooth", "Shade smooth"),
                plain("shade_flat", "Shade flat"),
            ],
        ),
    ],
);
/// Over the UV map, in place of `EDIT`.
pub static UV: KeyList = KeyList::new(
    "modelling_uv",
    "Model, UV map",
    Runs::ByShell,
    &[
        (
            "Select",
            &[
                key("uv_points", "Vertices", NONE, Key::Num1),
                key("uv_edges", "Edges", NONE, Key::Num2),
                key("uv_faces", "Faces", NONE, Key::Num3),
                key("uv_islands", "Islands", NONE, Key::Num4),
                key("island_here", "Island under the mouse", NONE, Key::L).not_in_palette(),
                plain("overlapping", "Overlapping faces"),
                plain("outside", "Faces outside the sheet"),
            ],
        ),
        (
            "Lay out",
            &[
                key("unwrap", "Unwrap", NONE, Key::U),
                plain("auto", "Auto unwrap"),
                plain("project_view", "From the view"),
                plain("project_box", "From a box"),
                plain("project_cylinder", "From a cylinder"),
                plain("project_sphere", "From a sphere"),
                plain("uv_quads", "Quads in rows"),
                plain("relax", "Relax"),
                plain("pack", "Pack"),
                plain("same_scale", "Same scale"),
                plain("stack", "Stack"),
            ],
        ),
        (
            "Change",
            &[
                plain("straighten", "Straighten"),
                key("stitch", "Stitch", ALT, Key::V),
                key("weld", "Weld", NONE, Key::M),
                key("rip", "Rip", NONE, Key::V),
                key("pin", "Pin", NONE, Key::P),
                key("unpin", "Unpin", ALT, Key::P),
                plain("flip_x", "Flip left-right"),
                plain("flip_y", "Flip top-bottom"),
                plain("uv_left", "To the left"),
                plain("uv_middle_x", "To the middle, across"),
                plain("uv_right", "To the right"),
                plain("uv_up", "To the top"),
                plain("uv_middle_y", "To the middle, up and down"),
                plain("uv_down", "To the bottom"),
            ],
        ),
    ],
);
/// While something is held under the mouse the keys are its own: X is an axis then, and does not delete.
static HELD: KeyList = KeyList::new("modelling_held", "Model, while something moves", Runs::InTab, &[]);

pub static WHILE_HELD: &[&KeyList] = &[&HELD];
static IN_OBJECT: &[&KeyList] = &[&BOTH, &OBJECT];
static IN_EDIT: &[&KeyList] = &[&BOTH, &EDIT];
/// The Texture area, which answers alone: G, R and S would move what is painted.
pub static TEXTURE: KeyList = KeyList::new(
    "modelling_texture",
    "Model, Texture",
    Runs::ByShell,
    &[
        (
            "Paint",
            &[
                key("paint_brush", "Brush", NONE, Key::B),
                plain("paint_spray", "Airbrush"),
                key("paint_erase", "Eraser", NONE, Key::E),
                plain("paint_fill", "Fill"),
                plain("paint_smudge", "Smudge"),
                plain("paint_clone", "Clone stamp"),
                plain("paint_soften", "Soften"),
                plain("paint_line", "Line"),
                plain("paint_rect", "Rectangle"),
                plain("paint_ellipse", "Ellipse"),
                plain("paint_text", "Text"),
                plain("paint_decal", "Decal"),
                plain("paint_gradient", "Gradient"),
                key("paint_pick", "Pick colour", NONE, Key::I),
                key("brush_smaller", "Smaller brush", NONE, Key::OpenBracket).repeats(),
                key("brush_bigger", "Bigger brush", NONE, Key::CloseBracket).repeats(),
                key("swap_colours", "Swap the two colours", NONE, Key::X),
                plain("paint_mirror", "Paint both sides"),
                mouse("pick_now", "Pick the colour under the mouse, or what Clone stamp copies", "Alt+click"),
                key("decal_move", "Move the decal", NONE, Key::G),
                key("decal_size", "Size the decal", NONE, Key::S),
                key("decal_turn", "Turn the decal", NONE, Key::R),
                mouse("place_even", "Turn a decal in steps", "Hold Shift"),
                mouse("place_keep", "Keep a decal where a key took it", "Click or Enter"),
                mouse("place_give_up", "Put a decal back", "Right-click or Esc"),
                mouse("straight", "Straight line or gradient, square or circle", "Shift+drag"),
            ],
        ),
        (
            "Layers and sheets",
            &[
                plain("add_layer", "New layer"),
                plain("fill_layer", "Fill layer"),
                plain("rasterize_layer", "Rasterize layer"),
                plain("new_sheet", "New sheet"),
                plain("open_in_paint", "Open in Paint"),
            ],
        ),
        (
            "View",
            &[
                plain("texture_area", "Paint the materials, or go back"),
                key("frame", "Frame selected", SHIFT, Key::F),
                key("frame_all", "Frame all", NONE, Key::Home),
                key("isolate", "Isolate the selected objects, or show all", NONE, Key::Slash),
                key("front", "Front", NONE, Key::Num1),
                key("side", "Side", NONE, Key::Num3),
                key("top", "Top", NONE, Key::Num7),
                key("other_side", "The other side", NONE, Key::Num9),
                key("flat", "Perspective or orthographic", NONE, Key::Num5),
                key("look", "Shading", NONE, Key::Z),
                key("panels", "Show or hide the panels", NONE, Key::N),
                mouse("orbit", "Turn", "Middle or right drag"),
                mouse("pan", "Move the view", "Shift+middle drag"),
                mouse("zoom", "Zoom", "Scroll"),
            ],
        ),
    ],
);
pub static IN_TEXTURE: &[&KeyList] = &[&TEXTURE];
pub static IN_FLAT: &[&KeyList] = &[&BOTH, &UV];
/// All that the UV area can do, over the map or over the 3D view.
pub static IN_UV_AREA: &[&KeyList] = &[&BOTH, &EDIT, &UV];

/// The lists that answer in a mode.
pub fn lists(mode: Mode) -> &'static [&'static KeyList] {
    match mode {
        Mode::Object => IN_OBJECT,
        Mode::Edit => IN_EDIT,
    }
}
/// The list with an action's name in it.
pub fn list_of(mode: Mode, id: &str) -> Option<&'static KeyList> {
    let more: &[&KeyList] = if mode == Mode::Edit { &[&UV] } else { &[] };
    lists(mode).iter().chain(more).copied().find(|l| l.find(id).is_some())
}

/// What an action is called.
pub fn label(list: &KeyList, id: &str) -> &'static str {
    list.find(id).map_or("", |a| a.label)
}

/// The keys that a mode is mostly used with, for the bottom line.
pub fn hint(mode: Mode, is_flat: bool) -> String {
    let ids: &[&str] = match mode {
        Mode::Edit if is_flat => &["unwrap", "island_here", "pin", "stitch", "rip"],
        Mode::Object => &["move", "rotate", "scale", "mode"],
        Mode::Edit => &["points", "edges", "faces", "extrude", "mode"],
    };
    told(ids, |id| list_of(mode, id))
}
/// The same for the Texture area.
pub fn texture_hint() -> String {
    told(&["paint_brush", "paint_erase", "paint_pick", "brush_smaller", "brush_bigger", "swap_colours"], |_| Some(&TEXTURE))
}
/// The same while a decal can be changed.
pub fn decal_hint() -> String {
    told(&["decal_move", "decal_size", "decal_turn"], |_| Some(&TEXTURE))
}
fn told(ids: &[&str], list: impl Fn(&str) -> Option<&'static KeyList>) -> String {
    // One without a key says what the mouse does.
    let mouse = |list: &KeyList, id: &str| list.find(id).and_then(|a| a.mouse).unwrap_or_default().to_owned();
    let of = |id: &&str| {
        let list = list(id)?;
        Some((Some(list.label(id)).filter(|key| !key.is_empty()).unwrap_or_else(|| mouse(list, id)), label(list, id)))
    };
    let known = ids.iter().filter_map(of).filter(|(key, _)| !key.is_empty());
    known.map(|(key, label)| format!("{key} {label}")).collect::<Vec<_>>().join("   ")
}

/// A line of a menu.
pub enum Line {
    Do(&'static str),
    Gap,
    Sub(&'static str, &'static [Line]),
}
use Line::{Do, Gap, Sub};

pub const ADD: &[Line] = &[
    Do("plane"),
    Do("cube"),
    Do("circle"),
    Do("uv_sphere"),
    Do("icosphere"),
    Do("cylinder"),
    Do("cone"),
    Do("torus"),
    Do("grid"),
    Gap,
    Do("one_edge"),
    Do("one_vertex"),
];
pub const ADD_OBJECT: &[Line] = &[Sub("Mesh", ADD), Do("empty"), Sub("Reference picture", PICTURES), Do("folder"), Gap, Do("import")];
const PICTURES: &[Line] = &[Do("picture_front"), Do("picture_side"), Do("picture_top")];
pub const DELETE: &[Line] = &[Do("delete_points"), Do("delete_edges"), Do("delete_faces"), Do("delete_only_faces"), Gap, Do("dissolve")];
pub const MERGE: &[Line] = &[Do("merge_middle"), Do("merge_pieces"), Do("merge_last"), Do("merge_cursor"), Gap, Do("merge_near")];
pub const APPLY: &[Line] = &[
    Do("apply_at"),
    Do("apply_turn"),
    Do("apply_scale"),
    Do("apply_turn_scale"),
    Do("apply_all"),
    Gap,
    Do("clear_at"),
    Do("clear_turn"),
    Do("clear_scale"),
];
const VIEW_OBJECT: &[Line] = &[
    Do("frame"),
    Do("frame_all"),
    Do("isolate"),
    Gap,
    Do("front"),
    Do("side"),
    Do("top"),
    Do("other_side"),
    Do("flat"),
    Gap,
    Do("cursor_home"),
    Do("cursor_here"),
    Gap,
    Do("panels"),
];
const VIEW_EDIT: &[Line] = &[
    Do("frame"),
    Do("frame_all"),
    Do("isolate"),
    Gap,
    Do("front"),
    Do("side"),
    Do("top"),
    Do("other_side"),
    Do("flat"),
    Gap,
    Do("cursor_home"),
    Do("cursor_here"),
    Gap,
    Do("panels"),
];
pub const ORIGIN: &[Line] = &[Do("origin_middle"), Do("origin_bottom"), Do("origin_cursor"), Do("origin_world")];
pub const ALIGN: &[Line] = &[Do("align_x"), Do("align_y"), Do("align_z"), Gap, Do("align_low"), Do("align_high")];

pub const PROJECT: &[Line] = &[Do("project_view"), Gap, Do("project_box"), Do("project_cylinder"), Do("project_sphere")];
pub const UV_ALIGN: &[Line] = &[Do("uv_left"), Do("uv_middle_x"), Do("uv_right"), Gap, Do("uv_up"), Do("uv_middle_y"), Do("uv_down")];
pub const UV_MENU: &[Line] = &[
    Do("move"),
    Do("rotate"),
    Do("scale"),
    Gap,
    Do("unwrap"),
    Do("auto"),
    Sub("Project", PROJECT),
    Do("uv_quads"),
    Do("relax"),
    Gap,
    Do("pack"),
    Do("same_scale"),
    Do("stack"),
    Gap,
    Do("straighten"),
    Sub("Align", UV_ALIGN),
    Do("flip_x"),
    Do("flip_y"),
    Gap,
    Do("stitch"),
    Do("weld"),
    Do("rip"),
    Do("pin"),
    Do("unpin"),
];
/// The menus of the bar in the UV area.
pub const UV_MENUS: &[(&str, &[Line])] = &[
    ("View", VIEW_EDIT),
    (
        "Select",
        &[
            Do("all"),
            Do("nothing"),
            Do("invert"),
            Do("box"),
            Gap,
            Do("loops"),
            Do("rings"),
            Do("linked"),
            Do("more"),
            Do("less"),
            Gap,
            Do("overlapping"),
            Do("outside"),
        ],
    ),
    ("UV", UV_MENU),
    ("Seams", &[Do("seam"), Do("not_seam")]),
];
/// What the scene list offers for an object in the Texture area, where nothing is moved or shaped.
pub const TEXTURE_OBJECT: &[Line] =
    &[Do("duplicate"), Do("link_copy"), Do("own_mesh"), Gap, Do("rename"), Do("hide"), Do("hide_others"), Do("reveal"), Do("delete")];
pub const TEXTURE_MENUS: &[(&str, &[Line])] = &[
    (
        "View",
        &[
            Do("frame"),
            Do("frame_all"),
            Do("isolate"),
            Gap,
            Do("front"),
            Do("side"),
            Do("top"),
            Do("other_side"),
            Gap,
            Do("flat"),
            Do("panels"),
        ],
    ),
    (
        "Paint",
        &[
            Do("paint_brush"),
            Do("paint_spray"),
            Do("paint_erase"),
            Do("paint_fill"),
            Do("paint_smudge"),
            Do("paint_clone"),
            Do("paint_soften"),
            Gap,
            Do("paint_line"),
            Do("paint_rect"),
            Do("paint_ellipse"),
            Gap,
            Do("paint_text"),
            Do("paint_decal"),
            Do("paint_gradient"),
            Gap,
            Do("paint_pick"),
            Gap,
            Do("swap_colours"),
            Do("paint_mirror"),
        ],
    ),
    ("Layer", &[Do("add_layer"), Do("fill_layer"), Do("rasterize_layer"), Gap, Do("new_sheet"), Do("open_in_paint")]),
];
/// The menus of the bar.
pub fn menus(mode: Mode) -> &'static [(&'static str, &'static [Line])] {
    match mode {
        Mode::Object => &[
            ("View", VIEW_OBJECT),
            ("Select", &[Do("all"), Do("nothing"), Do("invert"), Do("box"), Do("brush"), Gap, Do("linked"), Do("more"), Do("less")]),
            ("Add", ADD_OBJECT),
            (
                "Object",
                &[
                    Do("move"),
                    Do("rotate"),
                    Do("scale"),
                    Gap,
                    Do("duplicate"),
                    Do("link_copy"),
                    Do("own_mesh"),
                    Do("join"),
                    Gap,
                    Do("parent"),
                    Do("unparent"),
                    Sub("Origin", ORIGIN),
                    Sub("Align", ALIGN),
                    Do("drop"),
                    Gap,
                    Do("shade_smooth"),
                    Do("shade_flat"),
                    Gap,
                    Do("rename"),
                    Do("hide"),
                    Do("hide_others"),
                    Do("reveal"),
                    Do("delete"),
                ],
            ),
            ("Apply", APPLY),
        ],
        Mode::Edit => &[
            ("View", VIEW_EDIT),
            (
                "Select",
                &[
                    Do("all"),
                    Do("nothing"),
                    Do("invert"),
                    Do("box"),
                    Do("brush"),
                    Gap,
                    Do("loops"),
                    Do("rings"),
                    Do("linked"),
                    Do("more"),
                    Do("less"),
                ],
            ),
            (
                "Mesh",
                &[
                    Do("move"),
                    Do("rotate"),
                    Do("scale"),
                    Gap,
                    Sub("Add", ADD),
                    Do("extrude"),
                    Do("extrude_each"),
                    Do("duplicate"),
                    Do("split"),
                    Do("separate"),
                    Do("knife"),
                    Gap,
                    Sub("Merge", MERGE),
                    Sub("Delete", DELETE),
                    Gap,
                    Do("hide"),
                    Do("hide_others"),
                    Do("reveal"),
                ],
            ),
            ("Vertex", &[Do("bevel_points"), Do("connect"), Do("fill"), Do("smooth"), Sub("Merge", MERGE)]),
            (
                "Edge",
                &[
                    Do("bevel"),
                    Do("loop_cut"),
                    Do("slide"),
                    Do("subdivide"),
                    Do("bridge"),
                    Gap,
                    Do("crease"),
                    Do("bevel_weight"),
                    Do("sharp"),
                    Do("not_sharp"),
                    Do("seam"),
                    Do("not_seam"),
                ],
            ),
            (
                "Face",
                &[
                    Do("inset"),
                    Do("fill"),
                    Do("poke"),
                    Do("triangulate"),
                    Do("quads"),
                    Gap,
                    Do("flip"),
                    Do("face_out"),
                    Gap,
                    Do("shade_smooth"),
                    Do("shade_flat"),
                ],
            ),
            ("UV", &[Do("unwrap"), Gap, Do("seam"), Do("not_seam")]),
        ],
    }
}

pub fn pick_of(id: &str) -> Option<Pick> {
    Some(match id {
        "all" => Pick::All,
        "nothing" => Pick::Nothing,
        "invert" => Pick::Invert,
        "linked" => Pick::Linked,
        "more" => Pick::More,
        "less" => Pick::Less,
        "loops" => Pick::Loops,
        "rings" => Pick::Rings,
        _ => return None,
    })
}

/// How far faces lean from each other where Auto unwrap cuts.
const AUTO_LEAN: f32 = 66.0 * std::f32::consts::PI / 180.0;
pub const BEVEL: Bevel = Bevel { width: 0.0, segments: 1, shape: 0.5, clamp: true };

/// The action that a name stands for, when it needs no mouse. `cursor` is where the 3D cursor is.
pub fn action_of(mode: Mode, id: &str, cursor: Vec3) -> Option<act::Action> {
    if let Some(shape) = shape_of(id) {
        return Some(act::Action::Object(ObjectTool::Add { shape, at: cursor }));
    }
    match mode {
        Mode::Object => object_tool(id, cursor).map(act::Action::Object),
        Mode::Edit => mesh_tool(id, cursor).map(act::Action::Mesh),
    }
}
fn shape_of(id: &str) -> Option<Shape> {
    // The rows of the Add menu carry the names of the shapes.
    let label = BOTH.find(id)?.label;
    Shape::ALL.into_iter().find(|s| s.label() == label)
}
fn object_tool(id: &str, cursor: Vec3) -> Option<ObjectTool> {
    let align = |axis, side| ObjectTool::Align { axis, side };
    let apply = |at, turn, scale| ObjectTool::Apply { at, turn, scale };
    let clear = |at, turn, scale| ObjectTool::Clear { at, turn, scale };
    Some(match id {
        "empty" => ObjectTool::AddEmpty { at: cursor },
        "folder" => ObjectTool::AddFolder,
        "own_mesh" => ObjectTool::Unlink,
        "delete" => ObjectTool::Delete,
        "join" => ObjectTool::Join,
        "parent" => ObjectTool::Parent,
        "unparent" => ObjectTool::Unparent,
        "shade_smooth" => ObjectTool::Shade { smooth: true },
        "shade_flat" => ObjectTool::Shade { smooth: false },
        "drop" => ObjectTool::Drop,
        "origin_middle" => ObjectTool::Origin(OriginTo::Middle),
        "origin_bottom" => ObjectTool::Origin(OriginTo::Bottom),
        "origin_cursor" => ObjectTool::Origin(OriginTo::Cursor(cursor)),
        "origin_world" => ObjectTool::Origin(OriginTo::World),
        "align_x" => align(0, Side::Middle),
        "align_y" => align(1, Side::Middle),
        "align_z" => align(2, Side::Middle),
        "align_low" => align(1, Side::Low),
        "align_high" => align(1, Side::High),
        "apply_at" => apply(true, false, false),
        "apply_turn" => apply(false, true, false),
        "apply_scale" => apply(false, false, true),
        "apply_turn_scale" => apply(false, true, true),
        "apply_all" => apply(true, true, true),
        "clear_at" => clear(true, false, false),
        "clear_turn" => clear(false, true, false),
        "clear_scale" => clear(false, false, true),
        _ => return None,
    })
}
/// A tool of the UV area, with the settings it starts with.
pub fn uv_tool(id: &str, how: Pack, same_size: bool) -> Option<UvTool> {
    let align = |axis, to| UvTool::Align { axis, to };
    Some(match id {
        "unwrap" => UvTool::Unwrap { even: false, how },
        "auto" => UvTool::Auto { lean: AUTO_LEAN, even: false, how },
        "project_box" => UvTool::Project(Around::Box),
        "project_cylinder" => UvTool::Project(Around::Cylinder),
        "project_sphere" => UvTool::Project(Around::Sphere),
        "uv_quads" => UvTool::Quads,
        "relax" => UvTool::Relax { times: 10 },
        "pack" => UvTool::Pack { how, same_size },
        "same_scale" => UvTool::SameScale,
        "stack" => UvTool::Stack,
        "straighten" => UvTool::Straighten,
        "stitch" => UvTool::Stitch,
        "weld" => UvTool::Weld,
        "pin" => UvTool::Pin { on: true },
        "unpin" => UvTool::Pin { on: false },
        "flip_x" => UvTool::Flip { axis: 0 },
        "flip_y" => UvTool::Flip { axis: 1 },
        "uv_left" => align(0, LineUp::Low),
        "uv_middle_x" => align(0, LineUp::Middle),
        "uv_right" => align(0, LineUp::High),
        "uv_down" => align(1, LineUp::Low),
        "uv_middle_y" => align(1, LineUp::Middle),
        "uv_up" => align(1, LineUp::High),
        _ => return None,
    })
}
fn mesh_tool(id: &str, cursor: Vec3) -> Option<MeshTool> {
    Some(match id {
        "split" => MeshTool::Split,
        "separate" => MeshTool::Separate,
        "delete_points" => MeshTool::Delete(Delete::Points),
        "delete_edges" => MeshTool::Delete(Delete::Edges),
        "delete_faces" => MeshTool::Delete(Delete::Faces),
        "delete_only_faces" => MeshTool::Delete(Delete::OnlyFaces),
        "dissolve" => MeshTool::Dissolve,
        "merge_middle" => MeshTool::Merge(MergeTo::Middle),
        "merge_pieces" => MeshTool::Merge(MergeTo::Pieces),
        "merge_last" => MeshTool::Merge(MergeTo::Active),
        "merge_cursor" => MeshTool::Merge(MergeTo::Cursor(cursor)),
        "merge_near" => MeshTool::MergeNear { distance: 0.001 },
        "hide" => MeshTool::Hide { others: false },
        "hide_others" => MeshTool::Hide { others: true },
        "reveal" => MeshTool::Reveal,
        "connect" => MeshTool::Connect,
        "smooth" => MeshTool::Smooth { share: 0.5, times: 1 },
        "subdivide" => MeshTool::Subdivide { cuts: 1 },
        "bridge" => MeshTool::Bridge { cuts: 0 },
        "crease" => MeshTool::Hold { what: Hold::Crease, value: 1.0 },
        "bevel_weight" => MeshTool::Hold { what: Hold::BevelWeight, value: 1.0 },
        "sharp" => MeshTool::Mark { what: Mark::Sharp, on: true },
        "not_sharp" => MeshTool::Mark { what: Mark::Sharp, on: false },
        "seam" => MeshTool::Mark { what: Mark::Seam, on: true },
        "not_seam" => MeshTool::Mark { what: Mark::Seam, on: false },
        "fill" => MeshTool::Fill,
        "poke" => MeshTool::Poke,
        "triangulate" => MeshTool::Triangulate,
        "quads" => MeshTool::Quads { flat: 40f32.to_radians() },
        "face_out" => MeshTool::FaceOut,
        "flip" => MeshTool::Flip,
        "shade_smooth" => MeshTool::Shade { smooth: true },
        "shade_flat" => MeshTool::Shade { smooth: false },
        _ => return None,
    })
}
/// The tools whose size the mouse sets, as they start.
pub fn pulled(id: &str) -> Option<MeshTool> {
    Some(match id {
        "inset" => MeshTool::Inset { width: 0.0, depth: 0.0, each: false },
        "bevel" => MeshTool::Bevel { what: What::Edges, how: BEVEL },
        "bevel_points" => MeshTool::Bevel { what: What::Points, how: BEVEL },
        "slide" => MeshTool::Slide { share: 0.0 },
        _ => return None,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/keys/tests.rs"]
mod tests;
