//! Everything that Paint can do with a key, from a menu or the search.
use egui::{Key, Modifiers};
use kiln_commands::{Action, ActionList};
use kiln_layers::rulers::Kind;
use kiln_look::Icon;

const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;
const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const CTRL_ALT: Modifiers = Modifiers::COMMAND.plus(Modifiers::ALT);

/// How the ids of the opacities begin: the rest is the opacity in percent.
pub(crate) const OPACITY: &str = "opacity_";

pub(crate) const BRUSH: &str = "tool_brush";
pub(crate) const ERASER: &str = "tool_eraser";
pub(crate) const PENCIL: &str = "tool_pencil";
pub(crate) const LINE: &str = "tool_line";
pub(crate) const SHAPE: &str = "tool_shape";
pub(crate) const OUTLINE: &str = "shape_outline";
pub(crate) const PICKER: &str = "tool_picker";
pub(crate) const MOVE: &str = "tool_move";
pub(crate) const FILL: &str = "tool_fill";
pub(crate) const GRADIENT: &str = "tool_gradient";
pub(crate) const FLATS: &str = "tool_flats";
pub(crate) const SELECT: &str = "tool_select";
pub(crate) const LASSO: &str = "tool_lasso";
pub(crate) const WAND: &str = "tool_wand";
pub(crate) const COLOUR_RANGE: &str = "tool_colour_range";
pub(crate) const CROP: &str = "tool_crop";
pub(crate) const SMALLER: &str = "brush_smaller";
pub(crate) const BIGGER: &str = "brush_bigger";
pub(crate) const RESIZE: &str = "brush_resize";
pub(crate) const SWAP: &str = "swap_colours";
pub(crate) const DELETE: &str = "delete";
pub(crate) const SELECT_ALL: &str = "select_all";
pub(crate) const DESELECT: &str = "deselect";
pub(crate) const INVERT: &str = "invert_selection";
pub(crate) const SELECT_PIXELS: &str = "select_pixels";
pub(crate) const GROW: &str = "grow_selection";
pub(crate) const SHRINK: &str = "shrink_selection";
pub(crate) const SOFTEN: &str = "soften_selection";
pub(crate) const BORDER: &str = "border_selection";
pub(crate) const FILL_SELECTION: &str = "fill_selection";
pub(crate) const ERASE_SELECTION: &str = "erase_selection";
pub(crate) const STROKE_SELECTION: &str = "stroke_selection";
pub(crate) const TRANSFORM: &str = "transform";
pub(crate) const COPY: &str = "copy";
pub(crate) const CUT: &str = "cut";
pub(crate) const PASTE: &str = "paste";
pub(crate) const COPY_CANVAS: &str = "copy_canvas";
pub(crate) const CROP_TO_SELECTION: &str = "crop_to_selection";
pub(crate) const RESIZE_CANVAS: &str = "resize_canvas";
pub(crate) const TRIM: &str = "trim_canvas";
pub(crate) const MIRROR_CANVAS: &str = "mirror_canvas";
pub(crate) const MIRROR_CANVAS_DOWN: &str = "mirror_canvas_down";
pub(crate) const TURN_CANVAS: &str = "turn_canvas";
pub(crate) const TURN_CANVAS_BACK: &str = "turn_canvas_back";
pub(crate) const RESTORE_CANVAS: &str = "restore_canvas";
pub(crate) const MIX_LIGHT: &str = "mix_light";
/// Those that are about what is selected, and need something to be.
pub(crate) const OF_SELECTION: [&str; 10] =
    [DESELECT, INVERT, GROW, SHRINK, SOFTEN, BORDER, FILL_SELECTION, ERASE_SELECTION, STROKE_SELECTION, CROP_TO_SELECTION];
/// Those that change a whole canvas.
pub(crate) const OF_CANVAS: [&str; 6] = [RESIZE_CANVAS, TRIM, MIRROR_CANVAS, MIRROR_CANVAS_DOWN, TURN_CANVAS, TURN_CANVAS_BACK];
/// How the ids begin of what changes the pixels of a layer. The rest is the key of the kind of node that does the same.
const FILTER: &str = "filter_";
pub(crate) const FIFTEEN_BITS: &str = "fifteen_bits";
pub(crate) const SNAP_TO_PALETTE: &str = "snap_to_palette";

