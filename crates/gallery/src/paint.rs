//! The page of Paint's drawing core: one canvas to draw on with every brush, with its layers, undo, and a file to save and open
//! again. It is a page to try it, and not how Paint looks.
use crate::undo_by_keys;
use egui::{Color32, Event, PointerButton, Pos2, Rect, Stroke, TouchPhase, Ui, pos2, vec2};
use kiln_brushes::settings::key;
use kiln_brushes::{Brush, Group, Pen, Setup, packs};
use kiln_controls::colour::checker;
use kiln_controls::list::row::{Part, Row};
use kiln_controls::{Button, DropDown, Property, Slider, button, colour};
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::gap;
use kiln_nodes::id::Id;
use kiln_paint::file::{self, Saved};
use kiln_paint::view::View;
use kiln_paint::{Drawing, On, Painting};
use kiln_panels::bar::{self, Slots, Strip};
use kiln_panels::{Content, Layout, Node, Panel, Panels, Room, Side};
use kiln_undo::{Limit, Undo};
use kiln_work::canvas::{self, Canvas, ZoomKeys};
use kiln_work::history::{self, UndoKeys};
use kiln_work::{Pointer, pen};
use semver::Version;
use std::io::{Error, Result};
use std::path::PathBuf;

const LIST: [Panel; 3] = [
    Panel::new("brushes", "Brushes", Icon::Brush).tip("Pick a brush, by kind").colour(GROUP_8).least(180.0),
    Panel::new("brush", "Brush", Icon::Sliders).tip("Its colours, size and opacity").least(150.0),
    Panel::new("layers", "Layers", Icon::Layers).tip("What the canvas is made of").least(180.0),
];
/// How much undo it keeps.
const LIMIT: Limit = Limit { steps: 200, bytes: 512 << 20 };
const UNDO: UndoKeys = UndoKeys { undo: "Ctrl+Z", redo: "Ctrl+Y" };
const SIZE: [u32; 2] = [1280, 800];
/// The squares behind what is see-through, in points on screen.
const CHECK: f32 = 12.0;
/// From this zoom on, pixels show as squares.
const SHARP: f32 = 2.0;
/// The ring around the brush, dark and light so that it shows on every paint, and how wide each line is.
const RING_DARK: Color32 = Color32::BLACK; // not a role: it has to show on any paint
const RING_LIGHT: Color32 = Color32::WHITE; // not a role: it has to show on any paint
const RING: f32 = 1.0;
/// What brushes paint with that copies from elsewhere, and what runs a filter: their places in the list of the setting.
const COPIES: [usize; 2] = [2, 3];
const FILTERS: usize = 4;

/// The page.
pub struct PaintPage {
    panels: Panels,
    pub work: Work,
}

/// What the page works on.
pub struct Work {
    pub painting: Painting,
    undo: Undo<kiln_layers::Layers>,
    /// The layer that is painted on.
    pub layer: Id,
    /// The brush, with the size that is set here.
    pub brush: Brush,
    group: &'static str,
    colours: [[u8; 3]; 2],
    erases: bool,
    /// Where a brush that copies takes its picture from, and how far that is from where it paints.
    source: Option<[f32; 2]>,
    /// How hard the pen presses. A mouse says nothing, and presses as hard as can be.
    pressure: f32,
    /// The time of the last frame, in seconds.
    last: f64,
    canvas: Canvas,
    view: View,
    saved: Saved,
    /// What is said at the bottom, and whether it went wrong.
    pub said: (String, bool),
}

impl Default for PaintPage {
    fn default() -> Self {
        let right = Node::column([Node::dock(["brush"]), Node::dock(["layers"])]);
        let start = Layout::new().edge(Side::Left, Room::MEDIUM.start, Node::dock(["brushes"])).edge(Side::Right, Room::RIGHT.start, right);
        let painting = Painting::new(kiln_layers::Layers::blank(SIZE, [255; 4]));
        let work = Work {
            layer: painting.layers().list()[1].id,
            undo: Undo::new(painting.layers(), LIMIT),
            painting,
            brush: packs::find(packs::USUAL).unwrap_or(&packs::all()[0]).clone(),
            group: packs::GROUPS[0],
            colours: [[40, 90, 190], [240, 200, 80]],
            erases: false,
            source: None,
            pressure: 1.0,
            last: 0.0,
            canvas: Canvas::new(),
            view: View::default(),
            saved: Saved::default(),
            said: Default::default(),
        };
        PaintPage { panels: Panels::new(LIST, start).left(Room::MEDIUM), work }
    }
}

