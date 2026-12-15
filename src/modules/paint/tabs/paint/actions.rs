//! Paint's actions (QA-0119): every key Paint answers to, listed once. The shell runs them from their keys (the
//! user's own from the shortcuts window, `ui::keymap`), F1 and the command palette list them, and Paint's buttons take
//! their keys from here. Ctrl+Z / Ctrl+Y, Ctrl+C / Ctrl+X / Ctrl+V, Esc and Backspace stay fixed (docs/design.md,
//! Shortcuts) and are handled in input.rs, like holding the Picker's key to pick for a moment.
use super::{Doc, Paint, TOOLS, Tool};
use crate::ui::actions::Action;
use egui::{Key, KeyboardShortcut, Modifiers as M};

/// Paint's tab id, which keeps the user's keys apart from other tabs'.
pub(super) const TAB: &str = "paint";

/// One action per tool, in the order of `TOOLS`.
pub(super) const TOOL_ACTIONS: [Action; 20] = [
    Action::new("tool_brush", "Brush").keys(M::NONE, Key::P),
    Action::new("tool_pencil", "Pixel pencil").keys(M::NONE, Key::B),
    Action::new("tool_eraser", "Eraser").keys(M::NONE, Key::E),
    Action::new("tool_fill", "Fill").keys(M::NONE, Key::G),
    Action::new("tool_dither", "Dither").keys(M::NONE, Key::D),
    Action::new("tool_spray", "Spray").keys(M::NONE, Key::S),
    Action::new("tool_line", "Line").keys(M::NONE, Key::L),
    Action::new("tool_rect", "Rect").keys(M::NONE, Key::R),
    Action::new("tool_ellipse", "Ellipse").keys(M::NONE, Key::O),
    Action::new("tool_gradient", "Gradient").keys(M::NONE, Key::J),
    Action::new("tool_picker", "Picker").keys(M::NONE, Key::I),
    Action::new("tool_select", "Select").keys(M::NONE, Key::M),
    Action::new("tool_lasso", "Lasso").keys(M::NONE, Key::Q),
    Action::new("tool_text", "Text").keys(M::NONE, Key::U),
    Action::new("tool_move", "Move layer").keys(M::NONE, Key::V),
    Action::new("tool_wand", "Magic wand").keys(M::NONE, Key::W),
    Action::new("tool_smudge", "Smudge").keys(M::NONE, Key::K),
    Action::new("tool_blur", "Blur").keys(M::NONE, Key::N),
    Action::new("tool_clone", "Clone stamp").keys(M::NONE, Key::C),
    Action::new("tool_heal", "Healing brush").keys(M::NONE, Key::Y),
];

