//! The parts of `Paint`: each owns one kind of state, so a feature touches the part it needs (QA-0256).
use super::*;

/// Timelapse recordings (QA-0205).
pub(super) struct Lapse {
    /// Timelapse recordings by canvas (QA-0205).
    pub(super) timelapse: HashMap<u32, timelapse::Rec>,
    /// The recording being played back in Canvas settings.
    pub(super) replay: Option<timelapse::Replay>,
    /// Timelapse export length: Short (spread frames) or Full.
    pub(super) timelapse_short: bool,
    /// The canvas whose Clear recording was pressed once; the second press clears.
    pub(super) timelapse_clear_armed: Option<u32>,
}

/// Artboards: every canvas side by side on one surface (board.rs).
pub(super) struct Board {
    pub(super) board_on: bool,
    pub(super) board_pos: std::collections::BTreeMap<u32, [i32; 2]>,
    /// The places on the board of the canvases in sight this frame, in board pixels, and the part of a header drag not yet applied.
    pub(super) board_rects: Vec<(u32, ERect)>,
    pub(super) board_acc: egui::Vec2,
    /// The canvas whose name tab the press under way began on.
    pub(super) head_held: Option<u32>,
    /// The view has been set once on the board, so opening another canvas does not move it.
    pub(super) view_set: bool,
    pub(super) sel: super::board_select::Picked,
    /// Every open canvas's place, also of those out of sight.
    pub(super) all_rects: Vec<(u32, ERect)>,
    /// How high the pictures on the boxes of closed groups are against their width, by the group's members.
    pub(super) box_high: Vec<(Vec<u32>, f32)>,
    /// The canvases drawn as one flat picture, for want of memory (`flat_on_board`).
    pub(super) flat: Vec<u32>,
    /// Until when those are composed this frame.
    pub(super) flat_until: Instant,
    /// No canvas is in sight, only nodes and closed groups (inside.rs).
    pub(super) bare: bool,
    /// Goes where the current canvas is: it was picked, or something on it has to be seen.
    pub(super) to_canvas: bool,
    /// Esc was pressed with nothing on the canvas for it to end.
    pub(super) esc_leaves: bool,
    /// The groups gone into, the outermost first (inside.rs).
    pub(super) inside: Vec<super::inside::Level>,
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
    /// Whether the line can be moved this frame (`Stack::held_rulers`), for the drop-down and the bar's tooltip.
    pub(super) sym_held: bool,
    pub(super) bar_rulers: bool,
    pub(super) bar_add_ruler: bool,
}

/// Who had the keys when the last frame ended. egui takes the focus from a field on Esc before the frame starts, and on
/// Enter before the canvas is reached, so by then the field no longer shows that the key was its own.
#[derive(Default)]
pub(super) struct KeysWere {
    /// A text field was being typed in.
    pub(super) field: bool,
    /// A menu or drop-down was open.
    pub(super) popup: bool,
}

/// The pen: pressure readings, its curve and calibration (pen_curve.rs).
pub(super) struct Pen {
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
    /// The Crop tool's frame, waiting for Apply (crop.rs).
    pub(super) crop: Option<crop::Crop>,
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
    /// Which colours go with the brush hue in the Colour dock: 0 pair, 1 near, 2 triad, 3 split.
    pub(super) harmony: usize,
    /// The palette before the last Presets, Clear, Import or Extract replaced it, for the palette's Undo button.
    pub(super) palette_before: Option<Vec<[u8; 3]>>,
    /// The colour of the palette the pointer is dragging in its picker: the drag is one undo step.
    pub(super) dragged: Option<usize>,
    pub(super) extract_n: i32,
    /// The colour wheel's shape, and the HSV it shows (kept so the hue holds while a grey is picked).
    pub(super) wheel: crate::ui::colour::wheel::Shape,
    pub(super) wheel_hsv: crate::ui::colour::wheel::Hsv,
}

impl Colours {
    /// The brush colour (0) or the second colour (1) as a swatch shows it: see-through when it is set to transparent.
    pub(super) fn shown(&self, n: usize) -> Option<[u8; 4]> {
        let [r, g, b] = if n == 0 { self.c1 } else { self.c2 };
        Some([r, g, b, if self.clear[n] { 0 } else { 255 }])
    }
}

