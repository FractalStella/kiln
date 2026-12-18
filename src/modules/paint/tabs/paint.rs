use crate::gpu::Gpu;
use crate::modules::*;
#[allow(unused_imports)]
use eframe::egui_wgpu;
use egui::{Color32, Pos2, Rect as ERect, Sense, Stroke as EStroke, pos2, vec2};
use serde::{Deserialize, Serialize};

// The dock frame's margin (theme::dock) is SPACE_M, so the bar starts SPACE_M above and right of the content's top-right corner: flush with the dock's top edge (QA-0160).
// The bar stays clear of the dock's right edge, where the scrollbars sit (QA-0210: its menu button overlapped them).
#[allow(unused_imports)]
use std::{any::Any, path::Path, sync::Arc, sync::Mutex};
use std::{
    cell::Cell,
    collections::HashMap,
    time::{Duration, Instant},
};

mod actions;
mod adjust;
mod adjust_ui;
mod aids;
mod anim;
mod app_file;
mod assist_ui;
mod blurs;
mod board;
mod brush_library;
mod brush_panel;
mod buf;
mod canvas;
mod canvas_tabs;
mod canvases;
mod chrome;
mod colour_panel;
mod copy_out;
mod cursor;
mod dialogs;
mod doc;
mod docks;
mod drops;
mod edit_menu;
mod effects;
mod file_formats;
mod fill;
mod float;
mod gpu_stack;
pub mod gradient;
mod guides;
mod harness;
mod history_panel;
mod import_menu;
mod input;
pub mod lasso;
mod layer_panel;
mod layers;
mod loading;
mod loads;
mod navigator;
pub(crate) mod new_texture;
mod ops;
mod pen_curve;
mod pinned;
mod pressure_panel;
mod preview;
mod quick;
mod quick_panel;
mod quickshape;
mod references;
mod sel_bar;
mod selection;
mod soft;
mod state;
mod status_bar;
mod strokes;
mod symmetry;
mod symmetry_ui;
mod text_edit;
mod timelapse;
mod tip_cursor;
mod tip_picker;
mod tool_bar;
mod tool_column;
mod tool_icons;
mod tools;
mod transform;
mod view;
mod warp;
use anim::{Kind, QuickAnim};
use buf::{PixBuf, Rect};
use canvas::{DrawCb, GpuDoc, Pipes, U};
use float::{Float, Mv};
use ops::Img;
use tool_icons::tool_icon;
use tools::*;

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(Paint::new(gpu, rs))
}

const PUBLISH_DELAY: Duration = Duration::from_millis(120);
const MAX_BRUSH: i32 = 128;
const MAX_SOFT_BRUSH: f32 = 500.0;
/// A canvas not drawn for this long lets go of its GPU layer stack (Board keeps one per canvas otherwise).
const GPU_STACK_IDLE: Duration = Duration::from_secs(10);
const SPRING: Duration = Duration::from_millis(250);
/// How long a freehand stroke must rest before it snaps to the shape it was meant to be (QA-0203).
const HOLD_SNAP: Duration = Duration::from_millis(600);
/// How far, on screen, the pen may drift and still count as resting.
const HOLD_SLOP: f32 = 4.0;
/// How close, in canvas pixels, a Polygon lasso click must be to its first corner to close the shape.
const POLY_CLOSE_PX: f32 = 8.0;
/// How fast a Ctrl+Space drag zooms: the zoom doubles about every 100 points dragged to the right.
const ZOOM_DRAG_RATE: f32 = std::f32::consts::LN_2 / 100.0;
/// One press of Rotate view turns the canvas this far (QA-0143).
const ROTATE_STEP: f32 = std::f32::consts::PI / 12.0;
const ROTATE_TIP: &str =
    "Turn the view to draw at a comfortable angle; the picture does not change. Click turns it right, right-click turns it upright";
const FLIP_TIP: &str = "See the canvas mirrored, to check the drawing; the picture does not change";

struct Doc {
    id: u32,
    buf: PixBuf,
    gpu: GpuDoc,
    rev: u32,
    push_at: Cell<Option<Instant>>,
    stack: layers::Stack,
    /// The all-layers picture on the CPU, composed only when something reads it while the GPU draws the canvas.
    view: Option<PixBuf>,
    /// The part of `view` not composed yet (GPU drawing leaves it for whoever reads `view` next).
    stale: Option<Rect>,
    /// The layers on the GPU (GPU drawing), made on the first frame that uses it.
    layers_gpu: Option<gpu_stack::GpuStack>,
    /// The last frame drew the GPU stack's picture, so `gpu`'s texture missed the changes since.
    shown_on_gpu: bool,
    /// When `show` last drew this canvas (`drop_idle_gpu`).
    shown_at: Option<Instant>,
}

impl Paint {
    fn saved(&self) -> Saved {
        Saved {
            opts: self.opts.clone(),
            c1: self.c1,
            c2: self.c2,
            clear: self.clear,
            recent: self.recent.clone(),
            palette: self.palette.clone(),
            cur: self.cur,
            tool: self.tool,
            wheel: self.wheel,
            brush_tweaks: self.brush_tweaks.clone(),
            open: self.open.clone(),
            board_on: self.board_on,
            board_pos: self.board_pos.clone(),
            refs: self.reference_metas(),
            refs_shown: self.refs_shown,
            guides: self.guides.clone(),
            assist: self.old_rulers.clone(),
        }
    }
}

