//! Paint while a project is open: all its drawings, and how their canvases look on the big canvas.
use crate::actions::{ACTIONS, BIGGER, BRUSH, ERASER, OF_LAYERS, OPACITY, PICKER, SMALLER, SWAP};
use crate::files::Work;
use crate::hand::{Does, Drag, Hold};
use crate::kit::{Kit, Tool};
use crate::new_canvas::{Asked, NewCanvas, Wanted};
use crate::notes::{Seen, Written};
use crate::panels::brushes::BrushList;
use crate::panels::layers::LayerList;
use crate::points::Points;
use crate::stock::Stock;
use egui::{Context, Pos2, Rect, Ui, Vec2, ViewportId, pos2, vec2};
use kiln_commands::{Action, hear};
use kiln_controls::colour::checker;
use kiln_layers::{Alone, Layers, Made, wiggle};
use kiln_look::colours::{CONTROL, DOCK, NO_TINT};
use kiln_nodes::board::{Board, Canvas, Content, Contents, Free, Given, Lost, Place};
use kiln_nodes::form::{Form, Thing};
use kiln_nodes::id::Id;
use kiln_nodes::wires::{Dot, From};
use kiln_paint::file::Saved;
use kiln_paint::view::View;
use kiln_paint::{Drawing, Painting};
use kiln_panels::tools::Tools;
use kiln_undo::Document as _;
use kiln_window::{Answer, Arranged, Loaded, Module, New, Now, Requests, folders_of};
use kiln_work::board::Sheet;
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
}

impl Sheets {
    fn new(layers: Layers) -> Sheets {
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
            written: Written::default(),
            tools: Tools::default(),
            points: HashMap::new(),
            drag: None,
            hold: None,
            key_down: None,
        }
    }

    /// Puts a drawing in the place of what was there of it.
    fn take(&mut self, id: Id, loaded: Loaded) {
        let Ok(work) = loaded.downcast::<Work>() else { return };
        let Work { mut drawing, saved } = *work;
        self.drag.take_if(|drag| drag.canvas.document == id);
        // What was looked at in them stays.
        let (before, rest) = std::mem::take(&mut self.canvases).into_iter().partition(|(canvas, _)| canvas.document == id);
        let (mut before, rest): (BTreeMap<Place, Sheets>, _) = (before, rest);
        self.canvases = rest;
        self.views.retain(|canvas, _| canvas.document != id);
        let canvases = std::mem::take(&mut drawing.canvases).into_iter();
        self.canvases.extend(canvases.map(|(canvas, layers)| {
            let place = Place::canvas(id, canvas);
            let seen = before.remove(&place).map(|sheets| sheets.seen()).or_else(|| self.written.seen(place)).unwrap_or_default();
            (place, Sheets { layer: seen.layer, folded: seen.folded, ..Sheets::new(layers) })
        }));
        self.drawings.insert(id, Rest { drawing, saved });
    }

    fn layers(&self, canvas: Place) -> Option<&Layers> {
        self.canvases.get(&canvas).map(|sheet| sheet.painting.layers())
    }

    /// Keeps a new canvas.
    fn keep(&mut self, document: Id, layers: Layers) -> Id {
        let id = Id::random();
        self.canvases.insert(Place::canvas(document, id), Sheets::new(layers));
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

impl Content for Sheets {
    // Wires come with Paint's own nodes, in step 6 of the rework.
    fn gives(&self) -> Vec<Given> {
        vec![]
    }
    fn takes(&self) -> Vec<Free> {
        vec![]
    }
    fn receives(&self) -> Vec<(Dot, From)> {
        vec![]
    }
    fn refuses(&self, _into: &Dot, _form: &Form) -> Option<String> {
        Some("Canvases cannot be joined in this version yet".into())
    }
    fn take(&mut self, into: &Dot, _from: &From, _form: &Form) -> Dot {
        into.clone()
    }
    fn follow(&mut self, _into: &Dot, _from: &From) {}
    fn lose(&mut self, _into: &Dot) -> Option<Lost> {
        None
    }
    fn give_back(&mut self, _lost: Lost) {}
    fn shows(&self, _dot: &Dot, _received: &[(Dot, Arc<dyn Thing>)]) -> Option<Arc<dyn Thing>> {
        None
    }
    fn version(&self) -> u64 {
        0
    }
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
        self.take(document, light);
    }
    fn open(&mut self, document: Id, loaded: Loaded) {
        self.take(document, loaded);
    }
    fn copy(&self, document: Id) -> Loaded {
        // The pixels are shared, so this costs almost nothing. The board is put in when it is written.
        let Some(rest) = self.drawings.get(&document) else { return Box::new(()) };
        let own = self.canvases.iter().filter(|(canvas, _)| canvas.document == document);
        let canvases = own.map(|(canvas, sheet)| (canvas.item.id(), sheet.painting.settled().clone())).collect();
        Box::new(Work { drawing: Drawing { canvases, ..rest.drawing.clone() }, saved: rest.saved.clone() })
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
        self.drawings.insert(document, Rest { drawing, saved: Arc::default() });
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
        self.work(ui.ctx(), canvas, sheet, kiln);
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
        self.cursor(ui.ctx(), canvas, sheet, kiln);
    }

    fn panels(&mut self, ui: &mut Ui, canvas: Option<Place>, kiln: &mut Requests) -> Rect {
        let (ctx, now) = (ui.ctx().clone(), ui.input(|i| i.time));
        self.kit.settle(hear::is_held(&ctx, &ACTIONS, PICKER), now, ctx.viewport_id());
        self.remember(ui, kiln);
        self.bars(ui, kiln);
        self.docks(ui, canvas, kiln)
    }

    fn run(&mut self, action: &'static Action, canvas: Option<Place>, kiln: &mut Requests) {
        match action.id {
            BRUSH => self.take_tool(Tool::Brush),
            ERASER => self.take_tool(Tool::Eraser),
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
        if let (Some(sheet), Some(layers)) = (self.canvases.get_mut(&canvas), held.downcast_mut::<Layers>()) {
            sheet.painting.turn(layers);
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
