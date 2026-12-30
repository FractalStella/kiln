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

pub(crate) mod actions;
mod adjust;
mod adjust_form;
mod adjust_panel;
mod adjust_ui;
mod aids;
mod anim;
mod app_file;
mod assist_ui;
mod blanks;
mod blurs;
mod board;
mod board_files;
mod board_groups;
mod board_select;
mod booklet;
mod booklet_ui;
mod brush_library;
mod brush_panel;
mod buf;
mod canvas;
mod canvas_tabs;
mod canvases;
mod chrome;
mod colour_panel;
mod copy_out;
mod crop;
mod cursor;
mod dialogs;
mod doc;
mod docks;
mod dots;
mod dots_ui;
mod drops;
mod edit_menu;
mod effects;
mod exporting;
mod file_formats;
mod fill;
mod filter_brush;
mod float;
mod frames_ui;
mod gallery;
mod gpu_stack;
pub mod gradient;
mod guides;
mod harness;
mod history_panel;
mod import_menu;
mod indexed_ui;
mod input;
pub mod lasso;
mod layer_panel;
mod layers;
mod letters;
mod links;
mod links_ui;
mod loading;
mod loads;
mod loop_fill;
mod navigator;
pub(crate) mod new_texture;
mod node_form;
mod node_menu;
mod nodes;
mod nodes_ui;
mod ops;
mod parts;
mod pen_curve;
mod pinned;
mod preview;
mod quick;
mod quick_panel;
mod quickshape;
mod references;
mod scribbles;
mod sel_bar;
mod selection;
mod slots;
mod soft;
mod state;
mod status_bar;
mod strokes;
mod symmetry;
mod symmetry_ui;
mod timelapse;
mod tip_cursor;
mod tool_bar;
mod tool_column;
mod tool_icons;
mod tool_kit;
mod tools;
mod transform;
mod trash;
mod view;
mod warp;
mod wires;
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
const FLIP_TIP: &str = "See the view mirrored, to check the drawing; the picture does not change";

struct Doc {
    id: u32,
    buf: PixBuf,
    gpu: GpuDoc,
    /// The shared texture's revision this canvas last put there or was read from.
    rev: Cell<u32>,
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
    /// What the picture shown last has on top of the layers' own pixels (`show_peek`).
    peek: Option<doc::Peek>,
    /// When `show` last drew this canvas (`drop_idle_gpu`).
    shown_at: Option<Instant>,
    /// The mark of the shared texture at a revision (`Doc::picture_mark`).
    mark: Cell<Option<(u32, u64)>>,
}

