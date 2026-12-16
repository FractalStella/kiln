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
mod anim;
mod assist_ui;
mod board;
mod brush_library;
mod brush_panel;
mod brush_popup;
mod brush_props;
mod buf;
mod canvas;
mod canvas_tabs;
mod chrome;
mod clone;
mod colour_panel;
mod copy_out;
mod cursor;
mod dialogs;
mod docks;
mod edit_menu;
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
mod navigator;
pub(crate) mod new_texture;
mod ops;
mod pen_curve;
mod pressure_panel;
mod preview;
mod quickshape;
mod references;
mod sel_bar;
mod soft;
mod status_bar;
mod symmetry;
mod symmetry_ui;
mod text_edit;
mod timelapse;
mod tip_cursor;
mod tip_picker;
mod tool_bar;
mod tool_panel;
mod tools;
mod transform;
mod warp;
use anim::{Kind, QuickAnim};
use buf::{PixBuf, Rect};
use canvas::{DrawCb, GpuDoc, Pipes, U};
use float::{Float, Mv};
use ops::Img;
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
            assist: self.assist.clone(),
        }
    }
}

impl Doc {
    /// Brings the all-layers picture up to date where the live layer changed, so the canvas and publishing read it
    /// instead of composing every layer of a big canvas again (QA-0122). False when one plain layer is the picture.
    fn refresh_view(&mut self) -> bool {
        self.stack.same_size(self.buf.w, self.buf.h);
        if self.stack.simple() {
            self.stale = None;
            if self.view.take().is_some() {
                self.buf.dirty = Some(self.buf.full());
            }
            return false;
        }
        if self.view.as_ref().is_none_or(|v| (v.w, v.h) != (self.buf.w, self.buf.h)) {
            self.view = Some(PixBuf::new(self.buf.w, self.buf.h, vec![0; self.buf.px.len()]));
            self.stale = Some(self.buf.full());
        }
        self.take_dirty();
        if let Some(view) = &mut self.view
            && let Some(area) = self.stale.take()
        {
            self.stack.compose_into(&self.buf, &mut view.px, area);
            view.mark(area);
        }
        true
    }
    /// Moves the live layer's changed area into `stale`.
    fn take_dirty(&mut self) {
        if let Some(area) = self.buf.dirty.take() {
            self.buf.resized = false;
            // The current layer's outline, shadow and glow change past where it was painted.
            let area = self.stack.fx_area(area);
            self.stale = Some(self.stale.map_or(area, |s| s.union(&area)));
        }
    }
    /// Brings the canvas picture up to date and gives the texture to draw, and whether it is premultiplied by alpha.
    /// With `on_gpu` (GPU drawing) and several layers the GPU stack composes it and `view` waits; otherwise, or when
    /// the GPU stack cannot draw this stack, the CPU composes the changed area and `gpu` uploads it.
    fn show(&mut self, gpu: &Gpu, on_gpu: bool) -> (eframe::wgpu::TextureView, bool) {
        self.stack.same_size(self.buf.w, self.buf.h);
        self.shown_at = Some(Instant::now());
        if !on_gpu || self.stack.simple() {
            self.layers_gpu = None;
        } else {
            let layers = self.layers_gpu.get_or_insert_with(|| gpu_stack::GpuStack::new(gpu));
            if layers.sync(&mut self.stack, &mut self.buf)
                && let Some(view) = layers.view().cloned()
            {
                self.take_dirty();
                self.shown_on_gpu = true;
                return (view, true);
            }
        }
        if std::mem::take(&mut self.shown_on_gpu) {
            self.buf.dirty = Some(self.buf.full());
            if let Some(view) = &mut self.view {
                view.dirty = Some(view.full());
            }
        }
        if self.refresh_view() {
            if let Some(view) = &mut self.view {
                self.gpu.sync(&gpu.device, &gpu.queue, view);
            }
        } else {
            self.gpu.sync(&gpu.device, &gpu.queue, &mut self.buf);
        }
        (self.gpu.view.clone(), false)
    }
    /// Lets go of the GPU layer stack when the canvas has not been drawn for `GPU_STACK_IDLE`.
    fn drop_idle_gpu(&mut self, now: Instant) {
        if self.shown_at.is_none_or(|t| now.duration_since(t) > GPU_STACK_IDLE) {
            self.layers_gpu = None;
        }
    }
    /// The picture as every shown layer makes it.
    fn flat(&mut self) -> Vec<u8> {
        if self.refresh_view()
            && let Some(view) = &self.view
        {
            return view.px.clone();
        }
        self.buf.px.clone()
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
    clone: Option<clone::Run>,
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
    /// Drawing rulers by canvas (QA-0196).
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
    /// The Navigator card (QA-0173) is shown over the canvas.
    navigator: bool,
    /// The Navigator's picture, kept while the canvas does not change: (doc id, revision, texture).
    nav_tex: Option<(u32, u32, egui::TextureHandle)>,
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
    clip_local_only: bool,
    /// The soft brush's tip edge for the cursor, with what it was made from, so it is found again only when the tip changes.
    tip_cursor: Option<(TipKey, Vec<(f32, f32)>)>,
    mouse: Option<(i32, i32)>,
    rng: u32,
    extract_n: i32,
    /// The adjustments' and filters' settings, and the one whose window is open with its live preview (adjust_ui.rs).
    adjust: adjust::Params,
    live: Option<adjust_ui::Live>,
    /// Guides by canvas (QA-0186), and the one being dragged.
    guides: std::collections::BTreeMap<u32, guides::Guides>,
    guide_drag: Option<(guides::Axis, usize)>,
    /// Drawing rulers by canvas (QA-0196), the handle being dragged (ruler, point) and what the stroke follows.
    assist: std::collections::BTreeMap<u32, Vec<crate::ui::canvas2d::assist::Ruler>>,
    assist_drag: Option<(usize, usize)>,
    assist_track: Option<crate::ui::canvas2d::assist::Track>,
    /// The symmetry handle being dragged (QA-0187).
    sym_drag: Option<symmetry_ui::Grab>,
    sym_arm: bool,
    bar_rulers: bool,
    bar_add_ruler: bool,
    anims: HashMap<u32, QuickAnim>,
    dialog: Option<Dialog>,
    thumbs: HashMap<u32, (u32, egui::TextureHandle)>,
    /// Layer previews by layer uid, with the pixel version they show.
    layer_thumbs: HashMap<u32, (u64, egui::TextureHandle)>,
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
    /// The brush library window, while open.
    brush_lib: Option<brush_library::View>,
    /// The Brushes dock's category chip (mockup Main: Sketch, Ink, Paint...); None shows every group.
    brush_chip: Option<String>,
    brush_previews: HashMap<String, egui::TextureHandle>,
    brush_name: String,
    brush_error: Option<String>,
    /// The compact brush settings window (QA-0058): open on this category, or closed.
    brush_pop: Option<&'static str>,
    /// Each brush's own changed settings (QA-0088), see `Saved::brush_tweaks`.
    brush_tweaks: std::collections::BTreeMap<String, crate::gfx::brush::model::Brush>,
    /// The paint a wet brush that is not cleaned still holds from its last stroke, with its brush's id (QA-0165).
    wet_carry: Option<(String, crate::gfx::brush::wet::Carry)>,
    /// Paper left wet by watercolour strokes that bled, with the canvas it is on (QA-0208, wet on wet).
    damp: (Option<u32>, crate::gfx::brush::wet::Damp),
    /// The brush in use before Smudge or Blur was picked, for the Brush button to go back to.
    before_wet: Option<String>,
    /// Where the Clone stamp and Healing brush copy from (set with Ctrl+click), and how far that is from the pen once a
    /// stroke has begun, which an aligned stamp keeps for the next stroke (QA-0188).
    clone_src: Option<(i32, i32)>,
    clone_off: Option<(i32, i32)>,
    status: String,
    start: Instant,
    ev_cursor: u64,
    pressure: Option<f32>,
    pen_pressure: bool,
    pen_curve: pen_curve::PenCurve,
    pen_curve_loaded: bool,
    pen_cal: Vec<f32>,
    spring: Option<(Tool, Instant, bool)>,
    /// The tool the canvas pointer last showed, and when it changed while over the canvas (its name shows a moment).
    cursor_tool: Tool,
    tool_flash: Option<Instant>,
    queued: Vec<&'static str>,
    shortcuts: crate::ui::shortcuts_window::ShortcutsWindow,
    /// The colour wheel's shape, and the HSV it shows (kept so the hue holds while a grey is picked).
    wheel: crate::theme::colour_wheel::Shape,
    wheel_hsv: crate::theme::colour_wheel::Hsv,
    shift_held: bool,
    fine: Option<(f32, f32)>,
    line_from: Option<(f32, f32)>,
    kept: HashMap<u32, (serde_json::Value, Vec<Vec<u8>>)>,
    /// The file type and JPEG quality the Export window opens with: the ones used last.
    export_pick: (file_formats::ExportFmt, u8, file_formats::ExportColour),
    colour_open: bool,
    brushes_open: bool,
    layers_open: bool,
    /// The Game preview dock, with the Navigator as its second tab.
    preview_open: bool,
    game: preview::GamePreview,
    /// The Tool properties dock (QA-0027).
    props_open: bool,
    /// The docks' shown / hidden choice this tab last read or saved, to tell its own changes from another tab's (QA-0125).
    docks_seen: Option<[bool; 5]>,
    /// The canvas shown mirrored left to right, to check a drawing; the picture itself is not changed (QA-0055).
    flip_view: bool,
    /// The view turned by this angle in radians about the canvas centre (QA-0143); only the drawing on screen.
    rot: f32,
    /// The open canvas's width while the view is flipped, so screen points map back to the right pixel.
    flip_w: Option<f32>,
    /// The canvas size in pixels, kept for the view's turning point.
    page_px: egui::Vec2,
}

fn tool_icon(p: &egui::Painter, t: Tool, c: Pos2, col: Color32) {
    let s = EStroke::new(1.6, col);
    let sq = |x: f32, y: f32, w: f32| ERect::from_min_size(c + vec2(x, y), vec2(w, w));
    match t {
        Tool::Brush => {
            // A paintbrush: handle, metal band and a fat tip (QA-0142).
            p.line_segment([c + vec2(6.5, -6.5), c + vec2(0.5, -0.5)], EStroke::new(1.8, col));
            p.line_segment([c + vec2(0.5, -0.5), c + vec2(-1.5, 1.5)], EStroke::new(3.4, col.gamma_multiply(0.6)));
            p.line_segment([c + vec2(-1.5, 1.5), c + vec2(-4.5, 4.5)], EStroke::new(4.0, col));
        }
        Tool::Pencil => crate::theme::glyph(p, "pen", c, col),
        Tool::Move => crate::theme::glyph(p, "move", c, col),
        Tool::Wand => {
            // A wand with a sparkle at its tip (QA-0142).
            p.line_segment([c + vec2(-6.5, 6.5), c + vec2(1.0, -1.0)], EStroke::new(2.4, col));
            let tip = c + vec2(3.5, -3.5);
            p.line_segment([tip + vec2(-3.5, 0.0), tip + vec2(3.5, 0.0)], EStroke::new(1.4, col));
            p.line_segment([tip + vec2(0.0, -3.5), tip + vec2(0.0, 3.5)], EStroke::new(1.4, col));
            p.circle_filled(c + vec2(-1.0, -5.5), 1.0, col);
        }
        Tool::Smudge => {
            // A finger drag: a solid blob pulling a fading smear behind it (QA-0142).
            p.circle_filled(c + vec2(3.5, 0.0), 3.4, col);
            for (k, y) in [-3.5, 0.0, 3.5].into_iter().enumerate() {
                let fade = 0.7 - k as f32 * 0.2;
                p.line_segment([c + vec2(-6.5, y), c + vec2(1.0, y)], EStroke::new(1.8, col.gamma_multiply(fade)));
            }
        }
        Tool::Blur => {
            // A water drop (QA-0142).
            let centre = c + vec2(0.0, 2.0);
            let mut pts = vec![c + vec2(0.0, -6.5)];
            let (from, to) = (58.0_f32.to_radians(), 302.0_f32.to_radians());
            for i in 0..=16 {
                let a = from + (to - from) * i as f32 / 16.0;
                pts.push(centre + vec2(a.sin(), -a.cos()) * 4.6);
            }
            p.add(egui::Shape::convex_polygon(pts, col.gamma_multiply(0.45), s));
        }
        Tool::Clone => {
            // A rubber stamp: knob, neck and a broad base over the ink line (QA-0188).
            p.circle_filled(c + vec2(0.0, -5.0), 2.6, col);
            p.line_segment([c + vec2(0.0, -3.0), c + vec2(0.0, 0.5)], EStroke::new(2.4, col));
            p.rect_filled(ERect::from_center_size(c + vec2(0.0, 2.5), vec2(12.0, 4.0)), 1.0, col);
            p.line_segment([c + vec2(-6.0, 6.5), c + vec2(6.0, 6.5)], EStroke::new(1.4, col.gamma_multiply(0.6)));
        }
        Tool::Heal => {
            // A sticking plaster set at a slant, with two dots in its pad (QA-0188).
            let (u, v) = (vec2(0.78, -0.62), vec2(0.62, 0.78));
            let corner = |a: f32, b: f32| c + u * a + v * b;
            p.add(egui::Shape::convex_polygon(
                vec![corner(-7.0, -3.0), corner(7.0, -3.0), corner(7.0, 3.0), corner(-7.0, 3.0)],
                col.gamma_multiply(0.35),
                s,
            ));
            p.rect_filled(ERect::from_center_size(c, vec2(5.0, 5.0)), 0.0, col);
            p.circle_filled(c + vec2(-1.0, -1.0), 0.7, crate::theme::BACKGROUND);
            p.circle_filled(c + vec2(1.0, 1.0), 0.7, crate::theme::BACKGROUND);
        }
        Tool::Eraser => crate::theme::glyph(p, "eraser", c, col),
        Tool::Fill => crate::theme::glyph(p, "bucket", c, col),
        Tool::Dither => {
            for (i, j) in [(0, 0), (2, 0), (1, 1), (0, 2), (2, 2)] {
                p.rect_filled(sq(-6.0 + i as f32 * 4.0, -6.0 + j as f32 * 4.0, 4.0), 0.0, col);
            }
            p.rect_stroke(sq(-6.0, -6.0, 12.0), 0.0, EStroke::new(1.0, col), egui::StrokeKind::Middle);
        }
        Tool::Spray => {
            for (x, y) in
                [(-5.0, -3.0), (-1.0, -6.0), (3.0, -4.0), (-3.0, 1.0), (1.0, -1.0), (5.0, 1.0), (-5.0, 5.0), (0.0, 4.0), (4.0, 6.0)]
            {
                p.circle_filled(c + vec2(x, y), 1.1, col);
            }
        }
        Tool::Line => {
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(6.0, -6.0)], s);
            p.circle_filled(c + vec2(-6.0, 6.0), 1.8, col);
            p.circle_filled(c + vec2(6.0, -6.0), 1.8, col);
        }
        Tool::Rect => {
            p.rect_stroke(ERect::from_center_size(c, vec2(13.0, 10.0)), 1.0, s, egui::StrokeKind::Middle);
        }
        Tool::Ellipse => {
            p.circle_stroke(c, 6.0, s);
        }
        Tool::Gradient => {
            for i in 0..4 {
                p.rect_filled(
                    ERect::from_min_size(c + vec2(-6.0 + i as f32 * 3.0, -6.0), vec2(3.0, 12.0)),
                    0.0,
                    col.gamma_multiply(1.0 - i as f32 * 0.28),
                );
            }
            p.rect_stroke(sq(-6.0, -6.0, 12.0), 0.0, EStroke::new(1.0, col), egui::StrokeKind::Middle);
        }
        Tool::Pick => {
            // An eyedropper: bulb, collar, glass tube and a drop at the tip (QA-0142).
            p.line_segment([c + vec2(4.0, -4.0), c + vec2(6.0, -6.0)], EStroke::new(3.6, col));
            p.line_segment([c + vec2(1.5, -1.5), c + vec2(4.5, -4.5)], EStroke::new(1.6, col));
            p.line_segment([c + vec2(2.5, -5.5), c + vec2(5.5, -2.5)], EStroke::new(1.6, col));
            p.line_segment([c + vec2(-4.5, 4.5), c + vec2(1.5, -1.5)], EStroke::new(2.4, col.gamma_multiply(0.7)));
            p.circle_filled(c + vec2(-6.0, 6.0), 1.2, col);
        }
        Tool::Lasso => {
            // A rope loop with a trailing end (QA-0142).
            let loop_points: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / 20.0;
                    c + vec2(0.0, -1.5) + vec2(a.cos() * 6.5, a.sin() * 4.5)
                })
                .collect();
            p.add(egui::Shape::line(loop_points, EStroke::new(1.4, col)));
            p.add(egui::Shape::line(vec![c + vec2(-2.5, 2.7), c + vec2(-4.5, 5.0), c + vec2(-1.5, 7.0)], EStroke::new(1.4, col)));
        }
        Tool::Text => {
            p.line_segment([c + vec2(-5.0, -5.5), c + vec2(5.0, -5.5)], EStroke::new(2.0, col));
            p.line_segment([c + vec2(0.0, -5.5), c + vec2(0.0, 6.0)], EStroke::new(2.0, col));
        }
        Tool::Select => {
            let r = ERect::from_center_size(c, vec2(13.0, 11.0));
            for (a, b) in [
                (r.left_top(), r.right_top()),
                (r.right_top(), r.right_bottom()),
                (r.right_bottom(), r.left_bottom()),
                (r.left_bottom(), r.left_top()),
            ] {
                let n = 4;
                for k in 0..n {
                    if k % 2 == 0 {
                        let (u, v) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                        p.line_segment([a + (b - a) * u, a + (b - a) * v], EStroke::new(1.4, col));
                    }
                }
            }
        }
    }
}
/// Dock sizes: narrower than DOCK_MIN_W or shorter than DOCK_MIN_H would cut off buttons and text, so a drag cannot
/// go below them (QA-0154).
const DOCK_W: f32 = 260.0;
/// The tabs of each dock (Colour, Brushes, Layers with History, Fill layer and Layer effects, Game preview with Navigator and Timelapse, Tool properties with Pen pressure), in the
/// colours of the Docks menu's groups.
const DOCK_TABS: [&[crate::ui::dock::PanelTab<'static>]; 5] = [
    &[
        crate::ui::dock::PanelTab { glyph: "paint", name: "Colour", colour: crate::theme::GROUP_2 },
        crate::ui::dock::PanelTab { glyph: "grid", name: "Swatches", colour: crate::theme::GROUP_2 },
        crate::ui::dock::PanelTab { glyph: "rows", name: "Sliders", colour: crate::theme::GROUP_2 },
    ],
    &[
        crate::ui::dock::PanelTab { glyph: "brush", name: "Brushes", colour: crate::theme::GROUP_1 },
        crate::ui::dock::PanelTab { glyph: "library", name: "Library", colour: crate::theme::GROUP_1 },
    ],
    &[
        crate::ui::dock::PanelTab { glyph: "layers", name: "Layers", colour: crate::theme::GROUP_6 },
        crate::ui::dock::PanelTab { glyph: "undo", name: "History", colour: crate::theme::GROUP_6 },
        crate::ui::dock::PanelTab { glyph: "grid", name: "Fill layer", colour: crate::theme::GROUP_6 },
        crate::ui::dock::PanelTab { glyph: "sparkle", name: "Layer effects", colour: crate::theme::GROUP_6 },
    ],
    &[
        crate::ui::dock::PanelTab { glyph: "play", name: "Game preview", colour: crate::theme::GROUP_5 },
        crate::ui::dock::PanelTab { glyph: "patterns", name: "Navigator", colour: crate::theme::GROUP_5 },
        crate::ui::dock::PanelTab { glyph: "animate", name: "Timelapse", colour: crate::theme::GROUP_5 },
    ],
    &[crate::ui::dock::PanelTab { glyph: "gear", name: "Tool properties", colour: crate::theme::GROUP_3 }],
];
const DOCK_MIN_W: f32 = 256.0;
const DOCK_MAX_W: f32 = 420.0;
const DOCK_MIN_H: f32 = 150.0;
const DOCK_MIN_H_COLOUR: f32 = 230.0;
/// Where Colour and Brushes start, so the Layers dock keeps room below them at 1366x768.
const DOCK_START_H_COLOUR: f32 = 260.0;
const DOCK_START_H_BRUSHES: f32 = 420.0;

/// The tool column's width: a 30 px tool button, the dock's 8 px margin on each side and its outline.
/// What the cursor's tip edge was made from: the tip's name and picture size, its type and hardness.
type TipKey = (String, u64, usize, u32);
const TOOL_COLUMN_W: f32 = 48.0;
use crate::ui::egui_util::rgb as c32;
fn rgba(c: [u8; 3]) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}
type Copy2 = (symmetry::Aff, (f32, f32));
fn copies(o: &Opts, w: f32, h: f32) -> Vec<Copy2> {
    let sym = symmetry::Sym::of(o, w, h);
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

impl Paint {
    fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        rs.renderer.write().callback_resources.insert(Pipes::new(&gpu.device, rs.target_format));
        let s = Saved::default();
        Self {
            wanted_history: None,
            gpu: gpu.clone(),
            srgb_target: rs.target_format.is_srgb(),
            docs: HashMap::new(),
            linked: None,
            cur: None,
            open: vec![],
            board_on: false,
            board_pos: Default::default(),
            board_rects: vec![],
            board_acc: vec2(0.0, 0.0),
            view_set: false,
            refs: HashMap::new(),
            refs_shown: s.refs_shown,
            tool: s.tool,
            opts: s.opts,
            c1: s.c1,
            c2: s.c2,
            clear: s.clear,
            tile_off: (0, 0),
            pen_seen: false,
            pen_at: None,
            back_undoes: false,
            navigator: false,
            nav_tex: None,
            timelapse: HashMap::new(),
            replay: None,
            timelapse_short: false,
            timelapse_clear_armed: false,
            harmony: 0,
            recent: vec![],
            palette: s.palette,
            hex1: ops::rgb2hex(s.c1),
            zoom: 8.0,
            pan: vec2(0.0, 0.0),
            fit_pending: true,
            fit_state: None,
            canvas_rect: ERect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
            drag: None,
            sel: None,
            shape: None,
            sel_mode: lasso::SelMode::Replace,
            cur_mode: lasso::SelMode::Replace,
            sel_base: None,
            feather: 8,
            resize_by: 4,
            float: None,
            xform: None,
            outline: vec![],
            word_size: 64.0,
            word_auto: true,
            word_font: 0,
            word_align: layers::Align::Left,
            word_gap: 100,
            text_edit: None,
            text_synced: None,
            text_dirty: false,
            text_fresh: false,
            text_focus: false,
            text_c1: [0; 4],
            clip: None,
            clip_local_only: false,
            tip_cursor: None,
            mouse: None,
            rng: 0x9e3779b9,
            extract_n: 16,
            adjust: adjust::Params::default(),
            live: None,
            guides: Default::default(),
            guide_drag: None,
            assist: Default::default(),
            assist_drag: None,
            assist_track: None,
            sym_drag: None,
            sym_arm: false,
            bar_rulers: false,
            bar_add_ruler: false,
            anims: HashMap::new(),
            dialog: None,
            thumbs: HashMap::new(),
            layer_thumbs: HashMap::new(),
            layer_marks: std::collections::HashSet::new(),
            layer_marks_doc: None,
            layer_drag: None,
            brushes_mine: brush_panel::load_mine(),
            brush_shelf: crate::gfx::brush::library::Shelf::load(),
            brush_lib: None,
            brush_chip: None,
            brush_previews: HashMap::new(),
            brush_name: String::new(),
            brush_error: None,
            brush_pop: None,
            brush_tweaks: Default::default(),
            wet_carry: None,
            damp: Default::default(),
            before_wet: None,
            clone_src: None,
            clone_off: None,
            status: String::new(),
            start: Instant::now(),
            ev_cursor: 0,
            pressure: None,
            pen_pressure: true,
            pen_curve: pen_curve::PenCurve::default(),
            pen_curve_loaded: false,
            pen_cal: Vec::new(),
            spring: None,
            cursor_tool: Tool::Brush,
            tool_flash: None,
            queued: Vec::new(),
            shortcuts: Default::default(),
            wheel: s.wheel,
            wheel_hsv: crate::theme::colour_wheel::hsv_from_rgb(s.c1),
            shift_held: false,
            fine: None,
            line_from: None,
            kept: HashMap::new(),
            export_pick: (file_formats::ExportFmt::Png, 90, file_formats::ExportColour::default()),
            colour_open: true,
            brushes_open: true,
            layers_open: true,
            preview_open: true,
            game: Default::default(),
            props_open: true,
            docks_seen: None,
            flip_view: false,
            rot: 0.0,
            flip_w: None,
            page_px: vec2(0.0, 0.0),
        }
    }

    fn load_doc(&self, cx: &TabCtx, id: u32) -> Option<Doc> {
        let t = cx.shared.texture(id)?;
        let (w, h) = (t.w as i32, t.h as i32);
        let (stack, buf) = self
            .kept
            .get(&id)
            .and_then(|(meta, pictures)| layers::Stack::load(meta, pictures, &t.rgba, w, h))
            .unwrap_or_else(|| (layers::Stack::default(), PixBuf::new(w, h, t.rgba.to_vec())));
        Some(self.doc_from(id, t.rev, stack, buf))
    }
    fn doc_from(&self, id: u32, rev: u32, stack: layers::Stack, buf: PixBuf) -> Doc {
        let (w, h) = (buf.w, buf.h);
        Doc {
            id,
            buf,
            gpu: GpuDoc::new(&self.gpu.device, w, h),
            rev,
            push_at: Cell::new(None),
            stack,
            view: None,
            stale: None,
            layers_gpu: None,
            shown_on_gpu: false,
            shown_at: None,
        }
    }
    /// Puts the open canvas back with the others when another one opens in the same frame, so its layers and
    /// unpublished strokes are kept (dropping it lost them).
    fn park(&mut self, doc: &mut Option<Doc>) {
        if let Some(d) = doc.take() {
            self.docs.insert(d.id, d);
        }
    }
    fn publish(doc: &mut Doc, cx: &mut TabCtx) {
        let flat = doc.flat();
        cx.shared.update_texture(doc.id, doc.buf.w as u32, doc.buf.h as u32, flat);
        doc.rev = cx.shared.texture(doc.id).map_or(doc.rev, |t| t.rev);
        doc.push_at.set(None);
    }
    fn sync(&mut self, cx: &mut TabCtx) -> Option<Doc> {
        let ids: Vec<u32> = cx.shared.textures.iter().map(|t| t.id).collect();
        for (id, d) in &self.docs {
            if cx.shared.texture(*id).is_some_and(|t| t.rev != d.rev) && d.push_at.get().is_none() {
                match d.stack.save(&d.buf) {
                    Some(made) => {
                        self.kept.insert(*id, made);
                    }
                    None => {
                        self.kept.remove(id);
                    }
                }
            }
        }
        self.docs.retain(|id, d| ids.contains(id) && (d.push_at.get().is_some() || cx.shared.texture(*id).is_some_and(|t| t.rev == d.rev)));
        self.anims.retain(|id, _| ids.contains(id));
        if self.cur.is_none_or(|c| !ids.contains(&c)) {
            self.cur = ids.first().copied();
            self.reset_view_state();
        }
        self.tidy_tabs(&ids);
        let id = self.cur?;
        if !self.docs.contains_key(&id) {
            let d = self.load_doc(cx, id)?;
            self.kept.remove(&id);
            self.docs.insert(id, d);
            self.fit_pending = !(self.board_on && self.view_set);
        }
        self.load_open(cx);
        let dragging = self.drag.is_some();
        for d in self.docs.values_mut() {
            if let Some(t) = d.push_at.get() {
                if !dragging && t.elapsed() >= PUBLISH_DELAY {
                    Self::publish(d, cx);
                }
            }
        }
        self.docs.remove(&id)
    }
    fn consume_shared_events(&mut self, cx: &mut TabCtx) {
        for ev in cx.shared.poll(&mut self.ev_cursor) {
            match ev {
                SharedEvent::Removed(id) => {
                    self.docs.remove(&id);
                    self.kept.remove(&id);
                    self.anims.remove(&id);
                    self.thumbs.remove(&id);
                    self.refs.remove(&id);
                    self.timelapse.remove(&id);
                    if self.replay.as_ref().is_some_and(|r| r.id == id) {
                        self.replay = None;
                    }
                    if self.cur == Some(id) {
                        self.cur = None;
                        self.reset_view_state();
                    }
                    if matches!(self.dialog, Some(Dialog::Rename { id: i, .. } | Dialog::Delete { id: i }) if i == id) {
                        self.dialog = None;
                    }
                }
                SharedEvent::Reset => {
                    self.docs.clear();
                    self.kept.clear();
                    self.anims.clear();
                    self.thumbs.clear();
                    self.refs.clear();
                    self.timelapse.clear();
                    self.replay = None;
                    self.open.clear();
                    self.board_pos.clear();
                    self.view_set = false;
                    self.cur = None;
                    self.reset_view_state();
                }
                SharedEvent::Renamed(_) | SharedEvent::Added(_) | SharedEvent::Updated(_) => {}
            }
        }
        if let Some(id) = cx.shared.take_focus() {
            if cx.shared.texture(id).is_some() {
                self.select_tex(id);
            }
        }
    }
    fn reset_view_state(&mut self) {
        self.sel = None;
        self.drag = None;
        self.fit_pending = true;
    }
    fn select_tex(&mut self, id: u32) {
        if self.cur != Some(id) {
            self.line_from = None;
            self.cur = Some(id);
            self.reset_view_state();
            if self.board_on && self.view_set {
                self.fit_pending = false;
                self.board_reveal(id);
            }
        }
        self.open_tab(id);
    }
    fn add_tex(&mut self, cx: &mut TabCtx, name: &str, w: i32, h: i32, px: Vec<u8>) -> u32 {
        let id = cx.shared.add_texture(name, w as u32, h as u32, px);
        self.select_tex(id);
        id
    }
    /// A new canvas with the layers of `d`: its flat picture is the texture and the layers are kept beside it. Duplicate
    /// used to flatten them into one layer.
    fn duplicate_canvas(&mut self, cx: &mut TabCtx, d: &Doc, name: &str) {
        let made = d.stack.save(&d.buf);
        let id = self.add_tex(cx, name, d.buf.w, d.buf.h, d.stack.flat(&d.buf));
        if let Some(made) = made {
            self.kept.insert(id, made);
        }
    }
    fn mark_changed(doc: &Doc) {
        doc.push_at.set(Some(Instant::now()));
    }

    fn thumbs(&mut self, ctx: &egui::Context, cx: &TabCtx) {
        self.thumbs.retain(|id, _| cx.shared.texture(*id).is_some());
        for t in &cx.shared.textures {
            if self.thumbs.get(&t.id).is_some_and(|(r, _)| *r == t.rev) {
                continue;
            }
            let (tw, th, px) = ops::thumb(t.w as usize, t.h as usize, &t.rgba, 56);
            let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
            self.thumbs.insert(t.id, (t.rev, ctx.load_texture(format!("paint_thumb_{}", t.id), img, egui::TextureOptions::NEAREST)));
        }
    }

    fn fit(&mut self, doc: &Doc) {
        if self.board_on && !self.board_rects.is_empty() {
            self.view_set = true;
            return self.fit_board();
        }
        let k = if self.opts.tile { 3.0 } else { 1.0 };
        let r = self.canvas_rect;
        let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
        let z = ((r.width() - 40.0) / (w * k)).min((r.height() - 40.0) / (h * k)).max(0.02);
        self.zoom = if z >= 1.0 { ((z * 2.0).floor() / 2.0).max(1.0) } else { z };
        self.pan = vec2((r.width() - w * self.zoom) / 2.0, (r.height() - h * self.zoom) / 2.0);
        self.fit_state = Some((self.pan, self.zoom));
    }
    fn to_texel(&self, p: Pos2) -> (i32, i32) {
        let (x, y) = self.to_texel_f(p);
        (x.floor() as i32, y.floor() as i32)
    }
    fn to_texel_f(&self, p: Pos2) -> (f32, f32) {
        let o = self.canvas_rect.min + self.pan + self.board_offset();
        let v = self.turn(p - o - self.half_page(), -self.rot) + self.half_page();
        let x = v.x / self.zoom;
        (self.flip_w.map_or(x, |w| w - x), v.y / self.zoom)
    }
    /// Where a canvas point is on screen: the other way round from `to_texel_f`.
    fn to_screen(&self, x: f32, y: f32) -> Pos2 {
        let o = self.canvas_rect.min + self.pan + self.board_offset();
        let v = vec2(self.flip_w.map_or(x, |w| w - x) * self.zoom, y * self.zoom) - self.half_page();
        o + self.half_page() + self.turn(v, self.rot)
    }
    /// Half the canvas on screen: the point the view turns about.
    fn half_page(&self) -> egui::Vec2 {
        self.page_px * 0.5 * self.zoom
    }
    fn turn(&self, v: egui::Vec2, angle: f32) -> egui::Vec2 {
        let (s, c) = angle.sin_cos();
        vec2(v.x * c - v.y * s, v.x * s + v.y * c)
    }
    fn rotate_view(&mut self, by: f32) {
        if self.docs.len() > 1 {
            return;
        }
        self.rot = (self.rot + by).rem_euclid(std::f32::consts::TAU);
    }
    /// Zooms keeping the canvas point under `p` in place, also with the view turned (QA-0143): the screen point is
    /// o + half + turn(texel * zoom - half), so o is solved again for the new zoom.
    fn zoom_at(&mut self, p: Pos2, f: f32) {
        let nz = (self.zoom * f).clamp(0.02, 128.0);
        let o = self.canvas_rect.min + self.pan + self.board_offset();
        let t = (self.turn(p - o - self.half_page(), -self.rot) + self.half_page()) / self.zoom;
        self.zoom = nz;
        let half = self.half_page();
        let o2 = p - self.turn(t * nz - half, self.rot) - half;
        self.pan = o2 - self.canvas_rect.min - self.board_offset();
    }
    /// The pen's lean in canvas directions: the view's turn and flip undone (QA-0145 with QA-0143).
    fn canvas_lean(&self) -> crate::platform::tablet::Lean {
        let l = pen_lean();
        let l = crate::platform::tablet::Lean { az: l.az - self.rot, ..l };
        if self.flip_w.is_some() { leaned(l, symmetry::Aff::FLIP_X) } else { l }
    }

    fn set_color(&mut self, n: u8, c: [u8; 3]) {
        self.clear[usize::from(n == 2)] = false;
        if n == 2 {
            self.c2 = c;
        } else {
            self.c1 = c;
            self.hex1 = ops::rgb2hex(c);
        }
    }
    fn push_recent(&mut self, c: [u8; 3]) {
        self.recent.retain(|x| *x != c);
        self.recent.insert(0, c);
        self.recent.truncate(14);
    }
    fn swap_colors(&mut self) {
        let (a, b, clear) = (self.c1, self.c2, self.clear);
        self.set_color(1, b);
        self.set_color(2, a);
        self.clear = [clear[1], clear[0]];
    }
    /// Makes colour `n` (1 brush, 2 second) transparent (QA-0045).
    fn set_clear(&mut self, n: u8) {
        self.clear[usize::from(n == 2)] = true;
    }
    /// Colour `n` (1 brush, 2 second) as the tools paint it: fully transparent when it is set to transparent.
    fn paint_colour(&self, n: u8) -> [u8; 4] {
        let second = n == 2;
        if self.clear[usize::from(second)] { [0; 4] } else { rgba(if second { self.c2 } else { self.c1 }) }
    }

    fn eff_opts(&self) -> Opts {
        let mut o = self.opts.clone();
        if self.tool == Tool::Eraser {
            o.brush = o.eraser_brush.clone();
            o.size = o.eraser_size;
            o.round = o.eraser_round;
        }
        if matches!(self.tool, Tool::Clone | Tool::Heal) {
            o.size = o.clone_size;
        }
        if let (true, Some(p)) = (self.pen_pressure, self.shaped_pressure()) {
            o.size = ((o.size as f32 * (0.25 + 0.75 * p.clamp(0.0, 1.0))).round() as i32).max(1);
        }
        o
    }
    fn begin_draw(&mut self, doc: &mut Doc, x: i32, y: i32, button: u8, alt: bool, ctrl: bool) {
        let selecting = matches!(self.tool, Tool::Select | Tool::Lasso | Tool::Wand);
        // On the selection tools Alt takes away from the selection, as in other painting apps; elsewhere it picks a colour.
        if (alt && !selecting) || self.tool == Tool::Pick {
            self.pick_at(doc, x, y, button);
            self.drag = Some(Drag::Pick(button));
            if let Some(s) = &mut self.spring {
                s.2 = true;
            }
            return;
        }
        if self.tool == Tool::Text {
            self.text_press(doc, x, y, button);
            return;
        }
        let (x, y) = self.assist_begin(doc, x, y);
        if !doc.stack.list[doc.stack.active].shown && !matches!(self.tool, Tool::Select | Tool::Lasso | Tool::Wand) {
            self.status = "This layer is hidden: show it to draw on it".into();
            return;
        }
        if !matches!(self.tool, Tool::Select | Tool::Lasso) && self.refuse_folder(doc) {
            return;
        }
        let locked = &doc.stack.list[doc.stack.active];
        if doc.stack.refuses_paint() && !matches!(self.tool, Tool::Select | Tool::Lasso | Tool::Wand) {
            self.status = "This layer can't take paint: unlock or rasterize it".into();
            return;
        }
        if locked.lock_pos && self.tool == Tool::Move {
            self.status = "This layer's position is locked: unlock it in the Layers panel to move it".into();
            return;
        }
        if matches!(self.tool, Tool::Clone | Tool::Heal) {
            // Ctrl+click picks where to copy from; Alt stays the picker.
            if ctrl {
                self.clone_src = Some((x, y));
                self.clone_off = None;
                self.status = format!("Copying from {x}, {y}");
                return;
            }
            if self.clone_src.is_none() {
                self.status = "Ctrl+click on the canvas first, to set where to copy from".into();
                return;
            }
        }
        let (a, o) = if button == 2 { (self.paint_colour(2), self.paint_colour(1)) } else { (self.paint_colour(1), self.paint_colour(2)) };
        let tool = self.tool;
        self.cur_mode = match (selecting, self.shift_held, alt) {
            (false, ..) => lasso::SelMode::Replace,
            (_, true, true) => lasso::SelMode::Intersect,
            (_, true, false) => lasso::SelMode::Add,
            (_, false, true) => lasso::SelMode::Subtract,
            _ => self.sel_mode,
        };
        self.sel_base =
            (self.cur_mode != lasso::SelMode::Replace && tool != Tool::Wand).then(|| self.sel.map(|r| (r, self.active_shape()))).flatten();
        if !matches!(tool, Tool::Select | Tool::Lasso | Tool::Move) {
            self.float = None;
        }
        doc.buf.guard = self.guard_for_tool();
        doc.buf.lock_alpha = doc.stack.list[doc.stack.active].keep_alpha
            && !doc.stack.editing_mask()
            && !matches!(tool, Tool::Select | Tool::Lasso | Tool::Wand | Tool::Move);
        doc.buf.begin();
        if a[3] != 0 {
            self.push_recent(if button == 2 { self.c2 } else { self.c1 });
        }
        let at = self.fine.unwrap_or((x as f32 + 0.5, y as f32 + 0.5));
        let mut d = Draw {
            soft: vec![],
            from: at,
            raw: at,
            tool,
            x0: x,
            y0: y,
            lx: x,
            ly: y,
            a,
            o,
            new_sel: false,
            mv: None,
            path: vec![at],
            rest_at: at,
            rest_since: std::time::Instant::now(),
            snapped: false,
            clone: None,
        };
        let (sel, mut rng) = (self.sel, self.rng);
        let eo = self.eff_opts();
        // A locked layer's selection does not carry its pixels away: a press inside it starts a new selection.
        let pinned = doc.stack.list[doc.stack.active].lock_pixels || doc.stack.list[doc.stack.active].lock_pos;
        {
            let mut c = Ctx { o: &eo, sel, rng: &mut rng };
            match tool {
                // Inside a selection the lasso carries it like the rectangle does; anywhere else it starts a new one.
                Tool::Lasso if self.opts.lasso_poly && !self.outline.is_empty() => self.poly_point(doc, at),
                Tool::Lasso => {
                    let filling = self.opts.lasso_fill;
                    if !filling && self.inside_selection(x, y) && self.cur_mode == lasso::SelMode::Replace && !pinned {
                        d.mv = Some(self.carry(doc, ctrl));
                    } else {
                        if self.cur_mode == lasso::SelMode::Replace && !filling {
                            self.deselect();
                        }
                        self.outline = vec![at];
                    }
                }
                Tool::Select => {
                    if self.inside_selection(x, y) && self.cur_mode == lasso::SelMode::Replace && !pinned {
                        d.mv = Some(self.carry(doc, ctrl));
                    } else {
                        self.sel = None;
                        self.shape = None;
                        d.new_sel = true;
                    }
                }
                Tool::Fill => {
                    // A reference layer (not the current one) is the picture the fill finds its region in.
                    let seen = doc.stack.reference_px(&doc.buf).or_else(|| eo.fill_all.then(|| doc.stack.flat(&doc.buf)));
                    flood_seen(&mut doc.buf, seen.as_deref(), &c, x, y, a);
                }
                Tool::Move => d.mv = Some(self.carry(doc, ctrl)),
                Tool::Wand => {
                    let reference = doc.stack.reference_px(&doc.buf).or_else(|| eo.wand_all.then(|| doc.stack.flat(&doc.buf)));
                    let src = reference.as_deref().unwrap_or(&doc.buf.px[..]);
                    let spans = if eo.wand_contig {
                        ops::flood_spans(src, doc.buf.w, doc.buf.h, x, y, eo.tol, None)
                    } else {
                        ops::colour_spans(src, doc.buf.w, doc.buf.h, x, y, eo.tol)
                    };
                    let new = lasso::Shape::from_spans(&spans);
                    let base = if self.cur_mode == lasso::SelMode::Replace { None } else { self.base_shape() };
                    self.shape = match (base, new) {
                        (Some(b), Some(n)) => lasso::Shape::combine(&b, &n, self.cur_mode),
                        (Some(b), None) => Some(b),
                        (None, n) => n,
                    };
                    self.sel = self.shape.as_ref().map(|s| s.area);
                }
                t if self.is_soft(t) => {
                    let start = if self.shift_held { self.line_from.unwrap_or(at) } else { at };
                    d.soft = self.soft_strokes(doc, &eo, t, start, at, a, o);
                }
                t if is_brush(t) => brush_at(&mut doc.buf, &mut c, t, x, y, a, o),
                Tool::Clone | Tool::Heal => {
                    if let Some(src) = self.clone_src {
                        if !eo.clone_aligned || self.clone_off.is_none() {
                            self.clone_off = Some((src.0 - x, src.1 - y));
                        }
                        let off = self.clone_off.unwrap_or((0, 0));
                        let base = Arc::new(doc.buf.px.clone());
                        let from = if eo.clone_all { Arc::new(doc.stack.flat(&doc.buf)) } else { base.clone() };
                        let run = clone::Run {
                            src: from,
                            base,
                            w: doc.buf.w,
                            h: doc.buf.h,
                            off,
                            heal: tool == Tool::Heal,
                            hard: eo.clone_hard,
                            alpha: eo.clone_alpha,
                        };
                        clone::dab(&mut doc.buf, &run, x, y, eo.size, sel);
                        doc.buf.keep_inside_guard();
                        d.clone = Some(run);
                    }
                }
                _ => {}
            }
        }
        self.rng = rng;
        self.drag = Some(Drag::Draw(d));
        if matches!(tool, Tool::Fill | Tool::Wand) {
            self.end_draw(doc);
        }
    }
    /// The smooth-brush strokes (one per mirrored or wrapped copy) of a press at `start`, carried on to `to` when that differs.
    fn soft_strokes(
        &self,
        doc: &mut Doc,
        eo: &Opts,
        t: Tool,
        start: (f32, f32),
        to: (f32, f32),
        a: [u8; 4],
        o: [u8; 4],
    ) -> Vec<(symmetry::Aff, (f32, f32), soft::Stroke)> {
        let (w, h) = (doc.buf.w as f32, doc.buf.h as f32);
        let keep = doc.stack.list[doc.stack.active].keep_alpha && !doc.stack.editing_mask();
        let group = soft::Group::new();
        let lean = self.canvas_lean();
        let sel = self.sel;
        // A wet brush can look at every layer; one that is not cleaned starts with the last stroke's paint (QA-0165).
        let flat = soft::Stroke::wants_flat(&eo.brush)
            .then(|| Arc::new(crate::gfx::brush::wet::Flat { w: doc.buf.w, h: doc.buf.h, px: doc.stack.flat(&doc.buf) }));
        let resume = self.wet_carry.clone().filter(|(uuid, _)| *uuid == eo.brush.uuid && soft::Stroke::keeps_paint(&eo.brush));
        let erase = t == Tool::Eraser || a[3] == 0;
        // Paper only shapes where paint lands: the eraser lifts it evenly.
        let paper = if erase { None } else { eo.paper() };
        let mut out = vec![];
        for (flip, shift) in copies(eo, w, h) {
            let from = mirrored(start, flip, shift);
            let (main, other) = ([a[0], a[1], a[2]], [o[0], o[1], o[2]]);
            let mut stroke = soft::Stroke::new(&eo.brush, from, main, other, erase, keep, &group);
            stroke.lean(leaned(lean, flip));
            if let Some(p) = &paper {
                stroke.on_paper(p.clone());
            }
            if let Some(f) = &flat {
                stroke.sample_from(f.clone());
            }
            if let Some((_, c)) = &resume {
                stroke.resume(*c);
            }
            stroke.dab(&mut doc.buf, from, self.start_force(), sel);
            if start != to {
                stroke.move_to(&mut doc.buf, mirrored(to, flip, shift), self.force(), sel, false);
            }
            out.push((flip, shift, stroke));
        }
        out
    }
    /// A freehand stroke that has rested for `HOLD_SNAP` becomes the shape its path was heading for (QA-0203): the
    /// stroke is drawn again as that line, rectangle or ellipse, and the rest of the drag leaves it alone.
    fn hold_snap(&mut self, doc: &mut Doc) {
        let eo = self.eff_opts();
        let (sel, force) = (self.sel, self.force());
        let Some(Drag::Draw(d)) = &mut self.drag else { return };
        if d.snapped || d.mv.is_some() || d.rest_since.elapsed() < HOLD_SNAP || !eo.hold_snap || d.path.len() < 3 {
            return;
        }
        let soft_tool = !d.soft.is_empty();
        if !soft_tool && !is_brush(d.tool) {
            return;
        }
        let Some(found) = quickshape::recognise(&d.path) else {
            d.rest_since = std::time::Instant::now();
            return;
        };
        d.snapped = true;
        let (tool, a, o) = (d.tool, d.a, d.o);
        doc.buf.revert();
        if soft_tool {
            let line = quickshape::outline(&found);
            let strokes = self.soft_strokes(doc, &eo, tool, line[0], line[0], a, o);
            let Some(Drag::Draw(d)) = &mut self.drag else { return };
            d.soft = strokes;
            d.raw = line[line.len() - 1];
            for p in &line[1..] {
                for (flip, shifted, stroke) in &mut d.soft {
                    stroke.move_to(&mut doc.buf, mirrored(*p, *flip, *shifted), force, sel, true);
                }
            }
        } else {
            let (kind, p0, p1) = quickshape::corners(&found);
            let mut shape_opts = eo.clone();
            shape_opts.fill_shape = false;
            let col = if tool == Tool::Eraser { [0; 4] } else { a };
            let mut rng = self.rng;
            let mut c = Ctx { o: &shape_opts, sel, rng: &mut rng };
            shape(&mut doc.buf, &mut c, kind, p0.0, p0.1, p1.0, p1.1, col, false);
            self.rng = rng;
        }
        doc.buf.keep_inside_guard();
        self.status = "Snapped to a shape".into();
    }
    fn move_draw(&mut self, doc: &mut Doc, x: i32, y: i32, shift: bool) {
        let (sel, mut rng) = (self.sel, self.rng);
        let wrap = self.opts.wrap;
        let eo = self.eff_opts();
        let lean_now = self.canvas_lean();
        let force = self.force();
        let fine = self.fine.unwrap_or((x as f32 + 0.5, y as f32 + 0.5));
        let Some(Drag::Draw(d)) = &mut self.drag else {
            self.rng = rng;
            return;
        };
        if d.snapped {
            self.rng = rng;
            return;
        }
        d.raw = fine;
        if d.path.last().is_none_or(|p| (p.0 - fine.0).hypot(p.1 - fine.1) >= 0.5) {
            d.path.push(fine);
        }
        if (d.rest_at.0 - fine.0).hypot(d.rest_at.1 - fine.1) * self.zoom > HOLD_SLOP {
            d.rest_at = fine;
            d.rest_since = std::time::Instant::now();
        }
        if d.tool == Tool::Lasso && d.mv.is_none() {
            if !self.opts.lasso_poly && self.outline.last().is_none_or(|p| (p.0 - fine.0).hypot(p.1 - fine.1) >= 0.7) {
                self.outline.push(fine);
            }
            self.rng = rng;
            return;
        }
        if !d.soft.is_empty() {
            let lean = lean_now;
            for (flip, shifted, stroke) in &mut d.soft {
                stroke.lean(leaned(lean, *flip));
                stroke.move_to(&mut doc.buf, mirrored(fine, *flip, *shifted), force, sel, true);
            }
            doc.buf.keep_inside_guard();
            self.rng = rng;
            return;
        }
        let mut new_sel = None;
        {
            let mut c = Ctx { o: &eo, sel, rng: &mut rng };
            match d.tool {
                t if is_brush(t) => {
                    brush_line(&mut doc.buf, &mut c, t, (d.lx, d.ly), (x, y), d.a, d.o);
                    d.lx = x;
                    d.ly = y;
                }
                Tool::Clone | Tool::Heal => {
                    if let Some(run) = &d.clone {
                        clone::line(&mut doc.buf, run, (d.lx, d.ly), (x, y), eo.size, sel);
                        doc.buf.keep_inside_guard();
                    }
                    d.lx = x;
                    d.ly = y;
                }
                Tool::Line | Tool::Rect | Tool::Ellipse
                    if eo.smooth && !eo.wrap && !symmetry::Sym::of(&eo, doc.buf.w as f32, doc.buf.h as f32).active() =>
                {
                    doc.buf.revert();
                    let mut to = fine;
                    if shift {
                        let (ex, ey) = ops::constrain(d.tool == Tool::Line, d.x0, d.y0, x, y);
                        to = (ex as f32 + 0.5, ey as f32 + 0.5);
                    }
                    let what = match d.tool {
                        Tool::Line => soft::Outline::Line,
                        Tool::Rect => soft::Outline::Rect,
                        _ => soft::Outline::Ellipse,
                    };
                    soft::smooth_shape(
                        &mut doc.buf,
                        what,
                        d.from,
                        to,
                        eo.size as f32,
                        eo.fill_shape && d.tool != Tool::Line,
                        eo.round,
                        (d.a[3] != 0).then_some([d.a[0], d.a[1], d.a[2]]),
                        sel,
                    );
                }
                Tool::Line | Tool::Rect | Tool::Ellipse => {
                    doc.buf.revert();
                    shape(&mut doc.buf, &mut c, d.tool, d.x0, d.y0, x, y, d.a, shift);
                }
                Tool::Gradient => {
                    doc.buf.revert();
                    gradient(&mut doc.buf, &c, d.x0, d.y0, x, y, d.a, d.o);
                }
                Tool::Select | Tool::Lasso => {
                    if d.new_sel {
                        let (w, h) = (doc.buf.w, doc.buf.h);
                        let (ax, bx) = (d.x0.min(x).max(0), d.x0.max(x).min(w - 1));
                        let (ay, by) = (d.y0.min(y).max(0), d.y0.max(y).min(h - 1));
                        new_sel = Some(Rect::new(ax, ay, bx - ax + 1, by - ay + 1));
                    } else if let (Some(m), Some(_)) = (&d.mv, sel) {
                        let (nx, ny) = (m.sx + x - d.x0, m.sy + y - d.y0);
                        if let Some(shape) = place_moved(&mut doc.buf, m, nx, ny, wrap) {
                            self.shape = Some(shape);
                        }
                        new_sel = Some(Rect::new(nx, ny, m.fl.w, m.fl.h));
                    }
                }
                // The layer, or the selection when there is one; the selection follows it.
                Tool::Move => {
                    if let Some(m) = &d.mv {
                        let (nx, ny) = (m.sx + x - d.x0, m.sy + y - d.y0);
                        if let Some(shape) = place_moved(&mut doc.buf, m, nx, ny, wrap) {
                            self.shape = Some(shape);
                        }
                        if sel.is_some() {
                            new_sel = Some(Rect::new(nx, ny, m.fl.w, m.fl.h));
                        }
                    }
                }
                _ => {}
            }
        }
        self.rng = rng;
        doc.buf.keep_inside_guard();
        if new_sel.is_some() {
            self.sel = new_sel;
            if d.tool == Tool::Select && d.new_sel {
                self.shape = new_sel.filter(|_| self.opts.sel_ellipse).and_then(lasso::Shape::from_ellipse);
            }
        }
    }
    /// Sets the selection to `new`, joined with the one there was when the press came (`base`: Shift adds, Alt takes away,
    /// both keep the overlap). A click or a tiny loop leaves the selection as it was.
    fn join_sel(&mut self, base: Option<(Rect, Option<lasso::Shape>)>, new: Option<lasso::Shape>) {
        let Some((rect, shape)) = base else {
            self.shape = new;
            self.sel = self.shape.as_ref().map(|s| s.area);
            return;
        };
        match (shape.clone().or_else(|| lasso::Shape::from_rect(rect)), new) {
            (Some(b), Some(n)) => {
                self.shape = lasso::Shape::combine(&b, &n, self.cur_mode);
                self.sel = self.shape.as_ref().map(|s| s.area);
            }
            _ => {
                self.shape = shape;
                self.sel = Some(rect);
            }
        }
    }
    /// A click in Polygon mode adds a corner; a click on the first corner closes the shape (Enter does too).
    fn poly_point(&mut self, doc: &mut Doc, at: (f32, f32)) {
        let first = self.outline[0];
        if self.outline.len() >= 3 && (first.0 - at.0).hypot(first.1 - at.1) <= POLY_CLOSE_PX {
            self.poly_close(doc);
        } else {
            self.outline.push(at);
        }
    }
    /// Selects the polygon being clicked out, joined with the selection there was.
    fn poly_close(&mut self, doc: &mut Doc) {
        let new = lasso::Shape::from_outline(&self.outline, doc.buf.w, doc.buf.h).filter(|s| s.area.w * s.area.h > 1);
        self.outline.clear();
        if self.opts.lasso_fill {
            self.sel_base = None;
            self.lasso_fill(doc, new);
            return;
        }
        let base = self.sel_base.take();
        self.join_sel(base, new);
    }
    fn end_draw(&mut self, doc: &mut Doc) {
        let Some(d) = self.drag.take() else { return };
        let mut loop_fill = None;
        match d {
            Drag::Draw(mut d) => {
                if d.tool == Tool::Lasso && d.mv.is_none() && !self.opts.lasso_poly && self.opts.lasso_fill {
                    loop_fill = Some(lasso::Shape::from_outline(&self.outline, doc.buf.w, doc.buf.h).filter(|s| s.area.w * s.area.h > 1));
                    self.outline.clear();
                    self.sel_base = None;
                } else if d.tool == Tool::Lasso && d.mv.is_none() && !self.opts.lasso_poly {
                    // A click, or a loop too small to see, is a click away: it clears the selection.
                    self.shape = lasso::Shape::from_outline(&self.outline, doc.buf.w, doc.buf.h).filter(|s| s.area.w * s.area.h > 1);
                    self.sel = self.shape.as_ref().map(|s| s.area);
                    self.outline.clear();
                }
                if !d.soft.is_empty() {
                    let (force, sel) = (self.force(), self.sel);
                    for (flip, shift, stroke) in &mut d.soft {
                        stroke.move_to(&mut doc.buf, mirrored(d.raw, *flip, *shift), force, sel, false);
                    }
                    // Wet paper belongs to one canvas: another canvas starts dry.
                    if self.damp.0 != self.cur {
                        self.damp = (self.cur, Default::default());
                    }
                    let now = self.start.elapsed().as_secs_f64();
                    for (_, _, stroke) in &mut d.soft {
                        stroke.finish_on(&mut doc.buf, sel, &mut self.damp.1, now);
                    }
                    let uuid = self.opts.brush.uuid.clone();
                    self.wet_carry = d
                        .soft
                        .first()
                        .and_then(|(_, _, s)| s.carried())
                        .filter(|_| soft::Stroke::keeps_paint(&self.opts.brush))
                        .map(|c| (uuid, c));
                    self.line_from = Some(d.raw);
                }
                if d.tool == Tool::Select && d.new_sel && self.sel.is_some_and(|s| s.w * s.h <= 1) {
                    self.sel = None;
                }
                if matches!(d.tool, Tool::Select | Tool::Lasso)
                    && d.mv.is_none()
                    && !(d.tool == Tool::Lasso && self.opts.lasso_poly)
                    && !(d.tool == Tool::Lasso && self.opts.lasso_fill)
                {
                    if let Some(base) = self.sel_base.take() {
                        let new = if d.tool == Tool::Select {
                            self.shape.clone().or_else(|| self.sel.and_then(lasso::Shape::from_rect))
                        } else {
                            self.shape.clone()
                        };
                        self.join_sel(Some(base), new);
                    }
                }
                if doc.buf.end() {
                    doc.stack.wrote();
                    Self::mark_changed(doc);
                }
                doc.buf.guard = None;
                doc.buf.lock_alpha = false;
                // A carried selection stays floating: the next drag moves the same piece.
                self.float = match (d.mv, self.sel) {
                    (Some(mv), Some(at)) if !self.opts.wrap => {
                        Some(Float { doc: doc.id, layer: doc.stack.active, version: doc.buf.version, at, mv })
                    }
                    _ => None,
                };
            }
            _ => {}
        }
        if let Some(shape) = loop_fill {
            self.lasso_fill(doc, shape);
        }
    }
    fn inside_selection(&self, x: i32, y: i32) -> bool {
        self.sel.is_some_and(|s| s.contains(x, y)) && self.active_shape().is_none_or(|shape| shape.holds(x, y))
    }
    /// The piece a Select, Lasso or Move drag carries: the one still floating from the last drag, or the selection
    /// (the whole layer when nothing is selected) lifted now.
    fn carry(&self, doc: &Doc, copy: bool) -> Mv {
        let sel = self.sel;
        if let (Some(f), Some(at)) = (&self.float, sel) {
            if f.doc == doc.id && f.layer == doc.stack.active && f.version == doc.buf.version && f.at == at && !self.opts.wrap {
                return Mv { sx: at.x, sy: at.y, ..f.mv.clone() };
            }
        }
        Mv::lift(&doc.buf, sel.unwrap_or(doc.buf.full()), self.active_shape(), copy)
    }
    /// The one way to clear a selection, for every selection tool: a click away, Esc, Ctrl+D (as in painting apps; the
    /// module-scope rule in docs/design.md) and Edit > Deselect.
    fn deselect(&mut self) {
        self.sel = None;
        self.shape = None;
        self.float = None;
    }
    fn sample_xy(&self, doc: &Doc, x: i32, y: i32) -> Option<(i32, i32)> {
        if self.opts.tile {
            Some((x.rem_euclid(doc.buf.w), y.rem_euclid(doc.buf.h)))
        } else if x < 0 || y < 0 || x >= doc.buf.w || y >= doc.buf.h {
            None
        } else {
            Some((x, y))
        }
    }
    fn pick_at(&mut self, doc: &Doc, x: i32, y: i32, button: u8) {
        let Some((x, y)) = self.sample_xy(doc, x, y) else { return };
        // The sample is the pixel, or a 3x3 or 5x5 square of them, averaged by alpha so empty pixels do not dim it.
        let r = match self.opts.pick_size {
            3 => 1,
            5 => 2,
            _ => 0,
        };
        let (mut sum, mut alpha) = ([0f32; 3], 0f32);
        for py in y - r..=y + r {
            for px in x - r..=x + r {
                let (px, py) = if self.opts.tile {
                    (px.rem_euclid(doc.buf.w), py.rem_euclid(doc.buf.h))
                } else if px < 0 || py < 0 || px >= doc.buf.w || py >= doc.buf.h {
                    continue;
                } else {
                    (px, py)
                };
                let p = if self.opts.pick_layer { doc.buf.get(px, py) } else { doc.stack.seen(&doc.buf, px, py) };
                let a = p[3] as f32 / 255.0;
                alpha += a;
                for k in 0..3 {
                    sum[k] += p[k] as f32 * a;
                }
            }
        }
        // An empty sample picks transparent, so the picker can take the eraser colour back (QA-0045).
        if alpha <= 0.0 {
            self.set_clear(button);
            return;
        }
        let c = sum.map(|v| (v / alpha).round().clamp(0.0, 255.0) as u8);
        self.set_color(button, c);
        self.push_recent(c);
    }

    fn undo(&mut self, doc: &mut Doc) {
        if self.live.is_some() {
            return self.adjust_cancel(doc);
        }
        if self.xform.is_some() {
            return self.xform_undo(doc);
        }
        if doc.stack.undo(&mut doc.buf) {
            self.after_history(doc);
        }
    }
    fn redo(&mut self, doc: &mut Doc) {
        if self.xform.is_some() {
            return self.xform_redo();
        }
        if self.live.is_some() {
            return;
        }
        if doc.stack.redo(&mut doc.buf) {
            self.after_history(doc);
        }
    }
    fn is_soft(&self, t: Tool) -> bool {
        t == Tool::Brush || (t == Tool::Eraser && self.opts.smooth)
    }
    /// The brush the current tool draws with: the smooth eraser has its own (card 140).
    fn tool_brush(&self) -> &crate::gfx::brush::model::Brush {
        if self.tool == Tool::Eraser { &self.opts.eraser_brush } else { &self.opts.brush }
    }
    fn tool_brush_mut(&mut self) -> &mut crate::gfx::brush::model::Brush {
        if self.tool == Tool::Eraser { &mut self.opts.eraser_brush } else { &mut self.opts.brush }
    }
    /// Smooth shapes are drawn analytically (soft::smooth_shape), so they take the soft brush's size; hard-pixel tools stamp every pixel and stay at MAX_BRUSH.
    fn size_cap(&self) -> i32 {
        if matches!(self.tool, Tool::Line | Tool::Rect | Tool::Ellipse) && self.opts.smooth { MAX_SOFT_BRUSH as i32 } else { MAX_BRUSH }
    }
    /// The size the current tool draws at: the pixel eraser keeps its own (card 140).
    fn tool_size_mut(&mut self) -> &mut i32 {
        match self.tool {
            Tool::Eraser => &mut self.opts.eraser_size,
            Tool::Clone | Tool::Heal => &mut self.opts.clone_size,
            _ => &mut self.opts.size,
        }
    }
    fn force(&self) -> f32 {
        if self.pen_pressure { self.shaped_pressure().unwrap_or(1.0) } else { 1.0 }
    }
    /// The pressure for the first dab of a stroke. A pen's press arrives before its first reading: drawing that dab at
    /// full size left a stray dot at the start of the line (QA-0077), so it starts light instead.
    fn start_force(&self) -> f32 {
        if self.pen_pressure && self.pen_seen && self.pressure.is_none() { 0.0 } else { self.force() }
    }
    fn after_history(&mut self, doc: &Doc) {
        self.sel = self.sel.map(|s| s.clip(doc.buf.w, doc.buf.h)).filter(|s| !s.is_empty());
        Self::mark_changed(doc);
    }
    /// True (and says why in the status bar) when the current layer can't take paint because it is a folder or in a
    /// hidden folder (QA-0149): its pixels would never show.
    fn refuse_locked(&mut self, doc: &Doc) -> bool {
        if doc.stack.refuses_paint() {
            self.status = "This layer can't take paint: unlock or rasterize it".into();
            return true;
        }
        false
    }
    fn refuse_folder(&mut self, doc: &Doc) -> bool {
        let k = doc.stack.active;
        // A folder's mask can be painted on (QA-0194); its own pixels can't.
        if doc.stack.list[k].folder && !doc.stack.editing_mask() {
            self.status = "This is a folder: pick a layer in it to paint on".into();
            return true;
        }
        if doc.stack.hidden_by_folder(k) {
            self.status = "This layer's folder is hidden: show the folder to paint on the layer".into();
            return true;
        }
        false
    }
    fn filter(&mut self, doc: &mut Doc, whole: bool, f: impl FnOnce(Img) -> Img) {
        if self.refuse_folder(doc) {
            return;
        }
        if self.refuse_locked(doc) {
            return;
        }
        doc.buf.guard = if whole { None } else { self.active_shape() };
        let r = if whole { doc.buf.full() } else { self.sel.unwrap_or(doc.buf.full()) };
        let out = f(doc.buf.crop(r));
        if out.w == r.w && out.h == r.h {
            doc.buf.begin();
            doc.buf.write_img(r.x, r.y, &out);
            if doc.buf.end() {
                doc.stack.wrote();
            }
        } else {
            doc.buf.replace_all(out.w, out.h, out.d);
            doc.stack.wrote();
            self.sel = None;
            self.fit_pending = true;
        }
        Self::mark_changed(doc);
    }
    /// The selection as a shape, a plain rectangle included.
    fn base_shape(&self) -> Option<lasso::Shape> {
        self.active_shape().or_else(|| self.sel.and_then(lasso::Shape::from_rect))
    }
    fn active_shape(&self) -> Option<lasso::Shape> {
        self.shape.clone().filter(|shape| Some(shape.area) == self.sel)
    }
    fn guard_for_tool(&self) -> Option<lasso::Shape> {
        // Tools that move or pick the selection itself are not held inside it.
        if matches!(self.tool, Tool::Select | Tool::Lasso | Tool::Text | Tool::Move | Tool::Wand) { None } else { self.active_shape() }
    }
    fn copy_sel(&mut self, doc: &Doc) {
        match self.sel {
            Some(s) => {
                let piece = lasso::crop(&doc.buf, s, self.active_shape().as_ref());
                // Also on the system clipboard, so Paste takes the newest copy from here or from another program.
                self.clip_local_only = crate::platform::clipboard::copy_image(piece.w as usize, piece.h as usize, piece.d.clone()).is_err();
                self.clip = Some(piece);
                self.status = "Copied".into();
            }
            None => self.status = "Nothing selected".into(),
        }
    }
    fn clear_sel(&mut self, doc: &mut Doc) {
        if self.refuse_folder(doc) {
            return;
        }
        if self.refuse_locked(doc) {
            return;
        }
        if let Some(s) = self.sel {
            doc.buf.guard = None;
            doc.buf.begin();
            match self.active_shape() {
                Some(shape) => lasso::clear(&mut doc.buf, s, Some(&shape)),
                None => clear_rect(&mut doc.buf, s),
            }
            if doc.buf.end() {
                doc.stack.wrote();
                Self::mark_changed(doc);
            }
        }
    }
    /// Paste: a picture from the system clipboard (a screenshot, a copy from another program), else Paint's
    /// own copy, as a new layer in the transform box, centred, ready to move and size.
    fn paste(&mut self, doc: &mut Doc) {
        if self.refuse_folder(doc) {
            return;
        }
        if self.refuse_locked(doc) {
            return;
        }
        let outside = crate::platform::clipboard::paste_image().filter(|(w, h, d)| d.len() == w * h * 4).map(|(w, h, d)| Img {
            w: w as i32,
            h: h as i32,
            d,
        });
        let Some(img) = outside.or_else(|| self.clip.clone()) else {
            self.status = "Clipboard empty".into();
            return;
        };
        doc.stack.add(&mut doc.buf, None, Some("Pasted".into()));
        self.place_import(doc, img);
    }
    fn export_as(
        &mut self,
        doc: &Doc,
        name: &str,
        fmt: file_formats::ExportFmt,
        quality: u8,
        tags: crate::modules::PictureTags,
        colour: file_formats::ExportColour,
    ) {
        let n = format!("{name}.{}", fmt.ext());
        let (label, ext) = (fmt.label(), fmt.ext());
        match fmt
            .encode_in(&doc.stack, &doc.buf, tags, quality, colour)
            .map(|b| crate::ui::files::save_bytes(move || crate::ui::files::Dialog::new().add_filter(label, &[ext]).set_file_name(&n), b))
        {
            Ok(_) => {}
            Err(e) => self.status = format!("Export failed: {e}"),
        }
    }
    fn start_import(&mut self, p: &std::path::Path) {
        self.start_import_as(p, false);
    }
    fn start_import_as(&mut self, p: &std::path::Path, into: bool) {
        let (w, h, d, layered) = if file_formats::is_layered(p) {
            let Some((stack, live)) = file_formats::open_layered(p) else {
                self.status = format!("Could not read {}", p.display());
                return;
            };
            (live.w as u32, live.h as u32, stack.flat(&live), Some(Box::new((stack, live))))
        } else {
            let Ok(b) = std::fs::read(p) else {
                self.status = format!("Could not read {}", p.display());
                return;
            };
            let Some((w, h, d, from)) = crate::imgfmt::decode_rgba_managed(&b) else {
                self.status = "Could not decode image".into();
                return;
            };
            if let Some(from) = from {
                self.status = file_formats::converted_note(&from);
            }
            (w, h, d, None)
        };
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("image").to_string();
        let (iw, ih) = (w.min(new_texture::MAX_SIDE as u32) as i32, h.min(new_texture::MAX_SIDE as u32) as i32);
        self.dialog = Some(Dialog::Import {
            name,
            img: Img { w: w as i32, h: h as i32, d },
            into: into && self.cur.is_some(),
            w: iw,
            h: ih,
            layered,
        });
    }

    fn draw_noise(w: i32, h: i32) -> Vec<u8> {
        let mut i = Img::new(w, h);
        i.d.chunks_mut(4).for_each(|p| p[3] = 255);
        i.d.chunks_mut(4).for_each(|p| p[..3].fill(128));
        ops::add_noise(&mut i, 15.0, 7);
        i.d
    }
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
        let h = l.trim_start_matches('#');
        if h.len() >= 6 {
            if let Some(c) = ops::hex2rgb(&h[..6]) {
                out.push(c);
            }
        }
    }
    out
}

