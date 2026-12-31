//! Paint's actions (QA-0119): every key Paint answers to, listed once. The shell runs them from their keys (the
//! user's own from the F1 window, `ui::keymap`), F1 and the command palette list them, and Paint's buttons take
//! their keys from here. Ctrl+Z / Ctrl+Y, Ctrl+C / Ctrl+X / Ctrl+V, Esc and Backspace stay fixed (docs/design.md,
//! Shortcuts) and are handled in input.rs, like holding the Picker's key to pick for a moment.
use super::{Doc, Paint, SPECS, Tool};
use crate::gfx::brush::settings::key;
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs};
use egui::{Key, KeyboardShortcut, Modifiers as M};

/// Paint's tab id, which keeps the user's keys apart from other tabs'.
pub(super) const TAB: &str = "paint";

/// One action per tool, in the order of `SPECS`.
pub(super) const TOOL_ACTIONS: [Action; SPECS.len()] = {
    let mut out = [FIT; SPECS.len()];
    let mut n = 0;
    while n < SPECS.len() {
        out[n] = SPECS[n].action;
        n += 1;
    }
    out
};

pub(super) const SWAP: Action = Action::new("swap_colours", "Swap the brush colour and the second colour").keys(M::NONE, Key::X);
pub(super) const SHAPE_FORM: Action = Action::new("shape_form", "Shape: rectangle or ellipse").keys(M::SHIFT, Key::U);
pub(super) const GRID: Action = Action::new("grid", "Pixel grid");
pub(super) const HARD_PIXELS: Action = Action::new("hard_pixels", "Hard pixels");
pub(super) const TILE: Action = Action::new("tile", "See the canvas repeated, to check seams");
pub(super) const FLIP: Action = Action::new("flip_view", "Flip view").keys(M::NONE, Key::F);
pub(super) const ROTATE_LEFT: Action = Action::new("rotate_left", "Rotate view left").keys(M::NONE, Key::Comma).repeats();
pub(super) const ROTATE_RIGHT: Action = Action::new("rotate_right", "Rotate view right").keys(M::NONE, Key::Period).repeats();
pub(super) const ROTATE_RESET: Action = Action::new("rotate_reset", "Turn the view upright again");
pub(super) const PREVIEW_BOOKLET: Action = Action::new("preview_booklet", "Preview booklet");
pub(super) const FIT: Action = Action::new("fit", "Fit in view").keys(M::COMMAND, Key::Num0);
pub(super) const ACTUAL_SIZE: Action = Action::new("actual_size", "Actual size (100%)").keys(M::COMMAND, Key::Num1);
pub(super) const ZOOM_IN: Action = Action::new("zoom_in", "Zoom in").keys(M::NONE, Key::Equals).repeats();
pub(super) const ZOOM_OUT: Action = Action::new("zoom_out", "Zoom out").keys(M::NONE, Key::Minus).repeats();
pub(super) const SMALLER: Action = Action::new("brush_smaller", "Smaller brush").keys(M::NONE, Key::OpenBracket).repeats();
pub(super) const BIGGER: Action = Action::new("brush_bigger", "Bigger brush").keys(M::NONE, Key::CloseBracket).repeats();
/// Held, the tip grows as the pointer moves away and shrinks as it comes back (`cursor.rs`, `hold_size`).
pub(super) const RESIZE: Action = Action::new("brush_resize", "Resize brush: hold and move the pointer").held(Key::Q);
pub(super) const SELECT_ALL: Action = Action::new("select_all", "Select all").keys(M::COMMAND, Key::A);
pub(super) const DESELECT: Action = Action::new("deselect", "Deselect").keys(M::COMMAND, Key::D);
/// The picked nodes on the artboards, else the picked layers (`run_queued`).
pub(super) const GROUP_NODES: Action = Action::new("group_nodes", "Group picked layers or nodes").keys(M::COMMAND, Key::G);
pub(super) const UNGROUP: Action = Action::new("ungroup_layers", "Ungroup layer folder").keys(M::COMMAND.plus(M::SHIFT), Key::G);
pub(super) const NEW_LAYER: Action = Action::new("new_layer", "New layer").keys(M::COMMAND.plus(M::SHIFT), Key::N);
/// With several layers picked it opens the batch rename window.
pub(super) const RENAME_LAYER: Action = Action::new("rename_layer", "Rename layers").keys(M::NONE, Key::F2);
pub(super) const CLIP_LAYER: Action =
    Action::new("clip_layer", "Clip layers to the one below, or unclip").keys(M::COMMAND.plus(M::ALT), Key::G);
