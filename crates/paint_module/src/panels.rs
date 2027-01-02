//! The panels round the canvas while the user is in Paint, and where they begin.
use crate::actions::ACTIONS;
use crate::filtering;
use crate::module::Paint;
use egui::{Align2, Rect, Ui};
use kiln_controls::message::empty_note;
use kiln_look::Icon;
use kiln_look::colours::{GROUP_1, GROUP_2, GROUP_3, GROUP_6};
use kiln_look::sizes::gap;
use kiln_nodes::board::Place;
use kiln_panels::{Content, Layout, Node, Panel, Panels, Room, Side};
use kiln_window::{Arranged, Requests};

pub(crate) mod brushes;
pub(crate) mod colour;
pub(crate) mod drag;
pub(crate) mod layer_menu;
pub(crate) mod layers;
pub(crate) mod palettes;
pub(crate) mod rename;
pub(crate) mod row;
pub(crate) mod settings;
pub(crate) mod thumbs;

const COLOUR: &str = "colour";
const BRUSHES: &str = "brushes";
pub(crate) const LAYERS: &str = "layers";
const HISTORY: &str = "history";
const SETTINGS: &str = "layer_settings";
const FILTER: &str = "filter";
const PALETTES: &str = "palettes";

const LIST: [Panel; 7] = [
    Panel::new(COLOUR, "Colour", Icon::Eyedropper)
        .colour(GROUP_2)
        .tip("The two colours that you paint with")
        .least(colour::LEAST)
        .tight(colour::TIGHT),
    Panel::new(BRUSHES, "Brushes", Icon::Brush).colour(GROUP_1).tip("Every brush, to pick one").least(150.0).card(344.0, 480.0),
    Panel::new(LAYERS, "Layers", Icon::Layers).colour(GROUP_6).tip("What the canvas is made of").least(190.0).card(344.0, 420.0),
    Panel::new(PALETTES, "Palettes", Icon::PaintDots)
        .colour(GROUP_3)
        .tip("The colours of the drawing, and canvases that have only a few")
        .least(150.0)
        .card(344.0, 420.0),
    Panel::new(SETTINGS, "Layer settings", Icon::EffectLayer)
        .colour(GROUP_6)
        .tip("What a fill or a correction layer does, and the effects round a layer")
        .least(150.0)
        .card(344.0, 420.0),
    Panel::new(FILTER, "Filter", Icon::Filter)
        .colour(GROUP_6)
        .tip("The settings of the filter that is open")
        .least(150.0)
        .card(344.0, 420.0),
    Panel::new(HISTORY, "History", Icon::History).colour(GROUP_6).tip("What you did in this canvas, to go back to"),
];

/// A free place for a panel over the canvas, under the bar of the tool: left, top, width, height.
const FLOATS: [[f32; 4]; 2] = [[60.0, 20.0, 260.0, 300.0], [60.0, 340.0, 300.0, 360.0]];

fn to_the(side: Side, room: Room, nodes: &[&[&str]]) -> Layout {
    let docks: Vec<Node> = nodes.iter().map(|panels| Node::dock(panels.iter().copied())).collect();
    let node = if docks.len() == 1 { docks.into_iter().next().unwrap_or(Node::dock([])) } else { Node::column(docks) };
    Layout::new().edge(side, room.start, node)
}

/// One column: the colour, and under it all the rest with the layers in front.
fn start() -> Layout {
    to_the(Side::Right, Room::RIGHT, &[&[COLOUR, PALETTES], &[LAYERS, BRUSHES, HISTORY]])
}

/// Those that come by themselves when there is something to set. The list of layers stays in sight beside what is about a layer, and
/// the colours beside a filter, which can take the two that the user paints with.
fn asked_for(layout: Layout) -> Layout {
    hidden(hidden(layout, SETTINGS, COLOUR), FILTER, LAYERS)
}

