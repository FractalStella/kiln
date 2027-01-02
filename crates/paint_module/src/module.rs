//! Paint while a project is open: all its drawings, and how their canvases look on the big canvas.
use crate::actions::{
    ACTIONS, ADD_RULERS, BIGGER, CLEAR_GUIDES, CLEAR_RULERS, DELETE, HARD_PIXELS, OF_LAYERS, OPACITY, OUTLINE, PICKER, SMALLER, SWAP,
    SYMMETRY,
};
use crate::aids::Aids;
use crate::drawing_rulers::Picked;
use crate::files::Work;
use crate::hand::{Does, Drag, Hold};
use crate::kit::{Kit, Tool};
use crate::new_canvas::{Asked, NewCanvas, Wanted};
use crate::node_faces::Faces;
use crate::notes::{Seen, Written};
use crate::own::Own;
use crate::panels::brushes::BrushList;
use crate::panels::layers::LayerList;
use crate::points::Points;
use crate::results::Kept;
use crate::stock::Stock;
use crate::wires::Out;
use egui::epaint::Vertex;
use egui::{
    ColorImage, Context, Key, Mesh, Painter, Pos2, Rect, TextureHandle, TextureId, TextureOptions, Ui, Vec2, ViewportId, pos2, vec2,
};
use kiln_commands::{Action, hear};
use kiln_controls::colour::checker;
use kiln_controls::keyboard;
use kiln_layers::guides::Guides;
use kiln_layers::{Alone, Layers, Made, wiggle};
use kiln_look::colours::{CONTROL, DOCK, NO_TINT};
use kiln_nodes::board::{Board, Canvas, Content, Contents, Lost, Node, Place};
use kiln_nodes::id::Id;
use kiln_paint::file::Saved;
use kiln_paint::view::View;
use kiln_paint::{Drawing, Held, Layout, Painting};
use kiln_panels::tools::Tools;
use kiln_undo::Document as _;
use kiln_window::{Answer, Arranged, Loaded, Module, New, Now, Requests, folders_of};
use kiln_work::board::{Settings, Sheet};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

/// The widest bleed and margin of a page, in millimetres.
pub(crate) const MOST_MM: f32 = 50.0;
/// The id of the part "New canvas".
pub(crate) const CANVAS: &str = "canvas";
/// What the first canvas of a drawing is called in its file. The user sees the name of the drawing as long as it is alone.
const FIRST: &str = "Canvas";
/// The squares behind what is see-through, in points on screen.
const CHECK: f32 = 12.0;
/// From this zoom on, pixels show as squares.
const SHARP: f32 = 2.0;
/// How long the picture of a canvas stays on the graphics card when nobody looks at it, in seconds.
const RESTS: f64 = 10.0;

/// A canvas of a drawing.
pub(crate) struct Sheets {
    pub painting: Painting,
    /// The layer that the user picked to paint on.
    pub layer: Option<Id>,
    /// Several that are picked together, with that one. Empty when it is alone.
    pub picked: BTreeSet<Id>,
    /// The folders that are closed in the list.
    pub folded: BTreeSet<Id>,
    /// The layer that is shown alone, and what showed before.
    pub alone: Option<Alone>,
    /// The window in which a slider is dragged that changes the layer: no step yet.
    pub slides: Option<ViewportId>,
    /// What was worked out to see single pixels.
    pub made: Made,
    /// Where the last stroke ended, for a straight line from there.
    pub last: Option<(f32, f32)>,
    /// Where a copying brush copies from, and how far that is from where it paints.
    pub source: Option<[i32; 2]>,
    pub far: Option<(i32, i32)>,
    /// How many of its pixels an inch of paper has.
    pub dpi: u32,
    /// What went out of it the last time.
    pub out: Out,
    /// All of it was read, and not only its text.
    pub is_open: bool,
}

impl Sheets {
    fn new(layers: Layers, dpi: u32, is_open: bool) -> Sheets {
        Sheets {
            painting: Painting::new(layers),
            layer: None,
            picked: BTreeSet::new(),
            folded: BTreeSet::new(),
            alone: None,
            slides: None,
            made: Made::default(),
            last: None,
            source: None,
            far: None,
            dpi,
            out: Out::default(),
            is_open,
        }
    }

    /// What is remembered of it.
    pub fn seen(&self) -> Seen {
        Seen { layer: self.layer, folded: self.folded.clone() }
    }
}

