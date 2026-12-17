use super::buf::{PixBuf, Rect};
use super::ops::{self, Img};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Tool {
    Brush,
    Pencil,
    Eraser,
    Fill,
    Dither,
    Spray,
    Line,
    Rect,
    Ellipse,
    Gradient,
    Pick,
    Select,
    Lasso,
    Text,
    /// Moves the whole layer, or the selection when there is one (QA-0006).
    Move,
    /// Selects an area of similar colour (QA-0006).
    Wand,
    Smudge,
    Blur,
    /// Paints with a copy of another part of the picture (QA-0188): Ctrl+click sets where it copies from.
    Clone,
    /// Like Clone, but the copy takes on the light and colour of where it lands (QA-0188).
    Heal,
    /// Turns the view, not the picture: drag round the canvas centre, Shift snaps, double-click turns it upright (QA-0244).
    Rotate,
}
/// What kind of work a tool does. Every question about a tool (does it paint, select, take the symmetry...) is
/// answered from its `ToolSpec`, never from a written list of tools.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolKind {
    /// Freehand with a library brush, drawn by the shared brush engine.
    Brush,
    /// Freehand stamping hard pixels with a round or square tip (the smooth eraser draws with its own brush).
    Pixel,
    Shape,
    Fill,
    Gradient,
    Select,
    Move,
    Pick,
    Text,
    /// Changes only the view, never the picture.
    View,
}

/// The tool column's groups (QA-0185), in column order; each has its colour.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolGroup {
    Select,
    Paint,
    Fill,
    Shapes,
    Text,
    Picker,
}

impl ToolGroup {
    pub fn colour(self) -> egui::Color32 {
        use crate::theme::*;
        match self {
            ToolGroup::Select => GROUP_6,
            ToolGroup::Paint => GROUP_2,
            ToolGroup::Fill => GROUP_4,
            ToolGroup::Shapes => GROUP_5,
            ToolGroup::Text => GROUP_7,
            ToolGroup::Picker => GROUP_8,
        }
    }
}

/// Parts of Paint that are built but kept out of sight until they are reworked (docs/status/tasks.md, "Later").
/// The one switch for them: a hidden part has no button, key, palette entry or effect.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hidden {
    TextTool,
    HoldSnap,
}

pub const HIDDEN: &[Hidden] = &[Hidden::TextTool, Hidden::HoldSnap];

pub const fn hidden(h: Hidden) -> bool {
    let mut n = 0;
    while n < HIDDEN.len() {
        if HIDDEN[n] as u8 == h as u8 {
            return true;
        }
        n += 1;
    }
    false
}

/// Everything Paint knows about one tool.
pub struct ToolSpec {
    pub tool: Tool,
    /// Its action: id, name and default keys (the user can change the keys).
    pub action: Action,
    pub hint: &'static str,
    pub kind: ToolKind,
    pub group: ToolGroup,
    /// Acts on the press alone: no drag follows.
    pub click: bool,
    /// Lays the brush colour where it works (not the eraser, smears or copies).
    pub lays_colour: bool,
    /// Its strokes repeat in the symmetry's copies.
    pub symmetry: bool,
    /// Has the Smooth switch (anti-aliased edges or hard pixels).
    pub smooth: bool,
    /// Kept out of sight by this switch.
    pub hidden_by: Option<Hidden>,
}

const fn spec(tool: Tool, action: Action, kind: ToolKind, group: ToolGroup, hint: &'static str) -> ToolSpec {
    let paints = matches!(kind, ToolKind::Brush | ToolKind::Pixel | ToolKind::Shape);
    ToolSpec {
        tool,
        action,
        hint,
        kind,
        group,
        click: matches!(kind, ToolKind::Fill),
        lays_colour: matches!(kind, ToolKind::Brush | ToolKind::Pixel | ToolKind::Shape | ToolKind::Fill | ToolKind::Gradient),
        symmetry: paints,
        smooth: matches!(kind, ToolKind::Shape),
        hidden_by: None,
    }
}

impl ToolSpec {
    const fn click(mut self) -> ToolSpec {
        self.click = true;
        self
    }
    /// Smears, blurs, copies or erases what is there instead of laying the brush colour.
    const fn no_colour(mut self) -> ToolSpec {
        self.lays_colour = false;
        self
    }
    const fn no_symmetry(mut self) -> ToolSpec {
        self.symmetry = false;
        self
    }
    const fn smooth(mut self) -> ToolSpec {
        self.smooth = true;
        self
    }
    const fn hidden(mut self, h: Hidden) -> ToolSpec {
        self.hidden_by = Some(h);
        self
    }
}

use crate::ui::actions::Action;
use egui::{Key, Modifiers as M};

