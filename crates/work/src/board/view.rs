//! The state of the big canvas, and one frame of it.
use super::add::Adding;
use super::comments::Typing;
use super::laid::{Laid, LaidItem, Owner, Setup};
use super::moving::Moving;
use super::pull::Pull;
use super::stands::{Stands, things_of};
use super::{ACTIONS, Desk, Face, Offer, Offered, Templating, Thing, actions};
use crate::Canvas;
use crate::canvas::{SelectBox, View, grid};
use crate::hand::rests;
use egui::emath::TSTransform;
use egui::{Key, LayerId, Modifiers, PointerButton, Pos2, Rect, Response, Sense, Ui, UiBuilder, Vec2, pos2, vec2};
use kiln_controls::{Button, by_hand, keyboard, message};
use kiln_look::Icon;
use kiln_look::colours::{BACKGROUND, BAR, SEPARATOR, SHADOW, TEXT, WARNING, faded};
use kiln_look::sizes::{BORDER, CONTROL, ICON_BUTTON, ROUND, gap, text};
use kiln_nodes::board::{Board, Item, Place};
use kiln_nodes::follow::State;
use kiln_nodes::id::Id;
use kiln_nodes::steps::Change;
use kiln_nodes::templates::Template;
use kiln_nodes::wires::{Refused, Wire};
use kiln_undo::Step;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::hash::Hash;
use std::path::PathBuf;
use std::sync::Arc;

/// The squares behind everything, and how far apart they are on screen at least.
const SQUARE: f32 = 32.0;
const SQUARE_LEAST: f32 = 20.0;
/// This near the edge, something that is dragged moves the view along, faster the nearer it is.
const EDGE: f32 = 44.0;
const EDGE_SPEED: f32 = 900.0;
/// How dark everything is beside the canvas in focus.
const DIM: u8 = 150;
/// How long a reason stays, in seconds.
const TOLD: f64 = 8.0;
/// How wide a reason gets before it goes on in the next line.
const TOLD_WIDTH: f32 = 320.0;

/// What happened in a frame.
#[derive(Default)]
#[must_use = "a change that is not kept cannot be undone"]
pub struct Done {
    /// What was finished, each one step of undo for the history of the boards, with its name.
    pub steps: Vec<(String, Change)>,
    /// What the user wants with a template. Each is a file, so the program does it.
    pub template: Option<Templating>,
    /// An offer of the program that was picked in the add menu.
    pub offered: Option<Offered>,
    /// The key of the module whose group was pressed, or something in it.
    pub module: Option<String>,
}

/// A change that goes on, such as a slider that is being dragged. It is made anew in every frame, so it stays one step.
struct Doing {
    name: String,
    /// What is changed, so that the next change is not taken for the same one.
    what: String,
    change: Change,
}

/// Why something was not done.
struct Told {
    words: String,
    /// What the user may want to see.
    about: Vec<Place>,
    since: f64,
}

/// A canvas that fills the work area, with a zoom of its own: the board is as it was when it ends.
struct Full {
    place: Place,
    canvas: Canvas,
}

/// The big canvas. The program keeps it.
pub struct BoardView {
    canvas: Canvas,
    /// What is picked.
    pub picked: BTreeSet<Thing>,
    /// The closed groups, by their document and id. Kept on this computer, not in the project.
    pub closed: BTreeSet<(Id, Id)>,
    /// The templates that the add menu offers, with their files.
    pub templates: Arc<Vec<(PathBuf, Template)>>,
    /// The document on whose board the others stand: the project. None when they only stand side by side.
    pub project: Option<Id>,
    /// What the program puts in the add menu.
    pub offers: Vec<Offer>,
    /// The canvas in full screen is all there is, such as a drawing that is in no project: nothing leads back to the board.
    pub alone: bool,
    /// The canvas that the user is in.
    pub(super) open: Option<Place>,
    /// The last thing that was pressed was that canvas, and not the board.
    pub(super) in_hand: bool,
    full: Option<Full>,
    /// The canvases that are shown as in a mirror, to see mistakes. Nothing of it is saved.
    pub(super) flipped: BTreeSet<Place>,
    pub(super) focus: Option<Place>,
    pub(super) pull: Option<Pull>,
    pub(super) moving: Option<Moving>,
    pub(super) select: SelectBox,
    /// The wire whose menu is open.
    pub(super) on_wire: Option<Wire>,
    pub(super) adding: Option<Adding>,
    /// The module asked for the menu.
    pub(super) asks_add: bool,
    /// What `run` was asked, for the next frame.
    pub(super) asked: Vec<&'static str>,
    /// Whether the keys were for the board in the last frame, and not for what is drawn in a canvas.
    pub(super) takes_keys: bool,
    /// The group of a module is picked: it has no group round it, and stays.
    pub(super) picked_module: bool,
    /// The document with a frame of its own of which everything is picked, and nothing else.
    pub(super) picked_document: Option<Id>,
    pub(super) typing: Option<Typing>,
    doing: Option<Doing>,
    told: Option<Told>,
    done: Done,
    /// Everything that was drawn in a layer of its own in the last frame, and in this one.
    layers: HashSet<LayerId>,
    new_layers: HashSet<LayerId>,
    /// Where everything was in the last frame, on the board.
    bounds: Option<Rect>,
    shown: BTreeMap<Place, Rect>,
    /// What was in sight in the last frame.
    in_sight: Vec<Place>,
    /// Shows this part of the board in the next frame.
    wanted: Option<Want>,
    /// The work area in the last frame, and the window it was in.
    rect: Option<(Rect, Rect)>,
}