pub(super) const ERASE: Action = Action::new("erase_selection", "Erase selected area").keys(M::NONE, Key::Delete);
/// Alt+Backspace too, as in other painting apps.
pub(super) const FILL: Action =
    Action::new("fill_selection", "Fill selection").keys(M::ALT, Key::Delete).also(&[KeyboardShortcut::new(M::ALT, Key::Backspace)]);
pub(super) const TRANSFORM: Action = Action::new("transform", "Transform").keys(M::COMMAND, Key::T);
pub(super) const COPY_CANVAS: Action = Action::new("copy_canvas", "Copy canvas to clipboard").keys(M::COMMAND.plus(M::SHIFT), Key::C);
pub(super) const NEXT_CANVAS: Action = Action::new("next_canvas", "Next canvas").keys(M::COMMAND, Key::PageDown);
pub(super) const PREV_CANVAS: Action = Action::new("prev_canvas", "Previous canvas").keys(M::COMMAND, Key::PageUp);
pub(super) const REOPEN_CANVAS: Action = Action::new("reopen_canvas", "Restore deleted canvas").keys(M::COMMAND.plus(M::SHIFT), Key::T);
pub(super) const RULERS: Action = Action::new("rulers", "Rulers").keys(M::COMMAND, Key::R);
pub(super) const GUIDES: Action = Action::new("guides", "Guides").keys(M::COMMAND, Key::Semicolon);
pub(super) const SNAP: Action = Action::new("snap", "Snap").keys(M::COMMAND.plus(M::SHIFT), Key::Semicolon);
/// Ctrl+2 snap to special ruler.
pub(super) const DRAW_RULERS: Action = Action::new("drawing_rulers", "Follow drawing rulers").keys(M::COMMAND, Key::Num2);
pub(super) const LAYOUT_GRID: Action = Action::new("layout_grid", "Layout grid").keys(M::COMMAND, Key::Quote);
pub(super) const PAGE_GUIDES: Action = Action::new("page_guides", "Page guides");
pub(super) const LEVELS: Action = Action::new("levels", "Levels…").keys(M::COMMAND, Key::L);
pub(super) const CURVES: Action = Action::new("curves", "Curves…").keys(M::COMMAND, Key::M);
pub(super) const HUE_SAT: Action = Action::new("hue_saturation", "Hue, saturation, brightness…").keys(M::COMMAND, Key::U);
pub(super) const BALANCE: Action = Action::new("colour_balance", "Colour balance…").keys(M::COMMAND, Key::B);
pub(super) const DUPLICATE_LAYER: Action = Action::new("duplicate_layer", "Duplicate layer").keys(M::COMMAND, Key::J);
pub(super) const MERGE_DOWN: Action = Action::new("merge_down", "Merge down").keys(M::COMMAND, Key::E);
// The frame actions belong to the Frames dock: they take keys in the F1 window but stay out of the palette.
pub(super) const NEW_FRAME: Action = Action::new("new_frame", "New empty frame").not_in_palette();
pub(super) const COPY_FRAME: Action = Action::new("copy_frame", "New frame, a copy of this one").not_in_palette();
pub(super) const DELETE_FRAME: Action = Action::new("delete_frame", "Delete frame").not_in_palette();
pub(super) const FRAME_EARLIER: Action = Action::new("frame_earlier", "Move frame earlier").not_in_palette();
pub(super) const FRAME_LATER: Action = Action::new("frame_later", "Move frame later").not_in_palette();
pub(super) const NEXT_FRAME: Action = Action::new("next_frame", "Next frame").repeats().not_in_palette();
pub(super) const PREV_FRAME: Action = Action::new("prev_frame", "Previous frame").repeats().not_in_palette();
pub(super) const PLAY_FRAMES: Action = Action::new("play_frames", "Play or stop the frames").not_in_palette();

