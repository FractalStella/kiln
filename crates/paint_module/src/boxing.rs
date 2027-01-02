//! The box that transforms what is selected, a whole layer or a pasted picture: with the pointer, in numbers, and what bends it.
//! It is up until it is applied or cancelled; anything else the user does applies it first.
use crate::cursor::Mark;
use crate::hand::Does;
use crate::layer_acts::NO_PICTURE;
use crate::module::{Paint, Sheets};
use crate::moving::{draw_handles, tidy};
use crate::picks::{GRIDS, LIQUIFY, MODES, Picks};
use crate::selecting::NO_LAYER;
use egui::{Context, Modifiers, Pos2, Shape, Stroke, Ui, ViewportId, pos2};
use kiln_controls::choice::{self, Choice};
use kiln_controls::tip::group_on_if;
use kiln_controls::{Button, Number};
use kiln_layers::received::Lies;
use kiln_layers::{Edit, Kind, Layer, Layers, Pixels, Place as LayerPlace};
use kiln_look::Icon;
use kiln_look::colours::{ACCENT, BACKGROUND, TEXT_MUTED};
use kiln_look::sizes::BORDER;
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_paint::{Job, On};
use kiln_panels::bar::Pending;
use kiln_selections::Selection;
use kiln_selections::liquify::Does as Liquify;
use kiln_selections::transform::{CORNERS, Drag, FINE, Grab, Mode, TURN_OUT, Transform};
use kiln_window::{Level, Requests};
use kiln_work::board::Sheet;
use kiln_work::canvas::View;

/// After a slow frame Liquify does not catch up with all of it.
const MOST_SECONDS: f32 = 0.1;

/// See the top of the file.
pub(crate) struct Boxed {
    pub canvas: Place,
    pub window: ViewportId,
    transform: Transform,
    on: Target,
    /// The pointer moved it in this frame.
    is_new: bool,
}

/// What lies in the box.
enum Target {
    /// Pixels of a layer, while a job is open on it. What was selected is selected again when it is applied.
    Pixels { selects: bool },
    /// A picture on a new layer. A cancel takes that away, and goes back to the layer that was current.
    Pasted { new: Id, layer: Option<Id> },
    /// A layer that came by a wire: it goes with the box, and keeps its pixels.
    Received { layer: Id, was: Lies },
}

impl Target {
    fn is_received(&self) -> bool {
        matches!(self, Target::Received { .. })
    }
}

impl Boxed {
    /// Shows the layer as the box has it now.
    fn show(&mut self, sheets: &mut Sheets) {
        match &self.on {
            Target::Pixels { .. } | Target::Pasted { .. } => {
                let drawn = self.transform.draw();
                sheets.painting.draw_job(|pixels| *pixels = drawn);
            }
            Target::Received { layer, was } => {
                let lies = Lies { smooth: self.transform.pose().smooth, ..was.moved(|corner| self.transform.carried(corner)) };
                let layer = *layer;
                sheets.painting.change(false, |layers| layers.place_received(layer, lies));
            }
        }
    }

    /// What a press here would take hold of.
    pub fn grab(&self, view: &View, at: Pos2) -> Option<Grab> {
        let to = view.to_picture(at);
        self.transform.grab([to.x, to.y], view.zoom)
    }

    /// Whether the pointer takes hold of it beside the canvas: not all the way round it, as a click there applies it.
    pub fn takes(&self, view: &View, at: Pos2) -> bool {
        match self.grab(view, at) {
            None | Some(Grab::Liquify) => false,
            Some(Grab::Turn) => CORNERS.into_iter().any(|corner| {
                let [x, y] = self.transform.turn_handle(corner, TURN_OUT / view.zoom);
                view.to_screen(pos2(x, y)).distance(at) <= crate::place::GRAB
            }),
            Some(_) => true,
        }
    }

