//! The page of work areas: a small pretended document that a canvas, nodes, a timeline, a curve and a gradient all work
//! on. A ball goes over a picture; the timeline moves it, the curve and the gradient colour the picture. All of it has one
//! undo.
mod nodes;
mod time;

use egui::{Pos2, Rect, Stroke, TextureHandle, TextureOptions, Ui, pos2, vec2};
use kiln_base::gradient::{Stop, colour_at, evenly, tidy};
use kiln_controls::choice::{self, Choice};
use kiln_controls::menu::Item;
use kiln_controls::{Button, message};
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::{BORDER, SELECTED_EDGE, gap};
use kiln_panels::bar::{self, Slots};
use kiln_panels::{Content, Layout, Node, Panel, Panels, Room, Side};
use kiln_undo::{Document, Limit, Undo};
use kiln_work::canvas::{self, Ruler, SelectBox, Shown, ZoomKeys, grid};
use kiln_work::curve::CurveView;
use kiln_work::gradient::{self, Editor};
use kiln_work::hand::{self, drag_start, drag_step};
use kiln_work::history::{self, History, UndoKeys};
use kiln_work::{Canvas, picture};
use nodes::Sums;
use std::cell::RefCell;
use std::collections::BTreeSet;
use time::{Clock, Keys};

const PICTURE: Rect = Rect::from_min_max(Pos2::ZERO, pos2(320.0, 180.0));
const RULER: f32 = 16.0;
/// How large a dot on the canvas is.
const DOT: f32 = 5.0;
const UNDO: UndoKeys = UndoKeys { undo: "", redo: "" };

const LIST: [Panel; 4] = [
    Panel::new("time", "Timeline", Icon::Frames).tip("Where the ball is, over time").least(120.0),
    Panel::new("curve", "Curve", Icon::Curve).tip("How bright the picture is from left to right").least(200.0),
    Panel::new("gradient", "Gradient", Icon::Eyedropper).tip("The colours of the picture").least(110.0),
    Panel::new("history", "History", Icon::History).tip("What was done").least(110.0),
];

fn start() -> Layout {
    let right = [Node::dock(["curve"]), Node::dock(["gradient"]), Node::dock(["history"])];
    Layout::new().edge(Side::Right, Room::RIGHT.start, Node::column(right)).edge(Side::Bottom, 300.0, Node::dock(["time"]))
}

/// What is worked on, and what undo brings back.
#[derive(Clone, PartialEq, Debug)]
pub struct Paper {
    pub dots: Vec<Pos2>,
    pub points: Vec<[f32; 2]>,
    pub stops: Vec<Stop>,
    pub sums: Sums,
    pub keys: Keys,
}

impl Document for Paper {
    fn bytes_beside(&self, _: &Self) -> usize {
        size_of::<Self>() + self.stops.len() * size_of::<Stop>()
    }
}

/// What shows in the middle.
#[derive(Clone, Copy, PartialEq)]
enum Shows {
    Canvas,
    Nodes,
}

/// The page.
pub struct WorkPage {
    pub panels: Panels,
    pub desk: Desk,
}

/// The document and how each area looks at it.
pub struct Desk {
    pub paper: Paper,
    pub undo: Undo<Paper>,
    /// What the change that is under way is called in the history.
    doing: &'static str,
    shows: Shows,
    canvas: Canvas,
    select: SelectBox,
    dragged: bool,
    picked: BTreeSet<usize>,
    pub nodes: kiln_work::NodeCanvas,
    clock: Clock,
    /// The picture, and the curve and colours it was made of.
    picture: Option<(TextureHandle, Vec<[f32; 2]>, Vec<Stop>)>,
    said: String,
}

