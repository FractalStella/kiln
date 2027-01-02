//! What helps to lay a picture out and is in no picture: rulers, guides, the layout grid, the lines of a printed page and the
//! grid of pixels. Where a shape begins and ends snaps to them.
use crate::actions::{FOLLOW_RULERS, GO_ROUND, GUIDES, LAYOUT_GRID, PAGE_LINES, PIXEL_GRID, REPEATED, RULERS, SNAP};
use crate::module::{Paint, Sheets};
use crate::size::Unit;
use egui::{Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2};
use kiln_layers::guides::Guides;
use kiln_look::colours::{INFO, SHADOW, TEXT_MUTED, faded};
use kiln_look::sizes::{BORDER, gap};
use kiln_nodes::board::Place;
use kiln_paint::{End, Layout};
use kiln_work::board::Sheet;
use kiln_work::canvas::{RULER, Ruler, View, grid};
use serde::{Deserialize, Serialize};

/// How near something has to be on screen to snap to a line, or to take hold of it.
pub(crate) const SNAP_REACH: f32 = 6.0;
/// How strong the lines of the two grids are, and how dark the bleed is, of 255.
const LAYOUT_LINES: u8 = 90;
const PIXEL_LINES: u8 = 60;
const BLEED: u8 = 70;

/// What is on. It is for all canvases, and remembered on this computer: nobody else sees it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Aids {
    pub rulers: bool,
    pub guides: bool,
    pub layout_grid: bool,
    pub snap: bool,
    pub page_lines: bool,
    pub pixel_grid: bool,
    /// The canvas shows again on every side, in full screen.
    pub repeated: bool,
    /// What a stroke paints past an edge comes in at the other side.
    pub goes_round: bool,
    /// The drawing rulers show, and strokes follow them.
    pub follows: bool,
}

impl Default for Aids {
    fn default() -> Aids {
        Aids {
            rulers: false,
            guides: true,
            layout_grid: false,
            snap: true,
            page_lines: false,
            pixel_grid: false,
            repeated: false,
            goes_round: false,
            follows: true,
        }
    }
}

impl Aids {
    /// The switch that an action is for.
    pub fn switch(&mut self, action: &str) -> Option<&mut bool> {
        Some(match action {
            RULERS => &mut self.rulers,
            GUIDES => &mut self.guides,
            LAYOUT_GRID => &mut self.layout_grid,
            SNAP => &mut self.snap,
            PAGE_LINES => &mut self.page_lines,
            PIXEL_GRID => &mut self.pixel_grid,
            REPEATED => &mut self.repeated,
            GO_ROUND => &mut self.goes_round,
            FOLLOW_RULERS => &mut self.follows,
            _ => return None,
        })
    }
}

/// Where the paper is cut, and where the safe area ends, in pixels of the canvas. None where the lines would meet, as the canvas is
/// too small for that much.
pub fn page_lines(size: [u32; 2], dpi: u32, layout: &Layout) -> [Option<Rect>; 2] {
    let whole = Rect::from_min_size(Pos2::ZERO, Vec2::from(size.map(|side| side as f32)));
    let pixels = |mm: f32| (mm * Unit::Mm.pixels(dpi)).round();
    let inside = |by: f32| (2.0 * by < whole.size().min_elem()).then(|| whole.shrink(by));
    [inside(pixels(layout.bleed_mm)), inside(pixels(layout.bleed_mm) + pixels(layout.margin_mm))]
}

/// The lines that an end of a shape snaps to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines {
    /// The guides, the edges and the lines of a page: how far each upright one is from the left, and each level one from the top.
    pub at: Guides,
    /// The layout grid has a line every so many pixels.
    pub grid: Option<u32>,
    /// How near a line has to be, in pixels of the canvas.
    pub reach: f32,
}