    /// What the pointer looks like here, and for an arrow which way it goes on screen.
    pub fn mark(&self, view: &View, at: Pos2) -> Mark {
        let transform = &self.transform;
        let middle = transform.pose().middle;
        let away = |[x, y]: [f32; 2]| Mark::Pull(view.way_to_screen(pos2(x, y) - pos2(middle[0], middle[1])).normalized());
        let handle = |grab: Grab| transform.handles().into_iter().find(|(own, _)| *own == grab).map(|(_, at)| at);
        match self.grab(view, at) {
            Some(Grab::Move | Grab::Point(_)) => Mark::Move,
            Some(Grab::Turn) => Mark::Turn,
            Some(Grab::Liquify) => Mark::Ring,
            Some(grab) => handle(grab).map_or(Mark::Move, away),
            None => Mark::Nothing,
        }
    }
}

impl Sheets {
    /// Why the box cannot be opened on the current layer.
    pub fn no_box(&self) -> Option<&'static str> {
        let (layers, Some(on)) = (self.painting.layers(), self.on()) else { return Some(NO_LAYER) };
        let is_hidden = layers.get(on.layer).is_some_and(|layer| !layer.shown);
        layers.why_not(Edit::Transform, on.layer, on.mask).or(is_hidden.then_some("This layer is hidden: show it to transform it"))
    }

    /// Opens the box on what is selected, or on all of the current layer.
    fn lift_to_box(&mut self, grid: usize) -> Result<(Transform, Target), &'static str> {
        let (on, selection) = (self.on().ok_or(NO_LAYER)?, self.painting.selection().cloned());
        if let Some(why) = self.no_box() {
            return Err(why);
        }
        let layers = self.painting.layers();
        let layer = layers.get(on.layer).ok_or(NO_LAYER)?;
        let own = Target::Pixels { selects: selection.is_some() };
        let (pixels, target) = match (&layer.kind, &layer.mask) {
            (_, Some(mask)) if on.mask => (&mask.pixels, own),
            (Kind::Paint(pixels), _) => (pixels, own),
            (Kind::Received(_), _) if selection.is_some() => return Err("This layer moves as a whole: deselect first"),
            (Kind::Received(received), _) if received.lies().is_waiting() => return Err(NO_PICTURE),
            (Kind::Received(received), _) => (received.pixels(), Target::Received { layer: on.layer, was: received.lies() }),
            _ => return Err("This layer has no pixels to transform"),
        };
        let lifted = match selection {
            Some(selection) => selection.on(layers.size()).ok_or("Nothing to transform: the selection is outside the canvas")?,
            None => Selection::rectangle(pixels.drawn()).ok_or("Nothing to transform: draw on this layer or select something first")?,
        };
        let smooth = if let Target::Received { was, .. } = &target { was.smooth } else { true };
        let transform = Transform::of_selection(pixels, &lifted, grid, smooth).ok_or("Nothing to transform")?;
        if !target.is_received() {
            self.painting.begin_job(Job::moves(on, "Transform"))?;
        }
        Ok((transform, target))
    }

    /// Puts a picture on a new layer above the current one, and opens the box on it.
    fn paste_to_box(&mut self, picture: Pixels, grid: usize) -> Result<(Transform, Target), &'static str> {
        if self.painting.is_drawing() {
            return Err("Finish the stroke first");
        }
        let (size, layer) = (self.painting.layers().size(), self.layer);
        let current = self.layer().ok_or(NO_LAYER)?;
        let add = |layers: &mut Layers| {
            let new = Layer::new(layers.free_name("Pasted"), Kind::Paint(Pixels::new(layers.size())));
            layers.add(new, LayerPlace::Above, current)
        };
        let id = self.painting.change(false, add).flatten().ok_or("No layer can be added here")?;
        let empty = Pixels::new(size);
        let job = Job::moves(On { layer: id, mask: false }, "Paste");
        if let Err(why) = self.painting.begin_job(job) {
            self.painting.change(false, |layers| layers.remove(&[id]));
            return Err(why);
        }
        self.take_layer(id);
        Ok((Transform::of_picture(&empty, picture, grid), Target::Pasted { new: id, layer }))
    }
}