/// The file that the page saves and opens.
pub fn place() -> PathBuf {
    std::env::temp_dir().join("Kiln gallery").join(format!("canvas.{}", file::EXTENSION))
}

impl PaintPage {
    pub fn show(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        self.work.bar(ui);
        self.work.status(ui);
        ui.spacing_mut().item_spacing.y = gap::S;
        self.panels.show(ui, &mut self.work);
    }
}

impl Work {
    fn bar(&mut self, ui: &mut Ui) {
        while let Some(step) = self.painting.take_step() {
            self.undo.keep(self.painting.layers(), &step.name);
        }
        let past = self.undo.past();
        let (mut to, mut job) = (undo_by_keys(ui, past.done(), false), None);
        let has_saved = place().exists();
        let (erases, canvas) = (&mut self.erases, &mut self.canvas);
        let left = |ui: &mut Ui| {
            to = history::undo_buttons(ui, past, None, UNDO).or(to);
            Button::icon(Icon::Eraser, "Erase with this brush").switches(erases).show(ui);
            if Button::quiet("Save").with_icon(Icon::Save).tip("In one file that is only for this page").show(ui).clicked() {
                job = Some((Work::save as fn(&mut Work) -> Result<String>, "save"));
            }
            let open = Button::quiet("Open saved canvas").with_icon(Icon::Open).on_if(has_saved).why_off("Nothing is saved yet");
            if open.show(ui).clicked() {
                job = Some((Work::open, "open"));
            }
        };
        let right = |ui: &mut Ui| canvas::zoom_buttons(ui, canvas, true, ZoomKeys::default());
        bar::module(ui, "paint", Slots::new().left(left).right(right));
        if let Some(to) = to {
            let mut layers = self.painting.layers().clone();
            self.undo.go_to(&mut layers, to);
            self.painting.turn(&mut layers);
            self.find_layer();
        }
        if let Some((job, what)) = job {
            self.said = match job(self) {
                Ok(words) => (words, false),
                Err(error) => (format!("Kiln could not {what} the canvas: {error}"), true),
            };
        }
    }

    fn status(&self, ui: &mut Ui) {
        let (words, is_wrong) = &self.said;
        let [w, h] = self.painting.layers().size();
        let hint = match self.brush.pick(key::PAINTS) {
            FILTERS => "This brush needs the filters, which are not in this Kiln yet.",
            paints if COPIES.contains(&paints) && self.source.is_none() => "Hold Ctrl and click where this brush copies from.",
            _ => "",
        };
        let left = |ui: &mut Ui| {
            if !hint.is_empty() {
                bar::hint(ui, hint);
            }
            bar::message(ui, words, if *is_wrong { DANGER } else { SUCCESS });
        };
        bar::status(ui, "paint_status", left, |ui| _ = bar::fact(ui, "canvas", &format!("{w} × {h}")));
    }

    fn save(&mut self) -> Result<String> {
        let path = place();
        std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
        let (drawing, _) = Drawing::new("Canvas", self.painting.layers().clone());
        file::save(&path, &drawing, &self.saved, &Version::new(0, 0, 0))?;
        Ok(format!("Saved in {}", path.display()))
    }

    fn open(&mut self) -> Result<String> {
        let path = place();
        let read = file::open(&path, &self.saved)?;
        let layers = read.drawing.canvases.into_values().next().ok_or_else(|| Error::other("The file has no canvas"))?;
        // It is a step, so that what was drawn since can come back.
        self.painting.change(true, |now| *now = layers);
        self.find_layer();
        Ok(match read.wrongs.len() {
            0 => format!("Opened {}", path.display()),
            wrongs => format!("Opened, without {wrongs} things that could not be read"),
        })
    }

    /// Picks another layer when the one that was painted on is gone.
    fn find_layer(&mut self) {
        let layers = self.painting.layers();
        if let Some(top) = layers.list().last().filter(|_| layers.get(self.layer).is_none()) {
            self.layer = top.id;
        }
    }