/// A panel that is not there at first. It comes as a tab with another one.
fn hidden(layout: Layout, panel: &str, with: &str) -> Layout {
    layout.hide_at(panel, kiln_panels::Place::With(with.into()))
}

/// The panels with the ways of working that Paint comes with.
fn make() -> Panels {
    let beside = |left: &[&str], right: &[&str]| {
        to_the(Side::Right, Room::RIGHT, &[right]).edge(Side::Left, Room::TOOLS.start, Node::dock(left.iter().copied()))
    };
    let floats = |layout: Layout, panel: &str, [left, top, wide, high]: [f32; 4]| {
        let mut layout = layout;
        layout.floating.push(kiln_panels::layout::Floating { rect: [left, top, wide, high], node: Node::dock([panel]) });
        layout
    };
    let pixel_art = hidden(beside(&[COLOUR, PALETTES], &[LAYERS, HISTORY]), BRUSHES, LAYERS);
    let inking = floats(beside(&[BRUSHES], &[LAYERS, HISTORY]), COLOUR, FLOATS[0]);
    let focus = floats(floats(Layout::new(), COLOUR, FLOATS[0]), LAYERS, FLOATS[1]);
    let focus = hidden(hidden(focus, BRUSHES, LAYERS), HISTORY, LAYERS);
    let [inking, focus] = [inking, focus].map(|layout| hidden(layout, PALETTES, COLOUR));
    let away = |panel| move |layout: Layout| layout.hide_at(panel, kiln_panels::Place::Edge(Side::Right, Room::RIGHT.start));
    let only = [COLOUR, PALETTES, LAYERS, BRUSHES, HISTORY].into_iter().fold(Layout::new(), |layout, panel| away(panel)(layout));
    let all = [("Pixel art", pixel_art), ("Inking", inking), ("Focus", focus), ("Canvas only", only)];
    let all = all.map(|(name, layout)| (name, asked_for(layout)));
    Panels::new(LIST, asked_for(start())).left(Room::TOOLS).workspaces("Painting", all)
}

/// The panels of Paint in every window.
pub(crate) fn arranged() -> Arranged {
    Arranged::new("paint", make)
}

/// What is drawn in them.
struct Inside<'a, 'k> {
    paint: &'a mut Paint,
    kiln: &'a mut Requests<'k>,
    /// The canvas that the user is in.
    canvas: Option<Place>,
    free: Rect,
}

impl Content for Inside<'_, '_> {
    fn work(&mut self, ui: &mut Ui) {
        self.free = ui.available_rect_before_wrap();
    }
    fn panel(&mut self, ui: &mut Ui, panel: &str) {
        match (panel, self.canvas) {
            (COLOUR, _) => self.paint.colour_panel(ui),
            (BRUSHES, _) => self.paint.brush_panel(ui, self.kiln),
            (LAYERS, Some(canvas)) => self.paint.layer_panel(ui, canvas, self.kiln),
            (PALETTES, Some(canvas)) => self.paint.palettes_panel(ui, canvas, self.kiln),
            (SETTINGS, Some(canvas)) => self.paint.settings_panel(ui, canvas, self.kiln),
            (FILTER, Some(canvas)) => self.paint.filter_panel(ui, canvas),
            (HISTORY, Some(canvas)) => self.kiln.history(ui, canvas, &step_icon),
            (_, _) => {
                ui.add_space(gap::L);
                let (icon, what) = match panel {
                    LAYERS => (Icon::Layers, "its layers"),
                    SETTINGS => (Icon::EffectLayer, "the settings of a layer"),
                    PALETTES => (Icon::PaintDots, "the colours of its drawing"),
                    FILTER => (Icon::Filter, "the settings of a filter"),
                    _ => (Icon::History, "what you did in it"),
                };
                empty_note(ui, icon, "No canvas", &format!("Click in a canvas to see {what}."));
            }
        }
    }
}

