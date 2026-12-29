//! What the gallery shows. The tests draw the same page.
use egui::{Id, ScrollArea, Sense, Ui, UiBuilder, vec2};
use kiln_controls::choice::{self, Choice, Tile};
use kiln_controls::list::row::{Part, Row};
use kiln_controls::list::view::{self, ListMode};
use kiln_controls::menu::Item;
use kiln_controls::message::{self, Card};
use kiln_controls::*;
use kiln_look::colours::*;
use kiln_look::sizes::gap;
use kiln_look::{Density, Icon, State};

/// The least width of a column of the page.
const COLUMN: f32 = 300.0;

/// The page's own copy of everything its controls set.
pub struct Page {
    pub density: Density,
    pub clicks: usize,
    pub on: bool,
    pub grid: bool,
    pub size: f32,
    pub angle: f32,
    pub part: f32,
    pub count: u32,
    pub place: [f32; 3],
    pub name: String,
    pub search: String,
    pub notes: String,
    pub secret: String,
    pub mode: usize,
    pub blend: usize,
    pub paint: [u8; 3],
    pub glass: [u8; 4],
    pub nothing: Option<[u8; 3]>,
    pub due: String,
    pub tile: usize,
    pub layers: Vec<(String, bool, bool)>,
    pub layer: usize,
    pub tab: usize,
    pub list: ListMode,
    pub dialog: bool,
    pub delete: bool,
    pub window: bool,
}

impl Default for Page {
    fn default() -> Self {
        let layer = |name: &str| (name.to_owned(), true, false);
        Page {
            density: Density::Comfortable,
            clicks: 0,
            on: true,
            grid: false,
            size: 24.0,
            angle: -30.0,
            part: 0.35,
            count: 12,
            place: [1.5, -20.25, 300.0],
            name: "Forest".into(),
            search: "oak".into(),
            notes: "Two lines\nof notes".into(),
            secret: "secret".into(),
            mode: 0,
            blend: 1,
            paint: [214, 60, 52],
            glass: [70, 160, 180, 120],
            nothing: None,
            due: "2026-12-24".into(),
            tile: 0,
            layers: ["Sky", "Trees", "A layer whose name is far too long for its row"].map(layer).into(),
            layer: 1,
            tab: 0,
            list: ListMode::Tiles,
            dialog: false,
            delete: false,
            window: false,
        }
    }
}