    /// Draws with what the mouse or the pen did in this frame. `over` is whether it is on the canvas, and not on the hand.
    fn draw(&mut self, ui: &Ui, view: &canvas::View, over: bool) {
        let now = ui.input(|i| i.time);
        let speed = Pointer::of(ui.ctx()).speed;
        let events = pen::events(ui.ctx());
        let moves = events.iter().filter(|event| matches!(event, Event::PointerMoved(_))).count();
        let (since, mut moved) = (self.last, 0);
        // The moves of one frame came one after the other since the last one.
        let time = |moved: usize| since.max(now - LONGEST) + (now - since).min(LONGEST) * (moved as f64 / moves.max(1) as f64);
        let at = |work: &Work, pos: Pos2, time: f64| {
            let at = view.to_picture(pos);
            Pen { pressure: work.pressure, speed, ..Pen::mouse((at.x, at.y), time) }
        };
        for event in &events {
            match event {
                Event::Touch { phase, force, .. } => {
                    if let Some(force) = force {
                        self.pressure = *force;
                    } else if matches!(phase, TouchPhase::End | TouchPhase::Cancel) {
                        self.pressure = 1.0;
                    }
                }
                Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers } if over => {
                    let pen = at(self, *pos, time(moved));
                    if modifiers.command {
                        self.source = Some([pen.at.0, pen.at.1]);
                    } else {
                        self.press(&pen);
                    }
                }
                Event::PointerMoved(pos) => {
                    moved += 1;
                    let pen = at(self, *pos, time(moved));
                    self.painting.follow(&pen);
                }
                Event::PointerButton { button: PointerButton::Primary, pressed: false, .. } | Event::PointerGone => {
                    self.painting.lift(now);
                }
                _ => {}
            }
        }
        if moves == 0
            && let Some(pos) = Pointer::of(ui.ctx()).pos
            && self.painting.rest(&at(self, pos, now))
        {
            ui.ctx().request_repaint();
        }
        self.painting.show();
        self.last = now;
    }

    fn press(&mut self, pen: &Pen) {
        let layers = self.painting.layers();
        let all = || Some(layers.picture(&mut kiln_layers::Made::default(), None));
        let copies = COPIES.contains(&self.brush.pick(key::PAINTS));
        let source = self
            .source
            .filter(|_| copies)
            .map(|[x, y]| kiln_brushes::Source { off: ((x - pen.at.0).round() as i32, (y - pen.at.1).round() as i32), all: all() });
        let setup = Setup {
            colour: self.colours[0],
            second: self.colours[1],
            erase: self.erases,
            source,
            all: if kiln_brushes::Stroke::looks_at_all(&self.brush) { all() } else { None },
            ..Setup::default()
        };
        let on = On { layer: self.layer, mask: false };
        self.said = match self.painting.press(&self.brush, setup, on, pen, &Group::new()) {
            Ok(()) => Default::default(),
            Err(why) => (why.into(), true),
        };
    }

    fn brushes(&mut self, ui: &mut Ui) {
        Strip::top("groups").of_panel().padded().show(ui, |ui| {
            DropDown::of(ui, "Kind of brush", &mut self.group, &packs::GROUPS.map(|group| (group, group)));
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for brush in packs::all().iter().filter(|brush| brush.group == self.group) {
                let row = Row::new(ui.scope_id().with(&brush.id), &brush.name).selected(brush.id == self.brush.id);
                let row = row.column(packs::name_of(&brush.pack), 80.0, if brush.pack.is_empty() { "" } else { "The pack it comes with" });
                if row.show(ui, |_, _| ()).row.on_hover_text(&brush.note).clicked() {
                    self.brush = brush.clone();
                }
            }
        });
    }

    fn brush(&mut self, ui: &mut Ui) {
        for (colour, name) in self.colours.iter_mut().zip(["Colour", "Second colour"]) {
            Property::new(name).show(ui, |ui| colour::button(ui, colour, name));
        }
        for (id, name, range) in [(key::SIZE, "Size", 1.0..=500.0), (key::OPACITY, "Opacity", 0.0..=100.0)] {
            let mut value = self.brush.num(id);
            let unit = if id == key::SIZE { " px" } else { " %" };
            let slider = |ui: &mut Ui| Slider::new(&mut value, range, name).unit(unit).bare().show(ui);
            if Property::new(name).show(ui, slider).changed() {
                self.brush.values.set(id, value);
            }
        }
    }

    fn layers(&mut self, ui: &mut Ui) {
        Strip::bottom("layer_buttons").bare().row(ui, |ui| self.layer_buttons(ui));
        let Some(layer) = self.painting.layers().get(self.layer) else { return };
        let (mut blend, mut opacity) = (layer.blend, layer.opacity);
        let list = kiln_base::blend::Blend::ALL.map(|(blend, _, name)| (blend, name));
        let mixed = Property::new("Blend mode").show(ui, |ui| DropDown::of(ui, "Blend mode of the layer", &mut blend, &list));
        let slider = |ui: &mut Ui| Slider::new(&mut opacity, 0.0..=1.0, "Opacity of the layer").percent().bare().show(ui);
        let slid = Property::new("Opacity").show(ui, slider);
        if mixed.changed() || slid.changed() || slid.drag_stopped() {
            self.painting.change(!slid.dragged(), |layers| {
                if let Some(layer) = layers.get_mut(self.layer) {
                    (layer.blend, layer.opacity) = (blend, opacity);
                }
            });
        }
        let (mut shown, mut picked) = (None, None);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let layers = self.painting.layers();
            for layer in layers.list().iter().rev() {
                let row = Row::new(ui.scope_id().with(layer.id), &layer.name).selected(layer.id == self.layer);
                let out = row.depth(layers.folders_of(layer.id).count()).show(ui, |ui, part| {
                    let mut is_shown = layer.shown;
                    if matches!(part, Part::Eye) && button::eye(ui, &mut is_shown, "Show the layer").clicked() {
                        shown = Some((layer.id, is_shown));
                    }
                });
                if out.row.clicked() {
                    picked = Some(layer.id);
                }
            }
        });
        self.layer = picked.unwrap_or(self.layer);
        if let Some((id, is_shown)) = shown {
            self.painting.change(true, |layers| layers.get_mut(id).map(|layer| layer.shown = is_shown));
        }
    }

    fn layer_buttons(&mut self, ui: &mut Ui) {
        let id = self.layer;
        if Button::icon(Icon::Plus, "Add a layer above").show(ui).clicked() {
            let added = self.painting.change(true, |layers| {
                let pixels = kiln_layers::Pixels::new(layers.size());
                let layer = kiln_layers::Layer::new(layers.free_name("Layer"), kiln_layers::Kind::Paint(pixels));
                layers.add(layer, kiln_layers::Place::Above, id)
            });
            self.layer = added.flatten().unwrap_or(id);
        }
        for (icon, name, up) in [(Icon::Up, "Move the layer up", true), (Icon::Down, "Move the layer down", false)] {
            // A copy of the layers costs almost nothing, and shows whether there is a place to go to.
            let can = self.painting.layers().clone().shift(id, up);
            let why = if up { "It is the highest" } else { "It is the lowest" };
            if Button::icon(icon, name).on_if(can).why_off(why).show(ui).clicked() {
                self.painting.change(true, |layers| layers.shift(id, up));
            }
        }
        let layers = self.painting.layers();
        let below = layers.below(id).and_then(|below| layers.merge_why_not(&[below, id]).map_or(Ok(below), Err));
        let can_remove = layers.can_remove(&[id]);
        let merge = Button::icon(Icon::Merge, "Merge with the layer below");
        let merge = merge.on_if(below.is_ok()).why_off(below.err().unwrap_or_default());
        if merge.show(ui).clicked()
            && let Ok(below) = below
        {
            match self.painting.merge(&[below, id]) {
                Ok(merged) => self.layer = merged,
                Err(why) => self.said = (why.into(), true),
            }
        }
        let delete = Button::icon(Icon::Delete, "Delete the layer").on_if(can_remove).why_off("The last layer has to stay");
        if delete.show(ui).clicked() {
            self.painting.remove(&[id]);
        }
        self.find_layer();
    }
}