/// Brush opacity 10 % to 100 % on the number keys, smooth brush only.
pub(super) const OPACITY: [Action; 10] = [
    Action::new("opacity_10", "Brush opacity 10%").keys(M::NONE, Key::Num1).not_in_palette(),
    Action::new("opacity_20", "Brush opacity 20%").keys(M::NONE, Key::Num2).not_in_palette(),
    Action::new("opacity_30", "Brush opacity 30%").keys(M::NONE, Key::Num3).not_in_palette(),
    Action::new("opacity_40", "Brush opacity 40%").keys(M::NONE, Key::Num4).not_in_palette(),
    Action::new("opacity_50", "Brush opacity 50%").keys(M::NONE, Key::Num5).not_in_palette(),
    Action::new("opacity_60", "Brush opacity 60%").keys(M::NONE, Key::Num6).not_in_palette(),
    Action::new("opacity_70", "Brush opacity 70%").keys(M::NONE, Key::Num7).not_in_palette(),
    Action::new("opacity_80", "Brush opacity 80%").keys(M::NONE, Key::Num8).not_in_palette(),
    Action::new("opacity_90", "Brush opacity 90%").keys(M::NONE, Key::Num9).not_in_palette(),
    Action::new("opacity_100", "Brush opacity 100%").keys(M::NONE, Key::Num0).not_in_palette(),
];

/// What the mouse does, for F1 only: the canvas handles these itself.
const MOUSE: [Action; 15] = [
    Action::gesture("size_drag", "Brush size (sideways) and opacity (up and down)", "Alt+right drag"),
    Action::new("turn", "Turn the view").mouse("Shift+Space+drag").not_in_palette(),
    Action::new("pan", "Pan").mouse("Space+drag or middle drag").not_in_palette(),
    Action::new("zoom", "Zoom").mouse("Wheel, pinch or Ctrl+Space+drag").not_in_palette(),
    Action::new("pick", "Pick a colour").mouse("Alt+click, or hold the Picker's key").not_in_palette(),
    Action::new("clone_source", "Set the clone source").mouse("Ctrl+click with Clone stamp or Healing brush").not_in_palette(),
    Action::new("second_colour", "Draw with the second colour").mouse("Right mouse").not_in_palette(),
    Action::new("straight", "Straight line from the last stroke (brush)").mouse("Shift+click").not_in_palette(),
    Action::new("constrain", "Square, circle or 45° line").mouse("Shift while dragging a shape").not_in_palette(),
    Action::new("drop", "Import an image").mouse("Drop it on the window").not_in_palette(),
    Action::new("board_more", "Pick more nodes or canvases on the artboards").mouse("Shift+click or Ctrl+click").not_in_palette(),
    Action::new("board_box", "Box pick on the artboards").mouse("Drag on the empty board with a painting tool").not_in_palette(),
    Action::new("board_add", "Add a node or group on the artboards").mouse("Right-click the empty board").not_in_palette(),
    Action::gesture("group_open", "Go inside a collapsed group", "Double-click its box"),
    Action::gesture("group_leave", "Come out of a group", "Esc, or Back over the board"),
];