struct Draw {
    soft: Vec<(symmetry::Aff, (f32, f32), soft::Stroke)>,
    from: (f32, f32),
    raw: (f32, f32),
    tool: Tool,
    x0: i32,
    y0: i32,
    lx: i32,
    ly: i32,
    a: [u8; 4],
    o: [u8; 4],
    new_sel: bool,
    mv: Option<Mv>,
    path: Vec<(f32, f32)>,
    rest_at: (f32, f32),
    rest_since: std::time::Instant,
    snapped: bool,
    /// The options the stroke started with (pressure aside), so switching tools or settings mid-stroke changes nothing.
    eo: Opts,
    /// The stroke's size before pen pressure.
    size: i32,
    /// A Select or Lasso drag inside the selection moves its outline, not the pixels: where it was.
    sel_from: Option<(Rect, Option<lasso::Shape>)>,
}
/// A fingerprint of a clipboard picture, to tell whether the clipboard still holds the one it held before.
fn clip_print(w: usize, h: usize, d: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut s = std::collections::hash_map::DefaultHasher::new();
    (w, h, d).hash(&mut s);
    s.finish()
}
/// A brush `size` as pen `pressure` (when it sets the size) makes it: a quarter of it at the lightest touch.
fn pressed(size: i32, pressure: Option<f32>) -> i32 {
    match pressure {
        Some(p) => ((size as f32 * (0.25 + 0.75 * p.clamp(0.0, 1.0))).round() as i32).max(1),
        None => size,
    }
}
/// Puts a picked-up piece at (nx, ny) over the picture as it was when the drag began, clearing where it came from
/// unless it is a copy. Returns the piece's lasso shape at its new place, if it has one.
fn place_moved(buf: &mut PixBuf, m: &Mv, nx: i32, ny: i32, wrap: bool) -> Option<lasso::Shape> {
    buf.revert();
    // The layer as it was without the piece, so a piece carried again leaves no new hole behind it.
    float::restore(buf, &m.base, Rect::new(m.sx, m.sy, m.fl.w, m.fl.h));
    match &m.shaped {
        Some(shape) => {
            lasso::stamp(buf, &m.fl, nx, ny);
            Some(shape.moved_to(nx, ny))
        }
        None => {
            blit(buf, &m.fl, nx, ny, false, wrap);
            None
        }
    }
}
enum Drag {
    /// Move on a folder (audit D19): its layers move together on release, as one undo step.
    Folder {
        from: (i32, i32),
        to: (i32, i32),
    },
    Pan {
        start: Pos2,
        pan0: egui::Vec2,
    },
    /// Ctrl+Space drag (QA-0090): zooms about where the drag started, right to zoom in, left to zoom out.
    Zoom {
        anchor: Pos2,
        zoom0: f32,
    },
    /// Shift+Space drag (QA-0175): turns the view about the middle of the canvas, following the pointer's angle.
    Turn {
        centre: Pos2,
        angle0: f32,
        rot0: f32,
    },
    Pick(u8),
    Draw(Draw),
    /// Alt + right drag (QA-0177): sideways sizes the tip, up and down sets the brush's opacity. A press let go
    /// without moving still picks the second colour, as Alt + right click did before.
    Size {
        start: Pos2,
        at: (i32, i32),
        size0: f32,
        opacity0: Option<f32>,
        moved: bool,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum ResizeMode {
    Smooth,
    Scale,
    Crop,
}
enum Dialog {
    New(Box<new_texture::Form>),
    /// `anchor` is the 3x3 cell the picture keeps when cropping: (0, 0) top-left, (1, 1) centre.
    Resize {
        w: i32,
        h: i32,
        mode: ResizeMode,
        anchor: (i32, i32),
    },
    Rename {
        id: u32,
        name: String,
    },
    Delete {
        id: u32,
    },
    Import {
        name: String,
        img: Img,
        into: bool,
        w: i32,
        h: i32,
        /// The layers of an opened layered file, kept when it opens as a canvas at its own size.
        layered: Option<Box<(layers::Stack, PixBuf)>>,
        /// Bicubic scaling; off is nearest-neighbour.
        smooth: bool,
        /// The print size and linear-data mark the file carries, for a new canvas made from it.
        tags: Option<crate::modules::PictureTags>,
    },
    Export {
        name: String,
        fmt: file_formats::ExportFmt,
        quality: u8,
        colour: file_formats::ExportColour,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    opts: Opts,
    c1: [u8; 3],
    c2: [u8; 3],
    /// The brush colour and the second colour set to transparent (QA-0045): painting with it erases.
    clear: [bool; 2],
    recent: Vec<[u8; 3]>,
    palette: Vec<[u8; 3]>,
    cur: Option<u32>,
    tool: Tool,
    /// The shape inside the colour wheel's hue ring.
    wheel: crate::theme::colour_wheel::Shape,
    /// Settings changed on a brush since it was picked, by brush uuid (QA-0088), so each brush keeps its own.
    brush_tweaks: std::collections::BTreeMap<String, crate::gfx::brush::model::Brush>,
    /// The canvases with a tab, in order (QA-0121).
    open: Vec<u32>,
    /// The board: open canvases side by side on one surface (board.rs), and where each lies on it.
    board_on: bool,
    board_pos: std::collections::BTreeMap<u32, [i32; 2]>,
    /// Reference images by canvas (QA-0121); the pictures are the `refs/` files.
    refs: std::collections::BTreeMap<u32, Vec<references::RefMeta>>,
    refs_shown: bool,
    /// Guides by canvas (QA-0186).
    guides: std::collections::BTreeMap<u32, guides::Guides>,
    /// Drawing rulers by canvas (QA-0196), from before ruler layers (card 229): kept until each canvas loads.
    assist: std::collections::BTreeMap<u32, Vec<crate::ui::canvas2d::assist::Ruler>>,
}
fn default_palette() -> Vec<[u8; 3]> {
    ops::palette_presets()[0].1.iter().filter_map(|h| ops::hex2rgb(h)).collect()
}
impl Default for Saved {
    fn default() -> Self {
        Self {
            opts: Opts::default(),
            c1: [0xe8, 0xde, 0xc4],
            c2: [0x25, 0x1f, 0x19],
            clear: [false; 2],
            recent: vec![],
            palette: default_palette(),
            cur: None,
            tool: Tool::Brush,
            wheel: Default::default(),
            brush_tweaks: Default::default(),
            open: vec![],
            board_on: false,
            board_pos: Default::default(),
            refs: Default::default(),
            refs_shown: true,
            guides: Default::default(),
            assist: Default::default(),
        }
    }
}

pub struct Paint {
    wanted_history: Option<bool>,
    gpu: Gpu,
    srgb_target: bool,
    docs: HashMap<u32, Doc>,
    /// The canvas opened from a game file through Forge's Edit in Paint, the only one written back to it (QA-0104).
    linked: Option<u32>,
    cur: Option<u32>,
    /// The canvases with a tab (canvas_tabs.rs) and the reference images floating over each canvas (references.rs).
    open: Vec<u32>,
    board_on: bool,
    board_pos: std::collections::BTreeMap<u32, [i32; 2]>,
    /// The open canvases' places on the board this frame, in board pixels, and the part of a header drag not yet applied.
    board_rects: Vec<(u32, ERect)>,
    board_acc: egui::Vec2,
    /// The view has been set once on the board, so opening another canvas does not move it.
    view_set: bool,
    refs: HashMap<u32, Vec<references::Reference>>,
    refs_shown: bool,
    tool: Tool,
    opts: Opts,
    c1: [u8; 3],
    c2: [u8; 3],
    /// The brush colour and the second colour set to transparent (QA-0045): every tool erases with it. The RGB stays,
    /// so picking the colour again in the wheel brings it back.
    clear: [bool; 2],
    /// Where the copy of the picture a selection drag began in lies, so it counts as the middle copy (3x3 preview).
    tile_off: (i32, i32),
    /// A pen has sent a pressure reading: a press with none yet is the pen touching down, not a mouse click.
    pen_seen: bool,
    pen_at: Option<(Pos2, std::time::Instant)>,
    /// The pointer is over the canvas, so the Back button (pen, mouse, Alt+Left) undoes instead of leaving Paint.
    back_undoes: bool,
    /// The pointer button that started the drag in progress.
    drag_button: Option<egui::PointerButton>,
    /// The Navigator's picture, kept while the canvas does not change: (doc id, revision, texture).
    nav_tex: Option<(u32, u32, usize, egui::TextureHandle)>,
    /// Timelapse recordings by canvas (QA-0205).
    timelapse: HashMap<u32, timelapse::Rec>,
    /// The timelapse Replay window, when open.
    replay: Option<timelapse::Replay>,
    /// Timelapse export length: Short (spread frames) or Full.
    timelapse_short: bool,
    /// Clear recording was pressed once; the second press clears.
    timelapse_clear_armed: bool,
    /// Which colours go with the brush hue in the Colour dock: 0 pair, 1 near, 2 triad, 3 split.
    harmony: usize,
    recent: Vec<[u8; 3]>,
    palette: Vec<[u8; 3]>,
    hex1: String,
    zoom: f32,
    pan: egui::Vec2,
    fit_pending: bool,
    /// The pan and zoom `fit` last set: while the view still has them, a changed canvas area (a dock resized or
    /// shown) fits again; otherwise the view keeps the picture in the middle of the area it was in.
    fit_state: Option<(egui::Vec2, f32)>,
    canvas_rect: ERect,
    drag: Option<Drag>,
    sel: Option<Rect>,
    shape: Option<lasso::Shape>,
    /// Each other canvas's selection, kept while another canvas is current so switching back finds it again.
    sels: std::collections::HashMap<u32, (Rect, Option<lasso::Shape>)>,
    /// The canvas `sel` and `shape` belong to, and the canvas taken out to draw this frame (between `sync` and the
    /// end of `ui`): a switch while its owner is out waits for `leave_doc` to finish the stroke first (C12).
    sel_of: Option<u32>,
    doc_open: Option<u32>,
    /// How a new selection joins the one there is (the buttons of the selection tools; Shift and Alt override it).
    sel_mode: lasso::SelMode,
    /// The mode of the selection being drawn, and the selection it joins when the pen lifts.
    cur_mode: lasso::SelMode,
    sel_base: Option<(Rect, Option<lasso::Shape>)>,
    /// Pixels for Feather, and for Grow and Shrink, in the selection bar.
    feather: i32,
    resize_by: i32,
    /// The lifted selection that stays floating between drags (see float.rs).
    float: Option<Float>,
    /// The free transform box that is up, if any (transform.rs).
    xform: Option<transform::Xform>,
    outline: Vec<(f32, f32)>,
    /// The Text tool's next layer and the current text layer's look (text_edit.rs): size, font, alignment, line
    /// spacing. `word_auto` keeps the size at a sixteenth of the canvas until the size is set by hand.
    word_size: f32,
    word_auto: bool,
    word_font: u8,
    word_align: layers::Align,
    word_gap: u32,
    /// The uid of the text layer being typed in, the one the tool bar values were last read from, and whether the
    /// tool bar changed a value, the next edit is an undo step, and the typing box takes focus.
    text_edit: Option<u32>,
    text_synced: Option<u32>,
    text_dirty: bool,
    text_fresh: bool,
    text_focus: bool,
    text_c1: [u8; 4],
    clip: Option<Img>,
    /// What the system clipboard held just after Paint's last copy (its fingerprint; None when it held no picture):
    /// while it still holds that, Paint's own copy is the newest and is pasted as it is.
    clip_mark: Option<u64>,
    /// The soft brush's tip edge for the cursor, with what it was made from, so it is found again only when the tip changes.
    tip_cursor: Option<(TipKey, Vec<(f32, f32)>)>,
    mouse: Option<(i32, i32)>,
    rng: u32,
    extract_n: i32,
    /// The palette before the last Presets, Clear, Import or Extract replaced it, for the palette's Undo button.
    palette_before: Option<Vec<[u8; 3]>>,
    /// The adjustments' and filters' settings, and the one whose window is open with its live preview (adjust_ui.rs).
    adjust: adjust::Params,
    live: Option<adjust_ui::Live>,
    /// Guides by canvas (QA-0186), and the one being dragged.
    guides: std::collections::BTreeMap<u32, guides::Guides>,
    guide_drag: Option<(guides::Axis, usize)>,
    /// Aid edits made this frame, each with its canvas and the state before it (`aids.rs`).
    aid_edits: Vec<(u32, aids::Aid)>,
    aid_check: aids::AidCheck,
    /// Drawing rulers saved by canvas before ruler layers (card 229); each canvas's become a ruler layer when it
    /// loads (`load_doc`).
    old_rulers: std::collections::BTreeMap<u32, Vec<crate::ui::canvas2d::assist::Ruler>>,
    /// The ruler handle being dragged (ruler layer uid, ruler, point) and what the stroke follows.
    assist_drag: Option<(u32, usize, usize)>,
    /// The drawing ruler last pressed on (its canvas, ruler layer uid and place in that layer), which Delete takes away.
    assist_picked: Option<(u32, u32, usize)>,
    assist_track: Option<crate::ui::canvas2d::assist::Track>,
    /// The symmetry handle being dragged (QA-0187).
    sym_drag: Option<symmetry_ui::Grab>,
    sym_arm: bool,
    /// The symmetry being edited this frame: the target ruler layer's, read when the frame starts and written back
    /// when it ends (`sym_load`, `sym_store`), so the tool bar and its drop-down edit it without the canvas in hand.
    sym: symmetry::Symmetry,
    /// What `sym` was when read, and on which canvas.
    sym_was: Option<(u32, symmetry::Symmetry)>,
    bar_rulers: bool,
    bar_add_ruler: bool,
    anims: HashMap<u32, QuickAnim>,
    dialog: Option<Dialog>,
    thumbs: HashMap<u32, (u32, egui::TextureHandle)>,
    /// Layer previews by (canvas id, layer uid), with the pixel version they show and when they were made.
    layer_thumbs: HashMap<(u32, u32), layer_panel::Thumb>,
    /// Pictures being read on worker threads (B8).
    loads: loading::Loads,
    /// Saved layer and mask PNGs by (pixel storage, length, version): a save encodes only what changed (B9).
    pngs: Mutex<HashMap<(usize, usize, u64), Vec<u8>>>,
    /// Layers marked with Ctrl+click for Merge selected (QA-0151), by uid.
    layer_marks: std::collections::HashSet<u32>,
    /// The canvas the marks belong to: uids repeat across canvases, so the marks are dropped on a switch.
    layer_marks_doc: Option<u32>,
    /// The layer being dragged in the Layers list (QA-0137), by uid.
    layer_drag: Option<u32>,
    /// The Brushes panel: the user's saved brushes, sample strokes by brush setting, the name being typed, and the
    /// last save error.
    brushes_mine: brush_panel::Mine,
    /// Favourites and the dragged order of the brushes, Kiln-wide (QA-0191).
    brush_shelf: crate::gfx::brush::library::Shelf,
    /// The tool column's order (card 226, `tool_column.rs`), and the user's order before "Reset the tool order", which
    /// its menu can bring back (the reset would otherwise lose many drags in one click).
    tool_order: tool_column::Column,
    tool_order_was: Option<tool_column::Column>,
    /// The Quick access sets (card 227, `quick.rs`), the set name being typed, and the set just deleted, which the
    /// set menu can bring back.
    quick: quick::Quick,
    quick_renaming: Option<String>,
    quick_deleted: Option<(usize, quick::Set)>,
    /// The Brushes dock's search, category and tiles-or-list view.
    brush_lib: Option<brush_library::View>,
    brush_previews: brush_panel::Previews,
    /// The sample last shown in the brush drop-down: kept while a slider is dragged (B17).
    brush_sample: Option<egui::TextureHandle>,
    brush_name: String,
    brush_error: Option<String>,
    /// The section the brush settings drop-down shows (`drops.rs`); None is the first.
    brush_pop: Option<&'static str>,
    /// The tool bar drop-down that is open and the button it hangs under, and whether that button was drawn this
    /// frame (the drop-down closes once it is not).
    drop: Option<(drops::Drop, egui::Rect)>,
    drop_seen: bool,
    /// Each brush's own changed settings (QA-0088), see `Saved::brush_tweaks`.
    brush_tweaks: std::collections::BTreeMap<String, crate::gfx::brush::model::Brush>,
    /// The current brush's new stored version, when the Brushes module changed it while Paint holds changes to it (QA-0241).
    brush_changed: Option<crate::gfx::brush::model::Brush>,
    /// The paint a wet brush that is not cleaned still holds from its last stroke, with its brush's id (QA-0165).
    wet_carry: Option<(String, crate::gfx::brush::wet::Carry)>,
    /// Paper left wet by watercolour strokes that bled, with the canvas it is on (QA-0208, wet on wet).
    damp: (Option<u32>, crate::gfx::brush::wet::Damp),
    /// The brush in use before a pinned brush was picked, for the Brush button to go back to.
    before_pin: Option<String>,
    /// The pinned brush whose keys are being recorded (pinned.rs).
    pin_recording: Option<String>,
    /// Where the Clone stamp and Healing brush copy from (set with Ctrl+click), and how far that is from the pen once a
    /// stroke has begun, which an aligned stamp keeps for the next stroke (QA-0188).
    clone_src: Option<(i32, i32)>,
    clone_off: Option<(i32, i32)>,
    /// The status bar's message: a warning unless it is `status_note`, set by `note` for news of a thing done.
    status: String,
    status_note: String,
    start: Instant,
    ev_cursor: u64,
    pressure: Option<f32>,
    pen_pressure: bool,
    pen_curve: pen_curve::PenCurve,
    pen_curve_loaded: bool,
    pen_cal: Vec<f32>,
    spring: Option<(Tool, Instant, bool)>,
    /// The tool the canvas pointer last showed, and when it changed while over the canvas (its name shows a moment).
    cursor_tool: String,
    tool_flash: Option<Instant>,
    queued: Vec<&'static str>,
    shortcuts: crate::ui::shortcuts_window::ShortcutsWindow,
    /// The colour wheel's shape, and the HSV it shows (kept so the hue holds while a grey is picked).
    wheel: crate::theme::colour_wheel::Shape,
    wheel_hsv: crate::theme::colour_wheel::Hsv,
    shift_held: bool,
    fine: Option<(f32, f32)>,
    /// How fast the hand moves (`ui::pointer::Pointer::speed`), read once per frame for brushes that follow speed.
    pace: f32,
    line_from: Option<(f32, f32)>,
    kept: HashMap<u32, (serde_json::Value, Vec<Vec<u8>>)>,
    /// The file type and JPEG quality the Export window opens with: the ones used last.
    export_pick: (file_formats::ExportFmt, u8, file_formats::ExportColour),
    game: preview::GamePreview,
    /// A panel to show and bring to the front at the next frame (docks::show_panel).
    want_panel: Option<&'static str>,
    /// The layer (uid) whose Layer effects the user opened from its menu: its Effects tab shows before any effect is
    /// on (`Bodies::shows`).
    effects_for: Option<u32>,
    /// Layer effects being dragged in the Layer effects tab (layer uid, settings): shown on the canvas when the slider
    /// or colour is let go, because each change makes the layer's effects again over the whole canvas (audit B13).
    /// (canvas id, layer uid, settings): uids repeat across canvases.
    fx_drag: Option<(u32, u32, layers::Effects)>,
    /// The canvas shown mirrored left to right, to check a drawing; the picture itself is not changed (QA-0055).
    flip_view: bool,
    /// The view turned by this angle in radians about the canvas centre (QA-0143); only the drawing on screen.
    rot: f32,
    /// The open canvas's width while the view is flipped, so screen points map back to the right pixel.
    flip_w: Option<f32>,
    /// The canvas size in pixels, kept for the view's turning point.
    page_px: egui::Vec2,
}

/// Dock sizes: narrower than DOCK_MIN_W would cut off buttons and text, so a drag cannot go below it (QA-0154).
const DOCK_W: f32 = 260.0;
const DOCK_MIN_W: f32 = 256.0;
const DOCK_MAX_W: f32 = 420.0;

/// What the cursor's tip edge was made from: the tip's name and picture size, its type and hardness.
type TipKey = (String, u64, usize, u32);
use crate::ui::egui_util::rgb as c32;
fn rgba(c: [u8; 3]) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}
type Copy2 = (symmetry::Aff, (f32, f32));
/// The symmetry in force on `doc`: its shown ruler layers' (card 229).
fn sym_of(doc: &Doc) -> symmetry::Sym {
    symmetry::Sym::of(&doc.stack.symmetry(), doc.buf.w as f32, doc.buf.h as f32)
}
fn copies(o: &Opts, sym: symmetry::Sym, w: f32, h: f32) -> Vec<Copy2> {
    let mut shifts: Vec<(f32, f32)> = vec![(0.0, 0.0)];
    if o.wrap {
        for x in [-w, 0.0, w] {
            for y in [-h, 0.0, h] {
                if (x, y) != (0.0, 0.0) {
                    shifts.push((x, y));
                }
            }
        }
    }
    let mut all = vec![];
    for f in sym.copies() {
        for s in &shifts {
            all.push((f, *s));
        }
    }
    all
}
/// The pen's lean (QA-0145): upright for a mouse or a pen without tilt.
fn pen_lean() -> crate::platform::tablet::Lean {
    crate::platform::tablet::tilt().unwrap_or_default()
}
/// The lean for a symmetry copy of the stroke: its direction turns or flips with the copy.
fn leaned(l: crate::platform::tablet::Lean, copy: symmetry::Aff) -> crate::platform::tablet::Lean {
    crate::platform::tablet::Lean { az: copy.dir(l.az), ..l }
}
fn mirrored(p: (f32, f32), copy: symmetry::Aff, shift: (f32, f32)) -> (f32, f32) {
    let q = copy.apply(p);
    (q.0 + shift.0, q.1 + shift.1)
}
fn is_img_ext(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e))
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/paint/tabs/paint/tests.rs"]
mod tests;

fn parse_palette(t: &str) -> Vec<[u8; 3]> {
    let mut out = vec![];
    for ln in t.lines() {
        let l = ln.trim();
        if l.is_empty() || l.starts_with("GIMP") || l.starts_with("Name") || l.starts_with("Columns") {
            continue;
        }
        let nums: Vec<&str> = l.split_whitespace().take(3).collect();
        if nums.len() == 3 && nums.iter().all(|n| n.parse::<u8>().is_ok()) {
            out.push([nums[0].parse().unwrap(), nums[1].parse().unwrap(), nums[2].parse().unwrap()]);
            continue;
        }
        // A hex colour is the line's first word, whole: RRGGBB, or AARRGGBB as some palette files write it. Comment
        // lines are skipped, so words in them that look like hex do not become colours.
        if l.starts_with(';') || l.starts_with("//") || l.starts_with("# ") || l == "#" {
            continue;
        }
        let word = l.split_whitespace().next().unwrap_or("").trim_start_matches('#');
        if !word.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        // All ASCII now, so slicing by bytes is safe.
        let hex = match word.len() {
            6 => word,
            8 => &word[2..],
            _ => continue,
        };
        if let Some(c) = ops::hex2rgb(hex) {
            out.push(c);
        }
    }
    out
}

impl Tab for Paint {
    fn claims_new_key(&self) -> bool {
        true
    }
    fn undo_step(&mut self, redo: bool) -> bool {
        self.wanted_history = Some(redo);
        true
    }
    fn forge_files(&mut self, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        let Some(doc) = self.cur.and_then(|id| self.docs.get(&id)) else { return vec![] };
        let (w, h, flat) = (doc.buf.w as u32, doc.buf.h as u32, doc.stack.flat(&doc.buf));
        let tags = cx.shared.texture(doc.id).map(|t| t.tags).unwrap_or_default();
        vec![crate::auto_export::ForgeFile::later("sprites", format!("{stem}.png"), move || {
            crate::imgfmt::png_tagged(w, h, &flat, tags).unwrap_or_default()
        })]
    }
    fn id(&self) -> &'static str {
        actions::TAB
    }
    fn actions(&self) -> &'static [crate::ui::actions::Action] {
        &actions::ACTIONS
    }
    fn run(&mut self, action: &crate::ui::actions::Action, _cx: &mut TabCtx) {
        self.queued.push(action.id);
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.shell_menus(ui);
    }
    fn has_file_items(&self) -> bool {
        true
    }
    fn file_items(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        self.shell_file_items(ui, cx);
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        self.shell_bar_end(ui, cx);
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "paint_layer_name");
        }
        let ctx = ui.ctx().clone();
        // One type scale and control size for all of Paint's chrome (docs/design.md, Redesign system).
        crate::theme::chrome_scale(ui.style_mut());
        self.shortcuts.show(&ctx, "Paint shortcuts", actions::TAB, &actions::ACTIONS);
        self.consume_shared_events(cx);
        self.board_pick(ui);
        let mut doc = self.sync(cx);
        self.sym_load(doc.as_ref());
        self.doc_open = doc.as_ref().map(|d| d.id);
        self.timelapse_capture(cx);
        self.place_on_board(cx);
        self.xform_check(doc.as_mut());
        self.run_queued(doc.as_mut());
        self.run_pinned(&ctx, doc.as_mut());
        // Ctrl+N adds a canvas to the project, as painting apps do (Tab::claims_new_key); Esc on the window keeps the
        // canvas that was open.
        // Exact match, as the shell's take_key: Ctrl+Shift+N stays free.
        let cmd = egui::Modifiers::COMMAND;
        if self.dialog.is_none() && ctx.input_mut(|i| i.modifiers.matches_exact(cmd) && i.consume_key(cmd, egui::Key::N)) {
            self.new_dialog(cx);
        }
        self.thumbs(&ctx, cx);
        if let Some(p) = crate::ui::files::take("paint_img") {
            self.start_import(&p);
        }
        self.take_imports(&mut doc);
        self.take_loads(&mut doc, cx, &ctx);
        if let Some(p) = crate::ui::files::take(references::PICK_KEY) {
            self.add_reference(&p);
        }
        let hidden = crate::ui::dock::adaptive::tab_hides(&ctx);
        // Docked panels touch each other and the window edges, each outlined (docs/design.md, QA-0007).
        // Paint's menus and Export are in the shell's top bar (Tab::menus, Tab::bar_end); no menu bar row of its own.
        self.take_wanted_history(&mut doc);
        if doc.is_some() {
            crate::theme::edge_bar(ui, "paint_tool_bar", true, |ui| self.tool_bar(ui, &mut doc));
        }
        let here = match (doc.as_mut(), self.mouse) {
            (Some(d), Some((x, y))) if x >= 0 && y >= 0 && x < d.buf.w && y < d.buf.h => Some(((x, y), d.seen(x, y))),
            _ => None,
        };
        crate::theme::edge_bar(ui, "paint_status", false, |ui| self.status_bar(ui, doc.as_ref(), here));
        if !hidden {
            egui::Panel::left("paint_tools")
                .exact_size(crate::theme::rail_width(&ctx, "paint_tools"))
                .resizable(false)
                .frame(crate::theme::flush_dock())
                .show(ui, |ui| self.tool_column(ui));
        }
        // Screenshots of the built-in templates (dev builds only): KILN_PAINT_TEMPLATE names the one to show.
        #[cfg(feature = "dev")]
        if let Some(w) = std::env::var("KILN_PAINT_TEMPLATE").ok().and_then(|n| docks::presets().into_iter().find(|w| w.name == n)) {
            self.apply_layout(&ctx, &w.layout);
        }
        // The docks stay with no canvas open: Colour and Brushes still work, the others say how to get a canvas.
        self.docks_ui(ui, cx, &mut doc, hidden);
        let empty = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                self.canvas_tabs_row(ui, cx);
                let empty = self.canvas_ui(ui, &mut doc);
                self.board_ui(ui, cx);
                empty
            })
            .inner;
        match empty {
            Some(0) => self.new_dialog(cx),
            Some(_) => crate::ui::files::pick("paint_img", || {
                crate::ui::files::Dialog::new()
                    .add_filter("Images", &crate::imgfmt::EXTS)
                    .add_filter("Layered images", &file_formats::LAYERED)
            }),
            None => {}
        }
        self.references_ui(&ctx);
        self.adjust_window(&ctx, &mut doc);
        self.fx_drag_settle(&ctx, &mut doc);
        self.xform_tick(&ctx);
        self.xform_settle(ctx.input(|i| i.pointer.any_down()));
        if let Some(d) = doc.as_mut() {
            self.xform_paint(d);
        }
        self.sel_bar(&ctx, &mut doc);
        self.zoom_pill(&ctx, doc.as_ref());
        self.text_ui(&ctx, &mut doc);
        self.pen_curve_load(&ctx);
        self.dialogs(&ctx, cx, &mut doc);
        if let Some(d) = doc.as_mut() {
            self.sym_store(d);
            // Layer changes become one undo step each, a slider drag when the pointer is let go.
            d.stack.track(!ctx.input(|i| i.pointer.any_down()));
            self.flush_aids(d);
            d.stack.forget_lost(&d.buf);
        }
        if let Some(mut d) = doc {
            if self.cur != Some(d.id) {
                self.leave_doc(&mut d);
                // A drag or transform the switch finished files its selection on the canvas it was made on.
                self.flush_aids(&mut d);
            }
            self.docs.insert(d.id, d);
        }
        self.doc_open = None;
    }
    fn open_asset_file(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        // Read on a worker (B8); `take_loads` makes the canvas, or says why it could not.
        if !is_img_ext(p) || !p.is_file() {
            return false;
        }
        // Until it is read, writing back must not take the canvas opened from the game before.
        self.linked = None;
        self.start_load(p, loading::Want::Asset);
        true
    }
    fn asset_bytes(&mut self, ext: &str, cx: &mut TabCtx) -> Option<anyhow::Result<Vec<u8>>> {
        use anyhow::Context as _;
        if ext != "png" {
            return None;
        }
        let made = self.linked.context("this canvas was not opened from the game").and_then(|id| {
            let doc = self.docs.get(&id).context("the canvas opened from the game was closed")?;
            let tags = cx.shared.texture(id).map(|t| t.tags).unwrap_or_default();
            crate::imgfmt::png_tagged(doc.buf.w as u32, doc.buf.h as u32, &doc.stack.flat(&doc.buf), tags)
        });
        Some(made)
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if is_img_ext(p) || file_formats::is_layered(p) {
            self.start_import(p);
            true
        } else {
            false
        }
    }
    fn started_new(&mut self, cx: &mut TabCtx) {
        if !cx.shared.textures.is_empty() {
            crate::modules::notify(
                crate::modules::Level::Info,
                "The canvases stay open: another open module uses them. Close it first for an empty file",
            );
        }
        self.new_dialog(cx);
    }
    /// Counts every change `save_entries` would write, so the unsaved and autosave checks never encode a big
    /// canvas's layers to find out (QA-0122).
    fn revision(&self) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_vec(&self.saved()).unwrap_or_default().hash(&mut h);
        let mut anims: Vec<_> = self.anims.iter().collect();
        anims.sort_by_key(|(id, _)| **id);
        for (id, a) in anims {
            (id, serde_json::to_vec(a).unwrap_or_default(), a.graph_json().map(|g| g.to_string())).hash(&mut h);
        }
        let mut docs: Vec<_> = self.docs.values().collect();
        docs.sort_by_key(|d| d.id);
        for d in docs {
            d.id.hash(&mut h);
            d.stack.revision(&d.buf, &mut h);
        }
        self.timelapse_revision(&mut h);
        let mut kept: Vec<_> = self.kept.iter().collect();
        kept.sort_by_key(|(id, _)| **id);
        for (id, (meta, pictures)) in kept {
            (id, meta.to_string(), pictures.iter().map(Vec::len).collect::<Vec<_>>()).hash(&mut h);
        }
        Some(h.finish().max(1))
    }
    fn save_entries(&self, cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        // An open adjustment's preview is not saved: its canvas is saved as it was before the window opened.
        let held: HashMap<u32, PixBuf> = self.docs.values().filter_map(|d| Some((d.id, self.unpreviewed(d)?))).collect();
        for d in self.docs.values() {
            if d.push_at.get().is_some() {
                let flat = match (&d.view, held.get(&d.id)) {
                    (_, Some(b)) => d.stack.flat(b),
                    (Some(view), None) if d.buf.dirty.is_none() && d.stale.is_none() && !d.stack.simple() => view.px.clone(),
                    _ => d.stack.flat(&d.buf),
                };
                cx.shared.update_texture(d.id, d.buf.w as u32, d.buf.h as u32, flat);
                d.push_at.set(None);
            }
        }
        let saved = self.saved();
        let ref_files = self.reference_files();
        let mut anims: Vec<serde_json::Value> = self
            .anims
            .iter()
            .filter_map(|(id, a)| {
                Some(serde_json::json!({"tex": id, "name": cx.shared.texture(*id)?.name, "quick": a, "graph": a.graph_json()}))
            })
            .collect();
        anims.sort_by_key(|v| v["tex"].as_u64());
        let mut out = vec![
            ("state.json".into(), serde_json::to_vec_pretty(&saved).unwrap_or_default()),
            ("anims.json".into(), serde_json::to_vec_pretty(&serde_json::json!({"version": 1, "animations": anims})).unwrap_or_default()),
        ];
        out.extend(ref_files);
        out.extend(self.timelapse_files());
        let mut all: std::collections::BTreeMap<u32, (serde_json::Value, Vec<Vec<u8>>)> =
            self.kept.iter().map(|(id, v)| (*id, v.clone())).collect();
        let mut used = std::collections::HashSet::new();
        for (id, d) in &self.docs {
            match Self::save_stack(&self.pngs, &d.stack, held.get(id).unwrap_or(&d.buf), Some(&mut used)) {
                Ok(Some(made)) => {
                    all.insert(*id, made);
                }
                Ok(None) => {
                    all.remove(id);
                }
                // The layers saved last time stay: an empty picture in place of one would lose that layer.
                Err(e) => crate::modules::notify(
                    crate::modules::Level::Error,
                    format!("Paint could not save the layers of a canvas, so their last saved state is kept: {e}"),
                ),
            }
        }
        self.pngs.lock().unwrap_or_else(|e| e.into_inner()).retain(|k, _| used.contains(k));
        for (id, (meta, pictures)) in all {
            out.push((format!("layers/{id}.json"), serde_json::to_vec(&meta).unwrap_or_default()));
            for (k, png) in pictures.into_iter().enumerate() {
                out.push((format!("layers/{id}_{k}.png"), png));
            }
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        self.docs.clear();
        self.thumbs.clear();
        self.anims.clear();
        self.kept.clear();
        self.reset_view_state();
        self.load_timelapse(e);
        for (name, bytes) in e {
            let Some(id) = name.strip_prefix("layers/").and_then(|n| n.strip_suffix(".json")).and_then(|n| n.parse::<u32>().ok()) else {
                continue;
            };
            let Some(meta) = crate::project::parse::<serde_json::Value>(bytes) else { continue };
            let pictures: Vec<Vec<u8>> = (0..).map_while(|k| e.get(&format!("layers/{id}_{k}.png")).cloned()).collect();
            self.kept.insert(id, (meta, pictures));
        }
        if let Some(s) = e.get("state.json").and_then(|b| crate::project::parse::<Saved>(b)) {
            self.opts = s.opts;
            self.set_color(1, s.c1);
            self.set_color(2, s.c2);
            self.clear = s.clear;
            self.recent = s.recent;
            self.palette = s.palette;
            self.palette_before = None;
            self.cur = s.cur;
            self.tool = s.tool;
            self.wheel = s.wheel;
            self.brush_tweaks = s.brush_tweaks;
            self.open = s.open;
            self.board_on = s.board_on;
            self.board_pos = s.board_pos;
            self.refs_shown = s.refs_shown;
            self.guides = s.guides;
            self.aid_check.forget();
            self.old_rulers = s.assist;
            self.load_references(s.refs, e);
        }
        if let Some(v) = e.get("anims.json").and_then(|b| crate::project::parse::<serde_json::Value>(b)) {
            for a in v["animations"].as_array().cloned().unwrap_or_default() {
                if let (Some(id), Ok(q)) = (a["tex"].as_u64(), serde_json::from_value::<QuickAnim>(a["quick"].clone())) {
                    self.anims.insert(id as u32, q);
                }
            }
        }
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        self.scenario(cx);
    }
}