/// The kind of node that does the same as an action. None when it is no filter.
pub(crate) fn filter_kind(action: &str) -> Option<&str> {
    action.strip_prefix(FILTER)
}

pub(crate) const RULERS: &str = "rulers";
pub(crate) const GUIDES: &str = "guides";
pub(crate) const CLEAR_GUIDES: &str = "clear_guides";
pub(crate) const LAYOUT_GRID: &str = "layout_grid";
pub(crate) const SNAP: &str = "snap";
pub(crate) const PAGE_LINES: &str = "page_lines";
pub(crate) const PIXEL_GRID: &str = "pixel_grid";
pub(crate) const HARD_PIXELS: &str = "hard_pixels";
pub(crate) const REPEATED: &str = "repeated";
pub(crate) const GO_ROUND: &str = "go_round";
pub(crate) const SYMMETRY: &str = "symmetry";
pub(crate) const CLEAR_RULERS: &str = "clear_rulers";
/// The actions that add a drawing ruler: what it is, and to how many points the lines of a perspective run.
pub(crate) const ADD_RULERS: [(&str, Kind, usize); 6] = [
    ("ruler_line", Kind::Line, 2),
    ("ruler_curve", Kind::Curve, 3),
    ("ruler_ellipse", Kind::Ellipse, 3),
    ("ruler_perspective_1", Kind::Perspective, 1),
    ("ruler_perspective_2", Kind::Perspective, 2),
    ("ruler_perspective_3", Kind::Perspective, 3),
];
pub(crate) const FOLLOW_RULERS: &str = "follow_rulers";
pub(crate) const NEW_LAYER: &str = "new_layer";
pub(crate) const DUPLICATE_LAYER: &str = "duplicate_layer";
pub(crate) const MERGE_LAYERS: &str = "merge_down";
pub(crate) const GROUP_LAYERS: &str = "group_layers";
pub(crate) const UNGROUP_LAYERS: &str = "ungroup_layers";
pub(crate) const CLIP_LAYER: &str = "clip_layer";
pub(crate) const RENAME_LAYER: &str = "rename_layer";
/// Those of the layers, which need a canvas.
pub(crate) const OF_LAYERS: [&str; 7] = [NEW_LAYER, DUPLICATE_LAYER, MERGE_LAYERS, GROUP_LAYERS, UNGROUP_LAYERS, CLIP_LAYER, RENAME_LAYER];

const RULER_TIP: &str = "It goes on a layer of rulers. Its handles show while that is the current layer";