/// What the mouse and the fixed keys do with the Text and Panels tools, for F1 only (`letters/`).
const LETTERING: [Action; 13] = [
    Action::new("text_new", "New text").mouse("Click, or drag for a text box").not_in_palette(),
    Action::new("text_second", "New text in the second colour").mouse("Right click").not_in_palette(),
    Action::new("text_join", "New text on the same layer").mouse("Shift+click").not_in_palette(),
    Action::new("text_edit", "Type in the picked text").mouse("Click it again, or Enter").not_in_palette(),
    Action::new("text_nudge", "Move the picked text a pixel, or ten").mouse("Arrows, Shift+arrows").not_in_palette(),
    Action::new("text_straight", "Move straight, or turn in steps").mouse("Shift while dragging").not_in_palette(),
    Action::new("text_free", "Do not snap").mouse("Ctrl while dragging").not_in_palette(),
    Action::new("text_delete", "Delete the picked text or panel").mouse("Backspace, or the Erase key").not_in_palette(),
    Action::new("panel_cut", "Cut a panel in two").mouse("Drag a line through it").not_in_palette(),
    Action::new("panel_new", "New panel").mouse("Drag beside the panels").not_in_palette(),
    Action::new("panel_join", "Join two panels").mouse("Shift+click the neighbour").not_in_palette(),
    Action::new("panel_alone", "Move only this panel's edge").mouse("Alt while dragging the edge").not_in_palette(),
    Action::new("panel_stop", "Give up a panel drag").mouse("Right mouse").not_in_palette(),
];

/// Every action of Paint; the shell runs them.
pub static KEYS: KeyList = KeyList::new(
    TAB,
    "Paint",
    Runs::ByShell,
    &[
        ("Tools", &TOOL_ACTIONS),
        ("Brush and shape", &[SMALLER, BIGGER, RESIZE, SWAP, HARD_PIXELS, SHAPE_FORM]),
        ("Brush opacity", &OPACITY),
        (
            "Select and edit",
            &[
                SELECT_ALL,
                DESELECT,
                ERASE,
                FILL,
                TRANSFORM,
                DUPLICATE_LAYER,
                MERGE_DOWN,
                COPY_CANVAS,
                NEXT_CANVAS,
                PREV_CANVAS,
                REOPEN_CANVAS,
                GROUP_NODES,
                UNGROUP,
                NEW_LAYER,
                RENAME_LAYER,
                CLIP_LAYER,
            ],
        ),
        ("Adjust", &[LEVELS, CURVES, HUE_SAT, BALANCE]),
        ("View", &[FIT, ACTUAL_SIZE, ZOOM_IN, ZOOM_OUT, FLIP, ROTATE_LEFT, ROTATE_RIGHT, ROTATE_RESET, TILE, PREVIEW_BOOKLET]),
        ("Grid, rulers and guides", &[GRID, LAYOUT_GRID, RULERS, GUIDES, PAGE_GUIDES, SNAP, DRAW_RULERS]),
        ("Frames", &[NEW_FRAME, COPY_FRAME, DELETE_FRAME, FRAME_EARLIER, FRAME_LATER, NEXT_FRAME, PREV_FRAME, PLAY_FRAMES]),
        ("Mouse", &MOUSE),
        ("Text and panels", &LETTERING),
    ],
);

/// The keys of the booklet preview, which stands in place of the canvas (`booklet_ui.rs`).
pub static BOOKLET_KEYS: KeyList = KeyList::new(
    "paint_booklet",
    "Booklet preview",
    Runs::InTab,
    &[
        (
            "Pages",
            &[
                Action::new("page_right", "The pages at the right").keys(M::NONE, Key::ArrowRight).not_in_palette(),
                Action::new("page_left", "The pages at the left").keys(M::NONE, Key::ArrowLeft).not_in_palette(),
                Action::new("page_first", "Front cover").keys(M::NONE, Key::Home).not_in_palette(),
                Action::new("page_last", "Back cover").keys(M::NONE, Key::End).not_in_palette(),
            ],
        ),
        (
            "Mouse",
            &[
                Action::gesture("page_drag", "Turn a page", "Drag it"),
                Action::gesture("booklet_look", "Look from another side", "Right-drag, or drag beside the booklet"),
                Action::gesture("booklet_move", "Move the view", "Middle-drag"),
            ],
        ),
    ],
);

