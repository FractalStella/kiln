//! The tools that select, fill and lay gradients, and the piece that is carried from a selection or a layer.
use crate::aids::Lines;
use crate::hand::Does;
use crate::kit::Tool;
use crate::module::{Paint, Sheets};
use crate::picks::{Ends, Look};
use egui::Modifiers;
use kiln_base::gradient::{Stop, tidy};
use kiln_brushes::settings::key;
use kiln_layers::{Area, Edit, Kind, Layer, Layers, Pixel, Pixels};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_paint::{End, Job, On};
use kiln_selections::find::{alike, touching};
use kiln_selections::gradient::Gradient;
use kiln_selections::loops::Loop;
use kiln_selections::{Carried, Join, Selection, fill};

/// How far apart two points of a loop are at least, in pixels of the canvas.
const LOOP_STEP: f32 = 0.7;
/// How near the first corner of a polygon a click closes it, in points on screen.
pub(crate) const CLOSES: f32 = 8.0;

type Point = [f32; 2];

/// A drag that says what is selected.
pub(crate) struct Selects {
    pub what: Shape,
    join: Join,
    /// What was selected before.
    pub was: Option<Selection>,
}

pub(crate) enum Shape {
    /// A rectangle, or the ellipse in it.
    Box {
        lines: Lines,
        from: End,
        ellipse: bool,
    },
    Loop {
        lines: Lines,
        from: [i32; 2],
        points: Vec<Point>,
    },
    /// The one that is there is moved, without what is in it.
    Outline {
        from: [i32; 2],
    },
}

/// A loop that is filled while it is drawn.
pub(crate) struct Fills {
    lines: Lines,
    from: [i32; 2],
    points: Vec<Point>,
    /// How many of them are filled already.
    known: usize,
    /// How much of a shaky hand is taken out, from 0 to 1.
    steady: f32,
    how: FillsHow,
}

/// What a loop is filled with, and how.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct FillsHow {
    colour: Option<Pixel>,
    smooth: bool,
    lock_opacity: bool,
}

/// A gradient that is dragged from one pixel to another.
pub(crate) struct Lays {
    lines: Lines,
    from: [i32; 2],
    to: [i32; 2],
    which: usize,
}

/// The version of the canvas, what is filled, and the corners.
type MadeFrom = (u64, On, Vec<Point>);

/// The corners of a polygon that is clicked out: the button is up between two of them.
pub(crate) struct Polygon {
    pub canvas: Place,
    pub points: Vec<Point>,
    join: Join,
    /// What fills it, when it is not to select.
    fills: Option<FillsHow>,
    /// The canvas with the polygon filled so far, and what it was made from.
    shown: Option<(MadeFrom, Layers)>,
}

/// A piece that lies where it was let go. The next drag carries it on, unless anything was done meanwhile.
#[derive(Clone)]
pub(crate) struct Floating {
    carried: Carried,
    on: On,
    version: u64,
    by: [i32; 2],
}

/// A piece or whole layers that are dragged.
pub(crate) struct Carries {
    what: Carry,
    from: [i32; 2],
    by: [i32; 2],
    has_begun: bool,
}

enum Carry {
    Piece {
        piece: Floating,
        goes_round: bool,
        name: &'static str,
    },
    /// These layers, with all that is in them, from where they were.
    Layers(Vec<Id>, Layers),
}

/// The pixel at a place.
pub(crate) fn pixel_of(at: Point) -> [i32; 2] {
    at.map(|at| at.floor() as i32)
}

/// How a new selection joins the one that is there: the keys count more than what is chosen in the bar.
pub(crate) fn join_of(chosen: Join, keys: Modifiers) -> Join {
    match (keys.shift, keys.alt) {
        (true, true) => Join::Both,
        (true, false) => Join::Add,
        (false, true) => Join::Take,
        (false, false) => chosen,
    }
}

/// What is selected after something new was, or after nothing was: joined with what was there, that stays then.
fn joined(was: Option<&Selection>, new: Option<Selection>, join: Join) -> Option<Selection> {
    match (was.filter(|_| join != Join::Replace), new) {
        (Some(was), Some(new)) => was.joined(&new, join),
        // There is nothing that could be taken from, or that both have.
        (None, Some(_)) if matches!(join, Join::Take | Join::Both) => None,
        (was, None) => was.cloned(),
        (None, new) => new,
    }
}

