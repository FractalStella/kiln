//! What the tools do on a canvas: strokes, colours that are picked, and the brush that changes its size under the pointer.
use crate::actions::{ACTIONS, RESIZE};
use crate::kit::Tool;
use crate::module::{Paint, Sheets};
use crate::moving::Moving;
use crate::place::Keys;
use crate::points::{Act, Point, Read};
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, Rect, Response, Ui, ViewportId, vec2};
use kiln_brushes::stroke::Paints;
use kiln_brushes::{Group, Pen, Setup, Source, Stroke};
use kiln_commands::hear;
use kiln_controls::keyboard;
use kiln_layers::{Area, Kind, Layers, Pixels};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_paint::On;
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
        /// Where the hand is.
        at: (f32, f32),
    },
    /// Drags the box of a layer.
    Move(Moving),
    /// Takes the colour under the pointer, as the first or the second.
    Pick(usize),
    /// Sizes the brush from where the drag began, and from the size and opacity that it had.
    Size { from: Pos2, was: (f32, f32), moved: bool },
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

    /// The picture as it shows.
    fn all(&mut self) -> Pixels {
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
            self.layer().and_then(|id| self.painting.layers().get(id)?.pixels().map(|pixels| pixels.read(area))).unwrap_or_default()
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
        let Read { points, still, is_up } = self.points.entry(window).or_default().read(ctx, &sheet.view);
        if over.is_some() {
            history_by_hand(ctx, kiln);
        }
        self.hold(ctx, over.is_some(), &sheet.view);
        let moved = points.iter().any(|point| point.act == Act::Move);
        for point in points {
            self.point(ctx, (canvas, sheet.view.zoom), over, &point, kiln);
        }
        if !self.has_hand_on(canvas, window) {
            return;
        }
        let now = ctx.input(|i| i.time);
        if is_up {
            // It was let go beside the window, or another window came in front.
            return self.let_go(canvas, None, now);
        }
        if let Some(sheets) = self.canvases.get_mut(&canvas) {
            if let Some(still) = still.filter(|_| !moved)
                && sheets.painting.rest(&still)
            {
                ctx.request_repaint();
            }
            sheets.painting.show();
        }
    }

    fn point(&mut self, ctx: &Context, (canvas, zoom): (Place, f32), over: Option<Rect>, point: &Point, kiln: &mut Requests) {
        let window = ctx.viewport_id();
        match point.act {
            Act::Press(button, keys) => {
                // There is one pointer, so what another window or canvas still waits for never comes.
                if self.drag.as_ref().is_some_and(|drag| drag.window != window || drag.canvas != canvas) {
                    self.end_all(kiln);
                }
                let is_free = self.drag.is_none() && self.held(window).is_none() && over.is_some_and(|canvas| canvas.contains(point.at));
                if is_free && let Some(does) = self.press((canvas, zoom), (button, keys), point, kiln) {
                    self.drag = Some(Drag { canvas, window, button, does });
                }
            }
            Act::Move => self.moved(canvas, ctx, point),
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
        (canvas, zoom): (Place, f32),
        (button, keys): (PointerButton, Modifiers),
        point: &Point,
        kiln: &mut Requests,
    ) -> Option<Does> {
        let which = match button {
            PointerButton::Primary => 0,
            PointerButton::Secondary => 1,
            _ => return None,
        };
        if which == 1
            && keys.alt
            && let Some(was) = self.kit.size()
        {
            return Some(Does::Size { from: point.at, was, moved: false });
        }
        if keys.alt || self.kit.tool() == Tool::Picker {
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
        if self.kit.tool() == Tool::Move {
            let held = self.canvases.get(&canvas).filter(|_| which == 0)?.hold(point.pen.at.into(), zoom);
            return held
                .unwrap_or_else(|why| {
                    kiln.say(Level::Info, why);
                    None
                })
                .map(Does::Move);
        }
        // What comes by a wire is changed where it comes from, and a click leads there.
        let current = self.canvases.get(&canvas).and_then(|sheets| sheets.painting.layers().get(sheets.layer()?));
        if let Some(from) = current.filter(|layer| matches!(layer.kind, Kind::Received(_))).and_then(|layer| layer.from.as_ref()) {
            kiln.ask(Request::EditedOn(from.place));
            return None;
        }
        match self.stroke(canvas, which, keys.shift, &point.pen) {
            Ok(()) => Some(Does::Stroke { at: point.pen.at }),
            Err(why) => {
                kiln.say(Level::Info, why);
                None
            }
        }
    }

    /// Begins a stroke with the first or the second colour. With `goes_on` it is a straight line from the end of the last one.
    fn stroke(&mut self, canvas: Place, which: usize, goes_on: bool, pen: &Pen) -> Result<(), &'static str> {
        let kit = &self.kit;
        let (Some(brush), Some(paints), Some(sheets)) = (kit.brush(), kit.paints(), self.canvases.get_mut(&canvas)) else { return Ok(()) };
        if paints == Paints::Filter {
            return Err("This brush needs the filters, which are not in this Kiln yet: pick another one");
        }
        let id = sheets.layer().ok_or("This canvas has no layer to paint on")?;
        let layer = sheets.painting.layers().get(id).ok_or("This canvas has no layer to paint on")?;
        if !layer.shown {
            return Err("This layer is hidden: show it to paint on it");
        }
        let keeps_opacity = layer.keep_alpha;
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
            ..Setup::default()
        };
        let start = sheets.last.filter(|_| goes_on).unwrap_or(pen.at);
        sheets.painting.press(brush, setup, On { layer: id, mask: false }, &Pen { at: start, ..*pen }, &Group::new())?;
        if start != pen.at {
            sheets.painting.line_to(pen);
        }
        if let Some(colour) = inks[0].filter(|_| !is_eraser && paints == Paints::Colour && !kiln_brushes::carries_no_paint(brush)) {
            self.kit.painted_with(colour);
        }
        Ok(())
    }

    fn moved(&mut self, canvas: Place, ctx: &Context, point: &Point) {
        let window = ctx.viewport_id();
        let Some(drag) = self.drag.as_mut().filter(|drag| drag.canvas == canvas && drag.window == window) else { return };
        match &mut drag.does {
            Does::Stroke { at } => {
                *at = point.pen.at;
                if let Some(sheets) = self.canvases.get_mut(&canvas) {
                    sheets.painting.follow(&point.pen);
                }
            }
            Does::Move(moving) => {
                let keys = ctx.input(|i| Keys { alt: i.modifiers.alt, shift: i.modifiers.shift });
                if let Some(sheets) = self.canvases.get_mut(&canvas) {
                    sheets.drag_to(moving, point.pen.at.into(), keys);
                }
            }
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
        match self.drag.take().map(|drag| drag.does) {
            Some(Does::Stroke { at }) => {
                if let Some(sheets) = self.canvases.get_mut(&canvas).filter(|sheets| sheets.painting.is_drawing()) {
                    sheets.last = Some(at);
                    sheets.painting.lift(now);
                }
            }
            Some(Does::Move(_)) => {
                if let Some(sheets) = self.canvases.get_mut(&canvas) {
                    sheets.painting.change(true, |_| ());
                }
            }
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
        let slides: Vec<Place> = self.canvases.iter().filter(|(_, sheets)| sheets.slides.is_some()).map(|(canvas, _)| *canvas).collect();
        for canvas in slides {
            self.canvases.get_mut(&canvas).into_iter().for_each(Sheets::settle);
            self.give_steps(canvas, kiln);
        }
        if let Some(canvas) = self.drag.as_ref().map(|drag| drag.canvas) {
            self.let_go(canvas, None, self.ctx.input(|i| i.time));
            self.give_steps(canvas, kiln);
        }
    }

    /// Takes back the stroke that is being drawn on a canvas, or where a layer is dragged. False when neither is.
    pub(crate) fn drop_stroke(&mut self, canvas: Place) -> bool {
        let is_work = |drag: &mut Drag| drag.canvas == canvas && matches!(drag.does, Does::Stroke { .. } | Does::Move(_));
        let Some(drag) = self.drag.take_if(is_work) else { return false };
        if let Some(sheets) = self.canvases.get_mut(&canvas) {
            match drag.does {
                Does::Move(moving) => sheets.put_back(&moving),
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