/// What else a drawing has than its board and its canvases.
struct Rest {
    drawing: Drawing,
    saved: Arc<Saved>,
    kept: Arc<Kept>,
}

/// The module.
pub(crate) struct Paint {
    pub ctx: Context,
    pub canvases: BTreeMap<Place, Sheets>,
    drawings: BTreeMap<Id, Rest>,
    /// The pictures on screen, and when each was last drawn.
    views: BTreeMap<Place, (View, f64)>,
    /// Two squares by two, for a canvas that is turned.
    squares: Option<TextureHandle>,
    /// The window for a new drawing or canvas, while it is open.
    asking: Option<NewCanvas>,
    pub kit: Kit,
    /// The brushes that there are.
    pub stock: Stock,
    /// The panels, where they are, and what those of the brushes and the layers keep.
    pub arranged: Arranged,
    pub brushes: BrushList,
    pub layer_list: LayerList,
    pub faces: Faces,
    /// What the user set on this computer.
    pub own: Own,
    /// What helps to lay a picture out.
    pub aids: Aids,
    /// The drawing ruler that was clicked last.
    pub picked_ruler: Option<Picked>,
    /// The canvas on which the next drag draws a mirror line.
    pub arms_mirror: Option<Place>,
    /// The layout of a drawing while a number of it is dragged or typed, and the window in which that is.
    pub laying: Option<(Place, Layout, ViewportId)>,
    /// The window in which the pointer is over the list of layers, where Delete is about those.
    pub over_layers: Option<ViewportId>,
    /// What is remembered of the project.
    pub written: Written,
    /// The column of tools, as the user made it.
    pub tools: Tools,
    /// The pointer in each window.
    pub points: HashMap<ViewportId, Points>,
    /// What a button that is down does.
    pub drag: Option<Drag>,
    /// The brush is sized with a key, and the window in which that key is down.
    pub hold: Option<Hold>,
    pub key_down: Option<ViewportId>,
}

impl Paint {
    pub fn new(ctx: &Context) -> Paint {
        Paint {
            ctx: ctx.clone(),
            canvases: BTreeMap::new(),
            drawings: BTreeMap::new(),
            views: BTreeMap::new(),
            squares: None,
            asking: None,
            kit: Kit::default(),
            stock: Stock::default(),
            arranged: crate::panels::arranged(),
            brushes: BrushList::default(),
            layer_list: LayerList::default(),
            faces: Faces::default(),
            own: Own::read(ctx),
            aids: Aids::default(),
            picked_ruler: None,
            arms_mirror: None,
            laying: None,
            over_layers: None,
            written: Written::default(),
            tools: Tools::default(),
            points: HashMap::new(),
            drag: None,
            hold: None,
            key_down: None,
        }
    }

    /// Puts a drawing in the place of what was there of it.
    fn take(&mut self, id: Id, loaded: Loaded, is_open: bool) {
        let Ok(work) = loaded.downcast::<Work>() else { return };
        let Work { mut drawing, saved, kept } = *work;
        self.drag.take_if(|drag| drag.canvas.document == id);
        // What was looked at in them stays.
        let (before, rest) = std::mem::take(&mut self.canvases).into_iter().partition(|(canvas, _)| canvas.document == id);
        let (mut before, rest): (BTreeMap<Place, Sheets>, _) = (before, rest);
        self.canvases = rest;
        self.views.retain(|canvas, _| canvas.document != id);
        self.faces.forget(id);
        let canvases = std::mem::take(&mut drawing.canvases).into_iter();
        self.canvases.extend(canvases.map(|(canvas, layers)| {
            let place = Place::canvas(id, canvas);
            let dpi = drawing.board.canvases.get(&canvas).map_or(Wanted::default().dpi, dpi_of);
            let seen = before.remove(&place).map(|sheets| sheets.seen()).or_else(|| self.written.seen(place)).unwrap_or_default();
            (place, Sheets { layer: seen.layer, folded: seen.folded, ..Sheets::new(layers, dpi, is_open) })
        }));
        self.drawings.insert(id, Rest { drawing, saved, kept });
    }

    fn layers(&self, canvas: Place) -> Option<&Layers> {
        self.canvases.get(&canvas).map(|sheet| sheet.painting.layers())
    }