impl Default for WorkPage {
    fn default() -> Self {
        let paper = Paper {
            dots: vec![pos2(60.0, 60.0), pos2(120.0, 130.0), pos2(250.0, 50.0)],
            points: vec![[0.0, 0.0], [0.35, 0.6], [1.0, 1.0]],
            stops: evenly(&[[38, 20, 84], [190, 50, 110], [255, 140, 50], [255, 225, 130]]),
            sums: Sums::start(),
            keys: Keys::start(),
        };
        let desk = Desk {
            undo: Undo::new(&paper, Limit::default()),
            paper,
            doing: "",
            shows: Shows::Canvas,
            canvas: Canvas::new().zooms(0.1..=32.0).fits_up_to(8.0),
            select: SelectBox::default(),
            dragged: false,
            picked: BTreeSet::new(),
            nodes: kiln_work::NodeCanvas::new(),
            clock: Clock::default(),
            picture: None,
            said: String::new(),
        };
        WorkPage { panels: Panels::new(LIST, start()).row(Room::ROW).work_share(0.4), desk }
    }
}

impl WorkPage {
    /// The page with the nodes in the middle.
    pub fn show_nodes(&mut self) {
        self.desk.shows = Shows::Nodes;
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let Self { panels, desk } = self;
        ui.spacing_mut().item_spacing.y = 0.0;
        let shows = desk.shows;
        let mut to = None;
        // Both ends of the bar change it, one after the other.
        let desk = RefCell::new(desk);
        let left = |ui: &mut Ui| {
            let mut desk = desk.borrow_mut();
            let desk = &mut **desk;
            choice::row(ui, &mut desk.shows, &[Choice::new(Shows::Canvas, "Canvas"), Choice::new(Shows::Nodes, "Nodes")]);
            to = history::undo_buttons(ui, desk.undo.past(), desk.unkept(), UNDO);
            if shows == Shows::Nodes {
                nodes::buttons(ui, &mut desk.nodes);
            }
        };
        let right = |ui: &mut Ui| {
            let mut desk = desk.borrow_mut();
            let Desk { canvas, nodes, picked, paper, .. } = &mut **desk;
            let canvas = if shows == Shows::Canvas { canvas } else { &mut nodes.canvas };
            canvas::zoom_buttons(ui, canvas, true, ZoomKeys::default());
            if shows == Shows::Canvas {
                view_menu(ui, canvas, picked.iter().filter_map(|n| paper.dots.get(*n)));
            }
        };
        bar::module(ui, "work", Slots::new().left(left).right(right));
        let desk = desk.into_inner();
        let facts = |ui: &mut Ui| {
            if shows == Shows::Nodes {
                let (cards, wires) = desk.nodes.drawn();
                bar::fact(ui, "nodes", &format!("{cards} nodes and {wires} wires in view"));
            }
        };
        bar::status(ui, "work_status", |ui| bar::message(ui, &desk.said, WARNING), facts);
        ui.spacing_mut().item_spacing.y = gap::S;
        desk.clock.run(ui, &desk.paper.keys);
        desk.go(to);
        panels.show(ui, desk);
        desk.keep(ui);
    }
}

/// What a module can ask of its canvas, in a menu.
fn view_menu<'a>(ui: &mut Ui, canvas: &mut Canvas, picked: impl Iterator<Item = &'a Pos2>) {
    let part = Rect::from_points(&picked.copied().collect::<Vec<_>>());
    let some = part.is_finite();
    Button::icon(Icon::Eye, "View").menu(ui, |ui| {
        let why = "Select dots first";
        if Item::new("Show the selected dots").on_if(some).why_off(why).show(ui).clicked() {
            canvas.show_part(part.expand(DOT));
        }
        if Item::new("Move until they are in sight").on_if(some).why_off(why).show(ui).clicked() {
            canvas.reveal(part.expand(DOT));
        }
        if Item::new("Go to the corner").show(ui).clicked() {
            canvas.go_to(PICTURE.min);
        }
        if Item::new("Fit in whole pixels").show(ui).clicked() {
            *canvas = Canvas::new().whole_pixels();
        }
    });
}

impl Desk {
    /// Undoes or redoes until so many steps are done.
    fn go(&mut self, to: Option<usize>) {
        if let Some(to) = to {
            self.undo.go_to(&mut self.paper, to);
            self.picked.clear();
            self.nodes.picked.clear();
        }
    }

