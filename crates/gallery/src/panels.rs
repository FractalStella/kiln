//! The page of panels and bars: a pretended module with everything `panels/` has. Nothing on it does more than show that it
//! works.
use egui::{Align2, Ui};
use kiln_controls::list::row::Row;
use kiln_controls::menu::Item;
use kiln_controls::{Button, DropDown, Number, Property, Slider, Tick, choice, keyboard};
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::gap;
use kiln_panels::bar::{self, End, Pending, Slots, Strip};
use kiln_panels::documents::{self, Asked, Look, Tabs};
use kiln_panels::tools::{self, Tools};
use kiln_panels::{Content, Fit, Layout, Node, Panel, Panels, Place, Room, Side};

const LIST: [Panel; 8] = [
    Panel::new("brushes", "Brushes", Icon::Brush).tip("Every brush").colour(GROUP_6),
    Panel::new("sizes", "Sizes", Icon::Sliders).tip("The size of the brush and what changes it"),
    Panel::new("colour", "Colour", Icon::Eyedropper).tip("The colour to paint with").least(150.0).tight(100.0),
    Panel::new("swatches", "Swatches", Icon::Grid).tip("Colours to keep"),
    Panel::new("layers", "Layers", Icon::Layers).tip("What the canvas is made of").least(110.0),
    Panel::new("history", "History", Icon::History).tip("What was done"),
    Panel::new("frames", "Frames", Icon::Frames).tip("The pictures of an animation"),
    Panel::new("filter", "Filter", Icon::Filter).tip("What shows in the list of layers").card(260.0, 180.0),
];

/// Where the panels start.
fn start() -> Layout {
    let right = [Node::dock(["colour", "swatches"]), Node::dock(["layers", "history"])];
    Layout::new()
        .edge(Side::Left, Room::MEDIUM.start, Node::dock(["brushes", "sizes"]))
        .edge(Side::Right, Room::RIGHT.start, Node::column(right))
        .edge(Side::Bottom, Room::ROW.start, Node::dock(["frames"]))
        .hide_at("filter", Place::With("layers".into()))
}

/// The other workspace the page comes with.
fn animate() -> Layout {
    let left = Node::column([Node::dock(["layers"]), Node::dock(["colour", "brushes"])]);
    Layout::new().edge(Side::Left, Room::MEDIUM.start, left).edge(Side::Bottom, 200.0, Node::dock(["frames", "history"]))
}

/// The page.
pub struct PanelsPage {
    pub panels: Panels,
    pub tools: Tools,
    pub open: Vec<&'static str>,
    pub current: &'static str,
    content: Module,
}

/// What the pretended module knows and draws.
struct Module {
    tool: &'static str,
    size: f32,
    opacity: f32,
    ratio: bool,
    waits: bool,
    layer: usize,
    said: &'static str,
    has_history: bool,
    no_left: bool,
    tall: bool,
}

impl Default for PanelsPage {
    fn default() -> Self {
        let panels =
            Panels::new(LIST, start()).left(Room::MEDIUM).row(Room::ROW).work_share(0.5).workspaces("Draw", [("Animate", animate())]);
        let content = Module {
            tool: "Brush",
            size: 24.0,
            opacity: 0.8,
            ratio: true,
            waits: false,
            layer: 0,
            said: "",
            has_history: true,
            no_left: false,
            tall: false,
        };
        PanelsPage { panels, tools: Tools::default(), open: vec!["Forest", "River", "Castle"], current: "Forest", content }
    }
}

const SHAPES: [(Icon, &str); 3] = [(Icon::Rect, "Rectangle"), (Icon::Ellipse, "Ellipse"), (Icon::Polygon, "Polygon")];