    /// Keeps a new canvas.
    fn keep(&mut self, document: Id, wanted: &Wanted) -> Id {
        let id = Id::random();
        self.canvases.insert(Place::canvas(document, id), Sheets::new(wanted.layers(), wanted.dpi, true));
        id
    }

    /// Takes another tool.
    pub(crate) fn take_tool(&mut self, tool: Tool) {
        // The size that is dragged is that of the brush before.
        self.drag.take_if(|drag| matches!(drag.does, Does::Size { .. }));
        self.arms_mirror = self.arms_mirror.filter(|_| tool.draws());
        self.kit.take(tool, self.ctx.input(|i| i.time), self.ctx.viewport_id());
    }

    /// The squares behind what is see-through, turned with the canvas.
    fn turned_checker(&mut self, p: &Painter, canvas: Place, sheet: &Sheet) {
        let make = || {
            let picture = ColorImage::new([2, 2], vec![DOCK, CONTROL, CONTROL, DOCK]);
            p.ctx().load_texture("paint_squares", picture, TextureOptions::NEAREST_REPEAT)
        };
        let squares = self.squares.get_or_insert_with(make).id();
        let corners = sheet.view.corners(Rect::from_min_size(Pos2::ZERO, self.size(canvas)));
        let size = vec2(corners[0].distance(corners[1]), corners[0].distance(corners[3])) / (2.0 * CHECK);
        p.add(on_corners(squares, corners, Rect::from_min_size(Pos2::ZERO, size)));
    }

    /// How the canvases of a drawing are laid out.
    pub(crate) fn layout(&self, document: Id) -> Layout {
        self.drawings.get(&document).map(|rest| rest.drawing.layout()).unwrap_or_default()
    }

    /// Changes that, as a step of the canvas that the user is in.
    pub(crate) fn lay_out(&mut self, canvas: Place, new: Layout, name: &str, kiln: &mut Requests) {
        let was = self.layout(canvas.document);
        if let Some(rest) = self.drawings.get_mut(&canvas.document).filter(|_| was != new) {
            rest.drawing.set_layout(new);
            kiln.did(canvas, name, Box::new(was), size_of::<Layout>());
        }
    }

    /// The number of a layout that was dragged or typed is done: one step for all of it.
    pub(crate) fn end_layout(&mut self, kiln: &mut Requests) {
        if let Some((canvas, layout, _)) = self.laying.take() {
            self.lay_out(canvas, layout, "Layout of the drawing", kiln);
        }
    }

    /// Gives the finished steps to Kiln, which has the undo.
    pub(crate) fn give_steps(&mut self, canvas: Place, kiln: &mut Requests) {
        let Some(sheet) = self.canvases.get_mut(&canvas) else { return };
        while let Some(step) = sheet.painting.take_step() {
            kiln.did(canvas, step.name, Box::new(step.before), step.bytes);
        }
    }
}

/// The resolution that a canvas has in its file.
fn dpi_of(canvas: &Canvas) -> u32 {
    canvas.other.get("dpi").and_then(Value::as_f64).map_or(Wanted::default().dpi, |dpi| (dpi.round() as u32).max(1))
}

/// The canvas as it stands on the board of its drawing.
fn on_board(name: &str, wanted: &Wanted) -> Canvas {
    let mut canvas = Canvas { name: name.into(), ..Canvas::default() };
    // As in the file, where the usual ones are left out.
    let usual = Wanted::default();
    if wanted.dpi != usual.dpi {
        canvas.other.insert("dpi".into(), wanted.dpi.into());
    }
    if wanted.linear {
        canvas.other.insert("linear".into(), true.into());
    }
    canvas
}

impl Contents for Paint {
    fn get(&self, canvas: Place) -> Option<&dyn Content> {
        self.canvases.get(&canvas).map(|sheet| sheet as _)
    }
    fn get_mut(&mut self, canvas: Place) -> Option<&mut dyn Content> {
        self.canvases.get_mut(&canvas).map(|sheet| sheet as _)
    }
    fn remove(&mut self, canvas: Place) -> Option<Lost> {
        self.views.remove(&canvas);
        // It may be deleted in another view while a stroke is drawn.
        self.drop_stroke(canvas);
        self.drag.take_if(|drag| drag.canvas == canvas);
        let sheet = self.canvases.remove(&canvas)?;
        let layers = sheet.painting.layers();
        // All of it goes with the canvas: nothing else has its pixels.
        let bytes = layers.bytes_beside(&Layers::blank(layers.size(), [0; 4]));
        Some(Lost { bytes, held: Box::new(sheet) })
    }
    fn give_back(&mut self, canvas: Place, lost: Lost) {
        if let Ok(sheet) = lost.held.downcast::<Sheets>() {
            self.canvases.insert(canvas, *sheet);
        }
    }
}