/// The canvas view: zoom, pan, turn and flip, and the area it is drawn in (view.rs).
pub(super) struct View {
    pub(super) zoom: f32,
    pub(super) pan: egui::Vec2,
    pub(super) fit_pending: bool,
    /// The pan and zoom `fit` last set: while the view still has them, a changed canvas area (a dock resized or
    /// shown) fits again; otherwise the view keeps the picture in the middle of the area it was in.
    pub(super) fit_state: Option<(egui::Vec2, f32)>,
    pub(super) canvas_rect: ERect,
    /// The open canvas's pixels per inch, for the page guides' millimetres (guides.rs).
    pub(super) dpi: u32,
    /// The canvas shown mirrored left to right, to check a drawing; the picture itself is not changed (QA-0055).
    pub(super) flip_view: bool,
    /// The view turned by this angle in radians about the page centre (QA-0143); only the drawing on screen.
    pub(super) rot: f32,
    /// The open canvas's width while the view is flipped, so screen points map back to the right pixel.
    pub(super) flip_w: Option<f32>,
    /// The canvas size in pixels, kept for the view's turning point.
    pub(super) page_px: egui::Vec2,
}

/// The brush panels: saved brushes, the library, the drop-down and key recording (brush_panel.rs, brush_library.rs).
pub(super) struct BrushPanel {
    /// The Brushes panel: the user's saved brushes, sample strokes by brush setting, the name being typed, and the
    /// last save error.
    pub(super) brushes_mine: brush_panel::Mine,
    /// Favourites and the dragged order of the brushes, Kiln-wide (QA-0191).
    pub(super) brush_shelf: crate::gfx::brush::library::Shelf,
    /// The Brushes dock's search, category and tiles-or-list view.
    pub(super) brush_lib: Option<brush_library::View>,
    pub(super) brush_previews: crate::gfx::brush::samples::Previews,
    /// The sample last shown in the brush drop-down: kept while a slider is dragged (B17).
    pub(super) brush_sample: Option<egui::TextureHandle>,
    pub(super) brush_name: String,
    /// The search and the setting shown in the brush settings (`drops.rs`).
    pub(super) brush_editor: crate::gfx::brush::editor::panel::State,
    /// The pinned brush whose keys are being recorded (pinned.rs).
    pub(super) pin_recording: Option<String>,
}

/// The docks and tool bar: the tool column, Quick access and the panel to show (docks.rs, quick.rs).
pub(super) struct Docks {
    /// The tool column's order (card 226, `tool_column.rs`), and the user's order before "Reset the tool order", which
    /// its menu can bring back (the reset would otherwise lose many drags in one click).
    pub(super) tool_order: tool_column::Column,
    pub(super) tool_order_was: Option<tool_column::Column>,
    /// The Quick access sets (card 227, `quick.rs`), their undo, the set name being typed, and the set just deleted,
    /// which the set menu can bring back.
    pub(super) quick: quick::Quick,
    pub(super) quick_history: crate::ui::history::Steps<quick::Quick>,
    pub(super) quick_renaming: Option<String>,
    pub(super) quick_deleted: Option<(usize, quick::Set)>,
    /// A panel to show and bring to the front at the next frame (docks::show_panel).
    pub(super) want_panel: Option<&'static str>,
    /// The layer (uid) whose Layer effects the user opened from its menu: its Effects tab shows before any effect is
    /// on (`Bodies::shows`).
    pub(super) effects_for: Option<u32>,
}

/// What the Layers list keeps between frames: previews, picked and dragged layers (layer_panel.rs).
pub(super) struct LayerList {
    pub(super) layer_thumbs: crate::gfx::picture::panel::Thumbs,
    /// Layers marked with Ctrl+click for Merge selected (QA-0151), by uid.
    pub(super) layer_marks: std::collections::HashSet<u32>,
    /// The canvas the marks belong to: uids repeat across canvases, so the marks are dropped on a switch.
    pub(super) layer_marks_doc: Option<u32>,
    /// The layer being dragged in the Layers list (QA-0137), by uid.
    pub(super) layer_drag: Option<u32>,
    /// Layer effects being dragged in the Layer effects tab (layer uid, settings): shown on the canvas when the slider
    /// or colour is let go, because each change makes the layer's effects again over the whole canvas (audit B13).
    /// (canvas id, layer uid, settings): uids repeat across canvases.
    pub(super) fx_drag: Option<(u32, u32, layers::Effects)>,
    /// The pointer was over the Layers panel when it was last drawn. The Delete key then means the layer, not its pixels.
    pub(super) under_pointer: bool,
    /// The histograms of what is under the correction layer whose settings show (layer_panel/pages.rs).
    pub(super) under: Option<layer_panel::Under>,
    /// Delete was pressed over the panel: it takes the layer away when it is next drawn.
    pub(super) delete_wanted: bool,
    /// The layer whose name field opens when the panel is next drawn (F2).
    pub(super) rename_wanted: Option<u32>,
    /// What the previews of the batch rename window stand on.
    pub(super) rename_backdrop: layer_panel::rename::Backdrop,
}