/// Every tool, in the tool column's order.
pub const SPECS: [ToolSpec; 21] = [
    spec(
        Tool::Move,
        Action::new("tool_move", "Move layer").keys(M::NONE, Key::V),
        ToolKind::Move,
        ToolGroup::Select,
        "Drag to move the layer, or the selection if there is one. Ctrl = move a copy",
    ),
    spec(
        Tool::Select,
        Action::new("tool_select", "Select").keys(M::NONE, Key::M),
        ToolKind::Select,
        ToolGroup::Select,
        "Drag to select - drag inside to move the outline (Ctrl = move a copy of the pixels) - Ctrl+C/X/V - Del clears",
    ),
    spec(
        Tool::Lasso,
        Action::new("tool_lasso", "Lasso").keys(M::NONE, Key::L),
        ToolKind::Select,
        ToolGroup::Select,
        "Draw around any shape. Painting stays inside it. Drag inside to move the outline",
    ),
    spec(
        Tool::Wand,
        Action::new("tool_wand", "Magic wand").keys(M::NONE, Key::W),
        ToolKind::Select,
        ToolGroup::Select,
        "Click to select the touching area of similar colour (tolerance in options)",
    )
    .click(),
    spec(
        Tool::Brush,
        Action::new("tool_brush", "Brush").keys(M::NONE, Key::B),
        ToolKind::Brush,
        ToolGroup::Paint,
        "Smooth brush: pressure, steadying, Shift+click for a straight line",
    ),
    spec(
        Tool::Pencil,
        Action::new("tool_pencil", "Pixel pencil").keys(M::SHIFT, Key::B),
        ToolKind::Pixel,
        ToolGroup::Paint,
        "Left mouse paints the brush colour, right mouse the second colour. Hold Alt or I to pick",
    ),
    spec(Tool::Eraser, Action::new("tool_eraser", "Eraser").keys(M::NONE, Key::E), ToolKind::Pixel, ToolGroup::Paint, "Paints transparent")
        .no_colour()
        .smooth(),
    spec(
        Tool::Spray,
        Action::new("tool_spray", "Spray").keys(M::NONE, Key::S),
        ToolKind::Brush,
        ToolGroup::Paint,
        "Picks the Spray brush: small dabs sprayed around the tip",
    ),
    spec(
        Tool::Dither,
        Action::new("tool_dither", "Dither"),
        ToolKind::Brush,
        ToolGroup::Paint,
        "Mixes the brush colour and the second colour in a pattern",
    ),
    spec(
        Tool::Smudge,
        Action::new("tool_smudge", "Smudge").keys(M::NONE, Key::K),
        ToolKind::Brush,
        ToolGroup::Paint,
        "Drags colour along the stroke, like a finger in wet paint",
    )
    .no_colour()
    .no_symmetry(),
    spec(
        Tool::Blur,
        Action::new("tool_blur", "Blur").keys(M::NONE, Key::N),
        ToolKind::Brush,
        ToolGroup::Paint,
        "Softens what the brush passes over",
    )
    .no_colour()
    .no_symmetry(),
    spec(
        Tool::Clone,
        Action::new("tool_clone", "Clone stamp").keys(M::NONE, Key::C),
        ToolKind::Brush,
        ToolGroup::Paint,
        "Ctrl+click sets the source, then paint to copy it over",
    )
    .no_colour()
    .no_symmetry(),
    spec(
        Tool::Heal,
        Action::new("tool_heal", "Healing brush").keys(M::NONE, Key::Y),
        ToolKind::Brush,
        ToolGroup::Paint,
        "Ctrl+click sets the source, then paint to copy",
    )
    .no_colour()
    .no_symmetry(),
    spec(
        Tool::Fill,
        Action::new("tool_fill", "Fill").keys(M::NONE, Key::G),
        ToolKind::Fill,
        ToolGroup::Fill,
        "Flood fill, tolerance in options",
    ),
    spec(
        Tool::Gradient,
        Action::new("tool_gradient", "Gradient").keys(M::SHIFT, Key::G),
        ToolKind::Gradient,
        ToolGroup::Fill,
        "Drag from the brush colour to the second colour (dither optional)",
    ),
    spec(Tool::Line, Action::new("tool_line", "Line"), ToolKind::Shape, ToolGroup::Shapes, "Shift = 45 degree snap"),
    spec(Tool::Rect, Action::new("tool_rect", "Rect").keys(M::NONE, Key::U), ToolKind::Shape, ToolGroup::Shapes, "Shift = square"),
    spec(
        Tool::Ellipse,
        Action::new("tool_ellipse", "Ellipse").keys(M::SHIFT, Key::U),
        ToolKind::Shape,
        ToolGroup::Shapes,
        "Shift = circle",
    ),
    spec(
        Tool::Text,
        Action::new("tool_text", "Text").keys(M::NONE, Key::T),
        ToolKind::Text,
        ToolGroup::Text,
        "Click the canvas and type; click a text to edit it",
    )
    .hidden(Hidden::TextTool),
    spec(
        Tool::Pick,
        Action::new("tool_picker", "Picker").keys(M::NONE, Key::I),
        ToolKind::Pick,
        ToolGroup::Picker,
        "Left click picks the brush colour, right click the second colour. Hold Alt or I to pick with any tool",
    ),
    spec(
        Tool::Rotate,
        Action::new("tool_rotate", "Rotate view").keys(M::NONE, Key::H),
        ToolKind::View,
        ToolGroup::Picker,
        "Drag round the canvas to turn the view, Shift snaps to 15 degrees, double-click turns it upright. Only the view turns, not the picture",
    ),
];

