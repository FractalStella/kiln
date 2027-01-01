//! The list of modules. It is the only place in Kiln that knows all of them: a new one gets a line here.
use egui::Ui;
use kiln_commands::{Action, ActionList};
use kiln_gallery::{Gallery, Page};
use kiln_look::Icon;
use kiln_look::colours::GROUP_2;
use kiln_preferences::SETTINGS;
use kiln_window::{Kind, Module, Now, Requests};

/// Every module of this Kiln, in the order of Home.
pub fn all(is_beta: bool) -> &'static [&'static Kind] {
    static FINISHED: &[&Kind] = &[&SETTINGS];
    static BETA: &[&Kind] = &[&SETTINGS, &GALLERY];
    if is_beta { BETA } else { FINISHED }
}

/// Those that Home does not show: the top bar leads to the settings, and only the search and the help to the gallery.
pub const NOT_ON_HOME: &[&str] = &["settings", "gallery"];

/// Every control of Kiln, to try. In betas only: a finished Kiln has no way to it.
static GALLERY: Kind = Kind {
    id: "gallery",
    name: "Controls",
    icon: Icon::Sliders,
    colour: GROUP_2,
    about: "Every button, list, panel and work area that Kiln is made of, to try them. Nothing here changes your work.",
    files: None,
    is_plain: false,
    has_example: false,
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
        _ => Page::Controls,
    }
}

/// The gallery as a module.
struct Controls(Gallery);

impl Module for Controls {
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