    /// The change that is no step yet, by its name.
    fn unkept(&self) -> Option<&str> {
        self.undo.has_unkept(&self.paper).then_some(self.doing)
    }

    /// Makes one step of what changed, once the hand rests.
    fn keep(&mut self, ui: &Ui) {
        if hand::rests(ui.ctx()) {
            self.undo.keep(&self.paper, self.doing);
        }
    }

    /// The picture: the gradient from left to right, as bright as the curve says.
    fn drawn(&mut self, ui: &Ui) -> &TextureHandle {
        let Paper { points, stops, .. } = &self.paper;
        if self.picture.as_ref().is_none_or(|(_, p, s)| p != points || s != stops) {
            let sorted = tidy(stops, [[0, 0, 0, 255]; 2]);
            let (wide, high) = (PICTURE.width() as usize, 1);
            let pixel = |x: usize| {
                let share = x as f32 / (wide - 1) as f32;
                let [r, g, b, a] = colour_at(&sorted, share);
                let light = height_at(points, share);
                [r, g, b].map(|v| (f32::from(v) * light) as u8).into_iter().chain([a])
            };
            let rgba: Vec<u8> = (0..wide).flat_map(pixel).collect();
            let sent = picture::upload(ui.ctx(), "gallery_picture", [wide, high], &rgba, TextureOptions::NEAREST);
            self.picture = Some((sent, points.clone(), stops.clone()));
        }
        &self.picture.as_ref().expect("made just now").0
    }