/// The pixels from one to another, as far as they are on the canvas.
fn between([x, y]: [i32; 2], [u, v]: [i32; 2], canvas: [u32; 2]) -> Area {
    Area::new(x.min(u), y.min(v), (x - u).abs() + 1, (y - v).abs() + 1).meet(&Area::whole(canvas))
}

/// What a loop selects. None when that is too small to see.
fn in_loop(points: &[Point], canvas: [u32; 2]) -> Option<Selection> {
    Selection::in_loop(points, Area::whole(canvas), false).filter(|new| new.area().w * new.area().h > 1)
}

impl Selects {
    /// What was there and shows beside the new one, as that joins it.
    pub fn beside(&self) -> Option<&Selection> {
        self.was.as_ref().filter(|_| self.join != Join::Replace)
    }
    /// The loop that is still open.
    pub fn open(&self) -> &[Point] {
        if let Shape::Loop { points, .. } = &self.what { points } else { &[] }
    }

    /// What is selected when the drag ends here. It is shown without what was there.
    fn encloses(&self, to: End, canvas: [u32; 2]) -> Option<Selection> {
        match &self.what {
            Shape::Box { from, ellipse, .. } => {
                let area = between(from.pixel, to.pixel, canvas);
                // A click selects nothing.
                let area = if area.w * area.h > 1 { area } else { Area::default() };
                if *ellipse { Selection::ellipse(area) } else { Selection::rectangle(area) }
            }
            Shape::Loop { points, .. } => in_loop(points, canvas),
            Shape::Outline { from } => {
                let by = [0, 1].map(|n| to.pixel[n] - from[n]);
                self.was.as_ref().map(|was| was.moved(by))
            }
        }
    }
}

impl Sheets {
    /// The colours that a tool looks at, and whether those are of the layer that is painted on. The reference layer counts more
    /// than what was chosen.
    fn looked_at(&mut self, look: Look) -> Option<(Pixels, bool)> {
        let (current, picked) = (self.layer()?, self.targets());
        let layers = self.painting.layers();
        let reference = layers.list().iter().find(|layer| layer.reference && layer.id != current).and_then(Layer::pixels);
        if let Some(pixels) = reference {
            return Some((pixels.clone(), false));
        }
        let layer = layers.get(current)?;
        let own = self.painting.pixels_on(self.on()?);
        let some = match look {
            Look::Layer => {
                // A folder has no pixels of its own.
                if let Some(pixels) = own {
                    return Some((pixels.clone(), true));
                }
                None
            }
            Look::All => None,
            Look::Folder if layer.is_folder() => Some(vec![current]),
            Look::Folder => layers.folders_of(current).next().map(|folder| vec![folder.id]),
            Look::Picked => Some(picked),
        };
        let made = &mut self.made;
        let picture = match some {
            Some(ids) => layers.picture_of(made, &ids),
            None => layers.picture(made, None),
        };
        Some((picture, false))
    }

    /// Whether a place is in what is selected.
    pub fn is_selected(&self, at: [i32; 2]) -> bool {
        self.painting.selection().is_some_and(|selection| selection.cover(at) > 0)
    }