/// What to bring in sight.
enum Want {
    Picked,
    /// Moves only when it is not in sight.
    Place(Place),
    /// Fills the work area with it.
    Thing(Thing),
}

/// What all parts of a frame need to know.
pub(super) struct Frame<'a> {
    pub id: egui::Id,
    pub view: View,
    /// What is in sight on screen.
    pub area: Rect,
    /// The pointer, when it is on the board and not on something above it.
    pub pointer: Option<Pos2>,
    /// The hand moves the view, so nothing else feels the pointer.
    pub moves_view: bool,
    pub laid: Laid,
    pub states: &'a BTreeMap<Place, State>,
    /// The canvas in focus. A button can change it in the middle of a frame.
    pub focus: Option<Place>,
}

impl Default for BoardView {
    fn default() -> Self {
        Self::new()
    }
}

impl BoardView {
    /// It opens with everything in sight.
    pub fn new() -> Self {
        BoardView {
            canvas: Canvas::new().fits_up_to(1.0),
            picked: BTreeSet::new(),
            closed: BTreeSet::new(),
            templates: Arc::default(),
            project: None,
            offers: vec![],
            alone: false,
            open: None,
            in_hand: false,
            full: None,
            flipped: BTreeSet::new(),
            focus: None,
            pull: None,
            moving: None,
            select: SelectBox::default(),
            on_wire: None,
            adding: None,
            asks_add: false,
            asked: vec![],
            takes_keys: false,
            picked_module: false,
            picked_document: None,
            typing: None,
            doing: None,
            told: None,
            done: Done::default(),
            layers: HashSet::new(),
            new_layers: HashSet::new(),
            bounds: None,
            shown: BTreeMap::new(),
            in_sight: vec![],
            wanted: None,
            rect: None,
        }
    }

    /// How far it is zoomed, moved and turned. A canvas in full screen has its own.
    pub fn canvas(&mut self) -> &mut Canvas {
        self.full.as_mut().map_or(&mut self.canvas, |full| &mut full.canvas)
    }
    /// The canvas that the user is in: its module shows its tools and panels.
    pub fn open(&self) -> Option<Place> {
        self.open
    }
    /// The canvas that undo is about: the one that was worked in last. None when the last thing done was on the board.
    pub fn works_in(&self) -> Option<Place> {
        self.open.filter(|_| self.in_hand)
    }
    /// Goes into a canvas, or out of all.
    pub fn go_into(&mut self, canvas: Option<Place>) {
        (self.open, self.in_hand) = (canvas, canvas.is_some());
    }
    /// The canvas that fills the work area.
    pub fn full_screen(&self) -> Option<Place> {
        self.full.as_ref().map(|full| full.place)
    }
    /// Lets a canvas fill the work area, or goes back to where the board was. One that is alone stays.
    pub fn show_full_screen(&mut self, canvas: Option<Place>) {
        if canvas != self.full_screen() && !(self.alone && canvas.is_none()) {
            self.let_go();
            self.full = canvas.map(|place| Full { place, canvas: Canvas::new().fits_up_to(8.0).turns() });
            if canvas.is_some() {
                self.go_into(canvas);
            }
        }
    }
    /// The canvas in focus.
    pub fn focus(&self) -> Option<Place> {
        self.focus
    }
    /// Only this canvas feels the pointer from now on, or everything does again.
    pub fn focus_on(&mut self, canvas: Option<Place>) {
        self.let_go();
        self.focus = canvas;
        if canvas.is_some() {
            self.go_into(canvas);
        }
    }
    /// Shows what is picked, or everything when nothing is.
    pub fn show_picked(&mut self) {
        match &mut self.full {
            Some(full) => full.canvas.fit(),
            None => self.wanted = Some(Want::Picked),
        }
    }
    /// Brings something in sight when it is not.
    pub fn reveal(&mut self, place: Place) {
        self.show_full_screen(None);
        self.wanted = Some(Want::Place(place));
    }
    /// Fills the work area with something, and opens the closed groups that it is in.
    pub fn go_to(&mut self, thing: Thing) {
        self.show_full_screen(None);
        self.wanted = Some(Want::Thing(thing));
    }
    /// Which place of the board is in the middle, and how far it is zoomed: to come back to. None before the first frame.
    pub fn place(&self) -> Option<(Pos2, f32)> {
        self.rect.map(|(rect, _)| self.canvas.view_in(rect)).map(|view| (view.middle, view.zoom))
    }
    /// Goes back to a place.
    pub fn go_back_to(&mut self, (middle, zoom): (Pos2, f32)) {
        self.canvas.put(middle, zoom);
    }
    /// Keeps what the program offers and was picked.
    pub(super) fn offered(&mut self, offered: Offered) {
        self.done.offered = Some(offered);
    }
    /// Where something was on screen in the last frame. What is in a closed group is where the group is.
    pub fn place_of(&self, place: Place) -> Option<Rect> {
        self.shown.get(&place).copied()
    }
    /// The canvases and nodes that were in sight in the last frame: what `Follow::refresh` has to work out.
    pub fn in_sight(&self) -> &[Place] {
        &self.in_sight
    }
    /// Ends the change that is no step yet, and gives it: for a view that goes away in the middle of one.
    pub fn end(&mut self) -> Vec<(String, Change)> {
        self.end_doing();
        std::mem::take(&mut self.done.steps)
    }
    /// The change that is no step yet, by its name: a slider that is still being dragged.
    pub fn unkept(&self) -> Option<&str> {
        self.doing.as_ref().map(|doing| doing.name.as_str())
    }
    /// Takes that change back, for Undo.
    pub fn take_back(&mut self, boards: &mut BTreeMap<Id, Board>, face: &mut dyn Face) {
        if let Some(mut doing) = self.doing.take() {
            doing.change.undo(&mut Desk { boards, face }.whole());
        }
    }