pub(super) const SWAP: Action = Action::new("swap_colours", "Swap the brush colour and the second colour").keys(M::NONE, Key::X);
pub(super) const GRID: Action = Action::new("grid", "Pixel grid").keys(M::NONE, Key::H);
pub(super) const TILE: Action = Action::new("tile", "See the canvas repeated, to check seams").keys(M::NONE, Key::T);
pub(super) const FLIP: Action = Action::new("flip_view", "Flip view").keys(M::NONE, Key::F);
pub(super) const ROTATE_LEFT: Action = Action::new("rotate_left", "Rotate view left").keys(M::NONE, Key::Comma).repeats();
pub(super) const ROTATE_RIGHT: Action = Action::new("rotate_right", "Rotate view right").keys(M::NONE, Key::Period).repeats();
pub(super) const ROTATE_RESET: Action = Action::new("rotate_reset", "Turn the view upright again");
pub(super) const FIT: Action = Action::new("fit", "Fit in view").keys(M::COMMAND, Key::Num0);
pub(super) const ACTUAL_SIZE: Action = Action::new("actual_size", "Actual size (100%)").keys(M::COMMAND, Key::Num1);
pub(super) const ZOOM_IN: Action = Action::new("zoom_in", "Zoom in").keys(M::NONE, Key::Equals).repeats();
pub(super) const ZOOM_OUT: Action = Action::new("zoom_out", "Zoom out").keys(M::NONE, Key::Minus).repeats();
pub(super) const SMALLER: Action = Action::new("brush_smaller", "Smaller brush").keys(M::NONE, Key::OpenBracket).repeats();
pub(super) const BIGGER: Action = Action::new("brush_bigger", "Bigger brush").keys(M::NONE, Key::CloseBracket).repeats();
pub(super) const SELECT_ALL: Action = Action::new("select_all", "Select all").keys(M::COMMAND, Key::A);
pub(super) const DESELECT: Action = Action::new("deselect", "Deselect").keys(M::COMMAND, Key::D);
pub(super) const ERASE: Action = Action::new("erase_selection", "Erase selected area").keys(M::NONE, Key::Delete);
pub(super) const TRANSFORM: Action = Action::new("transform", "Transform").keys(M::COMMAND, Key::T);
pub(super) const COPY_CANVAS: Action = Action::new("copy_canvas", "Copy canvas to clipboard").keys(M::COMMAND.plus(M::SHIFT), Key::C);
pub(super) const NEXT_CANVAS: Action = Action::new("next_canvas", "Next canvas").keys(M::COMMAND, Key::PageDown);
pub(super) const PREV_CANVAS: Action = Action::new("prev_canvas", "Previous canvas").keys(M::COMMAND, Key::PageUp);
pub(super) const SHORTCUTS: Action = Action::new("shortcuts", "Keyboard shortcuts");
pub(super) const RULERS: Action = Action::new("rulers", "Rulers").keys(M::COMMAND, Key::R);
pub(super) const GUIDES: Action = Action::new("guides", "Guides").keys(M::COMMAND, Key::Semicolon);
pub(super) const SNAP: Action = Action::new("snap", "Snap").keys(M::COMMAND.plus(M::SHIFT), Key::Semicolon);
/// Ctrl+2 as Clip Studio's snap to special ruler.
pub(super) const DRAW_RULERS: Action = Action::new("drawing_rulers", "Follow drawing rulers").keys(M::COMMAND, Key::Num2);
pub(super) const LAYOUT_GRID: Action = Action::new("layout_grid", "Layout grid").keys(M::COMMAND, Key::Quote);
pub(super) const LEVELS: Action = Action::new("levels", "Levels…").keys(M::COMMAND, Key::L);
pub(super) const CURVES: Action = Action::new("curves", "Curves…").keys(M::COMMAND, Key::M);
pub(super) const HUE_SAT: Action = Action::new("hue_saturation", "Hue and saturation…").keys(M::COMMAND, Key::U);
pub(super) const BALANCE: Action = Action::new("colour_balance", "Colour balance…").keys(M::COMMAND, Key::B);

/// Brush opacity 10 % to 100 % on the number keys, smooth brush only.
const OPACITY: [Action; 10] = [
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
const MOUSE: [Action; 9] = [
    Action::new("turn", "Turn the view").mouse("Shift+Space+drag").not_in_palette(),
    Action::new("pan", "Pan").mouse("Space+drag or middle drag").not_in_palette(),
    Action::new("zoom", "Zoom").mouse("Wheel, pinch or Ctrl+Space+drag").not_in_palette(),
    Action::new("pick", "Pick a colour").mouse("Alt+click, or hold the Picker's key").not_in_palette(),
    Action::new("clone_source", "Set the clone source").mouse("Ctrl+click with Clone stamp or Healing brush").not_in_palette(),
    Action::new("second_colour", "Draw with the second colour").mouse("Right mouse").not_in_palette(),
    Action::new("straight", "Straight line from the last stroke (brush)").mouse("Shift+click").not_in_palette(),
    Action::new("constrain", "Square, circle or 45° line").mouse("Shift while dragging a shape").not_in_palette(),
    Action::new("drop", "Import an image").mouse("Drop it on the window").not_in_palette(),
];

const fn all() -> [Action; 69] {
    let mut out = [FIT; 69];
    let mut n = 0;
    while n < 20 {
        out[n] = TOOL_ACTIONS[n];
        n += 1;
    }
    let rest = [
        SWAP,
        GRID,
        TILE,
        FLIP,
        ROTATE_LEFT,
        ROTATE_RIGHT,
        ROTATE_RESET,
        FIT,
        ACTUAL_SIZE,
        ZOOM_IN,
        ZOOM_OUT,
        SMALLER,
        BIGGER,
        SELECT_ALL,
        DESELECT,
        ERASE,
        TRANSFORM,
        COPY_CANVAS,
        NEXT_CANVAS,
        PREV_CANVAS,
        SHORTCUTS,
        RULERS,
        GUIDES,
        SNAP,
        LAYOUT_GRID,
        DRAW_RULERS,
        LEVELS,
        CURVES,
        HUE_SAT,
        BALANCE,
    ];
    let mut k = 0;
    while k < rest.len() {
        out[20 + k] = rest[k];
        k += 1;
    }
    let mut k = 0;
    while k < 10 {
        out[50 + k] = OPACITY[k];
        k += 1;
    }
    let mut k = 0;
    while k < 9 {
        out[60 + k] = MOUSE[k];
        k += 1;
    }
    out
}

/// Every action of Paint, as `Tab::actions` gives them.
pub(super) static ACTIONS: [Action; 69] = all();

/// The action that picks the tool `t`.
pub(super) fn tool_action(t: Tool) -> &'static Action {
    let n = TOOLS.iter().position(|(tool, ..)| *tool == t).unwrap_or(0);
    &TOOL_ACTIONS[n]
}

