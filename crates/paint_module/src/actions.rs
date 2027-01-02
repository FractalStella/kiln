//! Everything that Paint can do with a key, from a menu or the search.
use egui::{Key, Modifiers};
use kiln_commands::{Action, ActionList};
use kiln_look::Icon;

const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const CTRL_ALT: Modifiers = Modifiers::COMMAND.plus(Modifiers::ALT);

/// How the ids of the opacities begin: the rest is the opacity in percent.
pub(crate) const OPACITY: &str = "opacity_";

pub(crate) const BRUSH: &str = "tool_brush";
pub(crate) const ERASER: &str = "tool_eraser";
pub(crate) const PICKER: &str = "tool_picker";
pub(crate) const MOVE: &str = "tool_move";
pub(crate) const SMALLER: &str = "brush_smaller";
pub(crate) const BIGGER: &str = "brush_bigger";
pub(crate) const RESIZE: &str = "brush_resize";
pub(crate) const SWAP: &str = "swap_colours";
pub(crate) const NEW_LAYER: &str = "new_layer";
pub(crate) const DUPLICATE_LAYER: &str = "duplicate_layer";
pub(crate) const MERGE_LAYERS: &str = "merge_down";
pub(crate) const GROUP_LAYERS: &str = "group_layers";
pub(crate) const UNGROUP_LAYERS: &str = "ungroup_layers";
pub(crate) const CLIP_LAYER: &str = "clip_layer";
pub(crate) const RENAME_LAYER: &str = "rename_layer";
/// Those of the layers, which need a canvas.
pub(crate) const OF_LAYERS: [&str; 7] = [NEW_LAYER, DUPLICATE_LAYER, MERGE_LAYERS, GROUP_LAYERS, UNGROUP_LAYERS, CLIP_LAYER, RENAME_LAYER];

pub(crate) static ACTIONS: ActionList = ActionList {
    id: "paint",
    title: "Paint",
    groups: &[
        (
            "Tools",
            &[
                Action::new(BRUSH, "Brush").icon(Icon::Brush).key(NONE, Key::B).tip("Paints. Shift-click draws a straight line"),
                Action::new(ERASER, "Eraser").icon(Icon::Eraser).key(NONE, Key::E).tip("Takes paint away, with a brush of its own"),
                Action::new(MOVE, "Move")
                    .icon(Icon::Move)
                    .key(NONE, Key::V)
                    .tip("Moves, scales and turns a layer that comes from another canvas"),
                Action::new(PICKER, "Picker")
                    .icon(Icon::Eyedropper)
                    .key(NONE, Key::I)
                    .tip("Takes a colour from the picture. Right-click sets the second colour. Hold its key to pick for a moment"),
            ],
        ),
        (
            "Brush",
            &[
                Action::new(SMALLER, "Smaller brush").key(NONE, Key::OpenBracket).repeats(),
                Action::new(BIGGER, "Larger brush").key(NONE, Key::CloseBracket).repeats(),
                Action::new(RESIZE, "Resize the brush").held(Key::Q).tip("Hold it and move the pointer. Esc puts the size back"),
                Action::new(SWAP, "Swap the two colours").icon(Icon::Swap).key(NONE, Key::X),
                Action::new("opacity_10", "Brush opacity 10 %").key(NONE, Key::Num1).not_in_search(),
                Action::new("opacity_20", "Brush opacity 20 %").key(NONE, Key::Num2).not_in_search(),
                Action::new("opacity_30", "Brush opacity 30 %").key(NONE, Key::Num3).not_in_search(),
                Action::new("opacity_40", "Brush opacity 40 %").key(NONE, Key::Num4).not_in_search(),
                Action::new("opacity_50", "Brush opacity 50 %").key(NONE, Key::Num5).not_in_search(),
                Action::new("opacity_60", "Brush opacity 60 %").key(NONE, Key::Num6).not_in_search(),
                Action::new("opacity_70", "Brush opacity 70 %").key(NONE, Key::Num7).not_in_search(),
                Action::new("opacity_80", "Brush opacity 80 %").key(NONE, Key::Num8).not_in_search(),
                Action::new("opacity_90", "Brush opacity 90 %").key(NONE, Key::Num9).not_in_search(),
                Action::new("opacity_100", "Brush opacity 100 %").key(NONE, Key::Num0).not_in_search(),
            ],
        ),
        (
            "Layers",
            &[
                Action::new(NEW_LAYER, "New layer").icon(Icon::Plus).key(CTRL_SHIFT, Key::N),
                Action::new(DUPLICATE_LAYER, "Duplicate layers").icon(Icon::Duplicate).key(CTRL, Key::J),
                Action::new(MERGE_LAYERS, "Merge down")
                    .icon(Icon::Merge)
                    .tip("The layer goes into the one below it. Several that are picked become one")
                    .key(CTRL, Key::E),
                Action::new(GROUP_LAYERS, "Group layers")
                    .icon(Icon::Folder)
                    .tip("Puts those that are picked in a folder")
                    .key(CTRL, Key::G),
                Action::new(UNGROUP_LAYERS, "Ungroup folder").icon(Icon::Ungroup).tip("What is in it stays").key(CTRL_SHIFT, Key::G),
                Action::new(CLIP_LAYER, "Clip to the layer below, or unclip")
                    .icon(Icon::Clip)
                    .tip("It shows only where that one has paint")
                    .key(CTRL_ALT, Key::G),
                Action::new(RENAME_LAYER, "Rename layers").icon(Icon::Rename).key(NONE, Key::F2),
                Action::gesture("delete_layers", "Delete layers", "Delete, over the Layers panel"),
                Action::gesture("pick_layers", "Pick several layers", "Ctrl-click or Shift-click"),
                Action::gesture("show_alone", "Show a layer alone", "Alt-click its eye"),
            ],
        ),
        (
            "Mouse and pen",
            &[
                Action::gesture("second", "Paint with the second colour", "Right-drag"),
                Action::gesture("straight", "Straight line from the last stroke", "Shift-click"),
                Action::gesture("pick", "Take a colour with any tool", "Alt-click"),
                Action::gesture("size", "Size and opacity of the brush", "Alt and right-drag"),
                Action::gesture("source", "Where a copying brush copies from", "Ctrl-click"),
                Action::gesture("box", "Scale from the middle, or both ways alike", "Alt or Shift while a handle is dragged"),
                Action::gesture("back", "Undo and redo", "Back and forward buttons"),
            ],
        ),
    ],
};