/// The longest time between two frames that a stroke counts, in seconds: after a pause it goes on as if there was none.
const LONGEST: f64 = 0.1;

impl Content for Work {
    fn work(&mut self, ui: &mut Ui) {
        let [w, h] = self.painting.layers().size().map(|side| side as f32);
        let whole = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
        let shown = self.canvas.show(ui, "Canvas", whole);
        let over = shown.tool().is_some_and(|resp| resp.contains_pointer());
        self.draw(ui, &shown.view, over);

        let on_screen = shown.view.part_to_screen(whole);
        let in_sight = on_screen.intersect(shown.resp.rect);
        if in_sight.is_positive() {
            checker(&shown.painter, in_sight, CHECK, DOCK, CONTROL);
        }
        let is_sharp = self.canvas.zoom() >= SHARP;
        let picture = self.view.show(ui.ctx(), self.painting.layers(), None, is_sharp);
        shown.painter.image(picture, on_screen, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), NO_TINT);

        if let Some(at) = Pointer::of(ui.ctx()).pos.filter(|_| over) {
            let radius = self.brush.num(key::SIZE) / 2.0 * self.canvas.zoom();
            for (ink, radius) in [(RING_DARK, radius + RING), (RING_LIGHT, radius)] {
                shown.painter.circle_stroke(at, radius, Stroke::new(RING, ink));
            }
        }
    }

    fn panel(&mut self, ui: &mut Ui, panel: &str) {
        match panel {
            "brushes" => self.brushes(ui),
            "brush" => self.brush(ui),
            _ => self.layers(ui),
        }
    }
}