impl Tool {
    pub fn spec(self) -> &'static ToolSpec {
        SPECS.iter().find(|s| s.tool == self).unwrap_or(&SPECS[0])
    }
    pub fn kind(self) -> ToolKind {
        self.spec().kind
    }
    pub fn name(self) -> &'static str {
        self.spec().action.label
    }
    /// Makes or changes the selection (Select, Lasso, Magic wand).
    pub fn selects(self) -> bool {
        self.kind() == ToolKind::Select
    }
    /// Draws freehand where the pointer goes.
    pub fn freehand(self) -> bool {
        matches!(self.kind(), ToolKind::Brush | ToolKind::Pixel)
    }
    /// Has a tip whose size the user sets: freehand tools and shapes.
    pub fn sized(self) -> bool {
        self.freehand() || self.kind() == ToolKind::Shape
    }
    /// Places an edge or an end, so its points snap to guides.
    pub fn snaps(self) -> bool {
        matches!(self.kind(), ToolKind::Shape | ToolKind::Gradient | ToolKind::Text) || (self.selects() && !self.spec().click)
    }
    /// Shown in the column, the palette and the keys (not kept out of sight by `HIDDEN`).
    pub fn shown(self) -> bool {
        self.spec().hidden_by.is_none_or(|h| !hidden(h))
    }
}

pub fn hint(t: Tool) -> &'static str {
    t.spec().hint
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Opts {
    /// The smooth brush: a library brush (`gfx::brush`). Canvases saved before it hold Paint's old `Soft`.
    #[serde(serialize_with = "brush_with_pictures", deserialize_with = "brush_or_soft")]
    pub brush: crate::gfx::brush::model::Brush,
    pub smooth: bool,
    pub size: i32,
    pub round: bool,
    /// The smooth eraser's own brush, and the pixel eraser's own size and tip: the eraser keeps its own settings (card 140).
    #[serde(serialize_with = "brush_with_pictures", deserialize_with = "brush_or_soft")]
    pub eraser_brush: crate::gfx::brush::model::Brush,
    pub eraser_size: i32,
    pub eraser_round: bool,
    /// The Clone stamp and Healing brush: whether the source moves with the pen across strokes (aligned), and whether
    /// it copies every layer as it shows (QA-0188). Their tip is their brush's, in the shared engine.
    pub clone_aligned: bool,
    pub clone_all: bool,
    pub fill_shape: bool,
    pub tol: f32,
    /// Fill by every layer as it shows, not the current layer alone.
    pub fill_all: bool,
    /// Select draws an ellipse instead of a rectangle.
    pub sel_ellipse: bool,
    /// Lasso clicks out a polygon point by point instead of drawing freehand.
    pub lasso_poly: bool,
    /// Lasso paints the loop with the main colour when it closes, and makes no selection.
    pub lasso_fill: bool,
    /// Magic wand: only the area the click reaches (on) or every pixel of that colour (off).
    pub wand_contig: bool,
    /// Magic wand samples every layer as it shows, not the current layer alone.
    pub wand_all: bool,
    /// The picker reads the current layer alone, not every layer as it shows.
    pub pick_layer: bool,
    /// Move layer: a press first makes the topmost layer with paint under the pointer the current one.
    pub move_auto: bool,
    /// The picker's sample: 1, 3 or 5 pixels square, averaged.
    pub pick_size: u8,
    /// Liquify in the transform box (QA-0197): what a dab does, the brush's width in canvas pixels and its strength.
    pub liq_kind: super::warp::Liq,
    pub liq_size: f32,
    pub liq_strength: f32,
    /// Warp in the transform box: control points along each side of the grid (4 to 6).
    pub warp_grid: usize,
    /// The widest opening in the lines a fill does not leak through, in pixels.
    pub fill_gap: i32,
    /// How far a fill spreads past its region, under the lines, in pixels.
    pub fill_grow: i32,
    pub sym_x: bool,
    pub sym_y: bool,
    /// Mirror (X and Y above), radial or kaleidoscope copies (QA-0187), about `sym_at` (parts of the canvas), the axis turned `sym_angle` degrees, `sym_n` turns.
    pub sym_kind: super::symmetry::Kind,
    pub sym_n: u32,
    pub sym_angle: f32,
    pub sym_at: (f32, f32),
    pub wrap: bool,
    /// Resting the pen at the end of a freehand stroke snaps it to a line, rectangle or ellipse (QA-0203).
    pub hold_snap: bool,
    pub grid: bool,
    /// The canvas is drawn with hard square pixels at every zoom (pixel art); off, it is filtered (QA-0245).
    pub hard_pixels: bool,
    /// Rulers, guides, the layout grid (every `grid_step` pixels, in `grid_colour`) and snapping to them (QA-0186).
    pub rulers: bool,
    pub show_guides: bool,
    pub layout_grid: bool,
    pub grid_step: i32,
    pub grid_colour: [u8; 4],
    pub snap: bool,
    /// Strokes follow the drawing rulers (QA-0196, assist_ui.rs).
    pub assist: bool,
    pub tile: bool,
    pub gdither: bool,
    /// Gradient: colour to colour, or with one end invisible so the drawing shows through.
    pub gmode: super::gradient::Fade,
    /// Gradient shape, and the multi-stop colours (two or more replace the two-colour mode; empty uses it).
    pub gshape: super::gradient::Shape,
    pub gstops: Vec<super::gradient::Stop>,
    /// The canvas's paper texture (QA-0206): every brush stroke catches on it. `paper_kind` names a built-in grain
    /// (`gfx::brush::tips::GRAINS`), `paper_scale` is its size in percent and `paper_depth` how deep its valleys are,
    /// in percent.
    pub paper: bool,
    pub paper_kind: String,
    pub paper_scale: f32,
    pub paper_depth: f32,
    /// Compose the layers on the GPU for the canvas (falls back to the CPU when the GPU cannot draw them).
    pub gpu_drawing: bool,
}

