//! What the tools do on a canvas: strokes, colours that are picked, and the brush that changes its size under the pointer.
use crate::actions::{ACTIONS, RESIZE};
use crate::aids::Lines;
use crate::drawing_rulers::{Aid, along};
use crate::filter_brush::FILTERS;
use crate::kit::Tool;
use crate::module::{Paint, Sheets};
use crate::moving::Moving;
use crate::place::Keys;
use crate::points::{Act, Point, Read};
use crate::scribbling::Draws;
use crate::selecting::{Carries, Fills, Lays, Selects};
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, Rect, Response, Ui, ViewportId, vec2};
use kiln_brushes::stroke::Paints;
use kiln_brushes::{Group, Pen, Setup, Source, Stroke};
use kiln_commands::hear;
use kiln_controls::keyboard;
use kiln_layers::rulers::Track;
use kiln_layers::{Area, Kind, Layers, Pixels};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_paint::{End, On};
use kiln_window::{Level, Request, Requests};
use kiln_work::Pointer;
use kiln_work::board::Sheet;
use kiln_work::canvas::View;

/// A drag that sizes the brush begins after so many points; until then it is a click.
const SLOP: f32 = 3.0;

/// What a button does as long as it is down.
pub(crate) struct Drag {
    pub canvas: Place,
    /// The window it is in: each hears its own pointer.
    pub window: ViewportId,
    button: PointerButton,
    pub does: Does,
}

pub(crate) enum Does {
    Stroke {
        /// Where it is drawn now.
        at: (f32, f32),
        /// The drawing ruler that it follows.
        track: Option<Track>,
    },
    /// A line or a shape. Its ends snap to these lines, and it began with this pixel.
    Shape {
        lines: Lines,
        from: [i32; 2],
    },
    /// Drags a guide, or a handle of a ruler or of the symmetry.
    Aid(Aid),
    /// Drags the box of a layer.
    Move(Moving),
    /// Drags the box that transforms what was lifted.
    Box,
    /// Drags the frame of the Crop tool.
    Frame,
    Select(Selects),
    Fill(Fills),
    Gradient(Lays),
    /// A rough stroke that becomes a flat colour.
    Scribble(Draws),
    /// Carries what is selected, a layer or several.
    Carry(Carries),
    /// Takes the colour under the pointer, as the first or the second.
    Pick(usize),
    /// Sizes the brush from where the drag began, and from the size and opacity that it had.
    Size {
        from: Pos2,
        was: (f32, Option<f32>),
        moved: bool,
    },
}

/// The key that sizes the brush is down: the ring stays, and its edge follows the pointer.
pub(crate) struct Hold {
    window: ViewportId,
    pub centre: Pos2,
    tool: Tool,
    /// The size of before, which Esc puts back.
    was: f32,
}

impl Sheets {
    /// The layer that is painted on: the one that was picked, or else the topmost that can be painted on.
    pub fn layer(&self) -> Option<Id> {
        let layers = self.painting.layers();
        let is_fine = |id: Id| layers.why_not(kiln_layers::Edit::Paint, id, false).is_none();
        let picked = self.layer.filter(|id| layers.get(*id).is_some());
        let all = || layers.list().iter().rev().map(|layer| layer.id);
        picked.or_else(|| all().find(|id| is_fine(*id))).or_else(|| all().next())
    }

    /// What is painted on: that layer, or its mask.
    pub fn on(&self) -> Option<On> {
        Some(On { layer: self.layer()?, mask: self.is_on_mask() })
    }

    /// Whether the mask of that layer is painted on.
    pub fn is_on_mask(&self) -> bool {
        self.on_mask && self.layer().and_then(|id| self.painting.layers().get(id)).is_some_and(|layer| layer.mask.is_some())
    }

    /// The picture as it shows.
    pub(crate) fn all(&mut self) -> Pixels {
        self.painting.layers().picture(&mut self.made, None)
    }

    /// The colour at a place, the mean of so many pixels across. None outside the canvas, and `Some(None)` where nothing is.
    pub fn colour_at(&mut self, at: (f32, f32), across: i32, all: bool) -> Option<Option<[u8; 3]>> {
        let layers: &Layers = self.painting.layers();
        let (x, y) = (at.0.floor() as i32, at.1.floor() as i32);
        if !Area::whole(layers.size()).contains([x, y]) {
            return None;
        }
        let reach = across / 2;
        let area = Area::new(x - reach, y - reach, across, across);
        let pixels = if all {
            layers.seen_in(&mut self.made, area)
        } else {
            self.on().and_then(|on| Some(self.painting.pixels_on(on)?.read(area))).unwrap_or_default()
        };
        Some(mean(&pixels))
    }
}

