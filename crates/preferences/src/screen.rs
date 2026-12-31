//! The screen: the list of pages at the left, the picked one beside it.
use crate::{Page, Preferences, about, computer, interface, look, storage, updates, yours};
use egui::{CentralPanel, Context, Frame, Key, Label, Rangef, Rect, RichText, ScrollArea, Stroke, Ui, UiBuilder};
use kiln_commands::change::ChangeKeys;
use kiln_commands::{Action, ActionList};
use kiln_controls::{DropDown, Field, choice};
use kiln_look::colours::{DOCK, GROUP_2, SEPARATOR, TEXT, TEXT_MUTED};
use kiln_look::sizes::{BORDER, gap, text};
use kiln_look::{Icon, see_through};
use kiln_window::{Kind, Module, Now, Requests};

/// The widest a page grows; on a wider screen it stands in the middle.
const PAGE: f32 = 760.0;
/// The width of the list of pages.
const LIST: f32 = 240.0;
/// Narrower than this, the list is a drop-down above the page.
const LIST_FROM: f32 = 640.0;

/// The settings, for the program's list of modules.
pub static SETTINGS: Kind = Kind {
    id: "settings",
    name: "Settings",
    icon: Icon::Gear,
    colour: GROUP_2,
    about: "How Kiln looks, its keys, what it keeps on this computer, and what it is made with.",
    files: None,
    is_plain: false,
    has_example: false,
    actions: &[&PAGES],
    make: |_| Box::new(Screen::default()),
};

/// An action for each page, so that the search of Kiln finds them.
static PAGES: ActionList = ActionList {
    id: "settings",
    title: "Settings",
    groups: &[(
        "Pages",
        &[
            Action::new("look", "Look: wallpaper and pattern").icon(Icon::Image),
            Action::new("text", "Text and size settings").icon(Icon::Text),
            Action::new("panels", "Panels and layout settings").icon(Icon::Docks),
            Action::new("keys", "Change keys").icon(Icon::Keyboard),
            Action::new("storage", "Storage: what Kiln keeps on this computer").icon(Icon::Archive),
            Action::new("yours", "Export or import your settings").icon(Icon::Export),
            Action::new("computer", "Your name, and the folder for new projects").icon(Icon::User),
            Action::new("updates", "Updates: finished versions or betas").icon(Icon::Import),
            Action::new("about", "About Kiln and its licences").icon(Icon::Info),
        ],
    )],
};

#[derive(Default)]
struct Screen {
    page: Page,
    typed: String,
    look: look::Look,
    keys: ChangeKeys,
    storage: storage::Storage,
    yours: yours::Yours,
    computer: computer::Computer,
    about: about::Shown,
}

impl Screen {
    /// Shows a page. What was open or asked on it before is forgotten.
    fn go(&mut self, page: Page) {
        if self.page != page {
            self.page = page;
            self.keys = ChangeKeys::default();
            self.computer.leave();
            self.yours.leave();
            self.look.leave();
            self.storage.leave();
        }
    }

    /// The title, the search and the names of the pages.
    fn list(&mut self, ui: &mut Ui) {
        let field = Field::search(&mut self.typed, "Search settings").width(f32::INFINITY).show(ui);
        let enter = field.lost_focus() && ui.input(|i| i.key_down(Key::Enter));
        ui.add_space(gap::S);
        let groups = Page::GROUPS.map(|group| group.iter().copied().filter(|page| page.found(&self.typed)).collect::<Vec<_>>());
        let groups: Vec<_> = groups.into_iter().filter(|group| !group.is_empty()).collect();
        let Some(first) = groups.first().and_then(|group| group.first()) else {
            ui.label(RichText::new("No setting matches").color(TEXT_MUTED));
            return;
        };
        if enter && !self.typed.trim().is_empty() {
            self.go(*first);
        }
        ScrollArea::vertical().id_salt("settings_list").auto_shrink(false).show(ui, |ui| {
            for (i, group) in groups.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                for page in group {
                    if choice::page(ui, page.name(), page.icon(), self.page == *page).clicked() {
                        self.go(*page);
                    }
                }
            }
        });
    }

    /// Draws the picked page.
    fn show_page(&mut self, ui: &mut Ui, preferences: &Preferences, kiln: &mut Requests) {
        match self.page {
            Page::Look => self.look.show(ui, preferences, kiln),
            Page::Text => interface::text_page(ui, preferences, kiln),
            Page::Panels => interface::panels_page(ui, preferences, kiln),
            Page::Keys => self.keys.show(ui, preferences.modules()),
            Page::Storage => self.storage.show(ui, preferences, kiln),
            Page::Yours => self.yours.show(ui, preferences),
            Page::Computer => self.computer.show(ui, &preferences.folders.state, kiln),
            Page::Updates => updates::page(ui, preferences, kiln),
            Page::About => self.about.show(ui, &preferences.about),
        }
    }
}

