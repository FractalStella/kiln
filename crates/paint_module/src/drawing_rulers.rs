//! The drawing rulers and the symmetry on the canvas: how they look, their handles, and what a drag of one does. With them the
//! guides, which are dragged the same way.
use crate::aids::SNAP_REACH;
use crate::hand::{Does, Drag};
use crate::kit::Tool;
use crate::module::{Paint, Sheets};
use egui::{Painter, Pos2, Shape, Stroke, ViewportId, pos2};
use kiln_layers::Layers;
use kiln_layers::rulers::{Kind, Ruler, Rulers, Track};
use kiln_layers::symmetry::{self, Symmetry};
use kiln_look::colours::{ACCENT, BACKGROUND, GROUP_6, INFO, SHADOW, faded};
use kiln_look::sizes::{BORDER, gap};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_work::board::Sheet;
use std::f32::consts::TAU;

/// On screen: how near a handle a press takes it, how near a ruler a stroke has to begin to follow it, and how far a stroke in
/// perspective goes before it picks its way.
const GRAB: f32 = 9.0;
const REACH: f32 = 24.0;
const LOCK: f32 = 6.0;
/// How many lines go out of each point of a perspective.
const FAN: usize = 24;
/// How far the handle that turns the symmetry is from its middle, and how far a new mirror line goes before it has a direction.
const ARM: f32 = 46.0;
const LEAST_LINE: f32 = 4.0;
/// How round a handle is, and the ring of the ruler that was clicked.
const HANDLE: f32 = 4.5;
const RING: f32 = 7.5;
const FAINT: u8 = 70;
const UNDER: u8 = 160;

/// What a press took hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Hold {
    /// A guide: whether it is upright, and its number.
    Guide(bool, usize),
    /// A handle of a drawing ruler: the number of the ruler, and of its point.
    Handle(usize, usize),
    /// The middle of the symmetry, and the handle that turns it.
    Middle,
    Turn,
    /// A new mirror line.
    Mirror,
}

/// A drag of one of them.
pub(crate) struct Aid {
    hold: Hold,
    /// All layers as they were, for Esc. The pixels are shared, so this is small.
    was: Layers,
    /// A guide that is taken away when it is let go here.
    goes: bool,
}

/// The drawing ruler that was clicked last, for Delete.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Picked {
    canvas: Place,
    layer: Id,
    ruler: usize,
}

impl Sheets {
    /// The rulers that can be changed on the canvas: those of the current layer, when it shows.
    pub fn held(&self) -> Option<(Id, &Rulers)> {
        let current = self.layer()?;
        self.painting.layers().rulers_in_use(Some(current)).filter(|(layer, _)| *layer == current)
    }

    /// The symmetry that strokes are drawn with.
    pub fn symmetry(&self) -> Symmetry {
        self.painting.layers().rulers_in_use(self.layer()).map(|(_, rulers)| rulers.symmetry).unwrap_or_default()
    }

    /// Whether its middle and its lines can be moved.
    pub fn holds_symmetry(&self) -> bool {
        self.held().is_some()
    }

    /// Changes it. While a slider is dragged in the window `held`, this is no step yet.
    pub fn set_symmetry(&mut self, new: Symmetry, held: Option<ViewportId>) {
        self.change_rulers(held, |rulers| rulers.symmetry = new);
    }

    pub fn change_rulers(&mut self, held: Option<ViewportId>, change: impl FnOnce(&mut Rulers)) {
        let current = self.layer();
        if self.painting.change(held.is_none(), |layers| layers.change_rulers(current, change)).is_some() {
            self.slides = held;
        }
    }

    pub fn add_ruler(&mut self, kind: Kind, points: usize) {
        let ruler = Ruler::new(kind, self.painting.layers().size(), points);
        self.change_rulers(None, |rulers| rulers.list.push(ruler));
    }

    /// What a stroke that begins at `at` follows, and where it begins then.
    pub fn track(&self, at: (f32, f32), zoom: f32) -> Option<(Track, (f32, f32))> {
        Track::begin(self.painting.layers().rulers(), at, REACH / zoom)
    }
}