    /// The piece that a drag carries: what is selected, or all of the layer. The one of the last drag when nothing was done since.
    fn lift(&self, copies: bool, goes_round: bool) -> Result<Floating, &'static str> {
        let (on, layers, selection) = (self.on().ok_or(NO_LAYER)?, self.painting.layers(), self.painting.selection());
        if let Some(why) = layers.why_not(Edit::Transform, on.layer, on.mask) {
            return Err(why);
        }
        let layer = layers.get(on.layer).ok_or(NO_LAYER)?;
        if !layer.shown {
            return Err("This layer is hidden: show it to move it");
        }
        let pixels = match (&layer.kind, &layer.mask) {
            (_, Some(mask)) if on.mask => &mask.pixels,
            (Kind::Paint(pixels), _) => pixels,
            (Kind::Received(_), _) if selection.is_some() => return Err("This layer moves as a whole: deselect first"),
            _ => return Err("This layer has no pixels to move"),
        };
        let is_still = |floating: &&Floating| {
            let is_same = floating.on == on && floating.version == self.painting.version();
            is_same && !copies && !goes_round && floating.carried.selection(floating.by).as_ref() == selection
        };
        if let Some(floating) = self.floating.as_ref().filter(is_still) {
            return Ok(floating.clone());
        }
        let carried = Carried::lift(pixels, selection, copies).ok_or(match selection {
            Some(_) => "What is selected is outside the canvas",
            None => "Nothing is on this layer yet",
        })?;
        Ok(Floating { carried, on, version: 0, by: [0; 2] })
    }

    /// Takes hold of what the Move tool moves.
    pub fn carry(&mut self, at: Point, copies: bool, goes_round: bool) -> Result<Carries, &'static str> {
        let (current, targets) = (self.layer().ok_or(NO_LAYER)?, self.targets());
        let layers = self.painting.layers();
        let is_folder = layers.get(current).is_some_and(Layer::is_folder) && !self.is_on_mask();
        let what = if is_folder || targets.len() > 1 {
            let ids = layers.outermost(&targets);
            let all = || ids.iter().flat_map(|id| layers.with_inside(*id));
            if all().any(|layer| layer.lock_pixels || layer.lock_position) {
                return Err("One of these layers is locked");
            }
            Carry::Layers(ids, layers.clone())
        } else {
            let name = if copies { "Move a copy" } else { "Move" };
            Carry::Piece { piece: self.lift(copies, goes_round)?, goes_round, name }
        };
        Ok(Carries { what, from: pixel_of(at), by: [0; 2], has_begun: false })
    }

    /// Drags it there, by whole pixels. With `straight` only across or only down.
    pub fn carry_to(&mut self, carries: &mut Carries, at: Point, straight: bool) -> Result<(), &'static str> {
        let to = pixel_of(at);
        let mut by = [0, 1].map(|n| to[n] - carries.from[n]);
        if straight {
            by[usize::from(by[0].abs() >= by[1].abs())] = 0;
        }
        if by == carries.by {
            return Ok(());
        }
        carries.by = by;
        match &carries.what {
            Carry::Piece { piece, goes_round, name } => {
                if !carries.has_begun {
                    self.painting.begin_job(Job::moves(piece.on, name))?;
                }
                let by = [0, 1].map(|n| piece.by[n] + by[n]);
                self.painting.draw_job(|pixels| *pixels = piece.carried.laid(by, *goes_round));
                self.painting.select(piece.carried.selection(by));
            }
            Carry::Layers(ids, was) => {
                self.painting.change(false, |layers| {
                    layers.back_to(was, ids);
                    layers.move_by(ids, by);
                });
            }
        }
        carries.has_begun = true;
        Ok(())
    }

    /// Lets it lie there, as one step.
    pub fn lay_down(&mut self, carries: Carries, now: f64) {
        if !carries.has_begun {
            return;
        }
        match carries.what {
            Carry::Piece { piece, goes_round, .. } => {
                self.painting.lift(now);
                let by = [0, 1].map(|n| piece.by[n] + carries.by[n]);
                let stays = !goes_round && self.painting.selection().is_some();
                self.floating = stays.then(|| Floating { by, version: self.painting.version(), ..piece });
            }
            Carry::Layers(..) => _ = self.painting.change(true, |_| ()),
        }
    }

    /// Puts it back where it was.
    pub fn carry_back(&mut self, carries: &Carries) {
        match &carries.what {
            Carry::Piece { .. } => self.painting.cancel(),
            Carry::Layers(ids, was) if carries.has_begun => _ = self.painting.change(false, |layers| layers.back_to(was, ids)),
            Carry::Layers(..) => {}
        }
    }
}

/// Why nothing can be done without a layer.
pub(crate) const NO_LAYER: &str = "This canvas has no layer";