    /// Drops what the hand holds.
    fn let_go(&mut self) {
        (self.pull, self.moving, self.adding, self.typing, self.select) = (None, None, None, None, SelectBox::default());
    }

    /// Notes that a wire was cut, or says why it was not.
    pub(super) fn did_cut(&mut self, ui: &Ui, cut: Result<Change, Refused>) {
        match cut {
            Ok(change) => self.did("Cut wire", change),
            Err(why) => self.refuse(ui, &why),
        }
    }

    /// Keeps a change as a step.
    pub(super) fn did(&mut self, name: impl Into<String>, change: Change) {
        self.end_doing();
        if !change.is_empty() {
            self.in_hand = false;
            self.done.steps.push((name.into(), change));
        }
    }

    /// Changes something again and again, as a slider does, and makes one step of it once the hand rests. `what` tells it
    /// apart from other changes.
    pub(super) fn does(&mut self, desk: &mut Desk, name: &str, what: String, make: impl FnOnce(&mut kiln_nodes::board::Whole) -> Change) {
        match self.doing.take() {
            Some(mut doing) if doing.what == what => doing.change.undo(&mut desk.whole()),
            other => {
                self.doing = other;
                self.end_doing();
            }
        }
        let change = make(&mut desk.whole());
        if !change.is_empty() {
            self.in_hand = false;
            self.doing = Some(Doing { name: name.into(), what, change });
        }
    }

    fn end_doing(&mut self) {
        if let Some(doing) = self.doing.take() {
            self.done.steps.push((doing.name, doing.change));
        }
    }

    /// Asks for a template to be kept or deleted.
    pub(super) fn template(&mut self, wanted: Templating) {
        self.done.template = Some(wanted);
    }

    /// Tells the user why something was not done.
    pub(super) fn refuse(&mut self, ui: &Ui, why: &Refused) {
        let about = if let Refused::InUse { users, .. } = why { users.clone() } else { vec![] };
        self.tell(ui, why.to_string(), about);
    }
    pub(super) fn tell(&mut self, ui: &Ui, words: String, about: Vec<Place>) {
        self.told = Some(Told { words, about, since: ui.input(|i| i.time) });
    }

    /// A layer for something with a scale of its own: places in it are in its own units, from its upper left corner at `at`.
    pub(super) fn layer(&mut self, ui: &mut Ui, frame: &Frame, salt: impl Hash + std::fmt::Debug, at: Pos2, scale: f32) -> Ui {
        let id = frame.id.with(salt);
        let layer = LayerId::new(ui.layer_id().order, id);
        let to_screen = TSTransform::new(at.to_vec2(), scale);
        ui.ctx().set_sublayer(ui.layer_id(), layer);
        ui.ctx().set_transform_layer(layer, to_screen);
        self.new_layers.insert(layer);
        let clip = to_screen.inverse() * frame.area;
        // egui takes the room of a `Ui` for something that covers what is below, so this one has none.
        let mut inside = ui.new_child(UiBuilder::new().layer_id(layer).max_rect(Rect::ZERO).id_salt(id));
        inside.set_clip_rect(clip);
        inside
    }

