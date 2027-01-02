//! Everything that Paint can do with a key, from a menu or the search.
use egui::{Key, Modifiers};
use kiln_commands::{Action, ActionList};
use kiln_look::Icon;

const NONE: Modifiers = Modifiers::NONE;

/// How the ids of the opacities begin: the rest is the opacity in percent.
pub(crate) const OPACITY: &str = "opacity_";

pub(crate) const BRUSH: &str = "tool_brush";
pub(crate) const ERASER: &str = "tool_eraser";
pub(crate) const PICKER: &str = "tool_picker";
pub(crate) const SMALLER: &str = "brush_smaller";
pub(crate) const BIGGER: &str = "brush_bigger";
pub(crate) const RESIZE: &str = "brush_resize";
pub(crate) const SWAP: &str = "swap_colours";

pub(crate) static ACTIONS: ActionList = ActionList {
    id: "paint",
    title: "Paint",
    groups: &[
        (
            "Tools",
            &[
                Action::new(BRUSH, "Brush").icon(Icon::Brush).key(NONE, Key::B).tip("Paints. Shift-click draws a straight line"),
                Action::new(ERASER, "Eraser").icon(Icon::Eraser).key(NONE, Key::E).tip("Takes paint away, with a brush of its own"),
                Action::new(PICKER, "Picker")
                    .icon(Icon::Eyedropper)
                    .key(NONE, Key::I)
                    .tip("Takes a colour from the picture, the right button the second colour. Hold its key to use it for a moment"),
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
            "Mouse and pen",
            &[
                Action::gesture("second", "Paint with the second colour", "Right-drag"),
                Action::gesture("straight", "Straight line from the last stroke", "Shift-click"),
                Action::gesture("pick", "Take a colour with any tool", "Alt-click"),
                Action::gesture("size", "Size and opacity of the brush", "Alt and right-drag"),
                Action::gesture("source", "Where a copying brush copies from", "Ctrl-click"),
                Action::gesture("back", "Undo and redo", "Back and forward buttons"),
            ],
        ),
    ],
};