impl Opts {
    /// The paper the brush strokes catch on, if it is on.
    pub fn paper(&self) -> Option<crate::gfx::brush::engine::Paper> {
        use crate::gfx::brush::tips::GRAINS;
        if !self.paper || self.paper_depth <= 0.0 {
            return None;
        }
        let kind = GRAINS.iter().find(|g| **g == self.paper_kind).copied().unwrap_or(GRAINS[0]);
        Some(crate::gfx::brush::engine::Paper::builtin(
            kind,
            (self.paper_scale / 100.0).clamp(PAPER_SCALE.0 / 100.0, PAPER_SCALE.1 / 100.0),
            (self.paper_depth / 100.0).clamp(0.0, 1.0),
        ))
    }
}

/// The paper's size range, in percent.
pub const PAPER_SCALE: (f32, f32) = (10.0, 400.0);
/// The brush with its tip, grain and second-tip pictures, which a brush's own JSON leaves out (a `.kbrush` keeps
/// them as files beside it).
fn brush_with_pictures<S: serde::Serializer>(b: &crate::gfx::brush::model::Brush, s: S) -> Result<S::Ok, S::Error> {
    let mut v = serde_json::to_value(b).map_err(serde::ser::Error::custom)?;
    if let Some(map) = v.as_object_mut() {
        let pngs = b.pics.iter().map(|p| serde_json::Value::String(crate::util::text::b64(&p.png))).collect();
        map.insert("pngs".into(), serde_json::Value::Array(pngs));
    }
    v.serialize(s)
}

fn brush_or_soft<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::gfx::brush::model::Brush, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    // Both read any map (every field has a default), so the old form is told apart by its fields.
    if v.get("vals").is_some() || v.get("uuid").is_some() {
        let pngs: Vec<Vec<u8>> = v
            .get("pngs")
            .and_then(|p| p.as_array())
            .map(|a| a.iter().map(|s| s.as_str().and_then(crate::util::text::unb64).unwrap_or_default()).collect())
            .unwrap_or_default();
        let mut b: crate::gfx::brush::model::Brush = serde_json::from_value(v).map_err(serde::de::Error::custom)?;
        for (pic, png) in b.pics.iter_mut().zip(pngs) {
            pic.png = png;
        }
        Ok(b)
    } else {
        let old: super::soft::Soft = serde_json::from_value(v).map_err(serde::de::Error::custom)?;
        Ok(old.brush("My brush"))
    }
}
impl Default for Opts {
    fn default() -> Self {
        Self {
            gpu_drawing: true,
            brush: crate::gfx::brush::kiln::default_brush(),
            smooth: true,
            size: 1,
            round: false,
            eraser_brush: crate::gfx::brush::kiln::default_brush(),
            eraser_size: 8,
            eraser_round: false,
            clone_aligned: true,
            clone_all: false,
            fill_shape: false,
            tol: 0.0,
            fill_all: false,
            sel_ellipse: false,
            lasso_poly: false,
            lasso_fill: false,
            wand_contig: true,
            wand_all: false,
            pick_layer: false,
            move_auto: false,
            pick_size: 1,
            liq_kind: super::warp::Liq::Push,
            liq_size: 80.0,
            liq_strength: 0.5,
            warp_grid: 4,
            fill_gap: 0,
            fill_grow: 0,
            sym_x: false,
            sym_y: false,
            sym_kind: super::symmetry::Kind::Mirror,
            sym_n: 6,
            sym_angle: 0.0,
            sym_at: (0.5, 0.5),
            wrap: false,
            hold_snap: false,
            grid: false,
            hard_pixels: false,
            rulers: false,
            show_guides: true,
            layout_grid: false,
            grid_step: 32,
            grid_colour: crate::theme::a(crate::theme::TEXT_MUTED, 90).to_srgba_unmultiplied(),
            snap: true,
            assist: true,
            tile: false,
            gdither: false,
            gmode: super::gradient::Fade::Colours,
            gshape: super::gradient::Shape::Linear,
            gstops: vec![],
            paper: false,
            paper_kind: "Paper".into(),
            paper_scale: 100.0,
            paper_depth: 60.0,
        }
    }
}