impl Page {
    pub fn show(&mut self, ui: &mut Ui) {
        ui.painter().rect_filled(ui.max_rect(), 0.0, DOCK);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(gap::M).show(ui, |ui| self.columns(ui));
        });
        self.windows(ui);
    }

    /// The parts of the page in as many columns as fit.
    fn columns(&mut self, ui: &mut Ui) {
        let parts: [fn(&mut Page, &mut Ui); 4] = [Self::press, Self::set, Self::pick, Self::lists];
        let count = ((ui.available_width() / COLUMN) as usize).clamp(1, parts.len());
        let width = (ui.available_width() - gap::XXL * (count - 1) as f32) / count as f32;
        let (mut top, start) = (ui.cursor().top(), ui.cursor().left());
        for row in parts.chunks(count) {
            let mut bottom = top;
            for (i, part) in row.iter().enumerate() {
                let place = egui::Rect::from_min_size(egui::pos2(start + i as f32 * (width + gap::XXL), top), vec2(width, 0.0));
                let mut column = ui.new_child(UiBuilder::new().max_rect(place).id_salt(i));
                part(self, &mut column);
                bottom = column.min_rect().bottom().max(bottom);
            }
            top = bottom + gap::L;
        }
        ui.advance_cursor_after_rect(egui::Rect::from_min_max(ui.min_rect().min, egui::pos2(start, top)));
    }

    fn press(&mut self, ui: &mut Ui) {
        section::heading(ui, "Density");
        let densities = [(Density::Compact, "Compact"), (Density::Comfortable, "Comfortable"), (Density::Large, "Large")];
        if choice::row(ui, &mut self.density, &densities.map(|(density, name)| Choice::new(density, name))) {
            self.density.apply(ui.ctx());
        }
        section::heading(ui, "Buttons");
        ui.horizontal_wrapped(|ui| {
            for button in [Button::new("Import"), Button::main("Export"), Button::quiet("Cancel")] {
                self.clicks += usize::from(button.show(ui).clicked());
            }
            Button::main("Delete for good").removes().with_icon(Icon::Delete).show(ui);
            Button::new("Save").with_icon(Icon::Save).keys("Ctrl+S").tip("Writes the project").show(ui);
            Button::new("Remove").with_icon(Icon::Delete).removes().show(ui);
            Button::quiet("Discard").removes().show(ui);
            Button::new("Chosen").chosen(true).show(ui);
        });
        ui.horizontal_wrapped(|ui| {
            let off =
                [Button::new("Import a file"), Button::main("Export all"), Button::quiet("Not now"), Button::main("Delete").removes()];
            for button in off {
                button.on_if(false).why_off("Open a project first").show(ui);
            }
        });
        ui.horizontal(|ui| {
            Button::icon(Icon::Undo, "Undo").keys("Ctrl+Z").show(ui);
            Button::icon(Icon::Redo, "Redo").on_if(false).why_off("Nothing was undone").show(ui);
            Button::icon(Icon::Delete, "Delete the layer").removes().show(ui);
            Button::icon(Icon::Play, "Play").show(ui);
            Button::icon(Icon::Grid, "Show the grid").switches(&mut self.grid).show(ui);
            Button::icon(Icon::Snap, "Snap").switches(&mut self.on).show(ui);
            button::link(ui, "A link");
        });
        ui.horizontal(|ui| {
            Button::tool(Icon::Brush, "Brush").keys("B").tip("Paints").chosen(true).show(ui);
            Button::tool(Icon::Eraser, "Eraser").keys("E").show(ui);
        });
        section::heading(ui, "Menus");
        ui.horizontal_wrapped(|ui| {
            Button::new("Edit").menu(ui, |ui| self.menu(ui));
            Button::quiet("View").with_icon(Icon::Eye).menu_that_stays(ui, |ui| {
                Item::tick(&mut self.grid, "Grid").show(ui);
                Item::tick(&mut self.on, "Snap").show(ui);
            });
            Button::icon(Icon::Menu, "More").menu(ui, |ui| self.menu(ui));
            let area = by_hand::area(ui, vec2(120.0, 22.0), Sense::click(), "Right-click here");
            ui.painter().rect_filled(area.rect, 4.0, BAR);
            menu::right_click(&area, |ui| self.menu(ui));
        });
        section::heading(ui, "Dialogs and windows");
        ui.horizontal_wrapped(|ui| {
            self.dialog |= Button::new("Ask a name").show(ui).clicked();
            self.delete |= Button::new("Ask before deleting").show(ui).clicked();
            self.window |= Button::new("Open a window").show(ui).clicked();
        });
        section::heading(ui, "Messages");
        message::note(ui, INFO, "Changes are saved as you make them.");
        message::note(ui, WARNING, "Two people changed this picture. Pick which one to keep, or keep both as layers.");
        message::failure(ui, "Blender did not download.", "error: dns lookup failed");
        message::progress(ui, 0.4, "Downloading, 40 %");
        message::loading_list(ui, "Reading the folder", "12 files", Some(0.6), 2);
    }

    fn menu(&mut self, ui: &mut Ui) {
        if Item::new("Duplicate").icon(Icon::Duplicate).keys("Ctrl+D").show(ui).clicked() {
            self.clicks += 1;
        }
        Item::new("Paste").icon(Icon::Paste).keys("Ctrl+V").on_if(false).why_off("Nothing was copied").show(ui);
        Item::new("Turn into").sub(ui, |ui| {
            Item::new("A sprite").thing(Icon::Image, GROUP_8).show(ui);
            Item::new("A mesh").thing(Icon::Mesh, GROUP_6).show(ui);
        });
        Item::tick(&mut self.grid, "Show the grid").show(ui);
        for (i, name) in ["Normal", "Multiply"].into_iter().enumerate() {
            Item::new(name).choose(ui, &mut self.blend, i);
        }
        Item::new("Delete").icon(Icon::Delete).keys("Del").removes().show(ui);
    }

    fn set(&mut self, ui: &mut Ui) {
        section::heading(ui, "Sliders and numbers");
        Slider::new(&mut self.size, 1.0..=500.0, "Size").unit(" px").logarithmic().tip("How wide the brush is").show(ui);
        Slider::new(&mut self.angle, -180.0..=180.0, "Angle").unit("°").decimals(0).icon(Icon::Rotate, GROUP_2).show(ui);
        Slider::new(&mut self.part, 0.0..=1.0, "Opacity").percent().show(ui);
        Slider::new(&mut self.part, 0.0..=1.0, "Not now").on_if(false).why_off("Pick a layer first").show(ui);
        Slider::new(&mut self.size, 1.0..=500.0, "Name inside").name_inside().unit(" px").show(ui);
        ui.horizontal(|ui| {
            Slider::new(&mut self.part, 0.0..=1.0, "Fader").upright().show(ui);
            Slider::new(&mut self.part, 0.0..=1.0, "Flow").without_number().bare().show(ui);
        });
        Property::new("Copies").show(ui, |ui| Number::new(&mut self.count, "Copies").range(1..=64).show(ui));
        Property::new("Width").changed(true).show(ui, |ui| {
            Number::new(&mut self.size, "Width").range(1.0..=4096.0).most_decimals(1).unit(" px").show(ui);
            Button::icon(Icon::Reset, "Back to 24 px").show(ui);
        });
        Vector::new("Position", &mut self.place).unit("m").most_decimals(2).show(ui);
        section::heading(ui, "Ticks");
        Tick::new(&mut self.on, "Snap to the grid").show(ui);
        Tick::new(&mut self.grid, "Some of them").some(true).show(ui);
        Tick::new(&mut self.on, "Off for now").on_if(false).why_off("Turn the grid on first").show(ui);
        ui.horizontal(|ui| {
            for (i, name) in ["Left", "Middle", "Right"].into_iter().enumerate() {
                Round::new(&mut self.mode, i, name).show(ui);
            }
        });
        Property::new("Visible").show(ui, |ui| Tick::new(&mut self.on, "Visible").bare().show(ui));
        section::heading(ui, "Text");
        Property::new("Name").show(ui, |ui| Field::line(&mut self.name, "Name").show(ui));
        Property::new("Password").show(ui, |ui| Field::line(&mut self.secret, "Password").secret().show(ui));
        Property::new("Wrong").show(ui, |ui| Field::line(&mut self.name, "A wrong name").wrong(true).show(ui));
        Property::new("Off").show(ui, |ui| Field::line(&mut self.name, "An old name").on_if(false).show(ui));
        Field::search(&mut self.search, "Search brushes").width(f32::INFINITY).show(ui);
        Field::lines(&mut self.notes, 2, "Notes").width(f32::INFINITY).show(ui);
        Property::new("Size on disk").show(ui, |ui| property::shown_value(ui, "12 MB", false));
    }

    fn pick(&mut self, ui: &mut Ui) {
        section::heading(ui, "Choices");
        choice::row(ui, &mut self.mode, &[Choice::new(0, "Draw").with_icon(Icon::Pen), Choice::new(1, "Erase"), Choice::new(2, "Fill")]);
        let icons = [(0, Icon::AlignLeft, "Left"), (1, Icon::AlignCentre, "Centre"), (2, Icon::AlignRight, "Right")];
        choice::even_row(ui, &mut self.mode, &icons.map(|(i, icon, name)| Choice::icon(i, icon, name)));
        let blends = [(0, "Normal"), (1, "Multiply"), (2, "A way of blending with a long name")];
        Property::new("Blend").show(ui, |ui| DropDown::of(ui, "Blend", &mut self.blend, &blends));
        Property::new("Person").show(ui, |ui| {
            let mark = |p: &egui::Painter, at: egui::Rect| person::draw(p, at.center(), at.width(), "", [160, 100, 200]);
            DropDown::new("Person", "Ada Lovelace").drawn(mark).show(ui, |ui| Item::round(true, "Ada Lovelace").show(ui));
        });
        Property::new("Off").show(ui, |ui| DropDown::new("Another blend", "Normal").on_if(false).show(ui, |_| ()));
        let about = [("2D game", "Sprites and tiles", Icon::Image, GROUP_8), ("3D game", "Models and lights", Icon::Cube, GROUP_6)];
        let tiles = about.map(|(name, about, icon, colour)| Tile { name, about, icon, colour, tip: "" });
        if let Some(tile) = choice::tiles(ui, 130.0, &tiles, Some(self.tile)) {
            self.tile = tile;
        }
        section::heading(ui, "Colours and dates");
        Property::new("Colour").show(ui, |ui| colour::button(ui, &mut self.paint, "Colour"));
        Property::new("Glass").show(ui, |ui| colour::button(ui, &mut self.glass, "Glass"));
        Property::new("Tag").show(ui, |ui| colour::choice(ui, &[[214, 60, 52], [100, 170, 90], [80, 120, 210]], &mut self.nothing));
        Property::new("Due").show(ui, |ui| date::field(ui, &mut self.due, "Due", "No date"));
        let mut hsv = colour::wheel::hsv_from_rgb(self.paint);
        ui.vertical_centered(|ui| {
            if colour::wheel::wheel(ui, &mut hsv, colour::wheel::Shape::Triangle, 120.0) {
                self.paint = colour::wheel::rgb_from_hsv(hsv);
            }
        });
        ui.horizontal(|ui| {
            chip::show(ui, "Ready", SUCCESS);
            chip::show(ui, "Late", DANGER);
            person::show(ui, 24.0, "Ada Lovelace", [160, 100, 200]);
        });
    }

    fn lists(&mut self, ui: &mut Ui) {
        section::heading(ui, "Lists");
        for i in 0..self.layers.len() {
            let mut picked = self.layer;
            let (name, visible, locked) = &mut self.layers[i];
            let row = Row::new(Id::unique(("layer", i)), name).depth(usize::from(i == 1)).selected(self.layer == i).lock(*locked);
            let out = row.fold((i == 0).then_some(true)).show(ui, |ui, part| match part {
                Part::Eye => drop(button::eye(ui, visible, "Show the layer")),
                Part::Picture => drop(button::mark(ui, Icon::Paper, TEXT_SECONDARY)),
                _ => {}
            });
            if out.lock_clicked {
                *locked = !*locked;
            }
            if out.row.clicked() {
                picked = i;
            }
            self.layer = picked;
        }
        ui.horizontal(|ui| view::mode_button(ui, &mut self.list));
        let cells = view::cells(self.list, ui.available_width(), gap::S);
        for name in ["Soft round", "Ink"] {
            let resp = by_hand::area_chosen(ui, cells.cell, Sense::click(), name, name == "Ink");
            view::ground(ui.painter(), self.list, resp.rect, State::of(&resp, name == "Ink"));
            let parts = view::parts(self.list, resp.rect);
            if let Some(preview) = parts.preview {
                ui.painter().rect_filled(preview, 2.0, BAR);
            }
            let font = egui::FontId::proportional(kiln_look::sizes::text::BODY);
            ui.painter().text(parts.name_at, egui::Align2::LEFT_CENTER, name, font, TEXT);
        }
        section::heading(ui, "Pages and folds");
        choice::page(ui, "Looks", Icon::Eye, true);
        choice::page(ui, "Keyboard", Icon::Keyboard, false);
        Fold::new("A fold").starts_open(true).show(ui, |ui| {
            Tick::new(&mut self.grid, "In the fold").show(ui);
            Fold::new("A quiet one inside").starts_open(true).show(ui, |ui| Tick::new(&mut self.on, "Further in").show(ui));
        });
        section::card(ui, "A card of a page", "", Icon::Gear, |ui| {
            Property::new("Autosave")
                .about("Writes the project every few minutes.")
                .show(ui, |ui| Tick::new(&mut self.on, "Autosave").bare().show(ui));
        });
        section::heading(ui, "Tabs");
        let open = self.tab;
        tabs::strip(ui, |ui| {
            for (i, name) in ["Forest.png", "Castle.png"].into_iter().enumerate() {
                let doc = tabs::Document { name, open: i == open, unsaved: i == 0, close: Some("Close") };
                if tabs::document(ui, &doc, tabs::icon(Icon::Image)).tab.clicked() {
                    self.tab = i;
                }
            }
        });
        tabs::strip(ui, |ui| {
            let panel = |name, count, alert| tabs::Panel { name, count, alert, tip: "" };
            tabs::panels(ui, &[panel("Layers", 0, false), panel("Problems", 3, true)], 0);
        });
        section::heading(ui, "Nothing here yet");
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 200.0), Sense::hover());
        Card::empty("No layers yet", "Add one to start drawing.").action("Add a layer").action("Import").show(ui, rect);
    }

    /// What floats over the page.
    fn windows(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if self.dialog && !dialog::ask_text(&ctx, "Rename the canvas", &mut self.name, "Forest", "Rename").waiting() {
            self.dialog = false;
        }
        let question = "Delete “Forest”? This cannot be undone.";
        if self.delete && !dialog::confirm(&ctx, "Delete a canvas", question, "Delete").waiting() {
            self.delete = false;
        }
        let mut open = self.window;
        if open {
            Window::new("A window").open(&mut open).default_size([320.0, 200.0]).show(&ctx, |ui| {
                Slider::new(&mut self.part, 0.0..=1.0, "Strength").percent().show(ui);
                window::footer(ui, |ui| Button::main("Apply").show(ui));
            });
        }
        self.window = open;
    }
}
