//! The lists of modules and screens. It is the only place in Kiln that knows all of them: a new one gets a line here.
use egui::{Ui, Vec2};
use kiln_commands::{Action, ActionList};
use kiln_gallery::{Gallery, Page};
use kiln_look::Icon;
use kiln_look::colours::{GROUP_2, GROUP_5};
use kiln_nodes::board::{Content, Contents, Lost, Place};
use kiln_preferences::SETTINGS;
use kiln_window::{Kind, Module, Now, Requests, Screen, ScreenKind};
use kiln_work::board::Sheet;

/// Every module of this Kiln, in the order of Home.
pub fn all() -> &'static [&'static Kind] {
    static ALL: &[&Kind] = &[&PAINT];
    ALL
}

/// How git merges the documents of each module, when two people changed the same one.
pub const DOCUMENTS: &[kiln_sharing::shared::Kind] = &[kiln_sharing::shared::Kind {
    name: kiln_paint::file::KIND,
    extension: kiln_paint::file::EXTENSION,
    items: &[],
    merge: Some(kiln_paint::merge::merge_entries),
}];

/// Every screen that is no module.
pub fn screens(is_beta: bool) -> &'static [&'static ScreenKind] {
    static FINISHED: &[&ScreenKind] = &[&SETTINGS];
    static BETA: &[&ScreenKind] = &[&SETTINGS, &GALLERY];
    if is_beta { BETA } else { FINISHED }
}

/// Paint. It has its group on the big canvas, and no drawings yet: those come with its own folder.
static PAINT: Kind = Kind {
    id: "paint",
    name: "Paint",
    icon: Icon::Brush,
    colour: GROUP_5,
    about: "Draw and animate. Its drawings are not in this version yet.",
    files: None,
    is_plain: false,
    has_example: false,
    actions: &[],
    make: |_| Box::new(Empty),
};

/// A module that has nothing in its group yet.
struct Empty;

impl Contents for Empty {
    fn get(&self, _canvas: Place) -> Option<&dyn Content> {
        None
    }
    fn get_mut(&mut self, _canvas: Place) -> Option<&mut dyn Content> {
        None
    }
    fn remove(&mut self, _canvas: Place) -> Option<Lost> {
        None
    }
    fn give_back(&mut self, _canvas: Place, _lost: Lost) {}
}

impl Module for Empty {
    fn size(&self, _canvas: Place) -> Vec2 {
        Vec2::ZERO
    }
    fn draw(&mut self, _ui: &mut Ui, _canvas: Place, _sheet: &Sheet, _kiln: &mut Requests) {}
}

/// Every control of Kiln, to try. In betas only: a finished Kiln has no way to it. The search and the help lead there.
static GALLERY: ScreenKind = ScreenKind {
    id: "gallery",
    name: "Controls",
    icon: Icon::Sliders,
    colour: GROUP_2,
    about: "Every button, list, panel and work area that Kiln is made of, to try them. Nothing here changes your work.",
    actions: &[&GALLERY_ACTIONS],
    make: |_| Box::new(Controls(Gallery::default())),
};

static GALLERY_ACTIONS: ActionList = ActionList {
    id: "gallery",
    title: "Controls",
    groups: &[(
        "Pages",
        &[
            Action::new("controls", "Show the controls"),
            Action::new("panels", "Show the panels and bars"),
            Action::new("work", "Show the work areas"),
            Action::new("board", "Show the big canvas"),
            Action::new("code", "Show the code editor"),
            Action::new("window", "Show search, help and saving"),
            Action::new("paint", "Show a canvas to draw on"),
        ],
    )],
};

/// The page of an action.
fn page_of(action: &str) -> Page {
    match action {
        "panels" => Page::Panels,
        "work" => Page::Work,
        "board" => Page::Board,
        "code" => Page::Code,
        "window" => Page::Window,
        "paint" => Page::Paint,
        _ => Page::Controls,
    }
}

/// The gallery as a screen.
struct Controls(Gallery);

impl Screen for Controls {
    fn show(&mut self, ui: &mut Ui, _kiln: &mut Requests) {
        self.0.show(ui);
    }
    fn run(&mut self, action: &'static Action, _kiln: &mut Requests) {
        self.0.page = page_of(action.id);
    }
    fn now(&self, action: &str) -> Now {
        Now { on: Some(self.0.page == page_of(action)), off: None }
    }
}