/// Moves the pen along what a stroke follows.
pub(crate) fn along(track: &mut Option<Track>, at: (f32, f32), zoom: f32) -> (f32, f32) {
    track.as_mut().map_or(at, |track| track.follow(at, LOCK / zoom))
}

impl Paint {
    /// Whether the symmetry counts, and so shows.
    fn shows_symmetry(&self, sheets: &Sheets) -> bool {
        self.kit.tool().draws() && sheets.symmetry().is_on()
    }

    /// Where its handles are on screen: the middle, and the one that turns it.
    fn symmetry_handles(&self, sheets: &Sheets, sheet: &Sheet) -> Option<(Pos2, Option<Pos2>)> {
        sheets.held().filter(|_| self.shows_symmetry(sheets))?;
        let now = sheets.symmetry();
        let (middle, way) = (now.middle_on(sheets.painting.layers().size()), now.handle());
        let on_screen = |far: f32| sheet.view.to_screen(pos2(middle.0 + way.cos() * far, middle.1 + way.sin() * far));
        Some((on_screen(0.0), (now.kind != symmetry::Kind::Turned).then(|| on_screen(ARM / sheet.view.zoom))))
    }

    /// What a press here takes hold of before the tool has it.
    fn hold_at(&self, canvas: Place, sheet: &Sheet, at: Pos2) -> Option<Hold> {
        let sheets = self.canvases.get(&canvas)?;
        if let Some(upright) = self.ruler_at(sheet, at) {
            return Some(Hold::Guide(upright, sheets.painting.layers().guides.list(upright).len()));
        }
        let to = sheet.view.to_picture(at);
        if self.kit.tool() == Tool::Move && self.aids.guides {
            let guide = sheets.painting.layers().guides.near((to.x, to.y), SNAP_REACH / sheet.view.zoom);
            if let Some((upright, n)) = guide {
                return Some(Hold::Guide(upright, n));
            }
        }
        if self.aids.follows
            && let Some((_, rulers)) = sheets.held()
        {
            let all = rulers.list.iter().enumerate().flat_map(|(n, ruler)| ruler.points.iter().enumerate().map(move |(k, at)| (n, k, *at)));
            let far = all.map(|(n, k, (x, y))| (sheet.view.to_screen(pos2(x, y)).distance(at), Hold::Handle(n, k)));
            if let Some((_, hold)) = far.filter(|(far, _)| *far <= GRAB).min_by(|a, b| a.0.total_cmp(&b.0)) {
                return Some(hold);
            }
        }
        if self.arms_mirror && self.kit.tool().draws() {
            return Some(Hold::Mirror);
        }
        let (middle, turn) = self.symmetry_handles(sheets, sheet)?;
        let is_near = |to: Pos2| to.distance(at) <= GRAB;
        if is_near(middle) { Some(Hold::Middle) } else { turn.is_some_and(is_near).then_some(Hold::Turn) }
    }

    /// Whether a press here would take hold of a handle or a guide.
    pub(crate) fn is_on_aid(&self, canvas: Place, sheet: &Sheet, at: Pos2) -> bool {
        self.hold_at(canvas, sheet, at).is_some_and(|hold| hold != Hold::Mirror)
    }

    /// Takes hold of a handle or a guide, when there is one.
    pub(crate) fn press_aid(&mut self, canvas: Place, sheet: &Sheet, at: Pos2) -> Option<Does> {
        self.picked_ruler = None;
        let hold = self.hold_at(canvas, sheet, at)?;
        let sheets = self.canvases.get_mut(&canvas)?;
        let was = sheets.painting.layers().clone();
        let to = sheet.view.to_picture(at);
        match hold {
            Hold::Handle(ruler, _) => {
                self.picked_ruler = sheets.layer().map(|layer| Picked { canvas, layer, ruler });
            }
            Hold::Guide(upright, n) => {
                self.aids.guides = true;
                sheets.painting.change(false, |layers| {
                    let list = layers.guides.list_mut(upright);
                    if n == list.len() {
                        list.push(if upright { to.x } else { to.y }.round());
                    }
                });
            }
            Hold::Mirror => {
                self.arms_mirror = false;
                let middle = part_of((to.x, to.y), was.size());
                let line = Symmetry { kind: symmetry::Kind::Mirror, across: true, down: false, middle, ..sheets.symmetry() };
                let current = sheets.layer();
                sheets.painting.change(false, |layers| layers.change_rulers(current, |rulers| rulers.symmetry = line));
            }
            Hold::Middle | Hold::Turn => {}
        }
        Some(Does::Aid(Aid { hold, was, goes: false }))
    }