impl Paint {
    /// Whether the box is up on this canvas.
    pub(crate) fn boxed_on(&self, canvas: Place) -> bool {
        self.boxed.as_ref().is_some_and(|boxed| boxed.canvas == canvas)
    }

    /// Opens it.
    pub(crate) fn open_box(&mut self, canvas: Place, kiln: &mut Requests) {
        self.end_all(kiln);
        let grid = self.kit.picks.grid;
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        let opened = sheets.lift_to_box(grid);
        self.put_up(canvas, opened, kiln);
    }

    /// Lays a picture in a box on a new layer.
    pub(crate) fn paste_picture(&mut self, canvas: Place, picture: Pixels, kiln: &mut Requests) {
        self.end_all(kiln);
        let grid = self.kit.picks.grid;
        let Some(sheets) = self.canvases.get_mut(&canvas) else { return };
        let opened = sheets.paste_to_box(picture, grid);
        self.put_up(canvas, opened, kiln);
    }

    fn put_up(&mut self, canvas: Place, opened: Result<(Transform, Target), &'static str>, kiln: &mut Requests) {
        match opened {
            Ok((transform, on)) => {
                let window = self.ctx.viewport_id();
                let mut boxed = Boxed { canvas, window, transform, on, is_new: false };
                // A picture was on no layer yet.
                if let Some(sheets) = self.canvases.get_mut(&canvas).filter(|_| matches!(boxed.on, Target::Pasted { .. })) {
                    boxed.show(sheets);
                }
                self.boxed = Some(boxed);
            }
            Err(why) => kiln.say(Level::Info, why),
        }
    }

    /// Ends it: what it did stays, as one step.
    pub(crate) fn apply_box(&mut self, kiln: &mut Requests) {
        let Some(mut boxed) = self.boxed.take() else { return };
        self.drag.take_if(|drag| matches!(drag.does, Does::Box));
        let Some(sheets) = self.canvases.get_mut(&boxed.canvas) else { return };
        boxed.transform.let_go();
        if boxed.transform.is_changed() || matches!(boxed.on, Target::Pasted { .. }) {
            boxed.show(sheets);
        }
        match boxed.on {
            Target::Received { .. } => _ = sheets.painting.change(true, |_| ()),
            Target::Pixels { selects } => {
                if selects {
                    sheets.painting.select(boxed.transform.selection());
                }
                sheets.painting.lift(0.0);
            }
            Target::Pasted { .. } => {
                sheets.painting.select(None);
                sheets.painting.lift(0.0);
            }
        }
        self.give_steps(boxed.canvas, kiln);
    }

    /// Ends it, and everything is as it was before.
    pub(crate) fn cancel_box(&mut self) {
        let Some(boxed) = self.boxed.take() else { return };
        self.drag.take_if(|drag| matches!(drag.does, Does::Box));
        let Some(sheets) = self.canvases.get_mut(&boxed.canvas) else { return };
        match boxed.on {
            Target::Pixels { .. } => sheets.painting.cancel(),
            Target::Pasted { new, layer } => {
                sheets.painting.cancel();
                sheets.painting.change(false, |layers| layers.remove(&[new]));
                sheets.layer = layer;
            }
            Target::Received { layer, was } => _ = sheets.painting.change(false, |layers| layers.place_received(layer, was)),
        }
    }

    /// Undo while it is up takes back the last thing that was done with it, and at last the box itself.
    pub(crate) fn step_box(&mut self, back: bool) {
        let Some(boxed) = &mut self.boxed else { return };
        self.drag.take_if(|drag| matches!(drag.does, Does::Box));
        if boxed.transform.step(back) {
            self.show_boxed();
        } else if back {
            self.cancel_box();
        }
    }