impl Paint {
    fn saved(&self) -> Saved {
        Saved {
            opts: self.opts.clone(),
            c1: self.col.c1,
            c2: self.col.c2,
            clear: self.col.clear,
            recent: self.col.recent.clone(),
            palette: self.col.palette.clone(),
            cur: self.canvases.cur,
            tool: self.tool,
            wheel: self.col.wheel,
            kit: Some(self.kit.clone()),
            open: self.canvases.open.clone(),
            fresh: self.canvases.fresh.clone(),
            was_at: self.canvases.was_at.clone(),
            used: self.canvases.used.clone(),
            trash: self.trash_list(),
            main: self.main_canvas(),
            board_on: self.board.board_on,
            board_pos: self.board.board_pos.clone(),
            links: self.joined.links.clone(),
            refs: self.reference_metas(),
            refs_shown: self.canvases.refs_shown,
            guides: self.rules.guides.iter().map(|(id, g)| (*id, g.clone())).chain(self.trash_guides()).collect(),
            assist: self.rules.old_rulers.clone(),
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
    /// Where the carried piece goes next; it is put there once a frame (`carry_on`), however often the pointer moved.
    mv_to: Option<(i32, i32)>,
    /// How many points of a Lasso fill's loop the layer shows filled (`loop_fill.rs`).
    filled: usize,
    path: Vec<(f32, f32)>,
    rest_at: (f32, f32),
    rest_since: std::time::Instant,
    snapped: bool,
    /// The options, brush and tip the stroke started with (pressure aside), so switching tools, brushes or settings
    /// mid-stroke changes nothing.
    eo: Opts,
    brush: crate::gfx::brush::model::Brush,
    /// The tip with the pen's pressure on it now (`size` is its size before pressure).
    tip: tool_kit::Tip,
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
fn place_moved(buf: &mut PixBuf, m: &mut Mv, nx: i32, ny: i32, wrap: bool) -> Option<lasso::Shape> {
    // The layer as it was without the piece, so a piece carried again leaves no new hole behind it. Only where the piece
    // lies now: everywhere else the layer is so already.
    float::restore(buf, &m.base, m.lies);
    let lies = Rect::new(nx, ny, m.fl.w, m.fl.h);
    m.lies = if wrap && lies.clip(buf.w, buf.h) != lies { buf.full() } else { lies };
    if let Some((_, _, was)) = m.home.as_ref().filter(|(x, y, _)| (*x, *y) == (nx, ny)) {
        blit(buf, was, nx, ny, false, false);
        return m.shaped.as_ref().map(|s| s.moved_to(nx, ny));
    }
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
        last: Pos2,
    },
    /// Ctrl+Space drag (QA-0090): zooms about where the drag started, right to zoom in, left to zoom out.
    Zoom {
        anchor: Pos2,
        zoom0: f32,
    },
    /// Shift+Space drag (QA-0175): turns the view about the middle of the canvas area, following the pointer's angle.
    Turn {
        centre: Pos2,
        angle0: f32,
        rot0: f32,
    },
    Pick(u8),
    Draw(Draw),
    Scribble(scribbles::Scribbling),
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
    /// Paint's own settings (`settings_page`).
    Settings,
    /// Make a palette from the canvas's colours.
    Extract,
    New(Box<new_texture::Form>),
    /// `anchor` is the 3x3 cell the picture keeps when cropping: (0, 0) top-left, (1, 1) centre.
    Resize {
        w: i32,
        h: i32,
        mode: ResizeMode,
        anchor: (i32, i32),
        /// Width and height change together.
        keep_shape: bool,
    },
    Rename {
        id: u32,
        name: String,
    },
    Delete {
        id: u32,
    },
    /// A deleted canvas goes for good.
    Forget {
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
    wheel: crate::ui::colour::wheel::Shape,
    /// What each tool draws with (`ToolKit`); None in a state saved before it, read by `ToolKit::from_old_state`.
    kit: Option<tool_kit::ToolKit>,
    /// The canvases with a tab, in order (QA-0121).
    open: Vec<u32>,
    /// Canvases made here and never drawn on (blanks.rs).
    fresh: std::collections::BTreeSet<u32>,
    /// Where those put away lay on the board, when each was last in front, and the deleted ones (trash.rs).
    was_at: std::collections::BTreeMap<u32, [i32; 2]>,
    used: std::collections::BTreeMap<u32, i64>,
    trash: std::collections::BTreeMap<u32, trash::About>,
    main: Option<u32>,
    /// The board: open canvases side by side on one surface (board.rs), and where each lies on it.
    board_on: bool,
    board_pos: std::collections::BTreeMap<u32, [i32; 2]>,
    /// The booklets and nodes on it (links.rs).
    links: links::Links,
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
            kit: None,
            open: vec![],
            fresh: Default::default(),
            was_at: Default::default(),
            used: Default::default(),
            trash: Default::default(),
            main: None,
            board_on: false,
            board_pos: Default::default(),
            links: Default::default(),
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
    /// The canvases: their pictures, the tabs, reference images and what is being loaded or saved (canvases.rs, loading.rs).
    canvases: parts::Canvases,
    /// Artboards: every open canvas side by side on one surface (board.rs).
    board: parts::Board,
    /// What the board joins: booklets, arrows and nodes (links.rs, links_ui.rs).
    joined: links_ui::Joined,
    /// The joined canvases as a booklet on a table, in place of the canvas (booklet_ui.rs).
    preview: booklet_ui::Slot,
    /// The work on flats layers (scribbles.rs).
    scribbles: scribbles::Scribbles,
    tool: Tool,
    opts: Opts,
    /// The brush colours, recent colours, the palette and the wheel (colours, palette).
    col: parts::Colours,
    /// Where the copy of the picture a selection drag began in lies, so it counts as the middle copy (3x3 preview).
    tile_off: (i32, i32),
    /// The pen: pressure readings, its curve and calibration (pen_curve.rs).
    pen: parts::Pen,
    /// The pointer is over the canvas, so the Back button (pen, mouse, Alt+Left) undoes instead of leaving Paint.
    back_undoes: bool,
    keys_were: parts::KeysWere,
    /// The pointer button that started the drag in progress.
    drag_button: Option<egui::PointerButton>,
    /// The Navigator's picture, kept while the canvas does not change: (doc id, revision, texture).
    nav_tex: Option<(u32, u32, usize, egui::TextureHandle)>,
    /// Timelapse recordings (QA-0205).
    lapse: parts::Lapse,
    /// The canvas view: zoom, pan, turn and flip, and the area it is drawn in (view.rs).
    view: parts::View,
    drag: Option<Drag>,
    /// The selection, its outline, the floating piece and the clipboard (selection.rs, float.rs, lasso.rs).
    pick: parts::Pick,
    /// The Text and Panels tools: what is picked and what the next one starts with (letters.rs).
    text: letters::Letters,
    /// The soft brush's tip edge for the cursor, with what it was made from, so it is found again only when the tip changes.
    tip_cursor: Option<(TipKey, Vec<(f32, f32)>)>,
    mouse: Option<(i32, i32)>,
    /// The adjustments' and filters' settings, and the one that is open with its live preview (adjust_ui.rs).
    adjust: adjust::Params,
    live: Option<adjust_ui::Live>,
    /// Guides, drawing rulers and symmetry in use, with what is being dragged (guides.rs, aids.rs, symmetry_ui.rs).
    rules: parts::Rules,
    dialog: Option<Dialog>,
    /// What the Layers list keeps between frames: previews, picked and dragged layers (layer_panel.rs).
    layer_list: parts::LayerList,
    /// The brush panels: saved brushes, the library, the drop-down and key recording (brush_panel.rs, brush_library.rs).
    brushes: parts::BrushPanel,
    /// The docks and tool bar: the tool column, Quick access, the open drop-down and the panel to show (docks.rs, quick.rs, drops.rs).
    docks: parts::Docks,
    /// What each tool draws with: brushes, sizes and tips (tool_kit.rs). The only way to change a brush.
    kit: tool_kit::ToolKit,
    /// The paint a wet brush that is not cleaned still holds from its last stroke, with its brush's id (QA-0165).
    wet_carry: Option<(String, crate::gfx::brush::wet::Carry)>,
    /// Paper left wet by watercolour strokes that bled, with the canvas it is on (QA-0208, wet on wet).
    damp: (Option<u32>, crate::gfx::brush::wet::Damp),
    /// Where the Clone stamp and Healing brush copy from (set with Ctrl+click), and how far that is from the pen once a
    /// stroke has begun, which an aligned stamp keeps for the next stroke (QA-0188).
    clone_src: Option<(i32, i32)>,
    clone_off: Option<(i32, i32)>,
    /// The status bar's message: a warning unless it is `status_note`, set by `note` for news of a thing done.
    status: String,
    status_note: String,
    start: Instant,
    ev_cursor: u64,
    spring: Option<(Tool, Instant, bool)>,
    /// The tip being sized by its held key (`cursor.rs`).
    hold: Option<cursor::HoldSize>,
    /// The tool the canvas pointer last showed, and when it changed while over the canvas (its name shows a moment).
    cursor_tool: String,
    tool_flash: Option<Instant>,
    queued: Vec<&'static str>,
    shift_held: bool,
    fine: Option<(f32, f32)>,
    /// How fast the hand moves (`ui::pointer::Pointer::speed`), read once per frame for brushes that follow speed.
    pace: f32,
    line_from: Option<(f32, f32)>,
    game: preview::GamePreview,
    frames: frames_ui::FramesView,
}

/// What the cursor's tip edge was made from: the tip's name and picture size, its type and hardness.
type TipKey = (String, u64, usize, u32);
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
        self.game_pictures(stem, cx)
    }
    fn id(&self) -> &'static str {
        actions::TAB
    }
    fn run(&mut self, action: &crate::ui::actions::Action, _cx: &mut TabCtx) {
        self.queued.push(action.id);
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.shell_menus(ui);
    }
    fn edit_items(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.shell_edit_items(ui);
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
        // Not while a pinned brush waits for keys: F2 is then one of them.
        let rename = self.brushes.pin_recording.is_none() && crate::theme::rename_key(ui.ctx());
        let ctx = ui.ctx().clone();
        // One type scale and control size for all of Paint's chrome (docs/design.md, Redesign system).
        crate::theme::chrome_scale(ui.style_mut());
        self.consume_shared_events(cx);
        self.take_mail(cx);
        self.forget_used(cx);
        self.drop_closed_blanks(cx);
        if self.preview_tab(ui, cx) {
            return;
        }
        self.board_pick(ui);
        let mut doc = self.sync(cx);
        if let Some(id) = self.canvases.cur {
            self.canvases.used.insert(id, crate::util::time::unix_now());
        }
        if rename && let Some(d) = &doc {
            self.show_panel("layers");
            layer_panel::rename_layer(&ctx, d.stack.list[d.stack.active].uid);
        }
        self.sym_load(doc.as_ref());
        self.pick.doc_open = doc.as_ref().map(|d| d.id);
        self.timelapse_capture(cx);
        self.place_on_board(cx);
        self.refresh_nodes(&ctx, cx);
        self.xform_check(doc.as_mut());
        // Only the key itself means the layer or the node: from the palette or Quick access the action erases, wherever the pointer is.
        if !layer_panel::delete_pressed(&ctx) {
            (self.layer_list.under_pointer, self.joined.under_pointer) = (false, None);
        }
        self.run_queued(doc.as_mut());
        self.run_pinned(&ctx, doc.as_mut());
        // Ctrl+N adds a canvas to the project, as painting apps do (Tab::claims_new_key); Esc on the window keeps the
        // canvas that was open.
        if self.dialog.is_none() && crate::ui::keymap::take_key(&ctx, egui::Modifiers::COMMAND, egui::Key::N) {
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
        if std::mem::take(&mut self.canvases.reopen_wanted) {
            self.reopen_canvas(cx);
        }
        if std::mem::take(&mut self.canvases.copy_wanted)
            && let Some(d) = &doc
        {
            let name = cx.shared.texture(d.id).map_or("texture".into(), |t| t.name.clone());
            self.duplicate_canvas(cx, d, &format!("{name}_copy"));
        }
        // Directly under Kiln's top bar, above the tool bar (the accepted picture): the bar's options belong to the canvas
        // the tab shows.
        self.canvas_tabs(ui, cx, &mut doc);
        if doc.is_some() {
            crate::theme::tool_strip(ui, "paint_tool_bar", |ui| self.tool_bar(ui, &mut doc));
        }
        let here = match (doc.as_mut(), self.mouse) {
            (Some(d), Some((x, y))) if x >= 0 && y >= 0 && x < d.buf.w && y < d.buf.h => Some(((x, y), d.seen(x, y))),
            _ => None,
        };
        // With no canvas there are no facts to show, so the bar is there only while it holds a message.
        if doc.is_some() || !self.status.is_empty() {
            self.status_bar(ui, doc.as_ref(), here);
        }
        if !hidden {
            egui::Panel::left("paint_tools")
                .exact_size(crate::theme::rail_width(&ctx, "paint_tools"))
                .resizable(false)
                .frame(crate::theme::flush_dock())
                .show(ui, |ui| self.tool_column(ui));
        }
        // The docks stay with no canvas open: Colour and Brushes still work, the others say how to get a canvas.
        self.docks_ui(ui, cx, &mut doc, hidden);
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
            Some(input::START_PASTE) => self.canvas_from_clipboard(cx),
            Some(_) => crate::ui::files::pick("paint_img", || {
                crate::ui::files::Dialog::new()
                    .add_filter("Images", &crate::imgfmt::EXTS)
                    .add_filter("Layered images", file_formats::LAYERED)
            }),
            None => {}
        }
        self.run_links(cx, &mut doc);
        self.references_ui(&ctx);
        self.adjust_tick(&ctx, &mut doc);
        self.fx_drag_settle(&ctx, &mut doc);
        self.xform_tick(&ctx);
        self.xform_settle(ctx.input(|i| i.pointer.any_down()));
        if let Some(d) = doc.as_mut() {
            self.xform_paint(d);
        }
        self.sel_bar(&ctx, &mut doc);
        self.pen_curve_load(&ctx);
        self.dialogs(&ctx, cx, &mut doc);
        if let Some(d) = doc.as_mut() {
            self.sym_store(d);
            // Layer changes become one undo step each, a slider drag when the pointer is let go.
            d.stack.track(!ctx.input(|i| i.pointer.any_down()));
            self.scribbles_upkeep(d);
            self.frames_upkeep(d);
            self.animation_upkeep(&ctx, d);
            self.flush_aids(d);
            d.stack.forget_lost(&d.buf);
        }
        self.park(&mut doc);
        self.pick.doc_open = None;
        self.keys_were = parts::KeysWere { field: ctx.text_edit_focused(), popup: egui::Popup::is_any_open(&ctx) };
    }
    fn open_asset_file(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        // Read on a worker (B8); `take_loads` makes the canvas, or says why it could not.
        if !is_img_ext(p) || !p.is_file() {
            return false;
        }
        // Until it is read, writing back must not take the canvas opened from the game before.
        self.canvases.linked = None;
        self.start_load(p, loading::Want::Asset);
        true
    }
    fn asset_bytes(&mut self, ext: &str, cx: &mut TabCtx) -> Option<anyhow::Result<Vec<u8>>> {
        use anyhow::Context as _;
        if ext != "png" {
            return None;
        }
        let made = self.canvases.linked.context("this canvas was not opened from the game").and_then(|id| {
            let doc = self.canvases.docs.get(&id).context("the canvas opened from the game was closed")?;
            let tags = cx.shared.texture(id).map(|t| t.tags).unwrap_or_default();
            crate::imgfmt::png_tagged(doc.buf.w as u32, doc.buf.h as u32, &self.settled_flat(doc), tags)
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
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        self.animations_given()
    }
    /// Counts every change `save_entries` would write, so the unsaved and autosave checks never encode a big
    /// canvas's layers to find out (QA-0122).
    fn revision(&self) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        // Looking at a canvas is no change to save.
        let saved = Saved { used: Default::default(), ..self.saved() };
        serde_json::to_vec(&saved).unwrap_or_default().hash(&mut h);
        let mut anims: Vec<_> = self.canvases.anims.iter().collect();
        anims.sort_by_key(|(id, _)| **id);
        for (id, a) in anims {
            (id, serde_json::to_vec(a).unwrap_or_default(), a.graph_json().map(|g| g.to_string())).hash(&mut h);
        }
        let mut docs: Vec<_> = self.canvases.docs.values().collect();
        docs.sort_by_key(|d| d.id);
        for d in docs {
            d.id.hash(&mut h);
            d.stack.revision(&d.buf, &mut h);
        }
        self.timelapse_revision(&mut h);
        let mut kept: Vec<_> = self.canvases.kept.iter().collect();
        kept.sort_by_key(|(id, _)| **id);
        for (id, (meta, pictures)) in kept {
            (id, meta.to_string(), pictures.iter().map(Vec::len).collect::<Vec<_>>()).hash(&mut h);
        }
        Some(h.finish().max(1))
    }
    fn save_entries(&self, cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        // An open adjustment's preview is not saved: its canvas is saved as it was before it opened.
        let held: HashMap<u32, PixBuf> = self.canvases.docs.values().filter_map(|d| Some((d.id, self.unpreviewed(d)?))).collect();
        for d in self.canvases.docs.values() {
            if d.push_at.get().is_some() {
                let flat = match (&d.view, held.get(&d.id)) {
                    (_, Some(b)) => d.stack.flat(b),
                    (Some(view), None)
                        if d.buf.dirty.is_none()
                            && d.stale.is_none()
                            && d.peek.is_none()
                            && !d.stack.simple()
                            && !d.stack.shows_mask()
                            && !d.stack.has_guides() =>
                    {
                        view.px.clone()
                    }
                    _ => d.stack.flat(&d.buf),
                };
                d.share(cx, flat);
            }
        }
        let mut saved = self.saved();
        // What another module may hold by now is not known any more once the file is opened again.
        saved.fresh.retain(|id| !cx.shared.seen_elsewhere(*id));
        let ref_files = self.reference_files();
        let deleted = self.canvases.trash.iter().filter(|(_, t)| !t.blank);
        let mut anims: Vec<serde_json::Value> = self
            .canvases
            .anims
            .iter()
            .map(|(id, a)| (id, a, cx.shared.texture(*id).map(|t| t.name.clone())))
            .chain(deleted.clone().filter_map(|(id, t)| Some((id, t.anim.as_ref()?, Some(t.about.name.clone())))))
            .filter_map(|(id, a, name)| Some(serde_json::json!({"tex": id, "name": name?, "quick": a, "graph": a.graph_json()})))
            .collect();
        anims.sort_by_key(|v| v["tex"].as_u64());
        let mut out = vec![
            ("state.json".into(), serde_json::to_vec_pretty(&saved).unwrap_or_default()),
            ("anims.json".into(), serde_json::to_vec_pretty(&serde_json::json!({"version": 1, "animations": anims})).unwrap_or_default()),
        ];
        out.extend(ref_files);
        out.extend(self.timelapse_files());
        out.extend(self.trash_files());
        let mut all: std::collections::BTreeMap<u32, (serde_json::Value, Vec<Vec<u8>>)> =
            self.canvases.kept.iter().map(|(id, v)| (*id, v.clone())).collect();
        all.extend(deleted.clone().filter_map(|(id, t)| Some((*id, t.kept.clone()?))));
        let mut used = std::collections::HashSet::new();
        for (id, d) in self.canvases.docs.iter().chain(deleted.filter_map(|(id, t)| Some((id, t.doc.as_ref()?)))) {
            match Self::save_stack(&self.canvases.pngs, &d.stack, held.get(id).unwrap_or(&d.buf), Some(&mut used)) {
                Ok(Some(mut made)) => {
                    let mark = cx.shared.texture(*id).and_then(|t| d.picture_mark(t));
                    if let Some(mark) = mark.or_else(|| self.canvases.trash.get(id)?.mark()) {
                        layers::put_mark(&mut made.0, mark);
                    }
                    all.insert(*id, made);
                }
                Ok(None) => {
                    all.remove(id);
                }
                // No layers rather than wrong ones: an empty picture in place of one would lose that layer unseen.
                Err(e) => {
                    let name = cx.shared.texture(*id).map_or("a canvas", |t| t.name.as_str());
                    crate::modules::notify(
                        crate::modules::Level::Error,
                        format!(
                            "This save holds {name} as one flat picture: a layer could not be written ({e}). Keep Paint open and save again"
                        ),
                    );
                }
            }
        }
        self.canvases.pngs.lock().unwrap_or_else(|e| e.into_inner()).retain(|k, _| used.contains(k));
        for (id, (meta, pictures)) in all {
            out.push((format!("layers/{id}.json"), serde_json::to_vec(&meta).unwrap_or_default()));
            for (k, png) in pictures.into_iter().enumerate() {
                out.push((format!("layers/{id}_{k}.png"), png));
            }
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        self.forget_project();
        self.canvases.loads = Default::default();
        self.canvases.imports.clear();
        self.load_timelapse(e);
        for (name, bytes) in e {
            let Some(id) = name.strip_prefix("layers/").and_then(|n| n.strip_suffix(".json")).and_then(|n| n.parse::<u32>().ok()) else {
                continue;
            };
            let Some(meta) = crate::project::parse::<serde_json::Value>(bytes) else { continue };
            // One picture a layer, then at most one mask each. A missing one leaves its place empty, so the ones after
            // it stay with their layers (`Stack::load` says which are missing).
            let most = 2 * meta["layers"].as_array().map_or(0, Vec::len);
            let mut pictures: Vec<Vec<u8>> =
                (0..most).map(|k| e.get(&format!("layers/{id}_{k}.png")).cloned().unwrap_or_default()).collect();
            while pictures.last().is_some_and(Vec::is_empty) {
                pictures.pop();
            }
            self.canvases.kept.insert(id, (meta, pictures));
        }
        let mut trash = Default::default();
        if let Some((s, raw)) =
            e.get("state.json").and_then(|b| Some((crate::project::parse::<Saved>(b)?, crate::project::parse::<serde_json::Value>(b)?)))
        {
            self.opts = s.opts;
            self.set_color(1, s.c1);
            self.set_color(2, s.c2);
            self.col.clear = s.clear;
            self.col.recent = s.recent;
            self.col.palette = s.palette;
            self.col.palette_before = None;
            self.canvases.cur = s.cur;
            self.pick.sel_of = s.cur;
            self.tool = s.tool;
            self.col.wheel = s.wheel;
            self.kit = s.kit.unwrap_or_else(|| tool_kit::ToolKit::from_old_state(&raw));
            self.canvases.open = s.open;
            self.canvases.fresh = s.fresh;
            self.canvases.was_at = s.was_at;
            self.canvases.used = s.used;
            trash = s.trash;
            self.canvases.main = s.main;
            self.board.board_on = s.board_on;
            self.board.board_pos = s.board_pos;
            self.joined.load(s.links);
            self.canvases.refs_shown = s.refs_shown;
            self.rules.guides = s.guides;
            self.rules.aid_check.forget();
            self.rules.old_rulers = s.assist;
            self.load_references(s.refs, e);
        }
        if let Some(v) = e.get("anims.json").and_then(|b| crate::project::parse::<serde_json::Value>(b)) {
            for a in v["animations"].as_array().cloned().unwrap_or_default() {
                if let (Some(id), Ok(q)) = (a["tex"].as_u64(), serde_json::from_value::<QuickAnim>(a["quick"].clone())) {
                    self.canvases.anims.insert(id as u32, q);
                }
            }
        }
        self.load_trash(trash, e, cx);
        // What was logged before this file came is about other canvases: a reset in it would empty what was just read.
        self.ev_cursor = cx.shared.cursor();
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        self.scenario(cx);
    }
}