pub struct Ctx<'a> {
    pub o: &'a Opts,
    pub sel: Option<Rect>,
    // Spray became a brush, so nothing draws from this any more; kept for the next tool that needs noise.
    #[allow(dead_code)]
    pub rng: &'a mut u32,
    /// The canvas's blending setting (card 238).
    pub space: crate::util::color::BlendSpace,
}
impl Ctx<'_> {
    #[allow(dead_code)]
    fn rand(&mut self) -> f32 {
        let mut x = *self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        *self.rng = x;
        (x >> 8) as f32 / (1 << 24) as f32
    }
}

pub fn put(b: &mut PixBuf, c: &Ctx, x: i32, y: i32, col: [u8; 4], nosym: bool) {
    let (w, h) = (b.w, b.h);
    let sym = super::symmetry::Sym::of(c.o, w as f32, h as f32);
    let n = if nosym { 1 } else { sym.count() };
    for i in 0..n {
        let (mut px, mut py) = if i == 0 { (x, y) } else { sym.nth(i).pixel(x, y) };
        if c.o.wrap {
            px = px.rem_euclid(w);
            py = py.rem_euclid(h);
        } else if px < 0 || py < 0 || px >= w || py >= h {
            continue;
        }
        if c.sel.is_some_and(|s| !s.contains(px, py)) {
            continue;
        }
        b.put(px, py, col);
    }
}
fn stamp(b: &mut PixBuf, c: &mut Ctx, x: i32, y: i32, size: i32, round: bool, f: impl FnMut(&mut Ctx, i32, i32) -> Option<[u8; 4]>) {
    let off = -((size - 1) / 2);
    let cr = (size - 1) as f32 / 2.0;
    let mut pixels = Vec::with_capacity((size.max(0) * size.max(0)) as usize);
    for j in 0..size {
        for i in 0..size {
            if round && size > 2 && (i as f32 - cr).powi(2) + (j as f32 - cr).powi(2) > (size as f32 / 2.0).powi(2) - 0.2 {
                continue;
            }
            pixels.push((x + off + i, y + off + j));
        }
    }
    put_all(b, c, &pixels, f);
}

/// Whether a symmetry copy only flips or turns by right angles, so each pixel lands on exactly one pixel.
fn straight(m: &super::symmetry::Aff) -> bool {
    m.m.iter().all(|v| (v.abs() < 1e-4) || ((v.abs() - 1.0).abs() < 1e-4))
}

