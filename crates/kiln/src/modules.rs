//! The lists of modules and screens. It is the only place in Kiln that knows all of them: a new one gets a line here.
use egui::Ui;
use kiln_commands::{Action, ActionList};
use kiln_gallery::{Gallery, Page};
use kiln_look::Icon;
use kiln_look::colours::GROUP_2;
use kiln_paint_module::PAINT;
use kiln_preferences::SETTINGS;
use kiln_window::{Kind, Now, Requests, Screen, ScreenKind};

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