/// The mean of some pixels, each as much as it is there. None when nothing is.
fn mean(pixels: &[[u8; 4]]) -> Option<[u8; 3]> {
    let all: f32 = pixels.iter().map(|pixel| f32::from(pixel[3])).sum();
    let part = |n: usize| pixels.iter().map(|pixel| f32::from(pixel[n]) * f32::from(pixel[3])).sum::<f32>() / all;
    (all > 0.0).then(|| [0, 1, 2].map(|n| part(n).round() as u8))
}

impl Paint {
    /// Whether the pointer of this window works on this canvas now.
    pub(crate) fn has_hand_on(&self, canvas: Place, window: ViewportId) -> bool {
        self.drag.as_ref().is_some_and(|drag| drag.canvas == canvas && drag.window == window)
    }

    /// Lets the tool in use do what the pointer says in this frame.
    pub(crate) fn work(&mut self, ui: &mut Ui, canvas: Place, sheet: &Sheet, kiln: &mut Requests) {
        let ctx = &ui.ctx().clone();
        let window = ctx.viewport_id();
        if sheet.tool.is_none() && !self.has_hand_on(canvas, window) {
            return;
        }
        let outside = self.outside(ui, canvas, sheet);
        let over = sheet.tool.iter().chain(&outside).find(|tool| is_over(tool)).map(|tool| tool.interact_rect);
        let hand = self.points.entry(window).or_default();
        hand.curve = self.own.pen;
        let Read { points, still, is_up } = hand.read(ctx, &sheet.view);
        if over.is_some() {
            history_by_hand(ctx, kiln);
        }
        self.hold(ctx, over.is_some(), &sheet.view);
        let moved = points.iter().any(|point| point.act == Act::Move);
        for point in points {
            self.point(ctx, (canvas, sheet), over, &point, kiln);
        }
        if !self.has_hand_on(canvas, window) {
            return;
        }
        if let Err(why) = self.show_selecting(canvas) {
            self.drag = None;
            return kiln.say(Level::Info, why);
        }
        self.show_box(ctx, canvas);
        let now = ctx.input(|i| i.time);
        if is_up {
            // It was let go beside the window, or another window came in front.
            return self.let_go(canvas, None, now);
        }
        // Shift can be pressed while the pointer rests.
        let shift = ctx.input(|i| i.modifiers.shift);
        if let (Some(Does::Shape { lines, from }), Some(still), Some(sheets)) =
            (self.drag.as_ref().map(|drag| &drag.does), still.filter(|_| !moved), self.canvases.get_mut(&canvas))
        {
            sheets.painting.shape_to(lines.end(still.at, Some(*from)), still.pressure, shift);
        } else if let Some(sheets) = self.canvases.get_mut(&canvas) {
            if let Some(still) = still.filter(|_| !moved)
                && sheets.painting.rest(&still)
            {
                ctx.request_repaint();
            }
            sheets.painting.show();
        }
    }

    fn point(&mut self, ctx: &Context, (canvas, sheet): (Place, &Sheet), over: Option<Rect>, point: &Point, kiln: &mut Requests) {
        let window = ctx.viewport_id();
        match point.act {
            Act::Press(button, keys) => {
                // There is one pointer, so what another window or canvas still waits for never comes.
                if self.drag.as_ref().is_some_and(|drag| drag.window != window || drag.canvas != canvas) {
                    self.end_all(kiln);
                }
                // A ruler at the edge of the work area is not on the canvas.
                let is_in = over.is_some_and(|canvas| canvas.contains(point.at));
                let is_free = self.drag.is_none() && self.held(window).is_none() && is_in;
                if is_free && let Some(does) = self.press((canvas, sheet), (button, keys), point, kiln) {
                    self.drag = Some(Drag { canvas, window, button, does });
                }
            }
            Act::Move => self.moved((canvas, sheet), ctx, point, kiln),
            Act::Lift(button) => {
                if self.has_hand_on(canvas, window) && self.drag.as_ref().is_some_and(|drag| drag.button == button) {
                    self.let_go(canvas, Some(&point.pen), ctx.input(|i| i.time));
                }
            }
        }
    }