impl Tab for Paint {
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
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "paint_layer_name");
        }
        let ctx = ui.ctx().clone();
        self.shortcuts.show(&ctx, "Paint shortcuts", actions::TAB, &actions::ACTIONS);
        self.consume_shared_events(cx);
        self.board_pick(ui);
        let mut doc = self.sync(cx);
        self.timelapse_capture(cx);
        self.place_on_board(cx);
        self.xform_check(doc.as_mut());
        if !self.queued.is_empty()
            && let Some(d) = doc.as_mut()
        {
            self.xform_commit(d);
        }
        self.run_queued(doc.as_mut());
        self.thumbs(&ctx, cx);
        if let Some(p) = crate::ui::files::take("paint_img") {
            self.start_import(&p);
        }
        self.take_imports(&mut doc);
        if let Some(p) = crate::ui::files::take(references::PICK_KEY) {
            self.add_reference(&p);
        }
        let width = ui.available_rect_before_wrap().width();
        let hidden = crate::ui::dock::adaptive::tab_hides(&ctx);
        // Docked panels touch each other and the window edges, each outlined (docs/design.md, QA-0007).
        egui::Panel::top("paint_top").frame(crate::theme::dock_bar()).show(ui, |ui| self.top_bar(ui, cx, &mut doc));
        if doc.is_some() {
            egui::Panel::top("paint_tool_bar").frame(crate::theme::dock_bar()).show(ui, |ui| self.tool_bar(ui, &mut doc));
        }
        egui::Panel::bottom("paint_status").frame(crate::theme::dock_bar()).show(ui, |ui| self.status_bar(ui, doc.as_ref()));
        if !hidden {
            egui::Panel::left("paint_tools")
                .exact_size(TOOL_COLUMN_W)
                .resizable(false)
                .frame(crate::theme::dock())
                .show(ui, |ui| self.tool_column(ui));
        }
        // Colour, Brushes and Layers are separate docks, each shown or hidden on its own (QA review F4). They share a
        // column and touch from top to bottom; the last one open takes the rest of the height. Their order and side
        // are moved with the buttons on each dock (QA-0044) and kept between runs.
        // Screenshots of the built-in templates (dev builds only): KILN_PAINT_TEMPLATE names the one to show.
        #[cfg(feature = "dev")]
        if let Some(w) = std::env::var("KILN_PAINT_TEMPLATE").ok().and_then(|n| docks::presets().into_iter().find(|w| w.name == n)) {
            self.apply_layout(&ctx, &w.layout);
        }
        let lay_id = docks::lay_id();
        self.keep_docks(&ctx);
        let plan = self.dock_plan(ui, width, doc.is_some(), hidden);
        let docked = |s: crate::ui::dock::adaptive::Side| matches!(s, crate::ui::dock::adaptive::Side::Dock { tabbed: false, .. });
        let mut lay = docks::read_lay(&ctx);
        let open = [self.colour_open, self.brushes_open, self.layers_open, self.preview_open];
        let mut floats = docks::read_floats(&ctx);
        let in_column: [bool; docks::COLUMN] =
            std::array::from_fn(|k| open[k] && (0..DOCK_TABS[k].len()).any(|t| floats[docks::fkey(k, t)].is_none()));
        let mut floated = None;
        let mut moved = None;
        let mut hidden = None;
        let rects_id = egui::Id::unique("paint_dock_rects");
        let prev: [Option<ERect>; docks::COLUMN] = ctx.data(|m| m.get_temp(rects_id)).unwrap_or_default();
        let mut rects: [Option<ERect>; docks::COLUMN] = [None; docks::COLUMN];
        let mut dropped = None;
        let centre = ctx.content_rect().center().x;
        let mut props_left = false;
        for left in [false, true] {
            if !docked(if left { plan.left } else { plan.right }) {
                continue;
            }
            let shown: Vec<usize> = lay.0.iter().copied().filter(|k| in_column[*k] && lay.1[*k] == left).collect();
            // Tool properties sits under the left column's docks (mockup Main: Brush settings under Brushes).
            let props_here = left && self.props_open && !shown.is_empty() && !docks::props_kept(&ctx).is_empty();
            props_left |= props_here;
            let Some(d) = doc.as_mut().filter(|_| !shown.is_empty()) else { continue };
            let side = if left { egui::Panel::left("paint_docks_left") } else { egui::Panel::right("paint_layers") };
            side.default_size(DOCK_W).size_range(DOCK_MIN_W..=DOCK_MAX_W).frame(egui::Frame::NONE).show(ui, |ui| {
                for (n, &k) in shown.iter().enumerate() {
                    let id = docks::FOLD_IDS[k];
                    // A tab floating as its own dock is not also in this one.
                    let kept: Vec<usize> = (0..DOCK_TABS[k].len()).filter(|t| floats[docks::fkey(k, *t)].is_none()).collect();
                    let tab_list: Vec<crate::ui::dock::PanelTab> = kept.iter().map(|t| DOCK_TABS[k][*t]).collect();
                    let tabs = &tab_list[..];
                    let name = tabs[0].name;
                    let active = crate::ui::dock::active(&ctx, id, tabs.len());
                    let page = kept[active];
                    // The frame (crate::ui::dock) draws the header: the tab, which moves the dock when dragged, the
                    // dock's menu and its fold (QA-0215: no arrows on the header).
                    let spec = crate::ui::dock::PanelSpec { id, tabs, active, menu: true, fold: true, control_rows: 0, footer: false };
                    let folded = crate::ui::dock::folded(&ctx, id);
                    let mut body = |ui: &mut egui::Ui| {
                        let mut menu = |ui: &mut egui::Ui| {
                            if n > 0
                                && crate::theme::icon_text_button(ui, "up", &format!("Move {name} up"), false, "Above the dock over it")
                                    .clicked()
                            {
                                moved = Some((k, shown[n - 1]));
                                ui.close();
                            }
                            if n + 1 < shown.len()
                                && crate::theme::icon_text_button(
                                    ui,
                                    "down",
                                    &format!("Move {name} down"),
                                    false,
                                    "Below the dock under it",
                                )
                                .clicked()
                            {
                                moved = Some((k, shown[n + 1]));
                                ui.close();
                            }
                            let (icon, to) = if left { ("right", "right") } else { ("left", "left") };
                            let tip = "Dragging the tab moves it too";
                            if crate::theme::icon_text_button(ui, icon, &format!("Move {name} to the {to} of the canvas"), false, tip)
                                .clicked()
                            {
                                moved = Some((k, k));
                                ui.close();
                            }
                            let tip = "Show it again from the Docks menu";
                            if crate::theme::icon_text_button(ui, "eye", &format!("Hide {name}"), false, tip).clicked() {
                                hidden = Some(k);
                                ui.close();
                            }
                        };
                        let parts = crate::ui::dock::Parts { menu: Some(&mut menu), ..Default::default() };
                        let out = crate::ui::dock::show(ui, &spec, parts, |ui| self.dock_page(ui, cx, k, page, d));
                        if let Some(i) = out.picked {
                            crate::ui::dock::set_active(&ctx, id, i);
                        }
                        rects[k] = Some(out.frame);
                        // Dragging the tab moves the dock: drop it on another dock (above or below it) or on the other half of the window.
                        let Some(tab) = out.drag else { return };
                        if tab.dragged() {
                            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                            if let Some(p) = ctx.pointer_latest_pos() {
                                let (to_left, target) = dock_drop(p, centre, &prev, &lay, &in_column, k);
                                let area = match target {
                                    Some((j, after)) => prev[j].map(|r| {
                                        if after {
                                            ERect::from_min_max(pos2(r.min.x, r.center().y), r.max)
                                        } else {
                                            ERect::from_min_max(r.min, pos2(r.max.x, r.center().y))
                                        }
                                    }),
                                    None => None,
                                }
                                .unwrap_or_else(|| {
                                    let c = ctx.content_rect();
                                    if to_left {
                                        ERect::from_min_max(c.min, pos2(centre, c.max.y))
                                    } else {
                                        ERect::from_min_max(pos2(centre, c.min.y), c.max)
                                    }
                                });
                                ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("paint_dock_drop")))
                                    .rect_filled(area, 6.0, crate::theme::a(crate::theme::ACCENT, 64));
                            }
                        }
                        if tab.drag_stopped()
                            && let Some(p) = ctx.pointer_latest_pos()
                        {
                            let (to_left, target) = dock_drop(p, centre, &prev, &lay, &in_column, k);
                            let zone = crate::ui::dock::movable::zone_at(ctx.content_rect(), p);
                            if target.is_none() && !matches!(zone, Some(crate::ui::dock::Edge::Left | crate::ui::dock::Edge::Right)) {
                                let q = crate::ui::dock::movable::clamp_float(p - egui::vec2(60.0, 14.0), ctx.content_rect());
                                floated = Some((k, [q.x, q.y]));
                            } else {
                                dropped = Some((k, to_left, target));
                            }
                        }
                    };
                    if n + 1 == shown.len() && !props_here {
                        egui::CentralPanel::default().frame(crate::theme::flush_dock()).show(ui, |ui| body(ui));
                    } else {
                        let panel = egui::Panel::top(id).frame(crate::theme::flush_dock());
                        let panel = if folded {
                            panel.resizable(false).exact_size(crate::ui::dock::folded_height())
                        } else {
                            // fixed_panel does not report its height, so the dock gets a starting height to drag from.
                            let start = if k == 0 { DOCK_START_H_COLOUR } else { DOCK_START_H_BRUSHES };
                            panel
                                .resizable(true)
                                .default_size(start)
                                .size_range(if k == 0 { DOCK_MIN_H_COLOUR } else { DOCK_MIN_H }..=640.0)
                        };
                        panel.show(ui, |ui| body(ui));
                    }
                }
                if props_here {
                    egui::CentralPanel::default().frame(crate::theme::flush_dock()).show(ui, |ui| {
                        if self.props_dock(ui, Some(d), false) {
                            self.props_open = false;
                        }
                    });
                }
            });
        }
        if let Some((k, at)) = floated {
            for t in 0..DOCK_TABS[k].len() {
                floats[docks::fkey(k, t)] = Some(at);
            }
            ctx.data_mut(|m| m.insert_persisted(docks::float_id(), floats));
        }
        let mut redock: Option<(usize, Vec<usize>, bool)> = None;
        let open_all = self.open_flags();
        if doc.is_some() {
            for (k, tabs) in DOCK_TABS.iter().enumerate() {
                if !open_all[k] {
                    continue;
                }
                // Tabs floating at the same spot are one dock; a tab pulled out on its own is a dock of one.
                let mut spots: Vec<([f32; 2], Vec<usize>)> = Vec::new();
                for t in 0..tabs.len() {
                    let Some(pos) = floats[docks::fkey(k, t)] else { continue };
                    match spots.iter_mut().find(|(p, _)| *p == pos) {
                        Some((_, ts)) => ts.push(t),
                        None => spots.push((pos, vec![t])),
                    }
                }
                for (pos, ts) in spots {
                    let out = self.float_dock(&ctx, cx, (k, &ts), pos, &mut doc);
                    if let Some(at) = out.moved {
                        for t in &ts {
                            floats[docks::fkey(k, *t)] = Some(at);
                        }
                        ctx.data_mut(|m| m.insert_persisted(docks::float_id(), floats));
                    }
                    if let Some(left) = out.dock_to {
                        redock = Some((k, ts.clone(), left));
                    }
                    if out.hide {
                        if k == docks::PROPS {
                            self.props_open = false;
                        } else if hidden.is_none() {
                            hidden = Some(k);
                        }
                    }
                }
            }
        }
        if let Some((k, ts, left)) = redock {
            for t in ts {
                floats[docks::fkey(k, t)] = None;
            }
            ctx.data_mut(|m| m.insert_persisted(docks::float_id(), floats));
            if k < docks::COLUMN {
                lay.1[k] = left;
                ctx.data_mut(|m| m.insert_persisted(lay_id, lay));
            }
        }
        match hidden {
            Some(0) => self.colour_open = false,
            Some(1) => self.brushes_open = false,
            Some(2) => self.layers_open = false,
            Some(_) => self.preview_open = false,
            None => {}
        }
        ctx.data_mut(|m| m.insert_temp(rects_id, rects));
        if let Some((k, to_left, target)) = dropped {
            lay.1[k] = to_left;
            let mut order: Vec<usize> = lay.0.iter().copied().filter(|x| *x != k).collect();
            let at = target.and_then(|(j, after)| order.iter().position(|x| *x == j).map(|i| i + usize::from(after)));
            order.insert(at.unwrap_or(order.len()), k);
            lay.0 = std::array::from_fn(|i| order[i]);
            ctx.data_mut(|m| m.insert_persisted(lay_id, lay));
        }
        if let Some((a, b)) = moved {
            if a == b {
                lay.1[a] = !lay.1[a];
            } else if let (Some(i), Some(j)) = (lay.0.iter().position(|x| *x == a), lay.0.iter().position(|x| *x == b)) {
                lay.0.swap(i, j);
            }
            ctx.data_mut(|m| m.insert_persisted(lay_id, lay));
        }
        // Added after the layers dock so it sits between that dock and the canvas.
        self.adaptive_docks(ui, cx, &plan, &mut doc);
        if self.props_open && !props_left && doc.is_some() && docked(plan.right) {
            if self.props_dock(ui, doc.as_mut(), true) {
                self.props_open = false;
            }
        }
        let empty = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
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
        self.navigator_card(&ctx, cx, &doc);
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
            // Layer changes become one undo step each, a slider drag when the pointer is let go.
            d.stack.track(!ctx.input(|i| i.pointer.any_down()));
        }
        if let Some(d) = doc {
            self.docs.insert(d.id, d);
        }
    }
    fn open_asset_file(&mut self, p: &std::path::Path, cx: &mut TabCtx) -> bool {
        let Some((w, h, px)) = std::fs::read(p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)) else { return false };
        let side = new_texture::MIN_SIDE as u32..=new_texture::MAX_SIDE as u32;
        if !side.contains(&w) || !side.contains(&h) {
            self.status = format!("Paint edits pictures from {} to {} pixels a side", side.start(), side.end());
            return false;
        }
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("image").to_string();
        self.linked = Some(self.add_tex(cx, &name, w as i32, h as i32, px));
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
        for d in self.docs.values() {
            if d.push_at.get().is_some() {
                let flat = match &d.view {
                    Some(view) if d.buf.dirty.is_none() && d.stale.is_none() && !d.stack.simple() => view.px.clone(),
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
        for (id, d) in &self.docs {
            match d.stack.save(&d.buf) {
                Some(made) => {
                    all.insert(*id, made);
                }
                None => {
                    all.remove(id);
                }
            }
        }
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
            self.cur = s.cur;
            self.tool = match s.tool {
                Tool::Smudge | Tool::Blur => Tool::Brush,
                t => t,
            };
            self.wheel = s.wheel;
            self.brush_tweaks = s.brush_tweaks;
            self.open = s.open;
            self.board_on = s.board_on;
            self.board_pos = s.board_pos;
            self.refs_shown = s.refs_shown;
            self.guides = s.guides;
            self.assist = s.assist;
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

/// Where a dragged dock lands: the side under the pointer, and the dock it is over with whether it goes after it.
fn dock_drop(
    p: Pos2,
    centre: f32,
    rects: &[Option<ERect>; docks::COLUMN],
    lay: &docks::DockLay,
    open: &[bool; docks::COLUMN],
    k: usize,
) -> (bool, Option<(usize, bool)>) {
    let left = p.x < centre;
    let target = lay
        .0
        .iter()
        .copied()
        .filter(|j| *j != k && open[*j] && lay.1[*j] == left)
        .find_map(|j| rects[j].filter(|r| r.contains(p)).map(|r| (j, p.y > r.center().y)));
    (left, target)
}