/// The left and right of a page in `room`: at most [`PAGE`] wide, in the middle.
fn column_in(room: Rect) -> Rangef {
    let width = (room.width() - 2.0 * gap::XL).clamp(0.0, PAGE);
    let left = room.center().x - width / 2.0;
    Rangef::new(left, left + width)
}

/// Draws between the left and right of `span`. The title and the page share one, so a scroll bar moves neither.
fn column<R>(ui: &mut Ui, span: Rangef, add: impl FnOnce(&mut Ui) -> R) -> R {
    let rect = Rect::from_x_y_ranges(span, ui.available_rect_before_wrap().y_range());
    ui.scope_builder(UiBuilder::new().max_rect(rect), add).inner
}

impl Module for Screen {
    fn show(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        let preferences = Preferences::of(ui.ctx());
        if let Some(of) = preferences.asked_keys() {
            self.go(Page::Keys);
            self.keys = ChangeKeys::of(of);
            self.typed.clear();
        }
        self.look.chosen(ui.ctx(), &preferences);
        self.yours.chosen(ui.ctx(), &preferences);
        self.computer.chosen(&preferences.folders.state, kiln);
        CentralPanel::default().frame(Frame::NONE.fill(see_through::fill(ui.ctx(), DOCK))).show(ui, |ui| {
            let mut room = ui.available_rect_before_wrap();
            let wide = room.width() >= LIST_FROM;
            if wide {
                let (list, page) = room.split_left_right_at_x(room.left() + LIST);
                ui.painter().vline(list.right(), list.y_range(), Stroke::new(BORDER, SEPARATOR));
                ui.scope_builder(UiBuilder::new().max_rect(list.shrink(gap::M)), |ui| self.list(ui));
                room = page;
            }
            let span = column_in(room);
            let mut page = ui.new_child(UiBuilder::new().max_rect(room));
            page.set_clip_rect(room.intersect(ui.clip_rect()));
            let ui = &mut page;
            ui.add_space(gap::L);
            column(ui, span, |ui| {
                if wide {
                    ui.add(Label::new(RichText::new(self.page.name()).size(text::TITLE).color(TEXT)));
                } else {
                    let mut picked = self.page;
                    let list: Vec<_> = Page::all().map(|page| (page, page.name())).collect();
                    DropDown::of(ui, "Page", &mut picked, &list);
                    self.go(picked);
                }
            });
            ui.add_space(gap::S);
            if self.page == Page::About {
                // Its two lists scroll by themselves.
                column(ui, span, |ui| self.show_page(ui, &preferences, kiln));
                return;
            }
            ScrollArea::vertical().id_salt(("settings_page", self.page.id())).auto_shrink(false).show(ui, |ui| {
                column(ui, span, |ui| self.show_page(ui, &preferences, kiln));
                ui.add_space(gap::L);
            });
        });
    }

    fn hidden(&mut self, ctx: &Context, kiln: &mut Requests) {
        let preferences = Preferences::of(ctx);
        self.look.chosen(ctx, &preferences);
        self.yours.chosen(ctx, &preferences);
        self.computer.chosen(&preferences.folders.state, kiln);
    }

    fn run(&mut self, action: &'static Action, _kiln: &mut Requests) {
        if let Some(page) = Page::all().find(|page| page.id() == action.id) {
            self.go(page);
        }
    }

    fn now(&self, action: &str) -> Now {
        Now { on: Some(self.page.id() == action), off: None }
    }
}