    /// A button goes down on the canvas. None when nothing goes on until it is let go.
    fn press(
        &mut self,
        (canvas, sheet): (Place, &Sheet),
        (button, keys): (PointerButton, Modifiers),
        point: &Point,
        kiln: &mut Requests,
    ) -> Option<Does> {
        let which = match button {
            PointerButton::Primary => 0,
            PointerButton::Secondary => 1,
            _ => return None,
        };
        if self.boxed_on(canvas) {
            return (which == 0 && self.press_box(canvas, sheet, point.pen.at.into(), keys, kiln)).then_some(Does::Box);
        }
        if which == 1
            && keys.alt
            && let Some(was) = self.kit.size()
        {
            return Some(Does::Size { from: point.at, was, moved: false });
        }
        // What lies over the picture is in front of the tools.
        // With these tools Alt takes away from what is selected.
        let tool = self.kit.tool();
        let selects = self.takes_away();
        let grabs = which == 0 && (!keys.alt || selects);
        // An open filter holds the layer. The picker takes the colours that it shows.
        if grabs && tool != Tool::Picker {
            let _ = self.yield_filter(canvas, true);
        }
        if grabs
            && !self.canvases.get(&canvas)?.painting.is_drawing()
            && let Some(aid) = self.press_aid(canvas, sheet, point.at)
        {
            return Some(aid);
        }
        if (keys.alt && !selects) || self.kit.tool() == Tool::Picker {
            self.kit.used();
            self.pick(canvas, which, &point.pen);
            return Some(Does::Pick(which));
        }
        if keys.command && self.kit.copies() {
            let sheets = self.canvases.get_mut(&canvas)?;
            let [x, y] = pixel_of(point.pen.at);
            (sheets.source, sheets.far) = (Some([x, y]), None);
            kiln.say(Level::Info, format!("Copying from {x}, {y}"));
            return None;
        }
        if (tool == Tool::Move || tool == Tool::Crop || selects)
            && let Err(why) = self.yield_filter(canvas, false)
        {
            kiln.say(Level::Info, why);
            return None;
        }
        if tool == Tool::Move || tool == Tool::Crop {
            let does = match tool {
                _ if which != 0 => Ok(None),
                Tool::Crop => Ok(self.press_frame(canvas, sheet, point).then_some(Does::Frame)),
                _ => self.press_move(canvas, sheet.view.zoom, point.pen.at.into(), keys),
            };
            return told(does, kiln);
        }
        if selects {
            return told(self.press_selecting((canvas, sheet.view.zoom), which, keys, point.pen.at), kiln);
        }
        if let Err(why) = self.yield_filter(canvas, tool.draws() || matches!(tool, Tool::Fill | Tool::Gradient)) {
            kiln.say(Level::Info, why);
            return None;
        }
        // It goes to a layer of its own, whatever the current one is.
        if tool == Tool::Flats {
            return told(self.press_scribble(canvas, which, point.pen.at.into()), kiln);
        }
        // What comes by a wire is changed where it comes from, and a click leads there.
        let current = self.canvases.get(&canvas).filter(|sheets| !sheets.is_on_mask());
        let current = current.and_then(|sheets| sheets.painting.layers().get(sheets.layer()?));
        if let Some(from) = current.filter(|layer| matches!(layer.kind, Kind::Received(_))).and_then(|layer| layer.from.as_ref()) {
            kiln.ask(Request::EditedOn(from.place));
            return None;
        }
        let place = (canvas, sheet.view.zoom);
        told(
            if tool.draws() {
                self.stroke(place, which, keys.shift, &point.pen)
            } else {
                self.press_selecting(place, which, keys, point.pen.at)
            },
            kiln,
        )
    }