impl Module for Paint {
    fn seen(&mut self, document: Id, light: Loaded) {
        self.take(document, light, false);
    }
    fn open(&mut self, document: Id, loaded: Loaded) {
        self.take(document, loaded, true);
    }
    fn copy(&self, document: Id) -> Loaded {
        // The pixels are shared, so this costs almost nothing. The board is put in when it is written.
        let Some(rest) = self.drawings.get(&document) else { return Box::new(()) };
        let own = self.canvases.iter().filter(|(canvas, _)| canvas.document == document);
        let canvases = own.map(|(canvas, sheet)| (canvas.item.id(), sheet.painting.settled().clone())).collect();
        Box::new(Work { drawing: Drawing { canvases, ..rest.drawing.clone() }, saved: rest.saved.clone(), kept: rest.kept.clone() })
    }

    fn wants(&mut self, new: New) -> bool {
        let is_drawing = !matches!(new, New::Part(..));
        self.asking = Some(NewCanvas::new(is_drawing, "", folders_of(&self.ctx).as_ref()));
        true
    }
    fn asks(&mut self, ctx: &Context, _: New, _: &mut Requests) -> Answer {
        let Some(asking) = &mut self.asking else { return Answer::No };
        let answer = match asking.show(ctx, self.kit.fills()) {
            Asked::Nothing => return Answer::Waits,
            Asked::Cancel => Answer::No,
            Asked::Make(name, wanted) => Answer::Yes { form: Box::new((name.clone(), wanted)), name },
        };
        self.asking = None;
        answer
    }
    fn start(&mut self, document: Id, _: bool, form: Loaded) -> Option<Board> {
        let (_, wanted) = asked(form);
        let id = self.keep(document, &wanted);
        let mut drawing = Drawing::empty(document);
        drawing.main = Some(id);
        drawing.board.canvases.insert(id, on_board(FIRST, &wanted));
        let board = drawing.board.clone();
        self.drawings.insert(document, Rest { drawing, saved: Arc::default(), kept: Arc::default() });
        Some(board)
    }
    fn add(&mut self, document: Id, _: &'static str, form: Loaded) -> Option<(Id, Canvas)> {
        let (name, wanted) = asked(form);
        let id = self.keep(document, &wanted);
        Some((id, on_board(if name.is_empty() { FIRST } else { &name }, &wanted)))
    }

    fn size(&self, canvas: Place) -> Vec2 {
        let [w, h] = self.layers(canvas).map(Layers::size).unwrap_or_default();
        vec2(w as f32, h as f32)
    }