fn shape_clip(b: &PixBuf, c: &Ctx) -> Rect {
    if c.o.wrap || super::symmetry::Sym::of(c.o, b.w as f32, b.h as f32).count() > 1 {
        return Rect::new(i32::MIN / 2, i32::MIN / 2, i32::MAX, i32::MAX);
    }
    c.sel.unwrap_or(b.full()).clip(b.w, b.h)
}
/// Puts `pixels` (each in the colour `f` gives it, or not at all) and their symmetry copies. A copy at an angle is
/// filled from where each of its own pixels comes from, so it has no pinholes; every copy gets the same colours.
fn put_all(b: &mut PixBuf, c: &mut Ctx, pixels: &[(i32, i32)], mut f: impl FnMut(&mut Ctx, i32, i32) -> Option<[u8; 4]>) {
    let Some(&first) = pixels.first() else { return };
    let (mut x0, mut y0, mut x1, mut y1) = (first.0, first.1, first.0, first.1);
    for &(x, y) in pixels {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    let (mw, mh) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut cols: Vec<Option<[u8; 4]>> = vec![None; (mw * mh) as usize];
    for &(x, y) in pixels {
        let col = f(c, x, y);
        cols[((y - y0) * mw + (x - x0)) as usize] = col;
        if let Some(col) = col {
            put(b, c, x, y, col, true);
        }
    }
    let sym = super::symmetry::Sym::of(c.o, b.w as f32, b.h as f32);
    for i in 1..sym.count() {
        let m = sym.nth(i);
        // Every pixel lands somewhere (a one-pixel line keeps all of its copy); at an angle the gaps between the
        // landing places are then filled from the way back.
        for y in y0..=y1 {
            for x in x0..=x1 {
                if let Some(col) = cols[((y - y0) * mw + (x - x0)) as usize] {
                    let (px, py) = m.pixel(x, y);
                    put(b, c, px, py, col, true);
                }
            }
        }
        if straight(&m) {
            continue;
        }
        // The maps are turns and mirrors, so the way back is the transpose.
        let back = super::symmetry::Aff { m: [m.m[0], m.m[2], m.m[1], m.m[3]], c: m.c };
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for corner in [(x0, y0), (x1 + 1, y0), (x0, y1 + 1), (x1 + 1, y1 + 1)] {
            let p = m.apply((corner.0 as f32, corner.1 as f32));
            lo = (lo.0.min(p.0), lo.1.min(p.1));
            hi = (hi.0.max(p.0), hi.1.max(p.1));
        }
        for py in lo.1.floor() as i32..hi.1.ceil() as i32 {
            for px in lo.0.floor() as i32..hi.0.ceil() as i32 {
                let (sx, sy) = back.pixel(px, py);
                if sx < x0 || sy < y0 || sx > x1 || sy > y1 {
                    continue;
                }
                if let Some(col) = cols[((sy - y0) * mw + (sx - x0)) as usize] {
                    put(b, c, px, py, col, true);
                }
            }
        }
    }
}
pub fn brush_at(b: &mut PixBuf, c: &mut Ctx, tool: Tool, x: i32, y: i32, a: [u8; 4]) {
    let (size, round) = (c.o.size, c.o.round);
    match tool {
        Tool::Pencil => stamp(b, c, x, y, size, round, |_, _, _| Some(a)),
        Tool::Eraser => stamp(b, c, x, y, size, round, |_, _, _| Some([0; 4])),
        _ => {}
    }
}
pub fn brush_line(b: &mut PixBuf, c: &mut Ctx, tool: Tool, from: (i32, i32), to: (i32, i32), a: [u8; 4]) {
    let mut pts = vec![];
    ops::bresenham(from.0, from.1, to.0, to.1, |x, y| pts.push((x, y)));
    let sp = (c.o.size / 4).max(1) as usize;
    let last = pts.len() - 1;
    for (i, &(x, y)) in pts.iter().enumerate() {
        if i == 0 && pts.len() > 1 {
            continue;
        }
        if i % sp != 0 && i != last {
            continue;
        }
        brush_at(b, c, tool, x, y, a);
    }
}
pub fn shape(b: &mut PixBuf, c: &mut Ctx, tool: Tool, x0: i32, y0: i32, mut x1: i32, mut y1: i32, col: [u8; 4], shift: bool) {
    if shift {
        let r = ops::constrain(tool == Tool::Line, x0, y0, x1, y1);
        x1 = r.0;
        y1 = r.1;
    }
    let (size, round) = (c.o.size, c.o.round);
    let mut pts: Vec<(i32, i32)> = vec![];
    match tool {
        Tool::Line => {
            ops::bresenham(x0, y0, x1, y1, |x, y| pts.push((x, y)));
            for (x, y) in pts {
                stamp(b, c, x, y, size, round, |_, _, _| Some(col));
            }
        }
        Tool::Rect => {
            let (ax, bx, ay, by) = (x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1));
            if c.o.fill_shape {
                let r = shape_clip(b, c);
                let pixels: Vec<(i32, i32)> = (ay.max(r.y)..=by.min(r.y + r.h - 1))
                    .flat_map(|y| (ax.max(r.x)..=bx.min(r.x + r.w - 1)).map(move |x| (x, y)))
                    .collect();
                put_all(b, c, &pixels, |_, _, _| Some(col));
            } else {
                for (p, q) in [((ax, ay), (bx, ay)), ((ax, by), (bx, by)), ((ax, ay), (ax, by)), ((bx, ay), (bx, by))] {
                    ops::bresenham(p.0, p.1, q.0, q.1, |x, y| pts.push((x, y)));
                }
                for (x, y) in pts {
                    stamp(b, c, x, y, size, round, |_, _, _| Some(col));
                }
            }
        }
        Tool::Ellipse => {
            let r = shape_clip(b, c);
            ops::ellipse_pixels(x0, y0, x1, y1, c.o.fill_shape, size, (r.x, r.y, r.w, r.h), |x, y| pts.push((x, y)));
            put_all(b, c, &pts, |_, _, _| Some(col));
        }
        _ => {}
    }
}
pub fn gradient(b: &mut PixBuf, c: &Ctx, x0: i32, y0: i32, x1: i32, y1: i32, a: [u8; 4], o: [u8; 4]) {
    let r = c.sel.unwrap_or(b.full()).clip(b.w, b.h);
    if r.is_empty() {
        return;
    }
    b.touch(r);
    let w = b.w as usize;
    let d = ((x1 - x0) as f32, (y1 - y0) as f32);
    let dith = c.o.gdither;
    let shape = c.o.gshape;
    let (a, to) = super::gradient::ends(c.o.gmode, a, o);
    let stops = if c.o.gstops.len() >= 2 { super::gradient::tidy(&c.o.gstops, (a, to)) } else { super::gradient::tidy(&[], (a, to)) };
    let ramp = (!dith).then(|| super::gradient::Ramp::new(&stops));
    // Linear and Reflected grow by a fixed step along a row, so they skip the per-pixel `param` call.
    let l2 = (d.0 * d.0 + d.1 * d.1).max(1.0);
    let (sx, sy) = (d.0 / l2, d.1 / l2);
    let straight = matches!(shape, super::gradient::Shape::Linear | super::gradient::Shape::Reflected);
    let mirrored = shape == super::gradient::Shape::Reflected;
    b.px.par_chunks_mut(w * 4).enumerate().skip(r.y as usize).take(r.h as usize).for_each(|(y, row)| {
        let row_t = (y as i32 - y0) as f32 * sy + (r.x - x0) as f32 * sx;
        for x in r.x..r.x + r.w {
            let t = if straight {
                let along = row_t + (x - r.x) as f32 * sx;
                (if mirrored { along.abs() } else { along }).clamp(0.0, 1.0)
            } else {
                super::gradient::param(shape, d, ((x - x0) as f32, (y as i32 - y0) as f32))
            };
            let col = if let Some(ramp) = &ramp {
                let noise = ops::hash32(x as u32 ^ (y as u32).wrapping_mul(0x9e37_79b9)) as f32 / u32::MAX as f32 - 0.5;
                ramp.at(t, noise)
            } else {
                let (s0, s1, k) = super::gradient::segment(&stops, t);
                if ops::bayer_t(x, y as i32) < k { s1 } else { s0 }
            };
            // Laid over what is there by its alpha, never replacing it: a gradient with some clear in it keeps the drawing.
            if col[3] == 0 {
                continue;
            }
            let at = x as usize * 4;
            let out = if col[3] == 255 {
                col
            } else {
                let under = [row[at], row[at + 1], row[at + 2], row[at + 3]];
                super::soft::over(under, [col[0], col[1], col[2]], col[3] as f32 / 255.0, false, c.space)
            };
            row[at..at + 4].copy_from_slice(&out);
        }
    });
}
/// A flood fill. `seen` is the picture the region is found in (every layer as it shows, QA gap review 29); None
/// reads the layer itself. With a picture of its own the soft-edge fringe is skipped: the layer's own pixels say
/// nothing about where the lines in that picture are, so use Expand to tuck the fill under them.
pub fn flood_seen(b: &mut PixBuf, seen: Option<&[u8]>, c: &Ctx, x: i32, y: i32, col: [u8; 4]) {
    if x < 0 || y < 0 || x >= b.w || y >= b.h {
        return;
    }
    if seen.is_none() && c.o.tol == 0.0 && c.o.fill_gap == 0 && c.o.fill_grow == 0 && b.get(x, y) == col {
        return;
    }
    let src = seen.filter(|s| s.len() == b.px.len()).unwrap_or(&b.px);
    let spans = super::fill::region(src, b.w, b.h, x, y, c.o.tol, c.sel, c.o.fill_gap, c.o.fill_grow);
    if spans.is_empty() {
        return;
    }
    let (mut r0, mut r1) = (i32::MAX, i32::MIN);
    let (mut y0, mut y1) = (i32::MAX, i32::MIN);
    for &(sy, a, z) in &spans {
        r0 = r0.min(a);
        r1 = r1.max(z);
        y0 = y0.min(sy);
        y1 = y1.max(sy);
    }
    let seed = b.get(x, y);
    b.touch(Rect::new(r0 - 1, y0 - 1, r1 - r0 + 3, y1 - y0 + 3));
    let area = Rect::new(r0, y0, r1 - r0 + 1, y1 - y0 + 1);
    let mut filled = FillMask::new(area);
    for &(sy, a, z) in &spans {
        for sx in a..=z {
            filled.set(sx, sy);
            let i = ((sy * b.w + sx) * 4) as usize;
            b.px[i..i + 4].copy_from_slice(&col);
        }
    }
    if seen.is_none() {
        fill_fringe(b, &filled, area, c.sel, seed, col);
    }
}