impl PanelsPage {
    pub fn show(&mut self, ui: &mut Ui) {
        if keyboard::pressed(ui.ctx(), egui::Key::Tab) {
            kiln_panels::hide(ui.ctx(), !kiln_panels::are_hidden(ui.ctx()));
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        let gap = ui.spacing().item_spacing.x;
        self.documents(ui);
        self.module_bar(ui);
        self.tool_bar(ui);
        self.status(ui);
        ui.spacing_mut().item_spacing = egui::vec2(gap, gap::S);
        self.tool_column(ui);
        if self.content.waits {
            // What the change needs stays there when the panels are hidden.
            self.panels.keep_in_sight("sizes", Align2::LEFT_TOP);
        }
        self.panels.show(ui, &mut self.content);
    }

    /// The tabs of the open canvases.
    fn documents(&mut self, ui: &mut Ui) {
        let tabs = Tabs::new("canvases", "canvas", &mut self.open, Some(self.current)).beside(None).renames();
        let look = |name: &&'static str| match *name {
            "River" => Some(Look::drawn(*name, |p, rect| {
                p.rect_filled(rect, 2.0, GROUP_6);
            })),
            _ => Some(Look::new(Icon::Image, *name).unsaved(*name == "Forest").tip(format!("{name}, 1920 × 1080"))),
        };
        let mut said = "";
        let rows = |ui: &mut Ui, _: &&str| {
            if Item::new("Show in its folder").icon(Icon::Folder).show(ui).clicked() {
                said = "It would show the folder";
            }
        };
        let mut new = false;
        let asked = tabs.show(ui, look, rows, |ui| new = Button::icon(Icon::Plus, "New canvas").show(ui).clicked());
        match asked {
            Some(Asked::Show(name) | Asked::Twice(name)) => self.current = name,
            Some(Asked::Rename(_)) => self.content.said = "It would ask for a name",
            None => {}
        }
        if new {
            documents::settle(&mut self.open, &["Forest", "River", "Castle"], None);
            let closed = ["Forest", "River", "Castle"].into_iter().find(|name| !self.open.contains(name));
            self.open.extend(closed);
        }
        if !said.is_empty() {
            self.content.said = said;
        }
    }

    /// The bar at the top, with what changes the panels as a whole.
    fn module_bar(&mut self, ui: &mut Ui) {
        let (panels, content) = (&mut self.panels, &mut self.content);
        let (no_left, tall) = (&mut content.no_left, &mut content.tall);
        let mut filter = None;
        let left = |ui: &mut Ui| {
            Button::quiet("Panels").with_icon(Icon::Docks).menu_that_stays(ui, |ui| panels.menu(ui));
            Button::quiet("Module").with_icon(Icon::Play).menu_that_stays(ui, |ui| module_acts(ui, panels, no_left, tall));
            filter = Some(Button::quiet("Filter").with_icon(Icon::Filter).chosen(panels.is_lit("filter")).show(ui));
        };
        let middle = |ui: &mut Ui| {
            let mut fit = Fit::of(ui.ctx());
            DropDown::new("Panels follow", fit.name()).show(ui, |ui| {
                for one in Fit::ALL {
                    Item::new(one.name()).tip(one.tip()).choose(ui, &mut fit, one);
                }
            });
            fit.apply(ui.ctx());
        };
        let right = |ui: &mut Ui| {
            if Button::main("Export").show(ui).clicked() {
                content.said = "Nothing is exported from here";
            }
            Button::new("Change something").switches(&mut content.waits).show(ui);
        };
        bar::module(ui, "module", Slots::new().left(left).middle(middle).right(right));
        if let Some(filter) = filter {
            self.panels.opened_by(&filter, "filter");
        }
    }

    /// The bar of the tool in use.
    fn tool_bar(&mut self, ui: &mut Ui) {
        let content = &mut self.content;
        let (size, ratio) = (&mut content.size, &mut content.ratio);
        let icon = SHAPES.iter().find(|(_, name)| *name == content.tool).map_or(Icon::Brush, |(icon, _)| *icon);
        let asked = bar::Tool::new(icon, content.tool, GROUP_6)
            .values(|ui| {
                Slider::new(size, 1.0..=200.0, "Brush size").show(ui);
            })
            .switches(|ui| {
                Button::icon(Icon::Ratio, "Keep the ratio").switches(ratio).show(ui);
            })
            .view(|ui| {
                Button::quiet("100 %").show(ui);
            })
            .pending(content.waits)
            .show(ui, "tool");
        if let Some(asked) = asked {
            content.waits = false;
            content.said = if asked == Pending::Apply { "Applied" } else { "Cancelled" };
        }
    }

    /// The line of facts.
    fn status(&mut self, ui: &mut Ui) {
        let content = &self.content;
        bar::status(
            ui,
            "status",
            |ui| {
                bar::fact(ui, "size", &format!("Size {:.0}", content.size));
                bar::fact_in(ui, "problems", "1 warning", WARNING);
                if content.waits {
                    bar::hint(ui, "Press Enter to apply the change, or Esc to cancel it");
                }
                bar::message(ui, content.said, SUCCESS);
            },
            |ui| {
                bar::fact(ui, "canvas", "1920 × 1080");
            },
        );
    }

