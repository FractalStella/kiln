//! Paint while a project is open: all its drawings, and how their canvases look on the big canvas.
use crate::actions::{ACTIONS, BIGGER, BRUSH, ERASER, MOVE, OF_LAYERS, OPACITY, PICKER, SMALLER, SWAP};
use crate::files::Work;
use crate::hand::{Does, Drag, Hold};
use crate::kit::{Kit, Tool};
use crate::new_canvas::{Asked, NewCanvas, Wanted};
use crate::node_faces::Faces;
use crate::notes::{Seen, Written};
use crate::panels::brushes::BrushList;
use crate::panels::layers::LayerList;
use crate::points::Points;
use crate::results::Kept;
use crate::stock::Stock;
use crate::wires::Out;
use egui::{Context, Pos2, Rect, Ui, Vec2, ViewportId, pos2, vec2};
use kiln_commands::{Action, hear};
use kiln_controls::colour::checker;
use kiln_layers::{Alone, Layers, Made, wiggle};
use kiln_look::colours::{CONTROL, DOCK, NO_TINT};
use kiln_nodes::board::{Board, Canvas, Content, Contents, Lost, Node, Place};
use kiln_nodes::id::Id;
use kiln_paint::file::Saved;
use kiln_paint::view::View;
use kiln_paint::{Drawing, Held, Painting};
use kiln_panels::tools::Tools;
use kiln_undo::Document as _;
use kiln_window::{Answer, Arranged, Loaded, Module, New, Now, Requests, folders_of};
use kiln_work::board::{Settings, Sheet};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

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
    /// What went out of it the last time.
    pub out: Out,
    /// All of it was read, and not only its text.
    pub is_open: bool,
}

impl Sheets {
    fn new(layers: Layers, is_open: bool) -> Sheets {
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
            asking: None,
            kit: Kit::default(),
            stock: Stock::default(),
            arranged: crate::panels::arranged(),
            brushes: BrushList::default(),
            layer_list: LayerList::default(),
            faces: Faces::default(),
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
            let seen = before.remove(&place).map(|sheets| sheets.seen()).or_else(|| self.written.seen(place)).unwrap_or_default();
            (place, Sheets { layer: seen.layer, folded: seen.folded, ..Sheets::new(layers, is_open) })
        }));
        self.drawings.insert(id, Rest { drawing, saved, kept });
    }

    fn layers(&self, canvas: Place) -> Option<&Layers> {
        self.canvases.get(&canvas).map(|sheet| sheet.painting.layers())
    }

    /// Keeps a new canvas.
    fn keep(&mut self, document: Id, layers: Layers) -> Id {
        let id = Id::random();
        self.canvases.insert(Place::canvas(document, id), Sheets::new(layers, true));
        id
    }

    /// Takes another tool.
    pub(crate) fn take_tool(&mut self, tool: Tool) {
        // The size that is dragged is that of the brush before.
        self.drag.take_if(|drag| matches!(drag.does, Does::Size { .. }));
        self.kit.take(tool, self.ctx.input(|i| i.time), self.ctx.viewport_id());
    }

    /// Gives the finished steps to Kiln, which has the undo.
    pub(crate) fn give_steps(&mut self, canvas: Place, kiln: &mut Requests) {
        let Some(sheet) = self.canvases.get_mut(&canvas) else { return };
        while let Some(step) = sheet.painting.take_step() {
            kiln.did(canvas, step.name, Box::new(step.before), step.bytes);
        }
    }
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
        let id = self.keep(document, wanted.layers());
        let mut drawing = Drawing::empty(document);
        drawing.main = Some(id);
        drawing.board.canvases.insert(id, on_board(FIRST, &wanted));
        let board = drawing.board.clone();
        self.drawings.insert(document, Rest { drawing, saved: Arc::default(), kept: Arc::default() });
        Some(board)
    }
    fn add(&mut self, document: Id, _: &'static str, form: Loaded) -> Option<(Id, Canvas)> {
        let (name, wanted) = asked(form);
        let id = self.keep(document, wanted.layers());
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
        let Some(layers) = self.canvases.get(&canvas).map(|sheet| sheet.painting.layers()) else { return };
        let in_sight = sheet.at.intersect(ui.clip_rect());
        if !in_sight.is_positive() {
            return;
        }
        checker(ui.painter(), in_sight, CHECK, DOCK, CONTROL);
        let wave = layers.moves().then(|| {
            let length = f64::from(wiggle::PICTURE_MS) / 1000.0;
            ui.ctx().request_repaint_after(Duration::from_millis(wiggle::PICTURE_MS.into()));
            ((now / length) as u64 % u64::from(wiggle::PICTURES)) as u8
        });
        let is_sharp = sheet.view.zoom >= SHARP;
        let (view, last) = self.views.entry(canvas).or_default();
        *last = now;
        let picture = view.show(ui.ctx(), layers, wave, is_sharp);
        ui.painter().image(picture, sheet.at, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), NO_TINT);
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
        match action.id {
            BRUSH => self.take_tool(Tool::Brush),
            ERASER => self.take_tool(Tool::Eraser),
            MOVE => self.take_tool(Tool::Move),
            PICKER => self.take_tool(Tool::Picker),
            SMALLER => self.kit.step_size(false),
            BIGGER => self.kit.step_size(true),
            SWAP => self.kit.colours.swap(0, 1),
            id => {
                if let Some(percent) = id.strip_prefix(OPACITY).and_then(|percent| percent.parse().ok()) {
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
        let is_about_brush = [SMALLER, BIGGER].contains(&action) || action.starts_with(OPACITY);
        let off = (is_about_brush && self.kit.brush().is_none()).then(|| "Take the brush or the eraser first".into());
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