    /// The pointer drags it to another place.
    pub(crate) fn drag_aid(&mut self, canvas: Place, sheet: &Sheet, at: Pos2) {
        let goes = self.takes_guide_away(sheet, at);
        let Some(Drag { does: Does::Aid(aid), .. }) = &mut self.drag else { return };
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        let to = sheet.view.to_picture(at);
        let (to, size, current) = ((to.x, to.y), sheets.painting.layers().size(), sheets.layer());
        let (hold, zoom) = (aid.hold, sheet.view.zoom);
        aid.goes = goes && matches!(hold, Hold::Guide(..));
        sheets.painting.change(false, |layers| {
            if let Hold::Guide(upright, n) = hold {
                if let Some(guide) = layers.guides.list_mut(upright).get_mut(n) {
                    *guide = if upright { to.0 } else { to.1 }.round();
                }
                return;
            }
            layers.change_rulers(current, |rulers| {
                let now = &mut rulers.symmetry;
                let middle = now.middle_on(size);
                match hold {
                    Hold::Handle(ruler, point) => {
                        if let Some(point) = rulers.list.get_mut(ruler).and_then(|ruler| ruler.points.get_mut(point)) {
                            *point = (to.0.round(), to.1.round());
                        }
                    }
                    Hold::Middle => now.middle = part_of(to, size),
                    // Too near to where it began, a line has no direction yet.
                    Hold::Mirror if (to.0 - middle.0).hypot(to.1 - middle.1) * zoom <= LEAST_LINE => {}
                    Hold::Mirror | Hold::Turn => now.angle = now.angle_towards(size, to).round(),
                    Hold::Guide(..) => {}
                }
            });
        });
    }

    /// It is let go, which makes a step of it.
    pub(crate) fn drop_aid(&mut self, canvas: Place, aid: &Aid) {
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        sheets.painting.change(true, |layers| {
            if let (Hold::Guide(upright, n), true) = (aid.hold, aid.goes) {
                let list = layers.guides.list_mut(upright);
                if n < list.len() {
                    list.remove(n);
                }
            }
        });
    }

    /// Esc: everything is as it was.
    pub(crate) fn put_aid_back(sheets: &mut Sheets, aid: Aid) {
        sheets.painting.change(false, |layers| *layers = aid.was);
    }

    /// The drawing ruler that Delete takes away.
    pub(crate) fn picked_ruler(&self, canvas: Option<Place>) -> Option<Picked> {
        let picked = self.picked_ruler.filter(|picked| Some(picked.canvas) == canvas && self.aids.follows)?;
        let (layer, rulers) = self.canvases.get(&picked.canvas)?.held()?;
        (layer == picked.layer && picked.ruler < rulers.list.len()).then_some(picked)
    }

    pub(crate) fn delete_ruler(&mut self, picked: Picked) {
        self.picked_ruler = None;
        if let Some(sheets) = self.canvases.get_mut(&picked.canvas) {
            sheets.change_rulers(None, |rulers| _ = rulers.list.remove(picked.ruler));
        }
    }