/// How far the edge of a flood fill reaches into the soft pixels along a line, so no pale outline is left inside the shape.
const FRINGE_REACH: i32 = 1;

/// Which pixels a flood fill covered, only over the filled area and the fringe around it (not the whole canvas:
/// one flag per pixel of an 8192² canvas would be 64 MB on every fill).
struct FillMask {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    on: Vec<bool>,
}

impl FillMask {
    fn new(area: Rect) -> Self {
        let (x, y) = (area.x - FRINGE_REACH, area.y - FRINGE_REACH);
        let (w, h) = (area.w + 2 * FRINGE_REACH, area.h + 2 * FRINGE_REACH);
        FillMask { x, y, w, h, on: vec![false; (w.max(0) * h.max(0)) as usize] }
    }
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (lx, ly) = (x - self.x, y - self.y);
        (lx >= 0 && ly >= 0 && lx < self.w && ly < self.h).then(|| (ly * self.w + lx) as usize)
    }
    fn set(&mut self, x: i32, y: i32) {
        if let Some(i) = self.index(x, y) {
            self.on[i] = true;
        }
    }
    fn get(&self, x: i32, y: i32) -> bool {
        self.index(x, y).is_some_and(|i| self.on[i])
    }
}

/// How far (largest channel, of 255) a fringe pixel may sit off the blend between the filled colour and the colour
/// beyond it and still count as a soft edge between the two.
const FRINGE_OFF_BLEND: f32 = 48.0;