pub(crate) static ACTIONS: ActionList = ActionList {
    id: "paint",
    title: "Paint",
    groups: &[
        (
            "Tools",
            &[
                Action::new(BRUSH, "Brush").icon(Icon::Brush).key(NONE, Key::B).tip("Paints. Shift-click draws a straight line"),
                Action::new(ERASER, "Eraser")
                    .icon(Icon::Eraser)
                    .key(NONE, Key::E)
                    .tip("Takes paint away, with a brush of its own or pixel by pixel"),
                Action::new(PENCIL, "Pencil").icon(Icon::Pencil).key(SHIFT, Key::B).tip("Draws whole pixels without soft edges"),
                Action::new(LINE, "Line").icon(Icon::Line).tip("Draws a line or an arrow. Shift keeps it level, upright or diagonal"),
                Action::new(SHAPE, "Shape")
                    .icon(Icon::Rect)
                    .key(NONE, Key::U)
                    .tip("Draws a rectangle or an ellipse. Shift makes all sides equal"),
                Action::new(OUTLINE, "Rectangle or ellipse")
                    .icon(Icon::Ellipse)
                    .key(SHIFT, Key::U)
                    .tip("Takes the Shape tool, or changes what it draws"),
                Action::new(MOVE, "Move")
                    .icon(Icon::Move)
                    .key(NONE, Key::V)
                    .tip("Moves what is selected, or the layer. Ctrl carries a copy"),
                Action::new(FILL, "Fill").icon(Icon::Bucket).key(NONE, Key::G).tip("Fills an area of one colour"),
                Action::new(GRADIENT, "Gradient").icon(Icon::Gradient).key(SHIFT, Key::G).tip("Drag from where it starts to where it ends"),
                Action::new(FLATS, "Scribble flats")
                    .icon(Icon::Scribble)
                    .tip("Scribble colours roughly over your lines: each shape fills with its colour, on a layer of its own"),
                Action::new(SELECT, "Select").icon(Icon::SelectBox).key(NONE, Key::M).tip("Selects a rectangle or an ellipse"),
                Action::new(LASSO, "Lasso").icon(Icon::Lasso).key(NONE, Key::L).tip("Draw round what you want to select, or fill the loop"),
                Action::new(WAND, "Wand").icon(Icon::Wand).key(NONE, Key::W).tip("Selects an area of one colour"),
                Action::new(COLOUR_RANGE, "Select by colour").icon(Icon::Scatter).key(SHIFT, Key::W).tip("Selects a colour wherever it is"),
                Action::new(CROP, "Crop").icon(Icon::Crop).key(SHIFT, Key::C).tip("Cuts the canvas to a frame"),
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
            "Edit",
            &[
                Action::new(COPY, "Copy").icon(Icon::Copy).tip("What is selected, or the whole layer"),
                Action::new(CUT, "Cut").icon(Icon::Cut).tip("What is selected"),
                Action::new(PASTE, "Paste").icon(Icon::Paste).tip("On a new layer, in a box to move and scale it"),
                Action::new(COPY_CANVAS, "Copy the canvas")
                    .icon(Icon::Image)
                    .key(CTRL_SHIFT, Key::C)
                    .tip("The picture as it shows, to paste in another program"),
                Action::new(TRANSFORM, "Transform")
                    .icon(Icon::Scale)
                    .key(CTRL, Key::T)
                    .tip("Moves, scales, turns and bends what is selected, or the layer"),
                Action::new(FILL_SELECTION, "Fill the selection").icon(Icon::Bucket).key(ALT, Key::Backspace).tip("With the first colour"),
                Action::new(STROKE_SELECTION, "Paint the border of the selection").icon(Icon::Brush).tip("With the first colour"),
                Action::new(ERASE_SELECTION, "Erase the selection").icon(Icon::Clear).tip("Leaves nothing there"),
            ],
        ),
        (
            "Selection",
            &[
                Action::new(SELECT_ALL, "Select all").icon(Icon::SelectAll).key(CTRL, Key::A),
                Action::new(DESELECT, "Deselect").icon(Icon::Deselect).key(CTRL, Key::D),
                Action::new(INVERT, "Invert the selection").icon(Icon::Invert).tip("Selects everything that is not selected now"),
                Action::new(SELECT_PIXELS, "Select what is on the layer").icon(Icon::Pixels).tip("As much of each pixel as can be seen"),
                Action::new(GROW, "Grow the selection")
                    .icon(Icon::Grow)
                    .tip("By the pixels that are set under More, in the bar below a selection"),
                Action::new(SHRINK, "Shrink the selection")
                    .icon(Icon::Shrink)
                    .tip("By the pixels that are set under More, in the bar below a selection"),
                Action::new(SOFTEN, "Soften the selection")
                    .icon(Icon::Liquid)
                    .tip("Gives it a soft edge, as wide as is set under More, in the bar below a selection"),
                Action::new(BORDER, "Select the border").icon(Icon::Frame).tip("Only what is along the edge, inside the selection"),
            ],
        ),
        (
            "Canvas",
            &[
                Action::new(RESIZE_CANVAS, "Resize the canvas").icon(Icon::SizeIn).tip("Scales the picture, or gives it more or less room"),
                Action::new(CROP_TO_SELECTION, "Crop to the selection").icon(Icon::Crop),
                Action::new(TRIM, "Trim the canvas").icon(Icon::FitShape).tip("Cuts the see-through edges off"),
                Action::new(MIRROR_CANVAS, "Mirror the canvas left to right").icon(Icon::Mirror),
                Action::new(MIRROR_CANVAS_DOWN, "Mirror the canvas top to bottom").icon(Icon::MirrorDown),
                Action::new(TURN_CANVAS, "Turn the canvas to the right").icon(Icon::Rotate),
                Action::new(TURN_CANVAS_BACK, "Turn the canvas to the left").icon(Icon::RotateLeft),
                Action::new(MIX_LIGHT, "Mix colours as light")
                    .icon(Icon::Blend)
                    .tip("As light mixes, without dark seams between soft colours. Off, they mix as most other programs do"),
                Action::new(RESTORE_CANVAS, "Restore a deleted canvas")
                    .icon(Icon::History)
                    .key(CTRL_SHIFT, Key::T)
                    .tip("Also one that undo has forgotten"),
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
                Action::gesture("mask_alone", "Show the mask of a layer alone", "Alt-click its mask"),
                Action::gesture("mask_off", "Turn a mask off or on", "Shift-click it"),
                Action::gesture("mask_select", "Select what a mask shows", "Ctrl-click it"),
                Action::gesture("mask_hides", "Add a mask that hides all", "Alt-click its button"),
                Action::gesture("palette_change", "Change a colour of the palette", "Alt-click or double-click it"),
                Action::gesture("palette_remove", "Take a colour out of the palette", "Shift-click it"),
                Action::gesture("palette_give", "Give a colour of the canvas the one that you paint with", "Ctrl-click it"),
                Action::gesture("palette_move", "Move a colour in the palette", "Drag it"),
            ],
        ),
        (
            "Filters",
            &[
                Action::new("filter_levels", "Levels").icon(Icon::Chart).key(CTRL, Key::L),
                Action::new("filter_curves", "Curves").icon(Icon::Curve).key(CTRL, Key::M),
                Action::new("filter_hue", "Hue, saturation, brightness").icon(Icon::Sparkle).key(CTRL, Key::U),
                Action::new("filter_hue_mix", "Colour mixer").icon(Icon::PaintDots),
                Action::new("filter_balance", "Colour balance").icon(Icon::Blend).key(CTRL, Key::B),
                Action::new("filter_split_tone", "Split toning").icon(Icon::Swap),
                Action::new("filter_gradient_map", "Gradient map").icon(Icon::EffectLayer),
                Action::new("filter_threshold", "Threshold").icon(Icon::Mask),
                Action::new("filter_blur", "Gaussian blur").icon(Icon::Fog),
                Action::new("filter_lens_blur", "Lens blur").icon(Icon::Scatter),
                Action::new("filter_motion_blur", "Motion blur").icon(Icon::Move),
                Action::new("filter_radial_blur", "Radial blur").icon(Icon::Rotate),
                Action::new("filter_oil_paint", "Oil paint").icon(Icon::Brush),
                Action::new("filter_sharpen", "Sharpen").icon(Icon::PenNib),
                Action::new("filter_high_pass", "High pass").icon(Icon::Curve),
                Action::new("filter_noise", "Add noise").icon(Icon::Sparkle),
                Action::new("filter_despeckle", "Despeckle").icon(Icon::Eraser),
                Action::new("filter_pixelate", "Pixelate").icon(Icon::Pixels),
                Action::new("filter_emboss", "Emboss").icon(Icon::Layers),
                Action::new("filter_find_edges", "Find edges").icon(Icon::Edge),
                Action::new("filter_glow", "Glow").icon(Icon::Sparkle),
                Action::new("filter_light_rays", "Light rays").icon(Icon::Tilt),
                Action::new("filter_stars", "Star sparkles").icon(Icon::Star),
                Action::new("filter_vignette", "Vignette").icon(Icon::Radial),
                Action::new("filter_colour_fringe", "Chromatic aberration").icon(Icon::Separate),
                Action::new("filter_lens_bend", "Lens distortion").icon(Icon::Fit),
                Action::new("filter_halftone", "Halftone and screentone").icon(Icon::Scatter),
                Action::new("filter_few_colours", "Reduce colours").icon(Icon::PaintDots),
                Action::new("filter_dither", "Dither").icon(Icon::Pixels),
                Action::new("filter_posterize", "Posterise").icon(Icon::Layers),
                Action::new("filter_invert", "Invert colours").icon(Icon::Invert),
                Action::new(FIFTEEN_BITS, "15-bit colour")
                    .icon(Icon::Chip)
                    .tip("Cuts colours to 5 bits for each channel, like a PlayStation"),
                Action::new(SNAP_TO_PALETTE, "Snap to palette")
                    .icon(Icon::Snap)
                    .tip("Moves every colour to the nearest one of the palette"),
                Action::new("filter_offset", "Offset").icon(Icon::OwnPivot),
                Action::new("filter_seamless", "Make seamless").icon(Icon::Patterns),
            ],
        ),
        (
            "View",
            &[
                Action::new(RULERS, "Rulers").icon(Icon::Rulers).key(CTRL, Key::R).tip("In full screen. Drag from one to pull out a guide"),
                Action::new(GUIDES, "Guides")
                    .icon(Icon::Guides)
                    .key(CTRL, Key::Semicolon)
                    .tip("With the Move tool, drag a guide to move it, or off the canvas to take it away"),
                Action::new(CLEAR_GUIDES, "Clear guides").icon(Icon::Clear).tip("Takes every guide off this canvas"),
                Action::new(LAYOUT_GRID, "Layout grid").icon(Icon::Grid).key(CTRL, Key::Quote).tip("Lines every so many pixels"),
                Action::new(SNAP, "Snap")
                    .icon(Icon::Snap)
                    .key(CTRL_SHIFT, Key::Semicolon)
                    .tip("Lines and shapes snap to guides, the layout grid, page lines and the edges of the canvas"),
                Action::new(PAGE_LINES, "Page lines")
                    .icon(Icon::Crop)
                    .tip("For printing: the bleed is dark, then the cut, and the safe area dashed"),
                Action::new(PIXEL_GRID, "Pixel grid").icon(Icon::Pixels).tip("A line round every pixel, from 300 % on"),
                Action::new(HARD_PIXELS, "Hard pixels")
                    .icon(Icon::Table)
                    .tip("Shows every pixel of this drawing as a square at any zoom, for pixel art"),
                Action::new(REPEATED, "Repeat the canvas")
                    .icon(Icon::Patterns)
                    .tip("Shows it again on every side in full screen, to look for seams"),
                Action::new(GO_ROUND, "Strokes go round the edges")
                    .icon(Icon::Wrap)
                    .tip("What leaves at one side comes in at the other, for patterns"),
                Action::new(FOLLOW_RULERS, "Strokes follow drawing rulers")
                    .icon(Icon::Measure)
                    .key(CTRL, Key::Num2)
                    .tip("A stroke that begins near one runs along it"),
                Action::new("ruler_line", "Add a line ruler").icon(Icon::Line).tip(RULER_TIP),
                Action::new("ruler_curve", "Add a curve ruler").icon(Icon::Curve).tip(RULER_TIP),
                Action::new("ruler_ellipse", "Add an ellipse ruler").icon(Icon::Ellipse).tip(RULER_TIP),
                Action::new("ruler_perspective_1", "Add a perspective with 1 point").icon(Icon::Cube).tip(RULER_TIP),
                Action::new("ruler_perspective_2", "Add a perspective with 2 points").icon(Icon::Cube).tip(RULER_TIP),
                Action::new("ruler_perspective_3", "Add a perspective with 3 points").icon(Icon::Cube).tip(RULER_TIP),
                Action::new(CLEAR_RULERS, "Clear drawing rulers").icon(Icon::Clear).tip("Those of the current layer"),
                Action::new(SYMMETRY, "Symmetry")
                    .icon(Icon::Mirror)
                    .tip("The next drag draws the line that strokes are mirrored at. Again, and it is off"),
                Action::new(DELETE, "Erase the selection, or delete the drawing ruler")
                    .icon(Icon::Delete)
                    .key(NONE, Key::Delete)
                    .key(NONE, Key::Backspace)
                    .tip("The ruler whose handle was clicked, or else what is selected"),
            ],
        ),
        (
            "Mouse and pen",
            &[
                Action::gesture("second", "Paint with the second colour", "Right-drag"),
                Action::gesture("straight", "Straight line from the last stroke", "Shift-click"),
                Action::gesture("even", "Equal sides, or a line in steps", "Shift while a shape is dragged"),
                Action::gesture("pick", "Take a colour with any tool", "Alt-click"),
                Action::gesture("size", "Size and opacity of the brush", "Alt and right-drag"),
                Action::gesture("source", "Where a copying brush copies from", "Ctrl-click"),
                Action::gesture("join", "Add to the selection, take from it, or keep the overlap", "Shift, Alt or both"),
                Action::gesture("carry", "Move a copy of what is selected", "Ctrl-drag in the selection, or with the Move tool"),
                Action::gesture("polygon", "Close a polygon", "Enter, or a click on its first corner"),
                Action::gesture("box", "Scale from the middle", "Alt while a handle is dragged"),
                Action::gesture("box_shape", "Keep the shape while scaling", "Shift while a handle is dragged"),
                Action::gesture("back", "Undo and redo", "Back and forward buttons"),
            ],
        ),
    ],
};