    /// Draws the rulers and the symmetry of a canvas.
    pub(crate) fn draw_rulers(&self, p: &Painter, sheets: &Sheets, sheet: &Sheet) {
        let (view, layers) = (&sheet.view, sheets.painting.layers());
        let on_screen = |(x, y): (f32, f32)| view.to_screen(pos2(x, y));
        // Long enough to leave the view from anywhere on the canvas.
        let seen = view.seen();
        let far = 2.0 * (layers.size().into_iter().max().unwrap_or_default() as f32 + seen.width() + seen.height());
        if self.aids.follows {
            for ruler in layers.rulers() {
                draw_ruler(p, ruler, far, &on_screen);
            }
            if let Some((layer, rulers)) = sheets.held() {
                for (n, ruler) in rulers.list.iter().enumerate() {
                    let is_picked = self.picked_ruler.is_some_and(|picked| picked.layer == layer && picked.ruler == n);
                    for point in &ruler.points {
                        if is_picked {
                            p.circle_stroke(on_screen(*point), RING, Stroke::new(2.0 * BORDER, GROUP_6));
                        }
                        dot(p, on_screen(*point), GROUP_6);
                    }
                }
            }
        }
        if self.shows_symmetry(sheets) {
            let now = sheets.symmetry();
            let middle = now.middle_on(layers.size());
            for way in now.lines() {
                let end = (middle.0 + way.cos() * far, middle.1 + way.sin() * far);
                // Only what is in view is cut into dashes, or a canvas that is zoomed in would have thousands.
                if let Some(line) = within(p.clip_rect(), [on_screen(middle), on_screen(end)]) {
                    p.extend(Shape::dashed_line(&line, Stroke::new(BORDER, INFO), gap::S, gap::S));
                }
            }
        }
        if let Some((middle, turn)) = self.symmetry_handles(sheets, sheet) {
            dot(p, middle, INFO);
            if let Some(turn) = turn {
                p.circle_stroke(turn, HANDLE, Stroke::new(3.0 * BORDER, BACKGROUND));
                p.circle_stroke(turn, HANDLE, Stroke::new(BORDER, ACCENT));
            }
        }
    }
}

/// A place as a part of the canvas, on a whole pixel, so that a line through it lies between pixels.
fn part_of((x, y): (f32, f32), size: [u32; 2]) -> [f32; 2] {
    let [w, h] = size.map(|side| side.max(1) as f32);
    [x.clamp(0.0, w).round() / w, y.clamp(0.0, h).round() / h]
}

fn dot(p: &Painter, at: Pos2, ink: egui::Color32) {
    p.circle(at, HANDLE, ink, Stroke::new(BORDER, BACKGROUND));
}

/// The part of a line in a rectangle. None when it goes past it.
fn within(room: egui::Rect, [from, to]: [Pos2; 2]) -> Option<[Pos2; 2]> {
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

fn draw_ruler(p: &Painter, ruler: &Ruler, far: f32, on_screen: &dyn Fn((f32, f32)) -> Pos2) {
    let (faint, line) = (Stroke::new(BORDER, faded(GROUP_6, FAINT)), Stroke::new(1.5 * BORDER, GROUP_6));
    if ruler.kind == Kind::Perspective {
        for (x, y) in ruler.points.iter().copied() {
            for n in 0..FAN {
                let (sin, cos) = (TAU * n as f32 / FAN as f32).sin_cos();
                p.line_segment([on_screen((x, y)), on_screen((x + cos * far, y + sin * far))], faint);
            }
        }
        if let Some(((x, y), (across, down))) = ruler.horizon() {
            let long = far / across.hypot(down).max(1e-4);
            let end = |side: f32| on_screen((x + across * long * side, y + down * long * side));
            p.line_segment([end(-1.0), end(1.0)], line);
        }
        return;
    }
    let outline: Vec<Pos2> = ruler.outline().into_iter().map(on_screen).collect();
    p.add(Shape::line(outline.clone(), Stroke::new(3.0 * BORDER, faded(SHADOW, UNDER))));
    p.add(Shape::line(outline, line));
    if let (Kind::Ellipse, [middle, ends @ ..]) = (ruler.kind, &ruler.points[..]) {
        for end in ends {
            p.extend(Shape::dashed_line(&[on_screen(*middle), on_screen(*end)], faint, gap::S, gap::S));
        }
    }
}
