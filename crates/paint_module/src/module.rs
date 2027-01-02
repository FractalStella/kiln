//! Paint while a project is open: all its drawings, and how their canvases look on the big canvas.
use crate::actions::{
    ACTIONS, ADD_RULERS, BIGGER, CLEAR_GUIDES, CLEAR_RULERS, DELETE, DESELECT, FIFTEEN_BITS, HARD_PIXELS, MIX_LIGHT, OF_LAYERS, OPACITY,
    OUTLINE, PICKER, SMALLER, SNAP_TO_PALETTE, SWAP, SYMMETRY, TRANSFORM, filter_kind,
};
use crate::aids::Aids;
use crate::boxing::Boxed;
use crate::cropping::Frame;
use crate::deleted::{Deleted, Restored};
use crate::drawing_rulers::Picked;
use crate::files::Work;
use crate::filtering::{Filtering, LastSettings};
use crate::hand::{Does, Drag, Hold};
use crate::kit::{Kit, Tool};
use crate::new_canvas::{Asked, NewCanvas, Wanted};
use crate::node_faces::Faces;
use crate::notes::{Seen, Written};
use crate::own::Own;
use crate::palette_acts::{PaletteWas, Waits};
use crate::panels::brushes::BrushList;
use crate::panels::layers::LayerList;
use crate::panels::palettes::PaletteList;
use crate::points::Points;
use crate::resizing::Resizing;
use crate::results::Kept;
use crate::scribbling::Works;
use crate::select_acts::{Copied, NO_CANVAS};
use crate::selecting::{Floating, Polygon};
use crate::stock::Stock;
use crate::wires::Out;
use egui::epaint::Vertex;
use egui::{
    ColorImage, Context, Key, KeyboardShortcut, Mesh, Painter, Pos2, Rect, TextureHandle, TextureId, TextureOptions, Ui, Vec2, ViewportId,
    pos2, vec2,
};
use kiln_base::blend::BlendSpace;
use kiln_commands::{Action, Fixed, hear};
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
use kiln_window::{Answer, Arranged, Level, Loaded, Module, New, Now, Requests, folders_of};
use kiln_work::board::{Settings, Sheet};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

/// The widest bleed and margin of a page, in millimetres.
pub(crate) const MOST_MM: f32 = 50.0;
/// The id of the part "New canvas".
pub(crate) const CANVAS: &str = "canvas";
/// The id of the part "Deleted canvas", which brings one back.
pub(crate) const DELETED: &str = "deleted";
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
    /// The mask of that layer is painted on, and not its pixels.
    pub on_mask: bool,
    /// The canvas shows that mask alone, in grey.
    pub mask_alone: bool,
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
    /// The piece that lies where it was carried to last.
    pub floating: Option<Floating>,
    /// What stands on the board of it, for when it is deleted.
    about: Canvas,
    /// What the user calls it.
    pub called: String,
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
            on_mask: false,
            mask_alone: false,
            picked: BTreeSet::new(),
            folded: BTreeSet::new(),
            alone: None,
            slides: None,
            made: Made::default(),
            last: None,
            source: None,
            far: None,
            dpi,
            floating: None,
            about: Canvas::default(),
            called: String::new(),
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
pub(crate) struct Rest {
    pub drawing: Drawing,
    saved: Arc<Saved>,
    kept: Arc<Kept>,
}