impl Lines {
    /// The line that a place snaps to, one way.
    fn near(&self, upright: bool, at: f32) -> Option<f32> {
        let grid = self.grid.map(|step| step.max(1) as f32).into_iter();
        let beside = grid.flat_map(|step| [(at / step).floor() * step, (at / step).ceil() * step]);
        let all = self.at.list(upright).iter().copied().chain(beside).map(|line| ((line - at).abs(), line));
        all.filter(|(far, _)| *far <= self.reach).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, line)| line)
    }

    /// Where a shape begins or ends that is dragged to `at`. `from` is the pixel it begins with: what is drawn up to a line ends with
    /// the pixel before it, so that a box between two guides has exactly the pixels between them.
    pub fn end(&self, at: (f32, f32), from: Option<[i32; 2]>) -> End {
        let (x, y) = (self.near(true, at.0), self.near(false, at.1));
        let pixel = |line: Option<f32>, at: f32, from: Option<i32>| match line.map(|line| line.round() as i32) {
            Some(line) if from.is_some_and(|from| line > from) => line - 1,
            Some(line) => line,
            None => at.floor() as i32,
        };
        End {
            at: (x.unwrap_or(at.0), y.unwrap_or(at.1)),
            pixel: [pixel(x, at.0, from.map(|from| from[0])), pixel(y, at.1, from.map(|from| from[1]))],
        }
    }
}

/// The rulers of a canvas in full screen: the one at the top and the one at the left. None while the view is turned, as their
/// numbers would be wrong.
fn strips(aids: &Aids, sheet: &Sheet) -> Option<[Rect; 2]> {
    let all = sheet.view.rect;
    let has = aids.rulers && sheet.is_full && sheet.view.is_upright();
    has.then(|| {
        [all.with_max_y(all.top() + RULER).with_min_x(all.left() + RULER), all.with_max_x(all.left() + RULER).with_min_y(all.top() + RULER)]
    })
}

impl Paint {
    /// Which ruler is at a place on screen: true for the one at the left, whose guides are upright.
    pub(crate) fn ruler_at(&self, sheet: &Sheet, at: Pos2) -> Option<bool> {
        let [top, left] = strips(&self.aids, sheet)?;
        if left.contains(at) { Some(true) } else { top.contains(at).then_some(false) }
    }

    /// Whether a guide that is let go here is taken away: beside the canvas, or in full screen over a ruler or beside the work area.
    pub(crate) fn takes_guide_away(&self, sheet: &Sheet, at: Pos2) -> bool {
        if sheet.is_full { !sheet.view.rect.contains(at) || self.ruler_at(sheet, at).is_some() } else { !sheet.at.contains(at) }
    }

    /// The lines that the ends of a shape snap to, with this zoom. There are none while Snap is off.
    pub(crate) fn lines(&self, canvas: Place, zoom: f32) -> Lines {
        let Some(sheets) = self.canvases.get(&canvas).filter(|_| self.aids.snap) else { return Lines::default() };
        let (layers, layout) = (sheets.painting.layers(), self.layout(canvas.document));
        let size = layers.size();
        // Only what shows.
        let mut at = if self.aids.guides { layers.guides.clone() } else { Guides::default() };
        let whole = Rect::from_min_size(Pos2::ZERO, Vec2::from(size.map(|side| side as f32)));
        let page = if self.aids.page_lines { page_lines(size, sheets.dpi, &layout) } else { [None; 2] };
        for lines in page.into_iter().flatten().chain([whole]) {
            at.upright.extend([lines.left(), lines.right()]);
            at.level.extend([lines.top(), lines.bottom()]);
        }
        Lines { at, grid: self.aids.layout_grid.then_some(layout.grid_step), reach: SNAP_REACH / zoom }
    }

    /// Draws all of them over the picture of a canvas.
    pub(crate) fn draw_aids(&self, ui: &Ui, canvas: Place, sheet: &Sheet) {
        let Some(sheets) = self.canvases.get(&canvas) else { return };
        let (p, view, layout) = (ui.painter(), &sheet.view, self.layout(canvas.document));
        let size = sheets.painting.layers().size();
        let whole = Rect::from_min_size(Pos2::ZERO, Vec2::from(size.map(|side| side as f32)));
        if self.aids.pixel_grid {
            grid(p, view, whole, Vec2::splat(1.0), faded(TEXT_MUTED, PIXEL_LINES));
        }
        if self.aids.layout_grid {
            grid(p, view, whole, Vec2::splat(layout.grid_step.max(1) as f32), faded(TEXT_MUTED, LAYOUT_LINES));
        }
        if self.aids.page_lines {
            draw_page(p, view, whole, page_lines(size, sheets.dpi, &layout));
        }
        if self.aids.guides {
            draw_guides(p, view, &sheets.painting.layers().guides);
        }
        self.draw_rulers(p, sheets, sheet);
        if let Some(strips) = strips(&self.aids, sheet) {
            self.draw_strips(p, view, sheets, strips);
        }
    }