    fn show_boxed(&mut self) {
        if let Some(boxed) = &mut self.boxed
            && let Some(sheets) = self.canvases.get_mut(&boxed.canvas)
        {
            boxed.show(sheets);
        }
    }

    /// A press while it is up. One beside it applies it, and does nothing else.
    pub(crate) fn press_box(&mut self, canvas: Place, sheet: &Sheet, at: [f32; 2], keys: Modifiers, kiln: &mut Requests) -> bool {
        let tip = self.kit.picks.tip();
        let Some(boxed) = self.boxed.as_mut().filter(|boxed| boxed.canvas == canvas) else { return false };
        match boxed.transform.grab(at, sheet.view.zoom) {
            Some(grab) => {
                boxed.transform.press(grab, &Drag { at, shift: keys.shift, alt: keys.alt, tip });
                boxed.is_new = true;
                true
            }
            None => {
                self.apply_box(kiln);
                false
            }
        }
    }

    pub(crate) fn drag_box(&mut self, canvas: Place, at: [f32; 2], ctx: &Context) {
        let (tip, keys) = (self.kit.picks.tip(), ctx.input(|i| i.modifiers));
        if let Some(boxed) = self.boxed.as_mut().filter(|boxed| boxed.canvas == canvas) {
            boxed.transform.drag(&Drag { at, shift: keys.shift, alt: keys.alt, tip });
            boxed.is_new = true;
        }
    }

    /// Draws what the pointer did with it in this frame. Liquify goes on while the button is down.
    pub(crate) fn show_box(&mut self, ctx: &Context, canvas: Place) {
        let tip = self.kit.picks.tip();
        let Some(boxed) = self.boxed.as_mut().filter(|boxed| boxed.canvas == canvas) else { return };
        if !boxed.is_new && boxed.transform.hold(&tip, ctx.input(|i| i.stable_dt).min(MOST_SECONDS)) {
            boxed.is_new = true;
        }
        if boxed.transform.grab([0.0; 2], 1.0) == Some(Grab::Liquify) && boxed.transform.is_held() {
            ctx.request_repaint();
        }
        self.show_new_box();
    }

    /// Draws what was done with it since it was drawn last.
    pub(crate) fn show_new_box(&mut self) {
        if self.boxed.as_mut().is_some_and(|boxed| std::mem::take(&mut boxed.is_new)) {
            self.show_boxed();
        }
    }

    pub(crate) fn let_go_of_box(&mut self) {
        if let Some(boxed) = &mut self.boxed {
            boxed.transform.let_go();
            boxed.transform.settle();
        }
    }

    /// Draws it over the canvas.
    pub(crate) fn draw_transform(&self, ui: &Ui, canvas: Place, sheet: &Sheet) {
        let Some(boxed) = self.boxed.as_ref().filter(|boxed| boxed.canvas == canvas) else { return };
        let (p, transform) = (ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(sheet.view.rect), &boxed.transform);
        let on_screen = |[x, y]: [f32; 2]| sheet.view.to_screen(pos2(x, y));
        if transform.mode == Mode::Warp {
            let (grid, side) = (transform.grid(FINE), transform.pose().grid.side);
            for line in 0..side {
                let along = (0..grid.side).map(|n| [n, line * FINE]);
                let down = (0..grid.side).map(|n| [line * FINE, n]);
                for points in [along.collect::<Vec<_>>(), down.collect()] {
                    let points = points.into_iter().map(|[x, y]| on_screen(grid.points[y * grid.side + x])).collect();
                    p.add(Shape::line(points, Stroke::new(BORDER, TEXT_MUTED)));
                }
            }
        }
        let outline: Vec<Pos2> = transform.outline().into_iter().map(on_screen).collect();
        if transform.mode == Mode::Liquify {
            for (width, ink) in [(3.0 * BORDER, BACKGROUND), (BORDER, ACCENT)] {
                p.add(Shape::closed_line(outline.clone(), Stroke::new(width, ink)));
            }
            return;
        }
        let handles: Vec<Pos2> = transform.handles().into_iter().map(|(_, at)| on_screen(at)).collect();
        let turns = CORNERS.map(|corner| on_screen(transform.turn_handle(corner, TURN_OUT / sheet.view.zoom)));
        draw_handles(&p, outline, &handles, &turns);
    }