/// The action that picks the tool `t`.
pub(super) fn tool_action(t: Tool) -> &'static Action {
    static LIST: [Action; SPECS.len()] = TOOL_ACTIONS;
    LIST.iter().find(|a| a.id == t.spec().action.id).unwrap_or(&LIST[0])
}

/// "Pixel grid (H)": the action's label and the keys the user gave it.
pub(super) fn tip(action: &Action) -> String {
    crate::ui::keymap::tooltip(TAB, action)
}

/// `text` with the action's keys after it, "Mirror the view (F)", for a tip that says more than the action's name.
pub(super) fn with_keys(text: &str, action: &Action) -> String {
    match crate::ui::keymap::all_keys_label(TAB, action) {
        Some(keys) => format!("{text} ({keys})"),
        None => text.to_string(),
    }
}

/// The same for a control that two actions drive, one each way: "Turn the view (, .)".
pub(super) fn with_both_keys(text: &str, a: &Action, b: &Action) -> String {
    let both = format!("{} {}", keys(a), keys(b));
    match both.trim() {
        "" => text.to_string(),
        k => format!("{text} ({k})"),
    }
}

/// The same for an action that Esc also does: "Clear the selection (Ctrl+D or Esc)".
pub(super) fn with_keys_or_esc(text: &str, action: &Action) -> String {
    match crate::ui::keymap::all_keys_label(TAB, action) {
        Some(keys) => format!("{text} ({keys} or Esc)"),
        None => format!("{text} (Esc)"),
    }
}

/// A menu label with the keys after two spaces ("Transform  Ctrl+T"), drawn as key caps by the kit.
pub(super) fn menu_label(action: &Action) -> String {
    crate::ui::keymap::menu_label(TAB, action)
}

/// The same with other words than the action's own ("Rename 3 layers  F2").
pub(super) fn menu_label_as(action: &Action, words: &str) -> String {
    crate::ui::keymap::menu_label_as(TAB, action, words)
}

/// The keys alone, "" when none.
pub(super) fn keys(action: &Action) -> String {
    crate::ui::keymap::keys_label(TAB, action).unwrap_or_default()
}

/// ", or hold Q and move the pointer" for a size tip; nothing when the action has no key.
pub(super) fn hold_hint() -> String {
    match keys(&RESIZE) {
        k if k.is_empty() => k,
        k => format!(", or hold {k} and move the pointer"),
    }
}

/// Actions that change only the view or a tool setting, never the picture or the selection: they leave an open
/// transform or adjustment as it is.
pub(super) fn view_only(id: &str) -> bool {
    OPACITY.iter().any(|a| a.id == id)
        || matches!(
            id,
            "swap_colours"
                | "grid"
                | "tile"
                | "play_frames"
                | "hard_pixels"
                | "flip_view"
                | "rotate_left"
                | "rotate_right"
                | "rotate_reset"
                | "fit"
                | "actual_size"
                | "zoom_in"
                | "zoom_out"
                | "brush_smaller"
                | "brush_bigger"
                | "rulers"
                | "guides"
                | "snap"
                | "layout_grid"
                | "page_guides"
                | "drawing_rulers"
        )
}

/// Whether it works on the open canvas's pixels or selection, not on whole layers.
fn on_pixels(id: &str) -> bool {
    [SELECT_ALL, DESELECT, ERASE, FILL, TRANSFORM].iter().any(|a| a.id == id)
}

