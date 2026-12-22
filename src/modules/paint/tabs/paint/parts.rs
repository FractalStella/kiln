//! The parts of `Paint`: each owns one kind of state, so a feature touches the part it needs (QA-0256).
use super::*;

/// Timelapse recordings (QA-0205).
pub(super) struct Lapse {
    /// Timelapse recordings by canvas (QA-0205).
    pub(super) timelapse: HashMap<u32, timelapse::Rec>,
    /// The timelapse Replay window, when open.
    pub(super) replay: Option<timelapse::Replay>,
    /// Timelapse export length: Short (spread frames) or Full.
    pub(super) timelapse_short: bool,
    /// Clear recording was pressed once; the second press clears.
    pub(super) timelapse_clear_armed: bool,
}

/// Artboards: every open canvas side by side on one surface (board.rs).
pub(super) struct Board {
    pub(super) board_on: bool,
    pub(super) board_pos: std::collections::BTreeMap<u32, [i32; 2]>,
    /// The open canvases' places on the board this frame, in board pixels, and the part of a header drag not yet applied.
    pub(super) board_rects: Vec<(u32, ERect)>,
    pub(super) board_acc: egui::Vec2,
    /// The view has been set once on the board, so opening another canvas does not move it.
    pub(super) view_set: bool,
}

/// The Text tool: the next layer's look and the layer being typed in (text_edit.rs).
pub(super) struct TextTool {
    /// The Text tool's next layer and the current text layer's look (text_edit.rs): size, font, alignment, line
    /// spacing. `word_auto` keeps the size at a sixteenth of the canvas until the size is set by hand.
    pub(super) word_size: f32,
    pub(super) word_auto: bool,
    pub(super) word_font: u8,
    pub(super) word_align: layers::Align,
    pub(super) word_gap: u32,
    /// The uid of the text layer being typed in, the one the tool bar values were last read from, and whether the
    /// tool bar changed a value, the next edit is an undo step, and the typing box takes focus.
    pub(super) text_edit: Option<u32>,
    pub(super) text_synced: Option<u32>,
    pub(super) text_dirty: bool,
    pub(super) text_fresh: bool,
    pub(super) text_focus: bool,
    pub(super) text_c1: [u8; 4],
}

/// Guides, drawing rulers and symmetry in use, with what is being dragged (guides.rs, aids.rs, symmetry_ui.rs).
pub(super) struct Rules {
    /// Guides by canvas (QA-0186), and the one being dragged.
    pub(super) guides: std::collections::BTreeMap<u32, guides::Guides>,
    pub(super) guide_drag: Option<(guides::Axis, usize)>,
    /// Aid edits made this frame, each with its canvas and the state before it (`aids.rs`).
    pub(super) aid_edits: Vec<(u32, aids::Aid)>,
    pub(super) aid_check: aids::AidCheck,
    /// Drawing rulers saved by canvas before ruler layers (card 229); each canvas's become a ruler layer when it
    /// loads (`load_doc`).
    pub(super) old_rulers: std::collections::BTreeMap<u32, Vec<crate::ui::canvas2d::assist::Ruler>>,
    /// The ruler handle being dragged (ruler layer uid, ruler, point) and what the stroke follows.
    pub(super) assist_drag: Option<(u32, usize, usize)>,
    /// The drawing ruler last pressed on (its canvas, ruler layer uid and place in that layer), which Delete takes away.
    pub(super) assist_picked: Option<(u32, u32, usize)>,
    pub(super) assist_track: Option<crate::ui::canvas2d::assist::Track>,
    /// The symmetry handle being dragged (QA-0187).
    pub(super) sym_drag: Option<symmetry_ui::Grab>,
    pub(super) sym_arm: bool,
    /// The symmetry being edited this frame: the target ruler layer's, read when the frame starts and written back
    /// when it ends (`sym_load`, `sym_store`), so the tool bar and its drop-down edit it without the canvas in hand.
    pub(super) sym: symmetry::Symmetry,
    /// What `sym` was when read, and on which canvas.
    pub(super) sym_was: Option<(u32, symmetry::Symmetry)>,
    pub(super) bar_rulers: bool,
    pub(super) bar_add_ruler: bool,
}

/// The pen: pressure readings, its curve and calibration (pen_curve.rs).
pub(super) struct Pen {
    /// A pen has sent a pressure reading: a press with none yet is the pen touching down, not a mouse click.
    pub(super) pen_seen: bool,
    pub(super) pen_at: Option<(Pos2, std::time::Instant)>,
    pub(super) pressure: Option<f32>,
    pub(super) pen_pressure: bool,
    pub(super) pen_curve: pen_curve::PenCurve,
    pub(super) pen_curve_loaded: bool,
    pub(super) pen_cal: Vec<f32>,
}

/// The selection, its outline, the floating piece and the clipboard (selection.rs, float.rs, lasso.rs).
pub(super) struct Pick {
    pub(super) sel: Option<Rect>,
    pub(super) shape: Option<lasso::Shape>,
    /// Each other canvas's selection, kept while another canvas is current so switching back finds it again.
    pub(super) sels: std::collections::HashMap<u32, (Rect, Option<lasso::Shape>)>,
    /// The canvas `sel` and `shape` belong to, and the canvas taken out to draw this frame (between `sync` and the
    /// end of `ui`): a switch while its owner is out waits for `leave_doc` to finish the stroke first (C12).
    pub(super) sel_of: Option<u32>,
    pub(super) doc_open: Option<u32>,
    /// How a new selection joins the one there is (the buttons of the selection tools; Shift and Alt override it).
    pub(super) sel_mode: lasso::SelMode,
    /// The mode of the selection being drawn, and the selection it joins when the pen lifts.
    pub(super) cur_mode: lasso::SelMode,
    pub(super) sel_base: Option<(Rect, Option<lasso::Shape>)>,
    /// Pixels for Feather, and for Grow and Shrink, in the selection bar.
    pub(super) feather: i32,
    pub(super) resize_by: i32,
    /// The lifted selection that stays floating between drags (see float.rs).
    pub(super) float: Option<Float>,
    /// The free transform box that is up, if any (transform.rs).
    pub(super) xform: Option<transform::Xform>,
    pub(super) outline: Vec<(f32, f32)>,
    pub(super) clip: Option<Img>,
    /// What the system clipboard held just after Paint's last copy (its fingerprint; None when it held no picture):
    /// while it still holds that, Paint's own copy is the newest and is pasted as it is.
    pub(super) clip_mark: Option<u64>,
}

/// The brush colours, recent colours, the palette and the wheel (colours, palette).
pub(super) struct Colours {
    pub(super) c1: [u8; 3],
    pub(super) c2: [u8; 3],
    /// The brush colour and the second colour set to transparent (QA-0045): every tool erases with it. The RGB stays,
    /// so picking the colour again in the wheel brings it back.
    pub(super) clear: [bool; 2],
    pub(super) recent: Vec<[u8; 3]>,
    pub(super) palette: Vec<[u8; 3]>,
    pub(super) hex1: String,
    /// Which colours go with the brush hue in the Colour dock: 0 pair, 1 near, 2 triad, 3 split.
    pub(super) harmony: usize,
    /// The palette before the last Presets, Clear, Import or Extract replaced it, for the palette's Undo button.
    pub(super) palette_before: Option<Vec<[u8; 3]>>,
    pub(super) extract_n: i32,
    /// The colour wheel's shape, and the HSV it shows (kept so the hue holds while a grey is picked).
    pub(super) wheel: crate::theme::colour_wheel::Shape,
    pub(super) wheel_hsv: crate::theme::colour_wheel::Hsv,
}