/// Colours the soft (anti-aliased) pixels that touch a filled area. A see-through one gets the fill laid behind it;
/// a solid one is pulled toward the fill by how much of the filled colour it holds. Only real soft edges change: a
/// pixel must be a blend of the filled colour and a colour just beyond it (or, see-through, lead to something more
/// solid), so the edge of a neighbouring flat shape keeps its colour.
fn fill_fringe(b: &mut PixBuf, filled: &FillMask, area: Rect, sel: Option<Rect>, seed: [u8; 4], col: [u8; 4]) {
    let (w, h) = (b.w, b.h);
    let px_at = |b: &PixBuf, x: i32, y: i32| b.get(x, y).map(|v| v as f32);
    let mut out: Vec<(usize, [u8; 4])> = vec![];
    for y in (area.y - FRINGE_REACH).max(0)..(area.y + area.h + FRINGE_REACH).min(h) {
        for x in (area.x - FRINGE_REACH).max(0)..(area.x + area.w + FRINGE_REACH).min(w) {
            if filled.get(x, y) || sel.is_some_and(|s| !s.contains(x, y)) {
                continue;
            }
            let around = || {
                (-FRINGE_REACH..=FRINGE_REACH)
                    .flat_map(|dy| (-FRINGE_REACH..=FRINGE_REACH).map(move |dx| (x + dx, y + dy)))
                    .filter(|&(nx, ny)| (nx, ny) != (x, y) && nx >= 0 && ny >= 0 && nx < w && ny < h)
            };
            if !around().any(|(nx, ny)| filled.get(nx, ny)) {
                continue;
            }
            let under = b.get(x, y);
            let apart = (0..4).map(|k| (under[k] as i32 - seed[k] as i32).abs()).max().unwrap_or(0) as f32 / 255.0;
            if apart >= 1.0 {
                continue;
            }
            // The colour just beyond: the unfilled neighbour least like the filled colour.
            let s = seed.map(|v| v as f32);
            let far = around().filter(|&(nx, ny)| !filled.get(nx, ny)).map(|(nx, ny)| px_at(b, nx, ny)).max_by(|a, c| {
                let gap = |p: &[f32; 4]| (0..4).map(|k| (p[k] - s[k]).abs()).fold(0.0, f32::max);
                gap(a).total_cmp(&gap(c))
            });
            let Some(far) = far else { continue };
            let u = under.map(|v| v as f32);
            let d: [f32; 4] = std::array::from_fn(|k| far[k] - s[k]);
            let v: [f32; 4] = std::array::from_fn(|k| u[k] - s[k]);
            let len2: f32 = d.iter().map(|c| c * c).sum();
            let t = if len2 > 0.0 { ((0..4).map(|k| v[k] * d[k]).sum::<f32>() / len2).clamp(0.0, 1.0) } else { 0.0 };
            let off = (0..4).map(|k| (v[k] - d[k] * t).abs()).fold(0.0, f32::max);
            if off > FRINGE_OFF_BLEND {
                continue;
            }
            let pull = 1.0 - t;
            if pull <= 0.0 {
                continue;
            }
            let px = if col[3] == 0 {
                // A transparent fill (QA-0045) clears the fringe as far as it is like the colour that was filled.
                super::soft::erased(under, pull)
            } else if under[3] < 255 {
                if far[3] <= under[3] as f32 {
                    continue;
                }
                // The line over the fill, as if the fill had been there first.
                let top = under[3] as f32 / 255.0;
                let mix = |k: usize| (under[k] as f32 * top + col[k] as f32 * (1.0 - top)).round() as u8;
                [mix(0), mix(1), mix(2), under[3].max(col[3])]
            } else {
                std::array::from_fn(|k| (under[k] as f32 + (col[k] as f32 - under[k] as f32) * pull).round() as u8)
            };
            out.push((((y * w + x) * 4) as usize, px));
        }
    }
    for (i, px) in out {
        b.px[i..i + 4].copy_from_slice(&px);
    }
}
pub fn blit(b: &mut PixBuf, img: &Img, x0: i32, y0: i32, blend: bool, wrap: bool) {
    if wrap {
        for j in 0..img.h {
            for i in 0..img.w {
                let q = ((j * img.w + i) * 4) as usize;
                if blend && img.d[q + 3] == 0 {
                    continue;
                }
                b.put((x0 + i).rem_euclid(b.w), (y0 + j).rem_euclid(b.h), [img.d[q], img.d[q + 1], img.d[q + 2], img.d[q + 3]]);
            }
        }
        return;
    }
    let r = Rect::new(x0, y0, img.w, img.h).clip(b.w, b.h);
    if r.is_empty() {
        return;
    }
    b.touch(r);
    for y in r.y..r.y + r.h {
        for x in r.x..r.x + r.w {
            let q = (((y - y0) * img.w + (x - x0)) * 4) as usize;
            if blend && img.d[q + 3] == 0 {
                continue;
            }
            let i = ((y * b.w + x) * 4) as usize;
            b.px[i..i + 4].copy_from_slice(&img.d[q..q + 4]);
        }
    }
}
pub fn clear_rect(b: &mut PixBuf, r: Rect) {
    let r = r.clip(b.w, b.h);
    if r.is_empty() {
        return;
    }
    b.touch(r);
    for y in r.y..r.y + r.h {
        let i = ((y * b.w + r.x) * 4) as usize;
        b.px[i..i + (r.w * 4) as usize].fill(0);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/tools/tests.rs"]
mod tests;