    /// Takes hold of what the Move tool moves: the box of a layer that came by a wire, or else the pixels themselves.
    fn press_move(&mut self, canvas: Place, zoom: f32, at: [f32; 2], keys: Modifiers) -> Result<Option<Does>, &'static str> {
        let goes_round = self.aids.goes_round;
        let takes = self.kit.picks.takes_layer;
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return Ok(None) };
        if takes && sheets.painting.selection().is_none() {
            let is_held = sheets.hold(at, zoom).is_ok_and(|moving| moving.is_some());
            if let Some(layer) = sheets.painting.layers().painted_at(pixel_of(at.into())).filter(|_| !is_held) {
                sheets.take_layer(layer);
            }
        }
        let is_received = |id| sheets.painting.layers().get(id).is_some_and(|layer| matches!(layer.kind, Kind::Received(_)));
        if sheets.targets().len() == 1
            && !sheets.is_on_mask()
            && sheets.painting.selection().is_none()
            && sheets.layer().is_some_and(is_received)
        {
            return sheets.hold(at, zoom).map(|moving| moving.map(Does::Move));
        }
        sheets.carry(at, keys.command, goes_round).map(|carries| Some(Does::Carry(carries)))
    }

    /// Begins a stroke or a shape with the first or the second colour. With `goes_on` a stroke is a straight line from the end of
    /// the last one.
    fn stroke(&mut self, (canvas, zoom): (Place, f32), which: usize, goes_on: bool, pen: &Pen) -> Result<Option<Does>, &'static str> {
        let (goes_round, follows, lines) = (self.aids.goes_round, self.aids.follows, self.lines(canvas, zoom));
        let (kit, Some(sheets)) = (&self.kit, self.canvases.get_mut(&canvas)) else { return Ok(None) };
        let on = sheets.on().ok_or("This canvas has no layer to paint on")?;
        let layer = sheets.painting.layers().get(on.layer).ok_or("This canvas has no layer to paint on")?;
        if !layer.shown {
            return Err("This layer is hidden: show it to paint on it");
        }
        let keeps_opacity = layer.keep_alpha && !on.mask;
        sheets.painting.goes_round = goes_round;
        if let Some(shape) = kit.shape_to_draw() {
            let from = lines.end(pen.at, None);
            sheets.painting.press_shape(shape, kit.plain.smooth, kit.colours[which], on, (from, pen))?;
            kit.colours[which].into_iter().for_each(|colour| self.kit.painted_with(colour));
            return Ok(Some(Does::Shape { lines, from: from.pixel }));
        }
        let (mut track, mut pen) = (None, *pen);
        if let Some((found, at)) = sheets.track(pen.at, zoom).filter(|_| follows) {
            (track, pen.at) = (Some(found), at);
        }
        let start = Pen { at: sheets.last.filter(|_| goes_on).unwrap_or(pen.at), ..pen };
        let does = Does::Stroke { at: pen.at, track };
        if let Some(tip) = kit.tip() {
            let is_eraser = kit.tool() == Tool::Eraser;
            sheets.painting.press_hard(tip, kit.colours[which], is_eraser, on, &start)?;
            if start.at != pen.at {
                sheets.painting.line_to(&pen);
            }
            kit.colours[which].into_iter().filter(|_| !is_eraser).for_each(|colour| self.kit.painted_with(colour));
            return Ok(Some(does));
        }
        let (Some(brush), Some(paints)) = (kit.brush(), kit.paints()) else { return Ok(None) };
        let mut source = None;
        if kit.copies() {
            let from = sheets.source.ok_or("Hold Ctrl and click where this brush copies from first")?;
            if !kit.copies_along || sheets.far.is_none() {
                let [x, y] = pixel_of(pen.at);
                sheets.far = Some((from[0] - x, from[1] - y));
            }
            let all = kit.copies_all.then(|| sheets.all());
            source = sheets.far.map(|off| Source { off, all });
        }
        let inks = [kit.colours[which], kit.colours[1 - which]];
        // What copies, or paints in a pattern of both colours, has no single colour that could be see-through.
        let is_clear = inks[0].is_none() && paints == Paints::Colour;
        let is_eraser = kit.tool() == Tool::Eraser;
        let setup = Setup {
            colour: inks[0].unwrap_or_default(),
            second: inks[1].unwrap_or_default(),
            clear: inks.map(|ink| ink.is_none()),
            erase: is_eraser || is_clear,
            // Only the eraser takes paint from a layer that keeps its opacity.
            lock_opacity: keeps_opacity && !is_eraser,
            source,
            all: Stroke::looks_at_all(brush).then(|| sheets.all()),
            filters: Some(&FILTERS),
            ..Setup::default()
        };
        sheets.painting.press(brush, setup, on, &start, &Group::new())?;
        if start.at != pen.at {
            sheets.painting.line_to(&pen);
        }
        if let Some(colour) = inks[0].filter(|_| !is_eraser && paints == Paints::Colour && !kiln_brushes::carries_no_paint(brush)) {
            self.kit.painted_with(colour);
        }
        Ok(Some(does))
    }

    fn moved(&mut self, (canvas, sheet): (Place, &Sheet), ctx: &Context, point: &Point, kiln: &mut Requests) {
        let window = ctx.viewport_id();
        let Some(drag) = self.drag.as_mut().filter(|drag| drag.canvas == canvas && drag.window == window) else { return };
        match &mut drag.does {
            Does::Stroke { at, track } => {
                *at = along(track, point.pen.at, sheet.view.zoom);
                if let Some(sheets) = self.canvases.get_mut(&canvas) {
                    sheets.painting.follow(&Pen { at: *at, ..point.pen });
                }
            }
            Does::Shape { lines, from } => {
                if let Some(sheets) = self.canvases.get_mut(&canvas) {
                    let to: End = lines.end(point.pen.at, Some(*from));
                    sheets.painting.shape_to(to, point.pen.pressure, ctx.input(|i| i.modifiers.shift));
                }
            }
            Does::Aid(_) => self.drag_aid(canvas, sheet, point.at),
            Does::Move(moving) => {
                let keys = ctx.input(|i| Keys { alt: i.modifiers.alt, shift: i.modifiers.shift });
                if let Some(sheets) = self.canvases.get_mut(&canvas) {
                    sheets.drag_to(moving, point.pen.at.into(), keys);
                }
            }
            Does::Carry(carries) => {
                let shift = ctx.input(|i| i.modifiers.shift);
                let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
                if let Err(why) = sheets.carry_to(carries, point.pen.at.into(), shift) {
                    self.drag = None;
                    kiln.say(Level::Info, why);
                }
            }
            Does::Scribble(draws) => draws.goes_to(point.pen.at.into()),
            Does::Select(_) | Does::Fill(_) | Does::Gradient(_) => self.drag_selecting(canvas, point.pen.at),
            Does::Box => self.drag_box(canvas, point.pen.at.into(), ctx),
            Does::Frame => self.drag_frame(canvas, sheet, point, ctx.input(|i| i.modifiers.shift)),
            Does::Pick(which) => {
                let which = *which;
                self.pick(canvas, which, &point.pen);
            }
            Does::Size { from, was, moved } => {
                *moved |= from.distance(point.at) > SLOP;
                if *moved {
                    self.kit.drag_size(*was, point.at - *from);
                }
            }
        }
    }

    /// What was going on is over. `pen` is where, when that is known.
    fn let_go(&mut self, canvas: Place, pen: Option<&Pen>, now: f64) {
        // What the pointer did in this same frame was not drawn yet.
        if self.show_selecting(canvas).is_err() {
            self.drag = None;
        }
        self.show_new_box();
        match self.drag.take().map(|drag| drag.does) {
            Some(Does::Stroke { at, .. }) => {
                if let Some(sheets) = self.canvases.get_mut(&canvas).filter(|sheets| sheets.painting.is_drawing()) {
                    sheets.last = Some(at);
                    sheets.painting.lift(now);
                }
            }
            Some(Does::Shape { .. }) => {
                if let Some(sheets) = self.canvases.get_mut(&canvas).filter(|sheets| sheets.painting.is_drawing()) {
                    sheets.painting.lift(now);
                }
            }
            Some(Does::Aid(aid)) => self.drop_aid(canvas, &aid),
            Some(Does::Move(_)) => {
                if let Some(sheets) = self.canvases.get_mut(&canvas) {
                    sheets.painting.change(true, |_| ());
                }
            }
            Some(Does::Carry(carries)) => {
                if let Some(sheets) = self.canvases.get_mut(&canvas) {
                    sheets.lay_down(carries, now);
                }
            }
            Some(does @ (Does::Select(_) | Does::Fill(_) | Does::Gradient(_))) => {
                self.end_selecting(canvas, does, pen.map(|pen| pen.at), now);
            }
            Some(Does::Scribble(draws)) => self.end_scribble(canvas, draws),
            Some(Does::Box) => self.let_go_of_box(),
            Some(Does::Frame) => self.let_go_of_frame(),
            // A click: it takes the second colour.
            Some(Does::Size { moved: false, .. }) => {
                if let Some(pen) = pen {
                    self.pick(canvas, 1, pen);
                }
            }
            _ => {}
        }
    }

    /// Ends what is going on in any window, which may not draw another frame, and gives Kiln the step.
    pub(crate) fn end_all(&mut self, kiln: &mut Requests) {
        self.hold = None;
        self.key_down = None;
        self.write_own(kiln);
        self.end_layout(kiln);
        let slides: Vec<Place> = self.canvases.iter().filter(|(_, sheets)| sheets.slides.is_some()).map(|(canvas, _)| *canvas).collect();
        for canvas in slides {
            self.canvases.get_mut(&canvas).into_iter().for_each(Sheets::settle);
            self.give_steps(canvas, kiln);
        }
        if let Some(canvas) = self.drag.as_ref().map(|drag| drag.canvas) {
            self.let_go(canvas, None, self.ctx.input(|i| i.time));
            self.give_steps(canvas, kiln);
        }
        self.polygon = None;
        self.drop_filter(kiln);
        self.apply_box(kiln);
    }

    /// Takes back the stroke that is being drawn on a canvas, or where a layer is dragged. False when neither is.
    pub(crate) fn drop_stroke(&mut self, canvas: Place) -> bool {
        let is_work =
            |drag: &mut Drag| drag.canvas == canvas && !matches!(drag.does, Does::Pick(_) | Does::Size { .. } | Does::Box | Does::Frame);
        let Some(drag) = self.drag.take_if(is_work) else { return false };
        if let Some(sheets) = self.canvases.get_mut(&canvas) {
            match drag.does {
                Does::Move(moving) => sheets.put_back(&moving),
                Does::Aid(aid) => Self::put_aid_back(sheets, aid),
                Does::Carry(carries) => sheets.carry_back(&carries),
                Does::Select(selects) => sheets.painting.select(selects.was),
                _ => sheets.painting.cancel(),
            }
        }
        true
    }

    fn pick(&mut self, canvas: Place, which: usize, pen: &Pen) {
        let (across, all) = (self.kit.pick_size, self.kit.picks_all);
        if let Some(colour) = self.canvases.get_mut(&canvas).and_then(|sheets| sheets.colour_at(pen.at, across, all)) {
            self.kit.colours[which] = colour;
        }
    }

    /// The key that sizes the brush: begins, follows and ends it.
    fn hold(&mut self, ctx: &Context, over: bool, view: &View) {
        let window = ctx.viewport_id();
        let is_down = hear::is_held(ctx, &ACTIONS, RESIZE);
        let was_down = self.key_down == Some(window);
        if is_down != was_down {
            self.key_down = is_down.then_some(window);
        }
        let at = Pointer::of(ctx).pos;
        if let Some(hold) = self.hold.take_if(|hold| hold.window == window) {
            if !is_down || hold.tool != self.kit.tool() {
                return;
            }
            if keyboard::pressed(ctx, Key::Escape) {
                return self.kit.set_size(hold.was);
            }
            if let Some(at) = at {
                self.kit.set_size(2.0 * at.distance(hold.centre) / view.zoom);
            }
            self.hold = Some(hold);
        } else if is_down
            && !was_down
            && over
            && self.drag.is_none()
            && ctx.input(|i| i.modifiers.is_none())
            && let (Some(at), Some((was, _))) = (at, self.kit.size())
        {
            // The pointer begins on the ring, so the size does not jump.
            let centre = at - vec2(was / 2.0 * view.zoom, 0.0);
            self.hold = Some(Hold { window, centre, tool: self.kit.tool(), was });
        }
    }

    /// Whether the key that sizes the brush is down in this window.
    pub(crate) fn held(&self, window: ViewportId) -> Option<&Hold> {
        self.hold.as_ref().filter(|hold| hold.window == window)
    }
}