/// The module.
pub(crate) struct Paint {
    pub ctx: Context,
    pub canvases: BTreeMap<Place, Sheets>,
    pub drawings: BTreeMap<Id, Rest>,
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
    /// The box that transforms something, the corners of a polygon, and the frame to crop to, as long as they are there.
    pub boxed: Option<Boxed>,
    pub palette_list: PaletteList,
    /// The colour of a palette that is being dragged.
    pub palette_waits: Option<(ViewportId, Waits)>,
    /// The filter that is open.
    pub filtering: Option<Filtering>,
    pub last_filters: LastSettings,
    /// The window where one was closed just now, which puts its panel away.
    pub filter_ended: Option<ViewportId>,
    /// The panels that were in sight before its panel came.
    pub filter_covers: Vec<&'static str>,
    /// The colours of flats layers that are being worked out.
    pub flats: Works,
    pub polygon: Option<Polygon>,
    pub frame: Option<Frame>,
    /// The window for another size of the canvas, while it is open.
    pub resizing: Option<Resizing>,
    /// What was copied, and the canvases that were deleted.
    pub copied: Copied,
    pub deleted: Deleted,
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
            boxed: None,
            palette_list: PaletteList::default(),
            palette_waits: None,
            filtering: None,
            last_filters: LastSettings::new(),
            filter_ended: None,
            filter_covers: vec![],
            flats: Works::default(),
            polygon: None,
            frame: None,
            resizing: None,
            copied: Copied::default(),
            deleted: Deleted::default(),
            hold: None,
            key_down: None,
        }
    }

    /// Puts a drawing in the place of what was there of it.
    fn take(&mut self, id: Id, loaded: Loaded, is_open: bool) {
        let Ok(work) = loaded.downcast::<Work>() else { return };
        let Work { mut drawing, saved, kept } = *work;
        self.drag.take_if(|drag| drag.canvas.document == id);
        self.boxed.take_if(|boxed| boxed.canvas.document == id);
        self.polygon.take_if(|polygon| polygon.canvas.document == id);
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

    pub(crate) fn layers(&self, canvas: Place) -> Option<&Layers> {
        self.canvases.get(&canvas).map(|sheet| sheet.painting.layers())
    }

    /// Keeps a new canvas.
    fn keep(&mut self, document: Id, wanted: &Wanted) -> Id {
        self.keep_layers(document, wanted.layers(), &on_board("", wanted))
    }

    /// Keeps these layers as a new canvas.
    pub(crate) fn keep_layers(&mut self, document: Id, layers: Layers, canvas: &Canvas) -> Id {
        let id = Id::random();
        self.canvases.insert(Place::canvas(document, id), Sheets::new(layers, dpi_of(canvas), true));
        id
    }

    /// Takes another tool, which applies the box of a transform.
    pub(crate) fn take_tool(&mut self, tool: Tool, kiln: &mut Requests) {
        self.apply_box(kiln);
        (self.polygon, self.frame) = (None, self.frame.take().filter(|_| tool == Tool::Crop));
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

impl Paint {
    /// Keeps what stands on the boards of the canvases, as one that is deleted is no longer there.
    fn look_at_boards(&mut self, kiln: &Requests) {
        let Some(boards) = kiln.boards() else { return };
        for (place, sheets) in &mut self.canvases {
            let canvas = boards.get(&place.document).and_then(|board| board.canvases.get(&place.item.id()));
            if let Some(canvas) = canvas.filter(|canvas| sheets.about != **canvas) {
                sheets.about.clone_from(canvas);
            }
            if let Some(name) = kiln.name(*place) {
                sheets.called = name;
            }
        }
    }

    /// Esc lets go of what was begun, and then of what is selected. Enter closes a polygon.
    fn end_by_key(&mut self, ctx: &Context, canvas: Place, kiln: &mut Requests) {
        let has_polygon = self.polygon.as_ref().is_some_and(|polygon| polygon.canvas == canvas);
        if has_polygon && keyboard::pressed(ctx, Key::Enter) {
            if let Err(why) = self.close_polygon() {
                kiln.say(Level::Info, why);
            }
            return self.give_steps(canvas, kiln);
        }
        if !keyboard::pressed(ctx, Key::Escape) {
            return;
        }
        if self.arms_mirror.take().is_some() || self.polygon.take().is_some() || self.drop_stroke(canvas) {
            return;
        }
        let has_selection = self.canvases.get(&canvas).is_some_and(|sheets| sheets.painting.selection().is_some());
        if has_selection && self.kit.tool().selects() {
            self.select_action(DESELECT, canvas, kiln);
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
        if self.boxed_on(canvas) {
            self.cancel_box();
        }
        if self.filters_on(canvas) {
            self.cancel_filter();
        }
        self.polygon.take_if(|polygon| polygon.canvas == canvas);
        self.drag.take_if(|drag| drag.canvas == canvas);
        let sheet = self.canvases.remove(&canvas)?;
        let layers = sheet.painting.layers();
        // All of it goes with the canvas: nothing else has its pixels.
        let bytes = layers.bytes_beside(&Layers::blank(layers.size(), [0; 4]));
        self.deleted.keep(canvas, &sheet.called, sheet.about.clone(), layers.clone());
        Some(Lost { bytes, held: Box::new(sheet) })
    }
    fn give_back(&mut self, canvas: Place, lost: Lost) {
        if let Ok(sheet) = lost.held.downcast::<Sheets>() {
            self.canvases.insert(canvas, *sheet);
            self.deleted.is_back(canvas);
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
        if matches!(new, New::Part(DELETED, _)) {
            self.ask_deleted();
            return true;
        }
        let is_drawing = !matches!(new, New::Part(..));
        self.asking = Some(NewCanvas::new(is_drawing, "", folders_of(&self.ctx).as_ref()));
        true
    }
    fn asks(&mut self, ctx: &Context, new: New, kiln: &mut Requests) -> Answer {
        if matches!(new, New::Part(DELETED, _)) {
            return self.asks_deleted(ctx, kiln);
        }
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
        let form = match form.downcast::<Restored>() {
            Ok(restored) => return Some(self.put_back(document, *restored)),
            Err(form) => form,
        };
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
        self.go_on_with_flats(ui.ctx(), canvas, kiln);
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
        let is_sharp = sheet.view.zoom >= SHARP || self.layout(canvas.document).hard_pixels;
        let Some(mut layers) = self.shown_layers(canvas).cloned() else { return };
        let alone = self.canvases.get(&canvas).filter(|sheets| sheets.mask_alone && sheets.is_on_mask()).and_then(Sheets::layer);
        if let Some(mask) = alone.and_then(|id| layers.mask_alone(id)) {
            layers = mask;
        }
        let wave = layers.moves().then(|| {
            let length = f64::from(wiggle::PICTURE_MS) / 1000.0;
            ui.ctx().request_repaint_after(Duration::from_millis(wiggle::PICTURE_MS.into()));
            ((now / length) as u64 % u64::from(wiggle::PICTURES)) as u8
        });
        let (view, last) = self.views.entry(canvas).or_default();
        *last = now;
        let picture = view.show(ui.ctx(), &layers, wave, is_sharp);
        let size = Vec2::from(layers.size().map(|side| side as f32));
        let around = if self.aids.repeated && sheet.is_full { -1..=1 } else { 0..=0 };
        for (x, y) in around.clone().flat_map(|x| around.clone().map(move |y| (x, y))) {
            let part = Rect::from_min_size(Pos2::ZERO, size).translate(vec2(x as f32, y as f32) * size);
            ui.painter().add(on_corners(picture, sheet.view.corners(part), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))));
        }
        self.draw_aids(ui, canvas, sheet);
        self.draw_box(ui, canvas, sheet);
        self.draw_scribbles(ui, canvas, sheet);
        self.draw_selection(ui, canvas, sheet);
        self.draw_frame(ui, canvas, sheet);
        self.draw_transform(ui, canvas, sheet);
        self.selection_bar(ui, canvas, sheet, kiln);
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
        self.look_at_boards(kiln);
        self.deleted.go_on(&ctx, kiln);
        self.tidy_frame(canvas, ctx.viewport_id());
        // Whoever goes into another canvas is done with the box in this one.
        if self.boxed.as_ref().is_some_and(|boxed| boxed.window == ctx.viewport_id() && Some(boxed.canvas) != canvas) {
            self.apply_box(kiln);
        }
        if canvas.is_some_and(|canvas| self.boxed_on(canvas)) && !keyboard::is_taken(&ctx) && Fixed::Redo.pressed(&ctx) {
            self.step_box(false);
        }
        self.go_on_filtering(&ctx, canvas, kiln);
        self.hear_clipboard(&ctx, canvas, kiln);
        self.remember(ui, kiln);
        self.follow_recoloured(canvas);
        self.bars(ui, canvas, kiln);
        if let Some(canvas) = canvas {
            self.end_by_key(&ctx, canvas, kiln);
        }
        if self.resizing.as_ref().is_some_and(|resizing| resizing.window == ctx.viewport_id()) {
            self.resize_window(&ctx, kiln);
        }
        // It went with its window.
        let is_gone = |window: ViewportId| !ctx.input(|i| i.raw.viewports.contains_key(&window));
        self.resizing.take_if(|resizing| is_gone(resizing.window));
        if self.filtering.as_ref().is_some_and(|open| is_gone(open.window)) {
            self.cancel_filter();
        }
        let free = self.docks(ui, canvas, kiln);
        // Another window does not know of the button that is down.
        let is_over = |window| is_gone(window) || window == ctx.viewport_id() && !ctx.input(|i| i.pointer.any_down());
        if self.palette_waits.as_ref().is_some_and(|(window, _)| is_over(*window)) {
            self.settle_palette(kiln);
        }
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
            return self.take_tool(tool, kiln);
        }
        if let Some(on) = self.aids.switch(action.id) {
            *on = !*on;
            return;
        }
        // What changes the canvas comes after the box. The brush has nothing to do with it.
        if ![SMALLER, BIGGER, SWAP, TRANSFORM].contains(&action.id) && !action.id.starts_with(OPACITY) {
            self.apply_box(kiln);
            // Another filter takes its place without a word.
            if filter_kind(action.id).is_none() {
                self.drop_filter(kiln);
            }
        }
        match action.id {
            OUTLINE => {
                if self.kit.tool() == Tool::Shape {
                    self.kit.plain.ellipse = !self.kit.plain.ellipse;
                }
                self.take_tool(Tool::Shape, kiln);
            }
            DELETE if self.picked_ruler(canvas).is_some() => {
                self.picked_ruler(canvas).into_iter().for_each(|picked| self.delete_ruler(picked));
            }
            SYMMETRY => canvas.into_iter().for_each(|canvas| self.switch_symmetry(canvas, kiln)),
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
            MIX_LIGHT => {
                if let Some(sheets) = canvas.and_then(|canvas| self.canvases.get_mut(&canvas)) {
                    sheets.painting.change(true, |layers| {
                        layers.space = if layers.space == BlendSpace::Linear { BlendSpace::Gamma } else { BlendSpace::Linear };
                    });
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
                } else if let Some(canvas) = canvas
                    && !self.filter_action(id, canvas, kiln)
                    && !self.select_action(id, canvas, kiln)
                {
                    self.layer_action(id, canvas, kiln);
                }
            }
        }
    }

    fn now(&self, action: &str, canvas: Option<Place>) -> Now {
        if OF_LAYERS.contains(&action) {
            return Now { on: None, off: canvas.is_none().then(|| NO_CANVAS.into()) };
        }
        if filter_kind(action).is_some() || [FIFTEEN_BITS, SNAP_TO_PALETTE].contains(&action) {
            return Now { on: None, off: canvas.is_none().then(|| NO_CANVAS.into()) };
        }
        let in_canvas = || canvas.is_none().then(|| NO_CANVAS.into());
        match action {
            DELETE => {
                let has_selection = canvas.and_then(|canvas| self.canvases.get(&canvas)?.painting.selection()).is_some();
                let off = self.over_layers.is_some() || self.picked_ruler(canvas).is_none() && !has_selection;
                return Now { on: None, off: off.then(|| "Select something, or click a handle of a drawing ruler first".into()) };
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
            MIX_LIGHT => {
                let on = canvas.and_then(|canvas| self.layers(canvas)).map(|layers| layers.space == BlendSpace::Linear);
                return Now { on, off: in_canvas() };
            }
            _ if ADD_RULERS.iter().any(|row| row.0 == action) => return Now { on: None, off: in_canvas() },
            HARD_PIXELS => {
                return Now { on: canvas.map(|canvas| self.layout(canvas.document).hard_pixels), off: in_canvas() };
            }
            _ => {}
        }
        if action == TRANSFORM && canvas.is_some_and(|canvas| self.boxed_on(canvas)) {
            return Now { on: None, off: Some("Its box is there already".into()) };
        }
        if let Some(now) = self.select_now(action, canvas) {
            return now;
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

    fn keeps_keys(&self, ctx: &Context) -> bool {
        // What was taken back in the box comes back there, and not in the canvas.
        let is_here = self.boxed.as_ref().is_some_and(|boxed| boxed.window == ctx.viewport_id());
        let is_redo = |key: &KeyboardShortcut| ctx.input(|i| i.key_pressed(key.logical_key) && i.modifiers.matches_exact(key.modifiers));
        is_here && !keyboard::is_taken(ctx) && Fixed::Redo.action().own_keys().any(|key| is_redo(&key))
    }

    fn cancel(&mut self, canvas: Place) -> bool {
        // A stroke that is drawn meanwhile goes first.
        if self.filters_on(canvas) {
            if !self.drop_stroke(canvas) {
                self.cancel_filter();
            }
            return true;
        }
        if self.boxed_on(canvas) {
            self.step_box(true);
            return true;
        }
        if let Some(polygon) = self.polygon.as_mut().filter(|polygon| polygon.canvas == canvas) {
            polygon.points.pop();
            self.polygon.take_if(|polygon| polygon.points.is_empty());
            return true;
        }
        if self.frame.take_if(|frame| frame.canvas == canvas).is_some() {
            return true;
        }
        self.drop_stroke(canvas)
    }

    fn finish(&mut self, kiln: &mut Requests) {
        self.end_all(kiln);
        self.deleted.go_on(&self.ctx.clone(), kiln);
        self.write_notes(kiln);
    }

    fn turn(&mut self, canvas: Place, held: &mut Loaded, _redo: bool) {
        if self.boxed_on(canvas) {
            self.cancel_box();
        }
        if self.filters_on(canvas) {
            self.cancel_filter();
        }
        self.polygon.take_if(|polygon| polygon.canvas == canvas);
        if let (Some(sheet), Some(held)) = (self.canvases.get_mut(&canvas), held.downcast_mut::<Held>()) {
            sheet.painting.turn(held);
        } else if let (Some(rest), Some(held)) = (self.drawings.get_mut(&canvas.document), held.downcast_mut::<Layout>()) {
            let now = rest.drawing.layout();
            rest.drawing.set_layout(std::mem::replace(held, now));
        } else if let (Some(rest), Some(PaletteWas(was))) = (self.drawings.get_mut(&canvas.document), held.downcast_mut()) {
            std::mem::swap(&mut rest.drawing.palette, was);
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
