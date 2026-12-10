use crate::gpu::Gpu;
use crate::modules::*;
#[allow(unused_imports)]
use eframe::egui_wgpu;
use egui::{Color32, Pos2, Rect as ERect, Sense, Stroke as EStroke, pos2, vec2};
use serde::{Deserialize, Serialize};
#[allow(unused_imports)]
use std::{any::Any, path::Path, sync::Arc, sync::Mutex};
use std::{
    cell::Cell,
    collections::HashMap,
    time::{Duration, Instant},
};

mod anim;
mod brush_panel;
mod buf;
mod canvas;
pub mod lasso;
mod colour_panel;
mod layer_panel;
mod layers;
pub(crate) mod new_texture;
mod ops;
mod smudge;
mod soft;
mod tools;
use anim::{Kind, QuickAnim};
use buf::{PixBuf, Rect};
use canvas::{DrawCb, GpuDoc, Pipes, U};
use ops::Img;
use tools::*;

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(Paint::new(gpu, rs))
}

const PUBLISH_DELAY: Duration = Duration::from_millis(120);
const MAX_BRUSH: i32 = 128;
const SPRING: Duration = Duration::from_millis(250);

struct Doc {
    id: u32,
    buf: PixBuf,
    gpu: GpuDoc,
    rev: u32,
    push_at: Cell<Option<Instant>>,
    stack: layers::Stack,
    view: Option<PixBuf>,
}

struct Mv {
    sx: i32,
    sy: i32,
    copy: bool,
    fl: Img,
    shaped: Option<lasso::Shape>,
}
struct Draw {
    soft: Vec<((f32, f32), (f32, f32), soft::Stroke)>,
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
    /// A Smudge or Blur stroke under way.
    smear: Option<smudge::Smear>,
}
/// Puts a picked-up piece at (nx, ny) over the picture as it was when the drag began, clearing where it came from
/// unless it is a copy. Returns the piece's lasso shape at its new place, if it has one.
fn place_moved(buf: &mut PixBuf, m: &Mv, nx: i32, ny: i32, wrap: bool) -> Option<lasso::Shape> {
    buf.revert();
    let from = Rect::new(m.sx, m.sy, m.fl.w, m.fl.h);
    match &m.shaped {
        Some(shape) => {
            if !m.copy {
                lasso::clear(buf, from, Some(shape));
            }
            lasso::stamp(buf, &m.fl, nx, ny);
            Some(shape.moved_to(nx, ny))
        }
        None => {
            if !m.copy {
                tools::clear_rect(buf, from);
            }
            blit(buf, &m.fl, nx, ny, false, wrap);
            None
        }
    }
}
enum Drag {
    Pan { start: Pos2, pan0: egui::Vec2 },
    Pick(u8),
    Draw(Draw),
}

#[derive(Clone, Copy, PartialEq)]
enum ResizeMode {
    Scale,
    Crop,
}
enum Dialog {
    New(Box<new_texture::Form>),
    Resize { w: i32, h: i32, mode: ResizeMode },
    Rename { id: u32, name: String },
    Delete { id: u32 },
    Import { name: String, img: Img, into: bool, w: i32, h: i32 },
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    opts: Opts,
    c1: [u8; 3],
    c2: [u8; 3],
    recent: Vec<[u8; 3]>,
    palette: Vec<[u8; 3]>,
    cur: Option<u32>,
    tool: Tool,
    /// The shape inside the colour wheel's hue ring.
    wheel: crate::ui::colour_wheel::Shape,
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
            recent: vec![],
            palette: default_palette(),
            cur: None,
            tool: Tool::Brush,
            wheel: Default::default(),
        }
    }
}

pub struct Paint {
    wanted_history: Option<bool>,
    gpu: Gpu,
    srgb_target: bool,
    docs: HashMap<u32, Doc>,
    cur: Option<u32>,
    tool: Tool,
    opts: Opts,
    c1: [u8; 3],
    c2: [u8; 3],
    recent: Vec<[u8; 3]>,
    palette: Vec<[u8; 3]>,
    hex1: String,
    hex2: String,
    zoom: f32,
    pan: egui::Vec2,
    fit_pending: bool,
    canvas_rect: ERect,
    drag: Option<Drag>,
    sel: Option<Rect>,
    shape: Option<lasso::Shape>,
    outline: Vec<(f32, f32)>,
    words: String,
    word_size: f32,
    turn: f32,
    grow: [f32; 2],
    clip: Option<Img>,
    mouse: Option<(i32, i32)>,
    rng: u32,
    adj: [f32; 4],
    extract_n: i32,
    quant_cols: i32,
    levels: i32,
    noise_amt: f32,
    off_xy: [i32; 2],
    seam_blend: f32,
    anims: HashMap<u32, QuickAnim>,
    dialog: Option<Dialog>,
    thumbs: HashMap<u32, (u32, egui::TextureHandle)>,
    /// Layer previews by layer uid, with the pixel version they show.
    layer_thumbs: HashMap<u32, (u64, egui::TextureHandle)>,
    /// The Brushes panel: the user's saved brushes, sample strokes by brush setting, the name being typed, and the
    /// last save error.
    brushes_mine: Vec<brush_panel::Mine>,
    brush_previews: HashMap<String, egui::TextureHandle>,
    brush_name: String,
    brush_error: Option<String>,