    fn draw(&mut self, ui: &mut Ui, canvas: Place, sheet: &Sheet, kiln: &mut Requests) {
        self.work(ui, canvas, sheet, kiln);
        self.give_steps(canvas, kiln);
        let now = ui.input(|i| i.time);
        self.views.retain(|_, (_, last)| now - *last < RESTS);
        let in_sight = sheet.at.intersect(ui.clip_rect());
        // In full screen there are rulers and repeats also when the canvas itself is out of sight.
        if !in_sight.is_positive() && !sheet.is_full {
            return;
        }
        if !in_sight.is_positive() {
            // No squares.
        } else if sheet.view.is_upright() {
            checker(ui.painter(), in_sight, CHECK, DOCK, CONTROL);
        } else {
            self.turned_checker(ui.painter(), canvas, sheet);
        }
        let Some(layers) = self.canvases.get(&canvas).map(|sheet| sheet.painting.layers()) else { return };
        let wave = layers.moves().then(|| {
            let length = f64::from(wiggle::PICTURE_MS) / 1000.0;
            ui.ctx().request_repaint_after(Duration::from_millis(wiggle::PICTURE_MS.into()));
            ((now / length) as u64 % u64::from(wiggle::PICTURES)) as u8
        });
        let is_sharp = sheet.view.zoom >= SHARP || self.layout(canvas.document).hard_pixels;
        let (view, last) = self.views.entry(canvas).or_default();
        *last = now;
        let picture = view.show(ui.ctx(), layers, wave, is_sharp);
        let size = Vec2::from(layers.size().map(|side| side as f32));
        let around = if self.aids.repeated && sheet.is_full { -1..=1 } else { 0..=0 };
        for (x, y) in around.clone().flat_map(|x| around.clone().map(move |y| (x, y))) {
            let part = Rect::from_min_size(Pos2::ZERO, size).translate(vec2(x as f32, y as f32) * size);
            ui.painter().add(on_corners(picture, sheet.view.corners(part), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))));
        }
        self.draw_aids(ui, canvas, sheet);
        self.draw_box(ui, canvas, sheet);
        self.cursor(ui.ctx(), canvas, sheet, kiln);
    }

    fn height(&self, place: Place, node: &Node) -> f32 {
        self.node_height(place, node)
    }
    fn show(&mut self, ui: &mut Ui, place: Place, node: &Node, at: Rect, kiln: &mut Requests) {
        self.show_node(ui, place, node, at, kiln);
    }
    fn form_height(&self, place: Place, node: &Node) -> f32 {
        self.node_form_height(place, node)
    }
    fn form(&mut self, ui: &mut Ui, place: Place, node: &Node, _: Rect, kiln: &mut Requests) -> Settings {
        self.node_form(ui, place, node, kiln)
    }
    fn starts(&self, kind: &str) -> Settings {
        self.node_starts(kind)
    }

    fn panels(&mut self, ui: &mut Ui, canvas: Option<Place>, kiln: &mut Requests) -> Rect {
        let (ctx, now) = (ui.ctx().clone(), ui.input(|i| i.time));
        self.kit.settle(hear::is_held(&ctx, &ACTIONS, PICKER), now, ctx.viewport_id());
        self.over_layers.take_if(|window| *window == ctx.viewport_id());
        if keyboard::pressed(&ctx, Key::Escape) {
            self.arms_mirror = None;
        }
        self.remember(ui, kiln);
        self.follow_recoloured(canvas);
        self.bars(ui, canvas, kiln);
        let free = self.docks(ui, canvas, kiln);
        // A slider is over when its button is. Another window does not know of that button.
        if let Some(canvas) = canvas.filter(|_| !ui.input(|i| i.pointer.any_down()))
            && let Some(sheets) = self.canvases.get_mut(&canvas).filter(|sheets| sheets.slides == Some(ctx.viewport_id()))
        {
            sheets.settle();
            self.give_steps(canvas, kiln);
        }
        free
    }

    fn run(&mut self, action: &'static Action, canvas: Option<Place>, kiln: &mut Requests) {
        if let Some(tool) = Tool::ALL.into_iter().find(|tool| tool.action().id == action.id) {
            return self.take_tool(tool);
        }
        if let Some(on) = self.aids.switch(action.id) {
            *on = !*on;
            return;
        }
        match action.id {
            OUTLINE => {
                if self.kit.tool() == Tool::Shape {
                    self.kit.plain.ellipse = !self.kit.plain.ellipse;
                }
                self.take_tool(Tool::Shape);
            }
            DELETE => {
                if let Some(picked) = self.picked_ruler(canvas) {
                    self.delete_ruler(picked);
                }
            }
            SYMMETRY => canvas.into_iter().for_each(|canvas| self.switch_symmetry(canvas)),
            CLEAR_RULERS => {
                if let Some(sheets) = canvas.and_then(|canvas| self.canvases.get_mut(&canvas)) {
                    sheets.change_rulers(None, |rulers| rulers.list.clear());
                }
            }
            CLEAR_GUIDES => {
                if let Some(sheets) = canvas.and_then(|canvas| self.canvases.get_mut(&canvas)) {
                    sheets.painting.change(true, |layers| layers.guides = Guides::default());
                }
            }
            HARD_PIXELS => {
                if let Some(canvas) = canvas {
                    let was = self.layout(canvas.document);
                    self.lay_out(canvas, Layout { hard_pixels: !was.hard_pixels, ..was }, action.name, kiln);
                }
            }
            SMALLER => self.kit.step_size(false),
            BIGGER => self.kit.step_size(true),
            SWAP => self.kit.colours.swap(0, 1),
            id => {
                if let Some((_, kind, points)) = ADD_RULERS.into_iter().find(|row| row.0 == id) {
                    self.aids.follows = true;
                    if let Some(sheets) = canvas.and_then(|canvas| self.canvases.get_mut(&canvas)) {
                        sheets.add_ruler(kind, points);
                    }
                } else if let Some(percent) = id.strip_prefix(OPACITY).and_then(|percent| percent.parse().ok()) {
                    self.kit.set_opacity(percent);
                } else if let Some(canvas) = canvas {
                    self.layer_action(id, canvas, kiln);
                }
            }
        }
    }

    fn now(&self, action: &str, canvas: Option<Place>) -> Now {
        if OF_LAYERS.contains(&action) {
            let off = canvas.is_none().then(|| "Click in a canvas first".into());
            return Now { on: None, off };
        }
        let in_canvas = || canvas.is_none().then(|| "Click in a canvas first".into());
        match action {
            DELETE => {
                let off = (self.over_layers.is_some() || self.picked_ruler(canvas).is_none())
                    .then(|| "Click a handle of a drawing ruler first".into());
                return Now { on: None, off };
            }
            CLEAR_GUIDES => {
                let has = canvas.and_then(|canvas| self.layers(canvas)).is_some_and(|layers| !layers.guides.is_empty());
                return Now { on: None, off: (!has).then(|| "This canvas has no guides".into()) };
            }
            CLEAR_RULERS => {
                let held = canvas.and_then(|canvas| self.canvases.get(&canvas)?.held());
                let has = held.is_some_and(|(_, rulers)| !rulers.list.is_empty());
                return Now { on: None, off: (!has).then(|| "Pick a layer with drawing rulers first".into()) };
            }
            SYMMETRY => {
                let on = canvas.and_then(|canvas| self.canvases.get(&canvas)).map(|sheets| sheets.symmetry().is_on());
                return Now { on, off: in_canvas() };
            }
            _ if ADD_RULERS.iter().any(|row| row.0 == action) => return Now { on: None, off: in_canvas() },
            HARD_PIXELS => {
                return Now { on: canvas.map(|canvas| self.layout(canvas.document).hard_pixels), off: in_canvas() };
            }
            _ => {}
        }
        if let Some(on) = { self.aids }.switch(action) {
            return Now { on: Some(*on), off: None };
        }
        let is_about_brush = [SMALLER, BIGGER].contains(&action) || action.starts_with(OPACITY);
        let off = match self.kit.size() {
            None if is_about_brush => Some("Take a tool that paints first".into()),
            Some((_, None)) if action.starts_with(OPACITY) => Some("This tool has no opacity".into()),
            _ => None,
        };
        let on = Tool::ALL.into_iter().find(|tool| tool.action().id == action).map(|tool| tool == self.kit.tool());
        Now { on, off }
    }

    fn cancel(&mut self, canvas: Place) -> bool {
        self.drop_stroke(canvas)
    }

    fn finish(&mut self, kiln: &mut Requests) {
        self.end_all(kiln);
        self.write_notes(kiln);
    }

    fn turn(&mut self, canvas: Place, held: &mut Loaded, _redo: bool) {
        if let (Some(sheet), Some(held)) = (self.canvases.get_mut(&canvas), held.downcast_mut::<Held>()) {
            sheet.painting.turn(held);
        } else if let (Some(rest), Some(held)) = (self.drawings.get_mut(&canvas.document), held.downcast_mut::<Layout>()) {
            let now = rest.drawing.layout();
            rest.drawing.set_layout(std::mem::replace(held, now));
        }
    }

    fn hidden(&mut self, _: &Context, kiln: &mut Requests) {
        self.views.clear();
        self.end_all(kiln);
    }
}

/// What the window asked for. The usual canvas when nobody asked.
fn asked(form: Loaded) -> (String, Wanted) {
    form.downcast().map(|form| *form).unwrap_or_default()
}

/// The part `of` a picture on four corners: the view can be turned or mirrored.
pub(crate) fn on_corners(picture: TextureId, corners: [Pos2; 4], of: Rect) -> Mesh {
    let mut mesh = Mesh::with_texture(picture);
    let places = [of.left_top(), of.right_top(), of.right_bottom(), of.left_bottom()];
    mesh.vertices.extend(corners.into_iter().zip(places).map(|(pos, uv)| Vertex { pos, uv, color: NO_TINT }));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    mesh
}