/// The canvases: their pictures, their order, reference images and what is being loaded or saved (canvases.rs, loading.rs).
pub(super) struct Canvases {
    /// Image > Duplicate canvas was picked: the menu cannot reach the project's canvases, so the next frame copies it.
    pub(super) copy_wanted: bool,
    pub(super) docs: HashMap<u32, Doc>,
    /// The canvas opened from a game file through Forge's Edit in Paint, the only one written back to it (QA-0104).
    pub(super) linked: Option<u32>,
    /// The canvases that are the sheet of a model, until Kiln closes.
    pub(super) sheets: HashMap<u32, sheets::Sheet>,
    pub(super) cur: Option<u32>,
    /// Every canvas of the file (canvas_button.rs) and the reference images floating over each canvas (references.rs).
    pub(super) open: Vec<u32>,
    /// The shared textures that are this file's canvases: others belong to other files or modules.
    pub(super) own: std::collections::BTreeSet<u32>,
    /// Whether each canvas is blank, and the state of its layers when that was looked at.
    pub(super) looked: std::cell::RefCell<HashMap<u32, (u64, bool)>>,
    /// Restore deleted canvas was asked for.
    pub(super) reopen_wanted: bool,
    /// Where each deleted canvas lay on the board.
    pub(super) was_at: std::collections::BTreeMap<u32, [i32; 2]>,
    /// The Unix second each canvas was last in front.
    pub(super) used: std::collections::BTreeMap<u32, i64>,
    /// Deleted canvases, and those the Undo on the last message brings back (trash.rs).
    pub(super) trash: HashMap<u32, trash::Deleted>,
    pub(super) undo_delete: Vec<u32>,
    pub(super) gallery: gallery::Gallery,
    /// The canvas whose picture in the game has the file's own name (`Paint::game_pictures`).
    pub(super) main: Option<u32>,
    pub(super) refs: HashMap<u32, Vec<references::Reference>>,
    pub(super) refs_shown: bool,
    pub(super) anims: HashMap<u32, QuickAnim>,
    pub(super) thumbs: HashMap<u32, (u32, egui::TextureHandle)>,
    /// Pictures being read on worker threads (B8).
    pub(super) loads: loading::Loads,
    /// Import windows of read pictures, waiting for the open window to close.
    pub(super) imports: std::collections::VecDeque<Dialog>,
    /// Saved layer and mask PNGs by (pixel storage, length, version): a save encodes only what changed (B9).
    pub(super) pngs: packed::Pngs,
    /// Pixels copied ahead for the autosave that comes next (`copy_for_autosave`).
    pub(super) copies: Mutex<HashMap<packed::Key, Arc<Vec<u8>>>>,
    /// The saved layers of canvases not opened yet.
    pub(super) kept: HashMap<u32, Arc<layers::Kept>>,
    /// The file type, JPEG quality, colours and size the Export card opens with: the ones used last.
    pub(super) export_pick: (exporting::Out, u8, file_formats::ExportColour, u32),
    /// Whether an exported booklet keeps every pixel, at the cost of a larger file.
    pub(super) export_lossless: bool,
    /// Whether a booklet's PNG pages go into one ZIP file.
    pub(super) export_zip: bool,
    /// The name typed in the Export card, and the canvas it is for.
    pub(super) export_name: Option<(u32, String)>,
}
impl Canvases {
    /// When canvas `id` was last in front, as a Unix second; 0 when it never was.
    pub(super) fn used_at(&self, id: u32) -> i64 {
        self.used.get(&id).copied().unwrap_or(0)
    }
}