    /// Fills the room left in `ui` with the boards. `name` is what screen readers call it. `states` says how far each node
    /// is, as `Follow::refresh` gives it.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        name: &str,
        boards: &mut BTreeMap<Id, Board>,
        face: &mut dyn Face,
        states: &BTreeMap<Place, State>,
    ) -> Done {
        let mut desk = Desk { boards, face };
        // As small as its panel: a larger one would run past the edge.
        let size = ui.available_size().max(vec2(CONTROL, CONTROL));
        let rect = ui.allocate_exact_size(size, Sense::hover()).0;
        kiln_look::see_through::cover(ui, rect);
        let id = ui.scope_id().with(("board", name));
        let area = rect.intersect(ui.clip_rect());
        self.forget_gone(&desk);

        let on_top = ui.input(|i| i.pointer.latest_pos()).filter(|p| area.contains(*p));
        let is_own = |layer: LayerId| layer == ui.layer_id() || self.layers.contains(&layer);
        let pointer = on_top.filter(|p| ui.ctx().layer_id_at(*p).is_some_and(is_own));
        self.new_layers.clear();
        if let Some(Full { place, canvas }) = &mut self.full {
            let place = *place;
            let picture = Rect::from_min_size(Pos2::ZERO, desk.face.size(place));
            canvas.flip_to(self.flipped.contains(&place));
            canvas.turns_by_key(actions::is_held(ui.ctx(), actions::BY_HAND));
            let (view, moves_view) = canvas.step(ui, id, rect, picture, pointer.is_some());
            let frame = Frame { id, view, area, pointer, moves_view, laid: Laid::default(), states, focus: None };
            // Delete would be about a canvas that is out of sight.
            self.takes_keys = false;
            self.show_full(ui, &mut desk, &frame, place);
        } else {
            self.show_board(ui, &mut desk, name, (id, rect, area), pointer, states);
        }
        self.layers = std::mem::take(&mut self.new_layers);
        if rests(ui.ctx()) {
            self.end_doing();
        } else if self.doing.is_some() {
            ui.ctx().request_repaint();
        }
        std::mem::take(&mut self.done)
    }

    /// Lets go of what is no longer on a board: another person or an undo can take it away.
    fn forget_gone(&mut self, desk: &Desk) {
        let has = |place: &Place| desk.boards.get(&place.document).is_some_and(|board| board.has(place.item));
        let has_group = |document: &Id, id: &Id| desk.boards.get(document).is_some_and(|board| board.groups.contains_key(id));
        self.picked.retain(|thing| match thing {
            Thing::Item(place) => has(place),
            Thing::Group(document, id) => has_group(document, id),
        });
        self.closed.retain(|(document, id)| has_group(document, id));
        self.open = self.open.filter(has);
        self.focus = self.focus.filter(has);
        self.flipped.retain(has);
        self.full.take_if(|full| !has(&full.place));
        self.moving
            .take_if(|moving| !moving.items().all(|place| has(&place)) || !moving.groups().all(|(document, id)| has_group(&document, &id)));
        self.adding.take_if(|adding| !adding.is_there(desk.boards));
        self.pull.take_if(|pull| !has(&pull.place()));
        self.typing.take_if(|typing| !typing.is_there(desk.boards));
    }

    /// The board with everything on it.
    fn show_board(
        &mut self,
        ui: &mut Ui,
        desk: &mut Desk,
        name: &str,
        (id, rect, area): (egui::Id, Rect, Rect),
        pointer: Option<Pos2>,
        states: &BTreeMap<Place, State>,
    ) {
        // A panel that opens beside the board takes room, and what is on the board stays where it is on the screen.
        let window = ui.ctx().content_rect();
        if let Some((old, _)) = self.rect.replace((rect, window)).filter(|(old, before)| *old != rect && *before == window) {
            self.canvas.slide((rect.center() - old.center()) / self.canvas.zoom());
        }
        let wanted = self.wanted.take();
        let inside = match &wanted {
            Some(Want::Place(place) | Want::Thing(Thing::Item(place))) => Stands::new(desk.boards).round_item(desk.boards, *place),
            Some(Want::Thing(Thing::Group(document, id))) => Stands::new(desk.boards).round(desk.boards, *document, Some(*id)),
            _ => vec![],
        };
        inside.iter().for_each(|group| _ = self.closed.remove(group));
        if self.bounds.is_none() || wanted.is_some() {
            // The first frame has to know where everything is before it can show it.
            let view = View::new(rect, Pos2::ZERO, 1.0);
            let laid = Laid::new(desk, &Setup { view, closed: &self.closed, moving: None, states });
            let on_board = |at: Rect| Rect::from_min_max(view.to_picture(at.min), view.to_picture(at.max));
            self.bounds = laid.bounds().map(on_board);
            match wanted {
                Some(Want::Picked) => {
                    let picked = laid.groups.iter().filter(|group| self.picked.contains(&Thing::Group(group.document, group.id)));
                    let items = laid.shown.iter().filter(|(place, _)| self.picked.contains(&Thing::Item(**place))).map(|(_, at)| *at);
                    match items.chain(picked.map(|group| group.at)).reduce(Rect::union) {
                        Some(all) => self.canvas.show_part(on_board(all)),
                        None => self.canvas.fit(),
                    }
                }
                Some(Want::Place(place)) => {
                    if let Some(at) = laid.shown.get(&place) {
                        self.canvas.reveal(on_board(*at));
                    }
                }
                Some(Want::Thing(Thing::Item(place))) => {
                    if let Some(at) = laid.shown.get(&place) {
                        self.canvas.show_part(on_board(*at));
                    }
                }
                Some(Want::Thing(Thing::Group(document, id))) => {
                    if let Some(group) = laid.groups.iter().find(|group| group.key() == (document, id)) {
                        self.canvas.show_part(on_board(group.at));
                    }
                }
                None => {}
            }
        }
        self.follow_edge(ui, area);
        let all = self.bounds.unwrap_or(Rect::from_min_size(Pos2::ZERO, Vec2::ZERO));
        let (view, moves_view) = self.canvas.step(ui, id, rect, all, pointer.is_some());
        if let Some(moving) = &mut self.moving {
            moving.follow(ui, &view);
        }
        let laid = Laid::new(desk, &Setup { view, closed: &self.closed, moving: self.moving.as_ref(), states });
        if self.moving.is_none() {
            self.bounds = laid.bounds().map(|at| Rect::from_min_max(view.to_picture(at.min), view.to_picture(at.max)));
        }
        let pointer = pointer.filter(|_| !moves_view);
        let mut frame = Frame { id, view, area, pointer, moves_view, laid, states, focus: self.focus };

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, ROUND, BACKGROUND);
        // Zoomed out, every second line goes, again and again.
        let square = SQUARE * (SQUARE_LEAST / (SQUARE * view.zoom)).log2().ceil().max(0.0).exp2();
        let squares = Rect::from_min_max(((view.seen().min / square).floor()) * square, view.seen().max);
        grid(&painter, &view, squares, Vec2::splat(square), faded(TEXT, 8));

        let back = by_hand::at(ui, rect, id.with("back"), Sense::click_and_drag(), name);
        let place = self.map_place(&frame);
        // What lies under the map, or beside the canvas in focus, does not feel the pointer.
        frame.pointer = frame.pointer.filter(|p| frame.focus.is_none() && !place.is_some_and(|map| map.contains(*p)));
        let frame = &frame;

        self.in_sight.clear();
        self.aim_moving(desk, frame);
        self.aim_pull(ui, desk, frame);
        self.show_frames(ui, desk, frame);
        self.show_documents(ui, desk, frame);
        self.show_canvases(ui, desk, frame);
        self.show_wires(ui, desk, frame, &back);
        for item in &frame.laid.canvases {
            self.show_dots(ui, desk, frame, Owner::Item(item.place), (Pos2::ZERO, 1.0));
        }
        self.show_comments(ui, desk, frame);
        self.show_boxes(ui, desk, frame);
        self.show_cards(ui, desk, frame);
        self.show_modules(ui, desk, frame);
        self.show_above(ui, desk, frame, place);
        if frame.laid.shown.is_empty() && frame.laid.groups.is_empty() && self.adding.is_none() && self.typing.is_none() {
            let card = message::Card::empty("Nothing here yet", "Everything you add stands here, and wires join it");
            let mut middle = ui.new_child(UiBuilder::new().max_rect(area).id_salt("nothing"));
            self.asks_add |= card.action_with_icon(Icon::Plus, "Add").show(&mut middle, area).is_some();
        }

        self.empty_board(ui, frame, &back);
        self.move_things(ui, desk, frame);
        self.pull_wire(ui, desk, frame);
        self.do_asked(ui, desk, frame);
        self.show_adding(ui, desk, frame);
        self.press_module(ui, desk, frame);
        self.shown = frame.laid.shown.iter().map(|(place, at)| (*place, *at)).collect();
    }

    /// What lies over everything: the map, the name that is typed, the dark beside the canvas in focus, and reasons.
    fn show_above(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame, map: Option<Rect>) {
        let mut above = self.layer(ui, frame, "above", Pos2::ZERO, 1.0);
        ui.ctx().move_to_top(above.layer_id());
        self.draw_pull(&above, frame);
        self.type_name(&mut above, desk, frame);
        if let Some(at) = map
            && frame.focus.is_none()
            && let Some(to) = self.show_map(&above, frame, at)
        {
            self.canvas.go_to(to);
            ui.ctx().request_repaint();
        }
        if let Some(place) = frame.focus {
            self.dim_beside(&mut above, desk, frame, place);
        }
        self.view_buttons(&mut above, frame);
        self.show_told(&mut above, frame);
        if frame.moves_view {
            // What moves the view presses nothing.
            by_hand::at(&above, frame.area, frame.id.with("cover"), Sense::click_and_drag(), "The view is moved");
        }
    }

    /// Everything but the canvas in focus is dark and deaf. That one is drawn over it, so that nothing lies on it either.
    fn dim_beside(&mut self, above: &mut Ui, desk: &mut Desk, frame: &Frame, place: Place) {
        let Some(at) = frame.laid.shown.get(&place).copied() else { return };
        above.painter().rect_filled(frame.area, 0.0, faded(SHADOW, DIM));
        by_hand::at(above, frame.area, frame.id.with("beside"), Sense::click_and_drag(), "Beside the canvas in focus");
        self.show_canvas(above, desk, frame, place, at);
        self.show_name(above, desk, frame, place, at, &mut vec![]);
    }

    /// Why something was not done, at the foot of the board, with a way to what it is about.
    fn show_told(&mut self, above: &mut Ui, frame: &Frame) {
        let Some(told) = &self.told else { return };
        let left = TOLD - (above.input(|i| i.time) - told.since);
        if left <= 0.0 {
            self.told = None;
            return;
        }
        above.ctx().request_repaint_after_secs(left as f32);
        let font = egui::FontId::proportional(text::BODY);
        let words =
            above.painter().layout(told.words.clone(), font, TEXT, TOLD_WIDTH.min(frame.area.width() - 2.0 * gap::XXL).max(CONTROL));
        let has_button = !told.about.is_empty();
        let button = if has_button { kiln_controls::button::width(above, "Go there") + gap::L } else { 0.0 };
        let size = words.size() + vec2(3.0 * gap::L + button + ICON_BUTTON, 2.0 * gap::M);
        let at = Rect::from_center_size(pos2(frame.area.center().x, frame.area.bottom() - gap::XXL - size.y * 0.5), size);
        above.painter().rect(at, ROUND, BAR, egui::Stroke::new(BORDER, SEPARATOR), egui::StrokeKind::Inside);
        above.painter().rect_filled(at.with_max_x(at.left() + gap::XS), ROUND, WARNING);
        let hit = by_hand::at(above, at, frame.id.with("told"), Sense::click(), &told.words);
        above.painter().galley(pos2(at.left() + gap::L, at.center().y - words.size().y * 0.5), words, TEXT);
        let close = Rect::from_center_size(pos2(at.right() - gap::S - ICON_BUTTON * 0.5, at.center().y), Vec2::splat(ICON_BUTTON));
        let mut ends = hit.clicked() || above.place(close, |ui: &mut Ui| Button::icon(Icon::Close, "Close").small().show(ui)).clicked();
        if let Some(place) = told.about.first().copied() {
            let room = Rect::from_min_size(pos2(close.left() - gap::S - button, at.center().y - CONTROL * 0.5), vec2(button, CONTROL));
            if above.place(room, |ui: &mut Ui| Button::new("Go there").show(ui)).clicked() {
                self.picked = [Thing::Item(place)].into();
                self.reveal(place);
                ends = true;
            }
        }
        if ends {
            self.told = None;
        }
    }

    /// Clicks and the selection box on the empty board.
    fn empty_board(&mut self, ui: &Ui, frame: &Frame, back: &Response) {
        let adds = adds(ui);
        if (back.clicked() || back.drag_started_by(PointerButton::Primary)) && !frame.moves_view {
            self.in_hand = false;
            if !adds {
                self.picked.clear();
            }
        }
        if back.secondary_clicked()
            && self.on_wire.is_none()
            && let Some(at) = frame.pointer
        {
            self.adding = Some(Adding::at(at, &frame.view));
        }
        if !frame.moves_view
            && back.drag_started_by(PointerButton::Primary)
            && let Some(from) = crate::hand::drag_start(back)
        {
            self.select.start(frame.view.to_picture(from), adds);
        }
        let Some((covered, _)) = self.select.show(ui, &ui.painter_at(frame.area), &frame.view) else { return };
        let covered = frame.view.part_to_screen(covered);
        let laid = &frame.laid;
        // A canvas has to be all in it, or a box beside a large one would take it along. So does the frame of a group.
        let canvases = laid.canvases.iter().filter(|item| covered.contains_rect(item.at)).map(|item| Thing::Item(item.place));
        let nodes = laid.nodes.iter().filter(|node| covered.intersects(node.at)).map(|node| Thing::Item(node.place));
        let comments = laid.comments.iter().filter(|item| covered.intersects(item.at)).map(|item| Thing::Item(item.place));
        let boxes = laid.groups.iter().filter(|group| group.is_closed && covered.intersects(group.at));
        self.picked.extend(canvases.chain(nodes).chain(comments).chain(boxes.map(|group| Thing::Group(group.document, group.id))));
    }

    /// Picks one thing, or with Shift puts it in or takes it out. The board is worked on from then on.
    pub(super) fn pick(&mut self, thing: Thing, adds: bool) {
        self.in_hand = false;
        if !adds {
            self.picked = [thing].into();
        } else if !self.picked.remove(&thing) {
            self.picked.insert(thing);
        }
    }

    /// Selecting, and the beginning of a drag and of a menu, the same for everything that can be picked.
    pub(super) fn use_thing(&mut self, ui: &Ui, desk: &Desk, frame: &Frame, thing: Thing, hit: &Response) {
        if frame.moves_view {
            return;
        }
        let starts = hit.drag_started_by(PointerButton::Primary);
        if hit.clicked() {
            self.pick(thing, adds(ui));
        } else if (starts || hit.secondary_clicked()) && !self.picked.contains(&thing) {
            self.pick(thing, starts && adds(ui));
        }
        if starts {
            self.begin_moving(ui, desk, frame);
        }
    }

    /// Begins to drag what is picked.
    pub(super) fn begin_moving(&mut self, ui: &Ui, desk: &Desk, frame: &Frame) {
        self.in_hand = false;
        self.moving = Moving::begin(ui, desk, &frame.view, &self.picked, self.picked_items(desk));
    }

    /// Moves the view while something is dragged at its edge.
    fn follow_edge(&mut self, ui: &Ui, area: Rect) {
        if self.pull.is_none() && self.moving.is_none() && !self.select.is_open() {
            return;
        }
        let Some(at) = ui.input(|i| i.pointer.latest_pos()) else { return };
        let speed = |at: f32, low: f32, high: f32| {
            // A small area would have no middle left.
            let edge = EDGE.min((high - low) * 0.25).max(1.0);
            let into = ((at - (high - edge)) / edge).max(0.0) - ((low + edge - at) / edge).max(0.0);
            into.clamp(-1.0, 1.0)
        };
        let speed = vec2(speed(at.x, area.left(), area.right()), speed(at.y, area.top(), area.bottom())) * EDGE_SPEED;
        if speed != Vec2::ZERO {
            let time = ui.input(|i| i.stable_dt).min(0.05);
            self.canvas.slide(speed * time / self.canvas.zoom());
            ui.ctx().request_repaint();
        }
    }

    /// Notes the module in whose group something was pressed.
    fn press_module(&mut self, ui: &Ui, desk: &Desk, frame: &Frame) {
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        let Some(at) = frame.pointer.filter(|_| pressed) else { return };
        let module = |document: Id, id: Id| desk.boards.get(&document)?.groups.get(&id)?.module.clone();
        let mut groups = frame.laid.groups.iter().filter(|group| group.at.contains(at));
        self.done.module = groups.find_map(|group| module(group.document, group.id));
    }

    /// Does what `run` was asked, and finds out whose keys the next ones are.
    fn do_asked(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame) {
        let in_canvas = |p: Pos2| frame.laid.canvases.iter().any(|item| Some(item.place) == self.open && item.at.contains(p));
        let is_over = frame.pointer.is_some_and(|p| !self.picked.is_empty() || !in_canvas(p));
        let is_busy = self.typing.is_some() || self.pull.is_some() || self.moving.is_some() || frame.focus.is_some();
        self.takes_keys = is_over && !is_busy;
        let is_module = |thing: &Thing| {
            let Thing::Group(document, id) = thing else { return false };
            desk.boards.get(document).and_then(|board| board.groups.get(id)).is_some_and(|group| group.module.is_some())
        };
        self.picked_module = self.picked.iter().any(is_module);
        let is_picked = |document: &&LaidItem| things_of(desk.boards, document.place).collect::<BTreeSet<_>>() == self.picked;
        self.picked_document = frame.laid.documents.iter().find(is_picked).map(|document| document.place.item.id());
        let asked = std::mem::take(&mut self.asked);
        if is_busy {
            return;
        }
        for action in asked {
            match action {
                "add" => self.adding = Some(Adding::at(frame.pointer.unwrap_or(frame.area.center()), &frame.view)),
                "group" => self.group_picked(ui, desk),
                "ungroup" => self.ungroup_picked(desk),
                "close_group" => {
                    for thing in &self.picked {
                        if let Thing::Group(document, id) = *thing
                            && !self.closed.remove(&(document, id))
                        {
                            self.closed.insert((document, id));
                        }
                    }
                }
                "show_picked" => self.show_picked(),
                "select_all" => {
                    self.in_hand = false;
                    let items = desk.boards.values().flat_map(|board| board.items().map(|item| Place { document: board.id, item }));
                    self.picked = items.filter(|place| !matches!(place.item, Item::Document(_))).map(Thing::Item).collect();
                }
                "duplicate" => self.duplicate_picked(desk),
                "rename" => self.rename_picked(desk),
                "delete" => self.delete_picked(ui, desk),
                _ => debug_assert!(false, "{} has no action {action}", ACTIONS.title),
            }
        }
        let clears = self.takes_keys && !self.picked.is_empty() && !keyboard::is_taken(ui.ctx());
        if clears && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.picked.clear();
        }
    }

    /// The items that a drag, a menu or a key is about: what is picked, with all that is in the picked groups.
    pub(super) fn picked_items(&self, desk: &Desk) -> BTreeSet<Place> {
        let stands = Stands::new(desk.boards);
        let of = |thing: &Thing| match *thing {
            Thing::Item(place) => vec![place],
            Thing::Group(document, id) => stands.all_in(desk.boards, (document, id)),
        };
        self.picked.iter().flat_map(of).collect()
    }

    /// What is picked, as the name of a step says it.
    pub(super) fn picked_words(&self) -> String {
        let one = match self.picked.first() {
            Some(Thing::Group(..)) => "group",
            Some(Thing::Item(place)) => match place.item {
                Item::Canvas(_) => "canvas",
                Item::Node(_) => "node",
                Item::Comment(_) => "comment",
                Item::Document(_) => "document",
            },
            None => "things",
        };
        if self.picked.len() > 1 { format!("{} things", self.picked.len()) } else { one.into() }
    }

    /// Deletes what is picked, or says who still uses it.
    pub(super) fn delete_picked(&mut self, ui: &Ui, desk: &mut Desk) {
        let items: Vec<Place> = self.picked_items(desk).into_iter().collect();
        let mut change = match desk.whole().remove(&items) {
            Ok(change) => change,
            Err(why) => return self.refuse(ui, &why),
        };
        // A group with a place of its own stays when it is empty, but this one is to go.
        for thing in &self.picked {
            if let Thing::Group(document, id) = *thing {
                change.and(desk.whole().remove_group(document, id));
            }
        }
        let name = format!("Delete {}", self.picked_words());
        self.picked.clear();
        self.did(name, change);
    }

    /// Copies the picked nodes and comments, and picks the copies.
    pub(super) fn duplicate_picked(&mut self, desk: &mut Desk) {
        const ASIDE: [i32; 2] = [24, 24];
        let items = self.picked_items(desk);
        let documents: BTreeSet<Id> = items.iter().map(|place| place.document).collect();
        let (mut new, mut change) = (BTreeSet::new(), Change::default());
        for document in documents {
            let own: Vec<Item> = items.iter().filter(|place| place.document == document).map(|place| place.item).collect();
            let (copies, made) = desk.whole().duplicate(document, &own, ASIDE);
            new.extend(copies.into_iter().map(|item| Thing::Item(Place { document, item })));
            change.and(made);
        }
        if !new.is_empty() {
            self.picked = new;
            self.did(format!("Duplicate {}", self.picked_words()), change);
        }
    }

    /// Remembers that something was drawn.
    pub(super) fn saw(&mut self, place: Place) {
        self.in_sight.push(place);
    }
    /// Remembers that this is all there is to see.
    pub(super) fn saw_only(&mut self, place: Place) {
        self.in_sight = vec![place];
    }

    /// What the user reads about the canvas in full screen or focus, for its two buttons.
    pub(super) fn canvas_buttons(&mut self, ui: &mut Ui, place: Place) {
        let is_full = self.full_screen() == Some(place);
        let (icon, name) = if is_full { (Icon::LeaveFullScreen, "Leave full screen") } else { (Icon::FullScreen, "Full screen") };
        if Button::icon(icon, name).small().keys(actions::keys(ui.ctx(), if is_full { "back" } else { "full_screen" })).show(ui).clicked() {
            self.show_full_screen((!is_full).then_some(place));
        }
        if is_full {
            return;
        }
        let on = self.focus == Some(place);
        let tip = if on { "Unlocks everything else" } else { "Locks everything but this canvas, until you press this again" };
        if Button::icon(Icon::Focus, "Focus")
            .small()
            .chosen(on)
            .keys(actions::keys(ui.ctx(), if on { "back" } else { "focus" }))
            .tip(tip)
            .show(ui)
            .clicked()
        {
            self.focus_on((!on).then_some(place));
        }
    }
}

/// Whether a click adds to what is picked.
pub(super) fn adds(ui: &Ui) -> bool {
    ui.input(|i| i.modifiers.shift || i.modifiers.command)
}