impl Paint {
    /// Runs the actions the shell or the palette handed over since the last frame. `doc` is the open canvas; actions
    /// on a canvas wait for one. A window over the canvas (New canvas, Import...) has the keys, so they are dropped then.
    /// While an adjustment is open only view actions run: the others would land in, or throw away, its preview.
    /// Any other action first finishes the stroke under way and commits an open transform; view actions leave both.
    pub(super) fn run_queued(&mut self, mut doc: Option<&mut Doc>) {
        let queued = std::mem::take(&mut self.queued);
        // Taken every frame: a panel that is closed or folded does not draw, so it could not say the pointer left.
        let over_layers = std::mem::take(&mut self.layer_list.under_pointer);
        let over_node = self.joined.under_pointer.take();
        if self.dialog.is_some() {
            return;
        }
        for id in queued {
            if !view_only(id) {
                if let Some(kind) = self.live.as_ref().map(|l| l.kind) {
                    self.status = format!("Apply or cancel {} first", kind.name());
                    continue;
                }
                if let Some(d) = doc.as_deref_mut() {
                    self.finish_drag(d);
                    self.xform_commit(d);
                }
            }
            if id == ERASE.id && over_layers {
                self.layer_list.delete_wanted = true;
                continue;
            }
            if id == ERASE.id && self.delete_picked(over_node) {
                continue;
            }
            if id == ERASE.id
                && let Some(node) = over_node
            {
                self.remove_nodes(&[node].into());
                continue;
            }
            // In a group the canvas is out of sight.
            if !self.board.inside.is_empty() && on_pixels(id) {
                self.status = super::inside::OUT_FIRST.into();
                continue;
            }
            // With words or a panel picked on the canvas the key takes those away.
            if id == ERASE.id && doc.as_deref_mut().is_some_and(|d| self.lettering_key(d, Key::Backspace, false)) {
                continue;
            }
            // Ctrl+G works where it is: over the Layers panel on layers, else on what is picked on the artboards.
            if id == GROUP_NODES.id && !over_layers && !(self.board.sel.nodes.set.is_empty() && self.board.sel.canvases.is_empty()) {
                self.group_picked();
                continue;
            }
            if id == GROUP_NODES.id || id == UNGROUP.id {
                if let Some(d) = doc.as_deref_mut() {
                    self.group_layers(d, id == GROUP_NODES.id);
                }
                continue;
            }
            // While a pinned brush waits for keys, F2 is one of them.
            if id == RENAME_LAYER.id && self.brushes.pin_recording.is_some() {
                continue;
            }
            if [NEW_LAYER.id, RENAME_LAYER.id, CLIP_LAYER.id].contains(&id) {
                if let Some(d) = doc.as_deref_mut() {
                    self.layer_key(d, id);
                }
                continue;
            }
            // Work on the canvas lets go of what is picked on the artboards (Deselect too).
            if !view_only(id) {
                self.board.sel.clear();
            }
            self.run_action(id, doc.as_deref_mut());
        }
    }