impl Paint {
    /// Draws the panels, and gives the room that is left.
    pub(crate) fn docks(&mut self, ui: &mut Ui, canvas: Option<Place>, kiln: &mut Requests) -> Rect {
        // Their content needs all of Paint, so they are out of it meanwhile.
        let mut arranged = std::mem::replace(&mut self.arranged, arranged());
        if self.layer_list.wants_rename == Some(ui.ctx().viewport_id()) {
            arranged.here(ui, kiln).bring(LAYERS);
        }
        if self.layer_list.wants_settings.take_if(|window| *window == ui.ctx().viewport_id()).is_some() {
            arranged.here(ui, kiln).bring(SETTINGS);
        }
        let window = ui.ctx().viewport_id();
        if self.filter_ended.take_if(|ended| *ended == window).is_some() && self.filter_bar(window).is_none() {
            let panels = arranged.here(ui, kiln);
            panels.put_away(FILTER);
            // The panel that it covered is in front again, and not the one beside it.
            for panel in std::mem::take(&mut self.filter_covers) {
                if panels.layout().is_open(panel) && !panels.in_sight(panel) {
                    panels.bring(panel);
                }
            }
        }
        let is_there = arranged.here(ui, kiln).layout().is_open(FILTER);
        if self.wants_filter_panel(window, is_there) {
            let panels = arranged.here(ui, kiln);
            self.filter_covers =
                [COLOUR, PALETTES, SETTINGS, LAYERS, BRUSHES, HISTORY].into_iter().filter(|panel| panels.in_sight(panel)).collect();
            panels.bring(FILTER);
        }
        if self.filter_bar(window).is_some() {
            arranged.here(ui, kiln).keep_in_sight(FILTER, Align2::RIGHT_TOP);
        }
        let free = ui.available_rect_before_wrap();
        let mut inside = Inside { paint: self, kiln, canvas, free };
        arranged.show(ui, &mut inside);
        let free = inside.free;
        self.arranged = arranged;
        if let Some(canvas) = canvas {
            self.give_steps(canvas, kiln);
        }
        self.rename_many(ui.ctx(), kiln);
        free
    }
}

/// The icon of a step by its name: that of the action when it has the name of one, or as [`kiln_layers::Layers::step_name`] and the brushes write it.
fn step_icon(name: &str) -> Icon {
    let icons = [
        ("New folder", Icon::Folder),
        ("New", Icon::Plus),
        ("Delete", Icon::Delete),
        ("Colours of the canvas", Icon::PaintDots),
        ("Scribbles", Icon::Scribble),
        ("One layer for each", Icon::Layers),
        ("Mix colours", Icon::Blend),
        ("Add mask", Icon::Mask),
        ("Apply the mask", Icon::Mask),
        ("Apply the effects", Icon::EffectLayer),
        ("Effects", Icon::EffectLayer),
        ("Fill of", Icon::Bucket),
        ("Correction", Icon::Sliders),
        ("Merge", Icon::Merge),
        ("Select", Icon::SelectBox),
        ("Move", Icon::Move),
        ("Rename", Icon::Rename),
        ("Show", Icon::Eye),
        ("Hide", Icon::EyeOff),
        ("Opacity", Icon::Opacity),
        ("Blend", Icon::Blend),
        ("Lock", Icon::Lock),
        ("Colour", Icon::Eyedropper),
        ("Clip", Icon::Clip),
        ("Unclip", Icon::Clip),
        ("Isolate", Icon::Group),
        ("Pass through", Icon::Group),
        ("Turn", Icon::Pixels),
        ("Eras", Icon::Eraser),
    ];
    let action = ACTIONS.actions().find(|action| action.name == name).and_then(filtering::icon_of);
    let known = || icons.into_iter().find(|(start, _)| name.starts_with(start)).map(|(_, icon)| icon);
    action.or_else(known).unwrap_or(Icon::Brush)
}