    /// The two rulers, with a mark for each guide.
    fn draw_strips(&self, p: &Painter, view: &View, sheets: &Sheets, [top, left]: [Rect; 2]) {
        let (origin, one) = (view.to_screen(Pos2::ZERO), view.way_to_screen(Vec2::splat(1.0)));
        Ruler::Top.draw(p, top, origin.x, one.x);
        Ruler::Left.draw(p, left, origin.y, one.y);
        p.rect_filled(Rect::from_min_max(pos2(left.left(), top.top()), pos2(top.left(), left.top())), 0.0, kiln_look::colours::BAR);
        if !self.aids.guides {
            return;
        }
        let (guides, mark) = (&sheets.painting.layers().guides, Stroke::new(gap::XS, INFO));
        for x in &guides.upright {
            let x = view.to_screen(pos2(*x, 0.0)).x;
            if top.x_range().contains(x) {
                p.vline(x, top.y_range(), mark);
            }
        }
        for y in &guides.level {
            let y = view.to_screen(pos2(0.0, *y)).y;
            if left.y_range().contains(y) {
                p.hline(left.x_range(), y, mark);
            }
        }
    }
}

/// A dashed line. Only what is in view is cut into dashes, or a canvas that is zoomed in would have thousands.
pub(crate) fn dashes(p: &Painter, line: [Pos2; 2], stroke: Stroke) {
    if let Some(line) = within(p.clip_rect(), line) {
        p.extend(Shape::dashed_line(&line, stroke, gap::S, gap::S));
    }
}

/// The part of a line in a rectangle. None when it goes past it.
fn within(room: Rect, [from, to]: [Pos2; 2]) -> Option<[Pos2; 2]> {
    let way = to - from;
    let (mut first, mut last) = (0.0f32, 1.0f32);
    for (start, step, low, high) in [(from.x, way.x, room.left(), room.right()), (from.y, way.y, room.top(), room.bottom())] {
        if step == 0.0 {
            if start < low || start > high {
                return None;
            }
            continue;
        }
        let (a, b) = ((low - start) / step, (high - start) / step);
        (first, last) = (first.max(a.min(b)), last.min(a.max(b)));
    }
    (first < last).then(|| [from + way * first, from + way * last])
}

/// Lines across all that is in view.
fn draw_guides(p: &Painter, view: &View, guides: &Guides) {
    let (seen, line) = (view.seen(), Stroke::new(BORDER, INFO));
    for x in &guides.upright {
        p.line_segment([pos2(*x, seen.top()), pos2(*x, seen.bottom())].map(|at| view.to_screen(at)), line);
    }
    for y in &guides.level {
        p.line_segment([pos2(seen.left(), *y), pos2(seen.right(), *y)].map(|at| view.to_screen(at)), line);
    }
}

/// The bleed dark, a line where the paper is cut, and a dashed one round the safe area.
fn draw_page(p: &Painter, view: &View, whole: Rect, [cut, safe]: [Option<Rect>; 2]) {
    let line = Stroke::new(BORDER, INFO);
    if let Some(cut) = cut {
        let (outer, inner) = (view.corners(whole), view.corners(cut));
        for n in 0..4 {
            let next = (n + 1) % 4;
            let side = vec![outer[n], outer[next], inner[next], inner[n]];
            p.add(Shape::convex_polygon(side, faded(SHADOW, BLEED), Stroke::NONE));
        }
        p.add(Shape::closed_line(inner.to_vec(), line));
    }
    if let Some(safe) = safe {
        let [a, b, c, d] = view.corners(safe);
        [[a, b], [b, c], [c, d], [d, a]].into_iter().for_each(|side| dashes(p, side, line));
    }
}