/// Says why something could not be done.
fn told(does: Result<Option<Does>, &'static str>, kiln: &mut Requests) -> Option<Does> {
    does.unwrap_or_else(|why| {
        kiln.say(Level::Info, why);
        None
    })
}

/// Whether the pointer is on the canvas, and on nothing above it. A quick click is over before its first frame.
fn is_over(tool: &Response) -> bool {
    tool.contains_pointer() || tool.is_pointer_button_down_on() || tool.clicked() || tool.secondary_clicked()
}

fn pixel_of(at: (f32, f32)) -> [i32; 2] {
    [at.0.floor() as i32, at.1.floor() as i32]
}

/// The back button of a mouse undoes, and the forward button does it again. That of a pen comes as a key, which one depends on
/// the tablet.
fn history_by_hand(ctx: &Context, kiln: &mut Requests) {
    ctx.input(|i| {
        for event in &i.events {
            match event {
                Event::PointerButton { button: PointerButton::Extra1, pressed: true, .. }
                | Event::Key { key: Key::BrowserBack, pressed: true, .. } => kiln.ask(Request::Undo),
                Event::PointerButton { button: PointerButton::Extra2, pressed: true, .. }
                | Event::Key { key: Key::BrowserForward, pressed: true, .. } => kiln.ask(Request::Redo),
                Event::Key { key: Key::ArrowLeft, pressed: true, repeat: false, modifiers, .. }
                    if modifiers.matches_exact(Modifiers::ALT) =>
                {
                    kiln.ask(Request::Undo);
                }
                _ => {}
            }
        }
    });
}