    /// Its values in the bar.
    pub(crate) fn box_bar(&mut self, ui: &mut Ui) {
        let Some(boxed) = &mut self.boxed else { return };
        let is_received = boxed.on.is_received();
        let changed = values(ui, &mut boxed.transform, &mut self.kit.picks, is_received);
        if changed {
            self.show_boxed();
        }
        if !ui.input(|i| i.pointer.any_down())
            && let Some(boxed) = &mut self.boxed
        {
            boxed.transform.settle();
        }
    }

    /// Cancel or Apply was asked in the bar.
    pub(crate) fn end_box(&mut self, asked: Pending, kiln: &mut Requests) {
        match asked {
            Pending::Apply => self.apply_box(kiln),
            Pending::Cancel => self.cancel_box(),
        }
    }
}

/// Draws the values. Whether one was changed.
fn values(ui: &mut Ui, transform: &mut Transform, picks: &mut Picks, is_received: bool) -> bool {
    let pose = transform.pose().clone();
    let size = transform.size();
    let sides = |scale: [f32; 2]| [0, 1].map(|n| size[n] * scale[n].abs());
    let was = [0, 1].map(|n| tidy(pose.middle[n] - sides(pose.scale)[n] / 2.0));
    let (mut at, mut percent, mut turn) = (was, pose.scale.map(|scale| tidy(scale * 100.0)), tidy(pose.turn));
    let value = |ui: &mut Ui, value: &mut f32, before: &str, unit: &str, name: &str| {
        Number::new(value, name).before(before).unit(unit).most_decimals(1).show(ui).changed()
    };
    let is_moved = value(ui, &mut at[0], "X ", "", "Left edge, in pixels") | value(ui, &mut at[1], "Y ", "", "Top edge, in pixels");
    let is_scaled =
        value(ui, &mut percent[0], "W ", " %", "Width, of what it was") | value(ui, &mut percent[1], "H ", " %", "Height, of what it was");
    let is_turned = value(ui, &mut turn, "Turn ", "°", "Turn, in degrees");
    if is_scaled {
        transform.rescale(percent.map(|percent| percent / 100.0));
    }
    if is_moved || is_scaled {
        let sides = sides(transform.pose().scale);
        transform.change(|pose| pose.middle = [0, 1].map(|n| at[n] + sides[n] / 2.0));
    }
    if is_turned {
        transform.change(|pose| pose.turn = turn);
    }
    let mut changed = is_moved || is_scaled || is_turned;
    let mut smooth = pose.smooth;
    let tip = "Scales and turns it smoothly. Off, every pixel keeps its edges, for pixel art";
    if Button::icon(Icon::Blend, "Smooth").tip(tip).switches(&mut smooth).show(ui).changed() {
        transform.change(|pose| pose.smooth = smooth);
        changed = true;
    }
    for (icon, name, left_right) in [(Icon::Mirror, "Mirror left to right", true), (Icon::MirrorDown, "Mirror top to bottom", false)] {
        if Button::icon(icon, name).show(ui).clicked() {
            transform.flip(left_right);
            changed = true;
        }
    }
    ui.separator();
    // A layer that came by a wire has no pixels here that could be bent.
    let modes = MODES.map(|mode| {
        let (icon, name, tip) = about(mode);
        Choice::icon(mode, icon, name).tip(tip)
    });
    choice::row(ui, &mut transform.mode, if is_received { &modes[..4] } else { &modes });
    let straight = Button::icon(Icon::Reset, "Straighten the box").tip("Takes back what Skew, Distort and Perspective did");
    if straight.on_if(!transform.is_plain()).why_off("No corner was pulled").show(ui).clicked() {
        transform.change(|pose| pose.pulls = Default::default());
        changed = true;
    }
    match transform.mode {
        Mode::Warp => changed |= warp(ui, transform, picks),
        Mode::Liquify => changed |= liquify(ui, transform, picks),
        _ => {}
    }
    changed
}