    /// The column of tools.
    fn tool_column(&mut self, ui: &mut Ui) {
        let content = &mut self.content;
        self.tools.show(ui, "tools", |column| {
            for (icon, name) in [(Icon::Select, "Select"), (Icon::Move, "Move"), (Icon::Brush, "Brush"), (Icon::Eraser, "Eraser")] {
                if column.add(|ui| Button::tool(icon, name).chosen(content.tool == name).show(ui)).clicked() {
                    content.tool = name;
                }
            }
            column.gap();
            let shapes = SHAPES.map(|(icon, name)| tools::Tool::new(icon, name).keys("U").tip("Draws a shape"));
            let chosen = SHAPES.iter().position(|(_, name)| *name == content.tool);
            if let (Some(picked), _) = column.group("shapes", GROUP_6, &shapes, chosen) {
                content.tool = SHAPES[picked].1;
            }
            let drawn = tools::Tool::drawn("Stamp", |p, at, ink| {
                p.circle_filled(at, 5.0, ink);
            });
            column.group("stamp", GROUP_6, &[drawn], None);
        });
    }
}

/// What a module does with its panels by itself, in a menu.
fn module_acts(ui: &mut Ui, panels: &mut Panels, no_left: &mut bool, tall: &mut bool) {
    if Item::new("Bring History to the front").show(ui).clicked() {
        panels.bring("history");
    }
    if Item::new("Hide Swatches").show(ui).clicked() {
        panels.put_away("swatches");
    }
    if Item::new("Show or hide Layers, as its key does").show(ui).clicked() {
        panels.flip("layers");
    }
    if Tick::new(no_left, "Nothing on the left").show(ui).changed() {
        panels.show_side(Side::Left, !*no_left);
    }
    if Tick::new(tall, "More height at the bottom for a while").show(ui).changed() {
        panels.lend(Side::Bottom, tall.then_some(300.0));
    }
}

impl Content for Module {
    fn work(&mut self, ui: &mut Ui) {
        ui.painter().rect_filled(ui.max_rect(), 0.0, BACKGROUND);
        bar::folding(ui, "view", self.ratio, 2, |ui, end, fold| {
            let names = [(Icon::Grid, "Show the grid"), (Icon::Rulers, "Show the rulers"), (Icon::Snap, "Snap to things")];
            for (icon, name) in names.into_iter().filter(|_| end == End::Left) {
                if fold == 0 { Button::quiet(name).with_icon(icon) } else { Button::icon(icon, name) }.show(ui);
            }
            if end == End::Right {
                Button::icon(Icon::Fit, "Show all of it").show(ui);
            }
        });
        egui::Frame::NONE.inner_margin(gap::M).show(ui, |ui| {
            ui.label("Drag the tab of a panel, or its icon, to move it.");
            ui.label("Tab hides the panels and shows them again.");
        });
    }

    fn panel(&mut self, ui: &mut Ui, panel: &str) {
        match panel {
            "layers" => {
                Strip::bottom("layers").bare().row(ui, |ui| {
                    Button::icon(Icon::Plus, "Add a new layer").show(ui);
                    Button::icon(Icon::Delete, "Delete the layer").show(ui);
                });
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    for (i, name) in ["Sky", "Trees", "Ground", "Sketch"].into_iter().enumerate() {
                        let row = Row::new(ui.scope_id().with(name), name).selected(self.layer == i);
                        if row.show(ui, |_, _| ()).row.clicked() {
                            self.layer = i;
                        }
                    }
                });
            }
            "sizes" => {
                Property::new("Opacity")
                    .show(ui, |ui| Slider::new(&mut self.opacity, 0.0..=1.0, "Opacity of the brush").percent().show(ui));
                Property::new("Width").show(ui, |ui| Number::new(&mut self.size, "Width of the brush").show(ui));
            }
            "history" => {
                Strip::top("history").of_panel().padded().show(ui, |ui| ui.label("The last thing is at the top."));
                Tick::new(&mut self.has_history, "This panel has something to show").show(ui);
            }
            "filter" => {
                choice::row(ui, &mut self.layer, &[choice::Choice::new(0, "All"), choice::Choice::new(1, "Visible")]);
            }
            _ => drop(ui.label("Nothing here: this panel is only to be moved.")),
        }
    }

    fn menu(&mut self, ui: &mut Ui, panel: &str) {
        if panel == "layers" && Item::new("Merge every layer").icon(Icon::Merge).show(ui).clicked() {
            self.said = "Nothing is merged here";
        }
    }

    fn count(&self, panel: &str) -> usize {
        if panel == "layers" { 4 } else { 0 }
    }

    fn shows(&self, panel: &str) -> bool {
        panel != "history" || self.has_history
    }
}