    fn canvas(&mut self, ui: &mut Ui) {
        let id = self.drawn(ui).id();
        let shown = self.canvas.show(ui, "Drawing", PICTURE);
        let Shown { view, painter: p, .. } = &shown;
        p.rect_filled(view.rect, 0.0, BACKGROUND);
        let sheet = view.part_to_screen(PICTURE);
        kiln_controls::colour::checker(p, sheet.intersect(view.rect), gap::M, CONTROL, DOCK);
        let as_it_is = egui::Color32::WHITE; // not a role: a picture keeps its colours
        p.image(id, sheet, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), as_it_is);
        grid(p, view, PICTURE, vec2(20.0, 20.0), faded(TEXT, 40));
        for (n, dot) in self.paper.dots.iter().enumerate() {
            let edge = if self.picked.contains(&n) { Stroke::new(SELECTED_EDGE, ACCENT) } else { Stroke::new(BORDER, SHADOW) };
            p.circle(view.to_screen(*dot), DOT * view.zoom.max(0.5), SELECTED, edge);
        }
        let ball = self.paper.keys.ball(self.clock.time);
        p.circle(view.to_screen(ball), 2.0 * DOT * view.zoom, TEXT, Stroke::new(BORDER, SHADOW));
        Ruler::Top.draw(p, view.rect.with_max_y(view.rect.top() + RULER), sheet.left(), view.zoom);
        Ruler::Left.draw(p, view.rect.with_max_x(view.rect.left() + 2.0 * RULER), sheet.top(), view.zoom);
        self.use_tool(ui, &shown);
    }

    /// A drag of a dot moves it, or all that are chosen; a drag beside them chooses.
    fn use_tool(&mut self, ui: &Ui, shown: &Shown) {
        let view = &shown.view;
        let adds = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        if let Some((covered, adds)) = self.select.show(ui, &shown.painter, view) {
            if !adds {
                self.picked.clear();
            }
            self.picked.extend((0..self.paper.dots.len()).filter(|n| covered.contains(self.paper.dots[*n])));
        }
        let Some(tool) = shown.tool() else { return };
        let near = |at: Pos2| self.paper.dots.iter().rposition(|dot| dot.distance(at) < 2.0 * DOT);
        if let Some(from) = drag_start(tool).map(|at| view.to_picture(at)) {
            match near(from) {
                Some(n) if !self.picked.contains(&n) => self.picked = [n].into(),
                Some(_) => {}
                None => self.select.start(from, adds),
            }
            self.dragged = !self.select.is_open();
        }
        if tool.clicked()
            && let Some(at) = tool.interact_pointer_pos()
        {
            let hit = near(view.to_picture(at));
            if !adds {
                self.picked.clear();
            }
            if let Some(n) = hit
                && !self.picked.insert(n)
            {
                self.picked.remove(&n);
            }
        }
        if tool.dragged() && self.dragged {
            let by = drag_step(tool) / view.zoom;
            for n in &self.picked {
                self.paper.dots[*n] = PICTURE.clamp(self.paper.dots[*n] + by);
            }
            self.doing = "Move dots";
        }
    }

    fn nodes(&mut self, ui: &mut Ui) {
        let done = self.nodes.show(ui, "Sums", &mut self.paper.sums);
        if let Some(name) = done.finished {
            self.doing = name;
        }
        if let Some(why) = done.refused {
            self.said = why;
        }
    }

    fn curve(&mut self, ui: &mut Ui) {
        let points = &mut self.paper.points;
        let line: Vec<[f32; 2]> = (0..=50).map(|n| n as f32 / 50.0).map(|x| [x, height_at(points, x)]).collect();
        let share = self.clock.time / self.paper.keys.length.max(0.01);
        let view = CurveView::new("Brightness", 0.0..=1.0, 0.0..=1.0, &line, 120.0).points(points).keep_ends().diagonal();
        let (_, edit) = view.histogram(&[2, 9, 14, 6, 1, 0, 3, 8, 21, 12, 4]).marker(Some([share, height_at(points, share)])).show(ui);
        if let Some(edit) = edit {
            edit.apply(points);
            self.doing = "Change the curve";
        }
        ui.horizontal(|ui| {
            CurveView::new("The curve, small", 0.0..=1.0, 0.0..=1.0, &line, 30.0).width(60.0).colour(GROUP_2).show(ui);
            CurveView::new("The curve, square", 0.0..=1.0, 0.0..=1.0, &line, 30.0).width(60.0).square().show(ui);
        });
    }

    fn gradient(&mut self, ui: &mut Ui) {
        let stops = &mut self.paper.stops;
        if let Some(edit) = (Editor { name: "Colours of the picture", stops, colours: None, least: 2, ordered: false }).show(ui) {
            edit.apply(stops);
            self.doing = "Change the gradient";
        }
        if let Some(ready) = gradient::ready_made(ui) {
            *stops = ready;
            self.doing = "Take another gradient";
        }
    }
}

/// How high the curve is at `x`: straight from point to point.
fn height_at(points: &[[f32; 2]], x: f32) -> f32 {
    let after = points.iter().position(|q| q[0] >= x);
    match after {
        Some(0) => points[0][1],
        Some(n) => {
            let ([ax, ay], [bx, by]) = (points[n - 1], points[n]);
            ay + (by - ay) * (x - ax) / (bx - ax).max(1e-6)
        }
        None => points.last().map_or(0.0, |q| q[1]),
    }
}

impl Content for Desk {
    fn work(&mut self, ui: &mut Ui) {
        match self.shows {
            Shows::Canvas => self.canvas(ui),
            Shows::Nodes => self.nodes(ui),
        }
    }

    fn panel(&mut self, ui: &mut Ui, panel: &str) {
        match panel {
            "time" => {
                if let Some(name) = self.clock.show(ui, &mut self.paper.keys) {
                    self.doing = name;
                }
            }
            "curve" => self.curve(ui),
            "gradient" => self.gradient(ui),
            "history" => {
                let icon = |name: &str| if name.starts_with("Move") { Icon::Move } else { Icon::Edit };
                let list =
                    History { start: "Opened", icon: &icon, keys: UNDO, unkept: self.unkept(), kept: "The last 200 steps, up to 64 MB" };
                let to = list.show(ui, self.undo.past());
                self.go(to);
            }
            _ => message::empty_note(ui, Icon::Docks, "Nothing here", ""),
        }
    }
}