impl Paint {
    /// The layer that a fill paints on, and whether it keeps its opacity.
    pub(crate) fn fills_on(&self, canvas: Place) -> Result<(On, bool), &'static str> {
        let sheets = self.canvases.get(&canvas).ok_or(NO_LAYER)?;
        let on = sheets.on().ok_or(NO_LAYER)?;
        if let Some(why) = sheets.refuses(on.layer) {
            return Err(why);
        }
        let layer = sheets.painting.layers().get(on.layer).ok_or(NO_LAYER)?;
        if !layer.shown {
            return Err("This layer is hidden: show it to paint on it");
        }
        Ok((on, layer.keep_alpha && !on.mask))
    }

    /// A press with one of these tools. None when nothing goes on until the button is let go.
    pub(crate) fn press_selecting(
        &mut self,
        (canvas, zoom): (Place, f32),
        which: usize,
        keys: Modifiers,
        at: (f32, f32),
    ) -> Result<Option<Does>, &'static str> {
        let (tool, lines) = (self.kit.tool(), self.lines(canvas, zoom));
        match tool {
            Tool::Fill => return self.fill_at(canvas, which, at.into()).map(|()| None),
            Tool::Gradient => {
                self.fills_on(canvas)?;
                let from = lines.end(at, None).pixel;
                return Ok(Some(Does::Gradient(Lays { lines, from, to: from, which })));
            }
            // The other button does nothing with a tool that selects.
            _ if which != 0 && !(tool == Tool::Lasso && self.kit.picks.fills) => return Ok(None),
            Tool::Wand | Tool::ColourRange => return self.pick_out(canvas, keys, at.into()).map(|()| None),
            _ => {}
        }
        let (join, picks) = (join_of(self.kit.picks.join, keys), &self.kit.picks);
        let fills = tool == Tool::Lasso && picks.fills;
        if let Some(polygon) = self.polygon.as_ref().filter(|polygon| tool == Tool::Lasso && polygon.canvas == canvas) {
            let far = |a: Point| (a[0] - at.0).hypot(a[1] - at.1) * zoom;
            if polygon.points.len() >= 3 && polygon.points.first().is_some_and(|first| far(*first) <= CLOSES) {
                self.close_polygon()?;
            } else if polygon.points.last().is_some_and(|last| far(*last) > 0.0) {
                let at = lines.end(at, None).at.into();
                self.polygon.iter_mut().for_each(|polygon| polygon.points.push(at));
            }
            return Ok(None);
        }
        let sheets = self.canvases.get_mut(&canvas).ok_or(NO_LAYER)?;
        let pixel = pixel_of(at.into());
        if !fills && join == Join::Replace && sheets.is_selected(pixel) {
            if keys.command {
                return sheets.carry(at.into(), true, false).map(|carries| Some(Does::Carry(carries)));
            }
            let was = sheets.painting.selection().cloned();
            return Ok(Some(Does::Select(Selects { what: Shape::Outline { from: pixel }, join, was })));
        }
        let from = lines.end(at, None);
        let points = vec![from.at.into()];
        let (ellipse, polygon, steady) = (picks.ellipse, picks.polygon, self.kit.own_brush().num(key::STEADY) / 100.0);
        let how = match fills {
            true => Some(self.fills_with(canvas, which)?),
            false => None,
        };
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return Ok(None) };
        if tool == Tool::Lasso && polygon {
            self.polygon = Some(Polygon { canvas, points, join, fills: how, shown: None });
            return Ok(None);
        }
        if let Some(how) = how {
            let (on, _) = self.fills_on(canvas)?;
            self.begin_fill(canvas, on, how)?;
            return Ok(Some(Does::Fill(Fills { lines, from: from.pixel, points, known: 0, steady, how })));
        }
        let was = sheets.painting.selection().cloned();
        sheets.painting.select(None);
        let what = if tool == Tool::Lasso { Shape::Loop { lines, from: from.pixel, points } } else { Shape::Box { lines, from, ellipse } };
        Ok(Some(Does::Select(Selects { what, join, was })))
    }

    /// How a loop is filled now: as opaque and as smooth as the brush.
    fn fills_with(&self, canvas: Place, which: usize) -> Result<FillsHow, &'static str> {
        let (_, lock_opacity) = self.fills_on(canvas)?;
        let opacity = (self.kit.own_brush().num(key::OPACITY) / 100.0).clamp(0.0, 1.0);
        let colour = self.kit.colours[which].map(|[r, g, b]| [r, g, b, (255.0 * opacity).round() as u8]);
        Ok(FillsHow { colour, smooth: self.kit.plain.smooth, lock_opacity })
    }

    fn begin_fill(&mut self, canvas: Place, on: On, how: FillsHow) -> Result<(), &'static str> {
        let inks: Vec<[u8; 3]> = how.colour.iter().map(|[r, g, b, _]| [*r, *g, *b]).collect();
        inks.iter().for_each(|ink| self.kit.painted_with(*ink));
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return Ok(()) };
        sheets.painting.begin_job(Job::new(on, "Lasso fill").with(inks))
    }

    /// The pointer drags what one of these tools began.
    pub(crate) fn drag_selecting(&mut self, canvas: Place, at: (f32, f32)) {
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        let Some(drag) = self.drag.as_mut() else { return };
        let size = sheets.painting.layers().size();
        let add = |points: &mut Vec<Point>, at: (f32, f32)| {
            let is_new = points.last().is_none_or(|last| (last[0] - at.0).hypot(last[1] - at.1) >= LOOP_STEP);
            if is_new {
                points.push(at.into());
            }
        };
        match &mut drag.does {
            Does::Select(selects) => {
                let to = match &mut selects.what {
                    Shape::Box { lines, from, .. } => lines.end(at, Some(from.pixel)),
                    Shape::Loop { lines, from, points } => {
                        add(points, lines.end(at, Some(*from)).at);
                        // What it selects is known when it closes.
                        return;
                    }
                    Shape::Outline { .. } => End { at, pixel: pixel_of(at.into()) },
                };
                let new = selects.encloses(to, size);
                sheets.painting.select(new);
            }
            Does::Fill(Fills { lines, from, points, steady, .. }) => {
                let (x, y) = lines.end(at, Some(*from)).at;
                // It follows the pointer a part of the way each time, as a stroke does.
                let goes = 1.0 - *steady;
                add(points, points.last().map_or((x, y), |last| (last[0] + (x - last[0]) * goes, last[1] + (y - last[1]) * goes)));
            }
            Does::Gradient(lays) => {
                let to = lines_to(&lays.lines, at, lays.from);
                if to != lays.to {
                    lays.to = to;
                }
            }
            _ => {}
        }
    }

    /// Draws what the pointer did with these tools in this frame.
    pub(crate) fn show_selecting(&mut self, canvas: Place) -> Result<(), &'static str> {
        let Some(drag) = self.drag.as_mut() else { return Ok(()) };
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return Ok(()) };
        match &mut drag.does {
            Does::Fill(Fills { points, how, known, .. }) => go_on(sheets, points, *how, std::mem::replace(known, points.len())),
            Does::Gradient(Lays { from, to, which, .. }) => {
                let (from, to, which) = (*from, *to, *which);
                if !sheets.painting.is_drawing() && from == to {
                    return Ok(());
                }
                let stops = self.stops(which);
                let (on, _) = self.fills_on(canvas)?;
                let Some(sheets) = self.canvases.get_mut(&canvas) else { return Ok(()) };
                if !sheets.painting.is_drawing() {
                    let inks = stops.iter().map(|stop| [stop.colour[0], stop.colour[1], stop.colour[2]]);
                    sheets.painting.begin_job(Job::new(on, "Gradient").with(inks))?;
                }
                let layers = sheets.painting.layers();
                let (space, whole) = (layers.space, Area::whole(layers.size()));
                let area = sheets.painting.selection().map_or(whole, |selection| selection.area().meet(&whole));
                let gradient = Gradient { shape: self.kit.picks.shape, stops, dots: self.kit.picks.dots, from, to };
                sheets.painting.draw_job(|pixels| {
                    if from != to {
                        gradient.lay(pixels, area, space);
                    }
                });
            }
            _ => {}
        }
        Ok(())
    }

    /// The colours of a gradient, begun with the first or the second button.
    fn stops(&self, which: usize) -> Vec<Stop> {
        let picks = &self.kit.picks;
        let [first, second] = [self.kit.colours[which], self.kit.colours[1 - which]];
        // What is see-through has the colour of the other end, or the gradient would be dirty between them.
        let clear = |other: Option<[u8; 3]>| {
            let [r, g, b] = other.unwrap_or_default();
            [r, g, b, 0]
        };
        let full = |colour: Option<[u8; 3]>, other| colour.map_or_else(|| clear(other), |[r, g, b]| [r, g, b, u8::MAX]);
        let (first, second) = (full(first, second), full(second, first));
        let faded = [first[0], first[1], first[2], 0];
        let ends = match picks.ends {
            Ends::Both => [first, second],
            Ends::ToClear => [first, faded],
            Ends::FromClear => [faded, first],
        };
        tidy(&picks.stops, ends)
    }

    /// The button went up after one of these tools.
    pub(crate) fn end_selecting(&mut self, canvas: Place, does: Does, pen: Option<(f32, f32)>, now: f64) {
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        let size = sheets.painting.layers().size();
        match does {
            Does::Select(selects) => {
                let new = match (&selects.what, pen) {
                    (Shape::Loop { points, .. }, _) => in_loop(points, size),
                    // It was let go beside the window: what shows stays.
                    (_, None) => sheets.painting.selection().cloned(),
                    (Shape::Box { lines, from, .. }, Some(at)) => selects.encloses(lines.end(at, Some(from.pixel)), size),
                    (Shape::Outline { .. }, Some(at)) => selects.encloses(End { at, pixel: pixel_of(at.into()) }, size),
                };
                let (join, name) = match selects.what {
                    Shape::Outline { .. } => (Join::Replace, "Move the selection"),
                    _ if new.is_none() && selects.join == Join::Replace => (Join::Replace, "Deselect"),
                    _ => (selects.join, "Select"),
                };
                sheets.painting.select(joined(selects.was.as_ref(), new, join));
                sheets.painting.end_select(name);
            }
            Does::Fill(Fills { points, .. }) => {
                if in_loop(&points, size).is_some() {
                    sheets.painting.lift(now)
                } else {
                    sheets.painting.cancel()
                }
            }
            Does::Gradient(lays) => {
                let inks = self.stops(lays.which);
                if let Some(sheets) = self.canvases.get_mut(&canvas).filter(|sheets| sheets.painting.is_drawing()) {
                    sheets.painting.lift(now);
                    if self.kit.picks.stops.len() < 2 {
                        inks.iter().filter(|stop| stop.colour[3] > 0).for_each(|stop| {
                            let [r, g, b, _] = stop.colour;
                            self.kit.painted_with([r, g, b]);
                        });
                    }
                }
            }
            _ => {}
        }
    }

    /// Fills the area of one colour at a place.
    fn fill_at(&mut self, canvas: Place, which: usize, at: Point) -> Result<(), &'static str> {
        let (on, _) = self.fills_on(canvas)?;
        let (ink, picks) = (self.kit.colours[which], self.kit.picks.clone());
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return Ok(()) };
        let at = pixel_of(at);
        let Some((picture, is_own)) = sheets.looked_at(picks.fill) else { return Ok(()) };
        let reach = picks.reach(true);
        let colour = ink.map_or([0; 4], |[r, g, b]| [r, g, b, u8::MAX]);
        // Nothing would change but the soft edge round it, a little more with each click.
        let is_done = is_own && picture.get(at) == colour && reach.tolerance == 0.0 && reach.gap == 0 && reach.grow == 0;
        let whole = Area::whole(sheets.painting.layers().size());
        if is_done || !whole.contains(at) {
            return Ok(());
        }
        let within = sheets.painting.selection().map_or(whole, |selection| selection.area().meet(&whole));
        let Some(region) = touching(&picture, at, reach, within) else { return Ok(()) };
        let paint = fill::Paint { colour: ink, space: sheets.painting.layers().space };
        let job = Job::new(on, "Fill").with(ink);
        sheets.painting.work(job, |pixels| fill::fill(pixels, &region, at, paint, is_own, within))?;
        ink.into_iter().for_each(|ink| self.kit.painted_with(ink));
        Ok(())
    }

    /// Selects what has the colour at a place: what touches it with the wand, and all of it with the other tool.
    fn pick_out(&mut self, canvas: Place, keys: Modifiers, at: Point) -> Result<(), &'static str> {
        let (picks, is_wand) = (self.kit.picks.clone(), self.kit.tool() == Tool::Wand);
        let sheets = self.canvases.get_mut(&canvas).ok_or(NO_LAYER)?;
        let (picture, _) = sheets.looked_at(if is_wand { picks.wand } else { picks.range }).ok_or(NO_LAYER)?;
        let (at, size) = (pixel_of(at), sheets.painting.layers().size());
        let reach = picks.reach(false);
        let region = if is_wand { touching(&picture, at, reach, Area::whole(size)) } else { alike(&picture, at, reach.tolerance) };
        let new = region.and_then(|region| region.selection(size));
        let all = joined(sheets.painting.selection(), new, join_of(picks.join, keys));
        sheets.painting.select(all);
        sheets.painting.end_select("Select");
        Ok(())
    }

    /// Closes the polygon that is clicked out: selects what is in it, or fills it.
    pub(crate) fn close_polygon(&mut self) -> Result<(), &'static str> {
        let Some(Polygon { canvas, points, join, fills, .. }) = self.polygon.take() else { return Ok(()) };
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return Ok(()) };
        let new = in_loop(&points, sheets.painting.layers().size());
        let Some(how) = fills else {
            sheets.painting.select(joined(sheets.painting.selection(), new, join));
            sheets.painting.end_select("Select");
            return Ok(());
        };
        if new.is_none() {
            return Ok(());
        }
        let (on, _) = self.fills_on(canvas)?;
        self.begin_fill(canvas, on, how)?;
        if let Some(sheets) = self.canvases.get_mut(&canvas) {
            go_on(sheets, &points, how, 0);
            sheets.painting.lift(self.ctx.input(|i| i.time));
        }
        Ok(())
    }

    /// The layers of a canvas as they show: with the polygon filled that is being clicked out. It is never in the layer itself, as
    /// anything can be done to that between two clicks.
    pub(crate) fn shown_layers(&mut self, canvas: Place) -> Option<&Layers> {
        let sheets = self.canvases.get(&canvas)?;
        let polygon = self.polygon.as_mut().filter(|polygon| polygon.canvas == canvas && polygon.points.len() > 2);
        let Some((polygon, how)) = polygon.and_then(|polygon| polygon.fills.map(|how| (polygon, how))) else {
            return Some(sheets.painting.layers());
        };
        let (version, on) = (sheets.painting.version(), sheets.on()?);
        let is_shown = polygon.shown.as_ref().is_some_and(|((v, of, points), _)| (*v, *of) == (version, on) && *points == polygon.points);
        if !is_shown {
            let mut layers = sheets.painting.layers().clone();
            let pixels = layers
                .get_mut(on.layer)
                .and_then(|layer| if on.mask { layer.mask.as_mut().map(|mask| &mut mask.pixels) } else { layer.paint() });
            if let Some(pixels) = pixels {
                let before = pixels.clone();
                looped(&polygon.points, how, sheets.painting.selection()).go_on(pixels, &before, 0);
            }
            polygon.shown = Some(((version, on, polygon.points.clone()), layers));
        }
        polygon.shown.as_ref().map(|(_, layers)| layers)
    }
}

/// Where an end is, in pixels.
fn lines_to(lines: &Lines, at: (f32, f32), from: [i32; 2]) -> [i32; 2] {
    lines.end(at, Some(from)).pixel
}

fn looped<'a>(points: &'a [Point], how: FillsHow, within: Option<&'a Selection>) -> Loop<'a> {
    let FillsHow { colour, smooth, lock_opacity } = how;
    Loop { points, smooth, colour, lock_opacity, within }
}

/// Fills the loop as far as it came. `known` points of it were filled before.
fn go_on(sheets: &mut Sheets, points: &[Point], how: FillsHow, known: usize) {
    let selection = sheets.painting.selection().cloned();
    sheets.painting.go_on(|pixels, before| looped(points, how, selection.as_ref()).go_on(pixels, before, known));
}