/// "Pixel grid (H)": the action's label and the keys the user gave it.
pub(super) fn tip(action: &Action) -> String {
    crate::ui::keymap::tooltip(TAB, action)
}

/// A menu label with the keys after two spaces ("Transform  Ctrl+T"), drawn as key caps by the kit.
pub(super) fn menu_label(action: &Action) -> String {
    match crate::ui::keymap::keys_label(TAB, action) {
        Some(k) => format!("{}  {k}", action.label),
        None => action.label.to_string(),
    }
}

/// The keys alone, "" when none.
pub(super) fn keys(action: &Action) -> String {
    crate::ui::keymap::keys_label(TAB, action).unwrap_or_default()
}

impl Paint {
    /// Runs the actions the shell or the palette handed over since the last frame. `doc` is the open canvas; actions
    /// on a canvas wait for one. A window over the canvas (New canvas, Import...) has the keys, so they are dropped then.
    pub(super) fn run_queued(&mut self, mut doc: Option<&mut Doc>) {
        let queued = std::mem::take(&mut self.queued);
        if self.dialog.is_some() {
            return;
        }
        for id in queued {
            self.run_action(id, doc.as_deref_mut());
        }
    }

    fn run_action(&mut self, id: &str, doc: Option<&mut Doc>) {
        if let Some(n) = TOOL_ACTIONS.iter().position(|a| a.id == id) {
            let t = TOOLS[n].0;
            if t == Tool::Pick {
                // Held, the Picker's key picks for a moment and gives the tool back on release (input.rs).
                if self.tool != Tool::Pick && self.spring.is_none() {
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
                self.tool_brush_mut().vals.set("opacity", (n + 1) as f32 * 10.0);
            }
            return;
        }
        match id {
            "swap_colours" => self.swap_colors(),
            "grid" => self.opts.grid = !self.opts.grid,
            "tile" => {
                self.opts.tile = !self.opts.tile;
                self.fit_pending = true;
            }
            "flip_view" => self.flip_view = !self.flip_view,
            "rotate_left" => self.rotate_view(-super::ROTATE_STEP),
            "rotate_right" => self.rotate_view(super::ROTATE_STEP),
            "rotate_reset" => self.rot = 0.0,
            "fit" => self.fit_pending = true,
            "actual_size" => self.set_zoom_at_centre(1.0),
            "zoom_in" => self.zoom_at(self.canvas_rect.center(), 1.25),
            "zoom_out" => self.zoom_at(self.canvas_rect.center(), 0.8),
            "brush_smaller" => self.step_brush_size(false),
            "brush_bigger" => self.step_brush_size(true),
            "next_canvas" => self.step_canvas(1),
            "prev_canvas" => self.step_canvas(-1),
            "shortcuts" => self.shortcuts.open = true,
            "rulers" => self.opts.rulers = !self.opts.rulers,
            "guides" => self.opts.show_guides = !self.opts.show_guides,
            "snap" => self.opts.snap = !self.opts.snap,
            "layout_grid" => self.opts.layout_grid = !self.opts.layout_grid,
            "drawing_rulers" => self.opts.assist = !self.opts.assist,
            _ => {
                let Some(doc) = doc else { return };
                match id {
                    "select_all" => self.sel = Some(doc.buf.full()),
                    "deselect" => self.deselect(),
                    "erase_selection" => self.clear_sel(doc),
                    "transform" => self.start_transform(doc),
                    "copy_canvas" => self.copy_canvas(doc),
                    "levels" => self.adjust_open(doc, super::adjust::Kind::Levels),
                    "curves" => self.adjust_open(doc, super::adjust::Kind::Curves),
                    "hue_saturation" => self.adjust_open(doc, super::adjust::Kind::HueSat),
                    "colour_balance" => self.adjust_open(doc, super::adjust::Kind::Balance),
                    _ => {}
                }
            }
        }
    }

    /// [ and ]: an eighth of the size, at least one pixel.
    fn step_brush_size(&mut self, bigger: bool) {
        if self.is_soft(self.tool) {
            let vals = &mut self.tool_brush_mut().vals;
            let s = vals.num("size");
            let step = (s / 8.0).max(1.0);
            let next = if bigger { (s + step).min(super::MAX_SOFT_BRUSH) } else { (s - step).max(1.0) };
            vals.set("size", next);
        } else {
            let cap = self.size_cap();
            let size = self.tool_size_mut();
            let s = *size;
            let step = (s / 8).max(1);
            *size = if bigger { (s + step).min(cap) } else { (s - step).max(1) };
        }
    }
}

/// The keys Paint's letters change to in the Photoshop key set (QA-0176): each action listed here gets these keys,
/// the others keep theirs, and the letters the set gives away (P, J, Q, O, R, D, H) are free.
const PHOTOSHOP: [(&str, Option<(M, Key)>); 11] = [
    ("tool_brush", Some((M::NONE, Key::B))),
    ("tool_pencil", Some((M::SHIFT, Key::B))),
    ("tool_dither", None),
    ("tool_line", None),
    ("tool_rect", Some((M::NONE, Key::U))),
    ("tool_ellipse", Some((M::SHIFT, Key::U))),
    ("tool_gradient", Some((M::SHIFT, Key::G))),
    ("tool_lasso", Some((M::NONE, Key::L))),
    ("tool_text", Some((M::NONE, Key::T))),
    ("grid", None),
    ("tile", None),
];

/// Puts Paint's keys back to Kiln's own (`photoshop` false), or switches to the Photoshop key set. Choosing a set
/// replaces the keys the user gave earlier, and says so in a message, so the button always answers.
pub(super) fn apply_key_set(photoshop: bool) {
    crate::ui::keymap::reset_tab(TAB);
    if photoshop {
        for (id, keys) in PHOTOSHOP {
            let Some(action) = ACTIONS.iter().find(|a| a.id == id) else { continue };
            let keys = keys.map(|(m, k)| KeyboardShortcut::new(m, k));
            if keys != action.keys {
                crate::ui::keymap::set(TAB, action, keys);
            }
        }
    }
    let msg = if photoshop { "Photoshop keys are on: B brush, U rect, L lasso, T text" } else { "Kiln keys are back" };
    crate::modules::notify(crate::modules::Level::Success, msg);
}

/// True when Paint's keys are the Photoshop set (`photoshop`) or Kiln's own (not `photoshop`), for the top bar's buttons.
pub(super) fn key_set_active(photoshop: bool) -> bool {
    PHOTOSHOP.iter().all(|(id, keys)| {
        let Some(action) = ACTIONS.iter().find(|a| a.id == *id) else { return true };
        let want = if photoshop { keys.map(|(m, k)| KeyboardShortcut::new(m, k)) } else { action.keys };
        crate::ui::keymap::keys(TAB, action) == want
    })
}

impl Paint {
    /// Zoom to `zoom` (1.0 is 100 %) about the middle of the canvas area.
    pub(super) fn set_zoom_at_centre(&mut self, zoom: f32) {
        let centre = self.canvas_rect.center();
        self.zoom_at(centre, zoom / self.zoom);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/actions/tests.rs"]
mod tests;