fn about(mode: Mode) -> (Icon, &'static str, &'static str) {
    match mode {
        Mode::Free => (Icon::Scale, "Free", "Move, scale and turn it"),
        Mode::Skew => (Icon::Edge, "Skew", "Drag a side along itself. Alt slides the other side too"),
        Mode::Distort => (Icon::Polygon, "Distort", "Drag a corner or a side anywhere"),
        Mode::Perspective => (Icon::CameraView, "Perspective", "Drag a corner, and the ones beside it go the other way"),
        Mode::Warp => (Icon::Grid, "Warp", "Drag the points of a grid to bend it"),
        Mode::Liquify => (Icon::Liquid, "Liquify", "Push, twirl, pinch or bloat its pixels with a brush"),
    }
}

/// How fine the grid is. Whether anything was changed.
fn warp(ui: &mut Ui, transform: &mut Transform, picks: &mut Picks) -> bool {
    let was = transform.pose().grid.side;
    let mut side = was;
    let sizes: Vec<(usize, String)> = GRIDS.map(|side| (side, format!("{0} × {0}", side - 1))).collect();
    let choices: Vec<Choice<usize>> =
        sizes.iter().map(|(side, name)| Choice::new(*side, name).tip("How many fields the grid has")).collect();
    choice::row(ui, &mut side, &choices);
    if side != was {
        picks.grid = side;
        transform.change(|pose| pose.grid = pose.grid.with_side(side));
    }
    let flatten = Button::icon(Icon::Clear, "Flatten the grid").on_if(transform.is_bent()).why_off("It is flat");
    let flattens = flatten.show(ui).clicked();
    if flattens {
        transform.change(|pose| pose.grid = kiln_selections::bend::Grid::flat(pose.grid.side));
    }
    side != was || flattens
}

/// The brush. Whether its work was taken back.
fn liquify(ui: &mut Ui, transform: &mut Transform, picks: &mut Picks) -> bool {
    let kinds = [
        Choice::icon(Liquify::Push, Icon::Move, "Push").tip("Takes the pixels along"),
        Choice::icon(Liquify::Twirl, Icon::Rotate, "Twirl").tip("Turns them clockwise while the button is down. Alt: the other way"),
        Choice::icon(Liquify::Pinch, Icon::Shrink, "Pinch").tip("Pulls them to the middle of the brush. Alt: away from it"),
        Choice::icon(Liquify::Bloat, Icon::Grow, "Bloat").tip("Pushes them away from the middle. Alt: to it"),
        Choice::icon(Liquify::Restore, Icon::Eraser, "Restore").tip("Paints back what was there before"),
    ];
    choice::row(ui, &mut picks.liquify, &kinds);
    Number::new(&mut picks.liquify_size, "Width of the brush").range(LIQUIFY).before("⌀ ").unit(" px").decimals(0).show(ui);
    Number::new(&mut picks.liquify_strength, "Strength of the brush").range(1.0..=100.0).unit(" %").decimals(0).show(ui);
    let is_there = transform.pose().field.is_some();
    let clears = group_on_if(ui, is_there, "Nothing was pushed yet", |ui| {
        Button::icon(Icon::Clear, "Take back what Liquify did").show(ui).clicked()
    });
    if clears {
        transform.change(|pose| pose.field = None);
    }
    clears
}