    fn run_action(&mut self, id: &str, doc: Option<&mut Doc>) {
        if let Some(t) = SPECS.iter().find(|s| s.action.id == id).map(|s| s.tool) {
            if t.springs() {
                // Held, the key of a momentary tool (Picker, Rotate view) works for a moment and gives the tool back
                // on release (input.rs).
                if self.tool != t && self.spring.is_none() {
                    self.spring = Some((self.tool, std::time::Instant::now(), false));
                }
            } else {
                self.spring = None;
            }
            self.select_tool(t);
            return;
        }
        if let Some(n) = OPACITY.iter().position(|a| a.id == id) {
            if self.is_soft(self.tool) {
                self.tool_brush_mut().vals.set(key::OPACITY, (n + 1) as f32 * 10.0);
            }
            return;
        }
        match id {
            "swap_colours" => self.swap_colors(),
            "shape_form" => {
                // From another tool it only picks Shape, as it was left.
                if self.tool == Tool::Shape {
                    self.opts.ellipse = !self.opts.ellipse;
                }
                self.spring = None;
                self.select_tool(Tool::Shape);
            }
            "grid" => self.opts.grid = !self.opts.grid,
            "hard_pixels" => self.opts.hard_pixels = !self.opts.hard_pixels,
            "tile" => {
                self.opts.tile = !self.opts.tile;
                self.view.fit_pending = true;
            }
            "preview_booklet" => self.toggle_preview(),
            "flip_view" => self.mirror_view(),
            "rotate_left" => self.rotate_view(-super::ROTATE_STEP),
            "rotate_right" => self.rotate_view(super::ROTATE_STEP),
            "rotate_reset" => self.turn_view_to(0.0),
            "fit" => self.view.fit_pending = true,
            "actual_size" => self.set_zoom_at_centre(1.0),
            "zoom_in" => self.zoom_at(self.view.canvas_rect.center(), 1.25),
            "zoom_out" => self.zoom_at(self.view.canvas_rect.center(), 0.8),
            "brush_smaller" => self.step_brush_size(false),
            "brush_bigger" => self.step_brush_size(true),
            "next_canvas" => self.step_canvas(1),
            "prev_canvas" => self.step_canvas(-1),
            "reopen_canvas" => self.canvases.reopen_wanted = true,
            "rulers" => self.opts.rulers = !self.opts.rulers,
            "guides" => self.opts.show_guides = !self.opts.show_guides,
            "snap" => self.opts.snap = !self.opts.snap,
            "layout_grid" => self.opts.layout_grid = !self.opts.layout_grid,
            "page_guides" => self.opts.page_guides = !self.opts.page_guides,
            "drawing_rulers" => self.opts.assist = !self.opts.assist,
            _ => {
                let Some(doc) = doc else { return };
                match id {
                    "select_all" => self.select_all(doc),
                    "deselect" => self.deselect(),
                    "erase_selection" => {
                        if !self.assist_remove_picked(doc) {
                            self.clear_sel(doc);
                        }
                    }
                    "fill_selection" if self.pick.sel.is_none() => self.status = "Select an area first".into(),
                    "fill_selection" => self.fill_selection(doc),
                    "transform" => self.start_transform(doc),
                    "copy_canvas" => self.copy_canvas(doc),
                    "levels" => self.adjust_open(doc, super::adjust::Kind::Levels),
                    "curves" => self.adjust_open(doc, super::adjust::Kind::Curves),
                    "hue_saturation" => self.adjust_open(doc, super::adjust::Kind::HueSat),
                    "colour_balance" => self.adjust_open(doc, super::adjust::Kind::Balance),
                    // QA-0265: Ctrl+J, as the layer panel's Duplicate does.
                    "duplicate_layer" => doc.stack.duplicate(&mut doc.buf),
                    "merge_down" => self.merge_current(doc),
                    "play_frames" => self.play_frames(doc),
                    _ if super::frames_ui::run(id, &mut doc.stack, &mut doc.buf) => {}
                    _ => {}
                }
            }
        }
    }

    /// [ and ]: an eighth of the size, at least one pixel.
    fn step_brush_size(&mut self, bigger: bool) {
        if self.is_soft(self.tool) {
            let vals = &mut self.tool_brush_mut().vals;
            let s = vals.num(key::SIZE);
            let step = (s / 8.0).max(1.0);
            let next = if bigger { (s + step).min(super::MAX_SOFT_BRUSH) } else { (s - step).max(1.0) };
            vals.set(key::SIZE, next);
        } else {
            let cap = self.size_cap();
            let size = &mut self.tool_tip_mut().size;
            let s = *size;
            let step = (s / 8).max(1);
            *size = if bigger { (s + step).min(cap) } else { (s - step).max(1) };
        }
    }
}

impl Paint {
    /// Zoom to `zoom` (1.0 is 100 %) about the middle of the canvas area.
    pub(super) fn set_zoom_at_centre(&mut self, zoom: f32) {
        let centre = self.view.canvas_rect.center();
        self.zoom_at(centre, zoom / self.view.zoom);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/actions/tests.rs"]
mod tests;
