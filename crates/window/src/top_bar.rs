//! The top bar: from the left Home, the menu, the project with the other projects, and Add; from the right the main action of
//! the module, help, settings, the search, the buttons to other places, New view, undo and whether all is saved; in between
//! what the module puts there. The right side is measured first and always keeps its room, so nothing overlaps.
use crate::module::{Request, Requests};
use crate::views::Where;
use crate::window::{BOARD_ID, KilnWindow, NO_SETTINGS, Page, Who, project_of};
use egui::{Align, Color32, FontId, Layout, Painter, Pos2, Rect, Response, Sense, Ui, UiBuilder, pos2, vec2};
use kiln_commands::{Action, ActionList, Fixed};
use kiln_controls::menu::Item;
use kiln_controls::{Button, by_hand, tabs, text as words, tip};
use kiln_look::colours::*;
use kiln_look::sizes::{CONTROL, ICON, ICON_BUTTON, ROUND, gap, text};
use kiln_look::{Icon, State, keys, see_through, states};
use kiln_project::list::Projects;
use kiln_work::board::ACTIONS;

/// From this width on the search shows its words. A laptop keeps that room for the module.
const SEARCH_WORDS_FROM: f32 = 1440.0;
const SEARCH: f32 = 190.0;
/// From this width on the project has room for a long name.
const WIDE_FROM: f32 = 1100.0;
/// From this width on Home and the project have their names beside their icons.
const NAMES_FROM: f32 = 720.0;
/// From this width on the bar says whether all is saved.
const STATE_FROM: f32 = 900.0;
/// The most letters of the project's name, in a wide window and in a narrow one.
const PROJECT: usize = 16;
const PROJECT_NARROW: usize = 8;
/// With less room than this, the module's middle does not show.
const MIDDLE_LEAST: f32 = 60.0;
/// The room to measure the middle in.
const ENDLESS: f32 = 10_000.0;
/// The menu that Undo and Redo are in.
const EDIT: &str = "Edit";

impl KilnWindow {
    /// Draws the bar over Kiln's window.
    pub(crate) fn top_bar(&mut self, ui: &mut Ui, bar: Rect) {
        ui.painter().rect_filled(bar, 0.0, see_through::fill(ui.ctx(), PANEL_HEADER));
        let right = self.right(ui, bar, None);
        let left = self.left(ui, bar, right);
        self.middle(ui, Rect::from_min_max(pos2(left + gap::L, bar.top()), pos2(right - gap::L, bar.bottom())), bar.center().x, None);
    }

    /// Draws the bar over the window of another view: the same, without what is about all of Kiln.
    pub(crate) fn view_bar(&mut self, ui: &mut Ui, bar: Rect, place: Where) {
        ui.painter().rect_filled(bar, 0.0, see_through::fill(ui.ctx(), PANEL_HEADER));
        let right = self.right(ui, bar, place);
        let room = Rect::from_min_max(pos2(bar.left() + gap::M, bar.top()), pos2(right, bar.bottom()));
        let mut row = ui.new_child(UiBuilder::new().max_rect(room).layout(Layout::left_to_right(Align::Center)).id_salt("kiln_left"));
        row.spacing_mut().item_spacing.x = gap::S;
        let menu = self.main_menu(&mut row, place);
        let left = if self.alone().is_none() { self.add_button(&mut row, place) } else { menu }.right();
        self.middle(ui, Rect::from_min_max(pos2(left + gap::L, bar.top()), room.max), bar.center().x, place);
    }

    /// Home, the menu, the project and Add. Gives where they end.
    fn left(&mut self, ui: &mut Ui, bar: Rect, right: f32) -> f32 {
        let place = Rect::from_min_max(pos2(bar.left() + gap::M, bar.top()), pos2(right, bar.bottom()));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Center)).id_salt("kiln_left"));
        ui.spacing_mut().item_spacing.x = gap::S;
        let is_home = self.page == Page::Home;
        let home = if bar.width() < NAMES_FROM { Button::icon(Icon::Flame, "Kiln") } else { Button::quiet("Kiln").with_icon(Icon::Flame) };
        let home = home.chosen(is_home).tip("Home: your modules, files and projects (Alt+Home)");
        if home.show(&mut ui).clicked() {
            self.run(Request::Home, &ui.ctx().clone(), None);
        }
        self.main_menu(&mut ui, None);
        ui.add_space(gap::M);
        let end = self.project_menu(&mut ui, bar.width()).right();
        if self.page == Page::Canvas && self.open.is_some() && self.alone().is_none() {
            self.add_button(&mut ui, None).right()
        } else {
            end
        }
    }

    /// The button that opens the menu of what can be added to the big canvas.
    fn add_button(&mut self, ui: &mut Ui, place: Where) -> Rect {
        // In a canvas the keys are for what is drawn there. They need the pointer over the big canvas, but the button must not
        // become narrower under a pointer that comes to it.
        let keys = if self.views[self.at(place)].board.works_in().is_none() { ACTIONS.keys(ui.ctx(), "add") } else { String::new() };
        let add = Button::quiet("Add").with_icon(Icon::Plus).tip("A module, a document, a node or a comment").keys(keys);
        let shown = add.show(ui);
        if shown.clicked() {
            self.run(Request::Add, &ui.ctx().clone(), place);
        }
        shown.rect
    }

    /// Everything at the right end. Gives where it begins.
    fn right(&mut self, ui: &mut Ui, bar: Rect, view: Where) -> f32 {
        let place = bar.shrink2(vec2(gap::M, 0.0));
        let layout = Layout::right_to_left(Align::Center);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(place).layout(layout).id_salt("kiln_right"));
        let ui = &mut ui;
        ui.spacing_mut().item_spacing.x = gap::S;
        let ctx = ui.ctx().clone();
        let mut asked = None;
        let before = ui.cursor().right();
        if let Some(Who::Module(id)) = self.here(view)
            && let Some(open) = &mut self.open
        {
            open.ask(id, |module, kiln| module.end(ui, kiln));
        }
        if ui.cursor().right() < before {
            ui.add_space(gap::M);
        }
        if Button::icon(Icon::Help, "Help").tip("Help and shortcuts").keys(Fixed::Help.keys()).show(ui).clicked() {
            asked = Some(Request::Help);
        }
        if view.is_none() {
            let gear = Button::icon(Icon::Gear, "Settings").tip("The look, the keys, updates and all else").keys(Fixed::Settings.keys());
            let is_shown = self.program.settings().is_some_and(|id| self.page == Page::Screen(id));
            if gear.chosen(is_shown).on_if(self.program.settings().is_some()).why_off(NO_SETTINGS).show(ui).clicked() {
                asked = Some(if is_shown { Request::Close } else { Request::Settings });
            }
            ui.add_space(gap::M);
            if search_field(ui, bar.width() >= SEARCH_WORDS_FROM).clicked() {
                asked = Some(Request::Search);
            }
            ui.add_space(gap::M);
            for place in self.program.places().into_iter().rev() {
                if self.place_button(ui, &place).clicked() {
                    asked = Some(Request::Show(place.kind));
                }
            }
        }
        if let Some(open) = self.open.as_ref().filter(|_| self.shows_canvas(view)) {
            ui.add_space(gap::M);
            let tip = "One more window on the same canvas, with its own place and zoom";
            if Button::icon(Icon::PopOut, "New view").tip(tip).keys(Fixed::NewView.keys()).show(ui).clicked() {
                asked = Some(Request::NewView);
            }
            for redo in [true, false] {
                let next = open.next_step(&self.views[self.at(view)].board, redo);
                if undo_button(ui, next, redo).clicked() {
                    asked = Some(if redo { Request::Redo } else { Request::Undo });
                }
            }
            if bar.width() >= STATE_FROM {
                ui.add_space(gap::M);
            }
            if save_state(ui, open.is_saving(), &open.unsaved_names(), bar.width() >= STATE_FROM).clicked() {
                asked = Some(Request::Save);
            }
        }
        if view.is_none() {
            let mut kiln = Requests::new(project_of(&self.open, &self.opening));
            self.program.passing(ui, &mut kiln);
            let asks = kiln.taken();
            self.answer(asks, &ctx, view);
        }
        let left = ui.min_rect().left();
        if let Some(request) = asked {
            self.run(request, &ctx, view);
        }
        left
    }

    /// A button that leads to a module or a screen: its icon, and how much waits there.
    fn place_button(&self, ui: &mut Ui, place: &crate::window::Place) -> Response {
        let screen = self.screen(place.kind).map(|screen| screen.name);
        let name = self.kind(place.kind).map(|kind| kind.name).or(screen).unwrap_or(place.kind);
        let is_open = matches!(self.here(None), Some(Who::Module(id) | Who::Screen(id)) if id == place.kind);
        let count = tabs::Count::new(ui.painter(), place.count);
        let size = vec2(ICON_BUTTON + count.width(), CONTROL);
        let spoken = if place.count == 0 { name.to_string() } else { format!("{name}, {}", place.count) };
        let resp = by_hand::area_chosen(ui, size, Sense::click(), &spoken, is_open);
        states::choice(ui.painter(), resp.rect, State::of(&resp, is_open));
        states::focus_ring(ui, &resp);
        let at = resp.rect.left_center() + vec2(ICON_BUTTON / 2.0, 0.0);
        place.icon.draw(ui.painter(), at, place.ink);
        count.draw(ui.painter(), at + vec2(ICON / 2.0, 0.0), false);
        tip::titled(resp, name, &place.tip)
    }

    /// Lets the module draw its part, in the middle of the bar when there is room for that.
    fn middle(&mut self, ui: &mut Ui, place: Rect, centre: f32, view: Where) {
        let (Some(Who::Module(id)), Some(open)) = (self.here(view), &mut self.open) else { return };
        if place.width() < MIDDLE_LEAST {
            return;
        }
        // As wide as it was in the last frame; in the first one it is measured, and drawn again in the right place. It has
        // all the room it wants, so nothing wraps; one that is wider than the place is only measured.
        let fits = self.middle <= place.width();
        let left = (centre - self.middle / 2.0).min(place.right() - self.middle).max(place.left());
        let rect = Rect::from_min_size(pos2(left, place.top()), vec2(ENDLESS, place.height()));
        let layout = Layout::left_to_right(Align::Center);
        let build = UiBuilder::new().max_rect(rect).layout(layout).id_salt("kiln_middle");
        let mut inside = ui.new_child(if fits { build } else { build.invisible() });
        inside.set_clip_rect(place.intersect(ui.clip_rect()));
        let ctx = ui.ctx().clone();
        open.ask(id, |module, kiln| module.middle(&mut inside, kiln));
        let took = inside.min_rect().width();
        if (took - self.middle).abs() > 0.5 {
            self.middle = took;
            ctx.request_discard("the middle of the top bar has another width");
        }
    }

    /// The menu with everything that Kiln, the big canvas and the module in this window can do.
    fn main_menu(&mut self, ui: &mut Ui, view: Where) -> Rect {
        let mut asked = None;
        let button = Button::icon(Icon::Menu, "Menu").tip("Files, undo, and all that can be done here");
        let shown = button.menu(ui, |ui| {
            let (here, canvas) = (self.here(view), self.shows_canvas(view) && self.open.is_some());
            Item::new("File").sub(ui, |ui| self.file_menu(ui, view, &mut asked));
            Item::new(EDIT)
                .on_if(canvas)
                .why_off(if self.alone().is_some() { "Go back to the file first" } else { "Open the big canvas first" })
                .sub(ui, |ui| {
                    let Some(open) = &self.open else { return };
                    for redo in [false, true] {
                        let next = open.next_step(&self.views[self.at(view)].board, redo);
                        if undo_item(next, redo).show(ui).clicked() {
                            asked = Some(if redo { Request::Redo } else { Request::Undo });
                        }
                    }
                    // Actions that a module calls Edit stand in this one.
                    for (who, list, _, actions) in here.into_iter().flat_map(|who| self.groups(who)).filter(|(.., name, _)| *name == EDIT) {
                        ui.separator();
                        self.action_rows(ui, view, (who, list), actions, &mut asked);
                    }
                });
            if canvas && self.alone().is_none() {
                ui.separator();
                self.action_menus(ui, view, Who::Board, &mut asked);
            }
            if let Some(who) = here {
                ui.separator();
                self.action_menus(ui, view, who, &mut asked);
            }
            ui.separator();
            for (name, icon, key, request) in [
                ("Search", Icon::Search, Fixed::Search, Request::Search),
                ("Messages", Icon::Info, Fixed::Messages, Request::Messages),
                ("Settings", Icon::Gear, Fixed::Settings, Request::Settings),
                ("Help", Icon::Help, Fixed::Help, Request::Help),
                ("Fullscreen", Icon::Expand, Fixed::Fullscreen, Request::Fullscreen),
            ] {
                let is_on = request != Request::Settings || self.program.settings().is_some();
                if Item::new(name).icon(icon).keys(key.keys()).on_if(is_on).why_off(NO_SETTINGS).show(ui).clicked() {
                    asked = Some(request);
                }
            }
            ui.separator();
            if Item::new("Quit Kiln").icon(Icon::Leave).show(ui).clicked() {
                asked = Some(Request::Quit);
            }
        });
        if let Some(request) = asked {
            self.run(request, &ui.ctx().clone(), view);
        }
        shown.response.rect
    }

    /// The menu File.
    fn file_menu(&self, ui: &mut Ui, view: Where, asked: &mut Option<Request>) {
        let module = if let Some(Who::Module(id)) = self.here(view) { self.kind(id) } else { None };
        let (kind, is_open) = (module.filter(|kind| kind.files.is_some()), self.open.is_some());
        let new = kind.and_then(|kind| kind.files).map_or("New document".into(), |files| format!("New {}", files.name.to_lowercase()));
        let single = self.document_here(view).map(|_| Request::SaveSingle);
        let none = "Open a project first";
        let no_new = module.map_or("Click in the group of a module first".into(), |module| format!("{} has no files yet", module.name));
        let rows = [
            (new, Icon::Plus, Some(Fixed::New), kind.map(|kind| Request::New(kind.id)), no_new.as_str()),
            ("Open…".into(), Icon::Folder, Some(Fixed::Open), self.opens_files().then_some(Request::ChooseFile), "No module has files yet"),
            ("Save".into(), Icon::Save, Some(Fixed::Save), is_open.then_some(Request::Save), none),
            ("Save a copy as one file…".into(), Icon::Export, None, single, "Click in a canvas first"),
            ("New view".into(), Icon::PopOut, Some(Fixed::NewView), is_open.then_some(Request::NewView), none),
            (
                "Close".into(),
                Icon::Close,
                Some(Fixed::Close),
                self.closes(view).then_some(Request::Close),
                "Only another view, a screen or a file without a project can be closed",
            ),
        ];
        for (name, icon, key, request, why) in rows {
            let keys = key.map(Fixed::keys).unwrap_or_default();
            let item = Item::new(name).icon(icon).keys(keys).on_if(request.is_some()).why_off(why);
            if item.show(ui).clicked() {
                *asked = request;
            }
        }
        ui.separator();
        // On Home, the files of every module.
        let recent: Vec<_> = self.remembered.recent.iter().filter(|file| kind.is_none_or(|kind| kind.opens(file))).collect();
        Item::new("Open recent").icon(Icon::History).on_if(!recent.is_empty()).why_off("No file was open yet").sub(ui, |ui| {
            for file in recent {
                if Item::new(crate::files::name_of(file)).tip(self.path_words(file)).show(ui).clicked() {
                    *asked = Some(Request::Open(file.clone()));
                }
            }
            ui.separator();
            if Item::new("Clear this list").icon(Icon::Clear).show(ui).clicked() {
                *asked = Some(Request::ForgetRecent(kind.map(|kind| kind.id)));
            }
        });
        if let Some(kind) = kind.filter(|kind| kind.has_example) {
            let about = "A filled-in document that shows what this module can do";
            if Item::new("Open an example").icon(Icon::Sparkle).tip(about).show(ui).clicked() {
                *asked = Some(Request::Example(kind.id));
            }
        }
    }

    /// Whether Close does something in this window.
    pub(crate) fn closes(&self, view: Where) -> bool {
        view.is_some() || matches!(self.page, Page::Screen(_)) || (self.page == Page::Canvas && self.alone().is_some())
    }

    /// The name on the button of the project.
    fn project_name(&self, bar: f32) -> String {
        let most = if bar >= WIDE_FROM { PROJECT } else { PROJECT_NARROW };
        let Some(name) = self.open_name() else { return "No project".into() };
        if name.chars().count() <= most { name.into() } else { name.chars().take(most - 1).chain(['…']).collect() }
    }

    /// The project: a click shows its big canvas. Beside it the projects of this computer, to change to one.
    fn project_menu(&mut self, ui: &mut Ui, bar: f32) -> Rect {
        let name = self.project_name(bar);
        let own = self.project().map(|project| project.folder.clone());
        let (mut asked, mut sets_up) = (None, false);
        let about = match (self.project(), self.alone()) {
            (Some(project), _) => Some((Icon::Board, format!("The big canvas of {}, in {}", project.about.name, project.folder.display()))),
            (None, file) => file.map(|file| {
                let kind = self.program.kinds().iter().find(|kind| kind.opens(file));
                (kind.map_or(Icon::Board, |kind| kind.icon), format!("{}\nIt is in no project", file.display()))
            }),
        };
        let is_open = about.is_some();
        if let Some((icon, about)) = about {
            let button = if bar < NAMES_FROM { Button::icon(icon, &*name) } else { Button::quiet(&*name) };
            let (mut button, ink) = (button.tip(about).chosen(self.page == Page::Canvas), self.project_colour);
            if bar >= WIDE_FROM && own.is_some() {
                button = button.drawn(move |p, at, _| draw_dot(p, at, ink));
            }
            if button.show(ui).clicked() {
                asked = Some(Request::Canvas);
            }
        }
        let button = match is_open.then_some(()) {
            Some(()) => {
                let more = if own.is_some() { "the settings of this one" } else { "closing this file" };
                Button::icon(Icon::Down, "Projects").small().tip(format!("Your projects, and {more}"))
            }
            None if bar < NAMES_FROM => Button::icon(Icon::Folder, name).tip(NO_PROJECT),
            None => Button::quiet(name).tip(NO_PROJECT),
        };
        let shown = button.menu(ui, |ui| {
            let known = Projects::load(&self.folders.state).map(|list| list.value).unwrap_or_default();
            for project in known.sorted() {
                let is_open = own.as_ref() == Some(&project.folder);
                let there = project.folder.is_dir();
                let item = Item::round(is_open, &*project.name).tip(project.folder.display().to_string());
                if item.on_if(there).why_off("Its folder is not there now").show(ui).clicked() && !is_open {
                    asked = Some(Request::Project(Some(project.folder.clone())));
                }
            }
            if known.known.is_empty() && Item::new("Make a project on Home").icon(Icon::Flame).show(ui).clicked() {
                asked = Some(Request::Home);
            }
            ui.separator();
            let settings = Item::new("Project settings…").icon(Icon::Gear).on_if(own.is_some()).why_off(if is_open {
                "This file is in no project"
            } else {
                "No project is open"
            });
            sets_up = settings.show(ui).clicked();
            let close = if self.alone().is_some() { "Close the file" } else { "Close the project" };
            if Item::new(close).icon(Icon::Close).on_if(is_open).why_off("No project is open").show(ui).clicked() {
                asked = Some(Request::Project(None));
            }
        });
        if let Some(project) = self.open.as_ref().map(|open| &open.project).filter(|_| sets_up) {
            self.program.set_up(project);
        }
        if let Some(request) = asked {
            self.run(request, &ui.ctx().clone(), None);
        }
        shown.response.rect
    }

    /// The groups of what something can do that a menu can show.
    fn groups(&self, who: Who) -> Vec<Group> {
        let id = match who {
            Who::Board => BOARD_ID,
            Who::Module(id) | Who::Screen(id) => id,
        };
        let can = |action: &&'static Action| action.mouse.is_none() && !action.held;
        let of = |list: &&'static ActionList| {
            let list = *list;
            list.groups.iter().map(move |(name, actions)| (who, list, *name, actions.iter().filter(can).collect()))
        };
        self.lists(id).iter().flat_map(of).filter(|(.., actions): &Group| !actions.is_empty()).collect()
    }

    /// A submenu for each group of what something can do. Groups with the same name are one.
    fn action_menus(&self, ui: &mut Ui, view: Where, who: Who, asked: &mut Option<Request>) {
        let groups = self.groups(who);
        for (n, (_, _, name, _)) in groups.iter().enumerate().filter(|(_, (.., name, _))| *name != EDIT) {
            if groups[..n].iter().any(|(.., other, _)| other == name) {
                continue;
            }
            Item::new(*name).sub(ui, |ui| {
                for (who, list, _, actions) in groups.iter().filter(|(.., other, _)| other == name) {
                    self.action_rows(ui, view, (*who, list), actions.clone(), asked);
                }
            });
        }
    }

    /// A row for each action, ticked or greyed as it stands now.
    fn action_rows(
        &self,
        ui: &mut Ui,
        view: Where,
        (who, list): (Who, &'static ActionList),
        actions: Vec<&'static Action>,
        asked: &mut Option<Request>,
    ) {
        let id = match who {
            Who::Board => BOARD_ID,
            Who::Module(id) | Who::Screen(id) => id,
        };
        for action in actions {
            let now = self.now(who, action.id, view);
            let mut on = now.on.unwrap_or_default();
            let item = if now.on.is_some() {
                Item::tick(&mut on, action.name).keys(list.keys(ui.ctx(), action.id)).tip(action.tip)
            } else {
                list.as_item(ui.ctx(), action.id)
            };
            if item.on_if(now.off.is_none()).why_off(now.off.unwrap_or_default()).show(ui).clicked() {
                *asked = Some(Request::Run(id, list.id, action.id));
            }
        }
    }
}

/// What the button says without a project.
const NO_PROJECT: &str = "Choose a project here, or make one on Home";

/// The dot in the colour of a project.
fn draw_dot(p: &Painter, at: Pos2, ink: Color32) {
    p.circle_filled(at, ICON / 4.0, ink);
}

/// A group of what can be done: who does it, its list, its name, and those of its actions that a click can do.
type Group = (Who, &'static ActionList, &'static str, Vec<&'static Action>);

/// The icon, the name and the keys of Undo, or of Redo.
fn undo_look(redo: bool) -> (Icon, &'static str, String) {
    if redo { (Icon::Redo, "Redo", Fixed::Redo.keys()) } else { (Icon::Undo, "Undo", Fixed::Undo.keys()) }
}

/// Undo or Redo in the bar. Its tip names the step.
fn undo_button(ui: &mut Ui, next: Option<String>, redo: bool) -> Response {
    let (icon, name, keys) = undo_look(redo);
    let why = format!("Nothing to {}", name.to_lowercase());
    Button::icon(icon, name).keys(keys).on_if(next.is_some()).tip(next.unwrap_or_default()).why_off(why).show(ui)
}

/// Undo or Redo in the menu, with the name of the step.
fn undo_item(next: Option<String>, redo: bool) -> Item<'static> {
    let (icon, name, keys) = undo_look(redo);
    let why = format!("Nothing to {}", name.to_lowercase());
    let words = next.as_ref().map_or(name.into(), |step| format!("{name} {step}"));
    Item::new(words).icon(icon).keys(keys).on_if(next.is_some()).why_off(why)
}

/// Whether everything is saved. A click saves it. Without `words` it is an icon, grey when there is nothing to save.
fn save_state(ui: &mut Ui, is_saving: bool, unsaved: &[String], words: bool) -> Response {
    const MOST: usize = 8;
    let (state, mut about) = match (is_saving, unsaved) {
        (true, _) => ("Saving…", "Your work is being written".to_string()),
        (_, []) => ("Saved", "Everything is saved".to_string()),
        (_, names) => {
            let names = names.iter().take(MOST).map(String::as_str).collect::<Vec<_>>().join("\n");
            ("Unsaved", format!("Click to save:\n{names}"))
        }
    };
    if unsaved.len() > MOST && !is_saving {
        about += &format!("\nand {} more", unsaved.len() - MOST);
    }
    if !words {
        let can_save = !is_saving && !unsaved.is_empty();
        return Button::icon(Icon::Save, state).tip(about.clone()).keys(Fixed::Save.keys()).on_if(can_save).why_off(about).show(ui);
    }
    let (p, font) = (ui.painter().clone(), FontId::proportional(text::SMALL));
    // Room for the longest one, so that nothing beside it moves.
    let width = ["Saving…", "Unsaved", "Saved"].map(|word| words::width(&p, word, font.clone())).into_iter().fold(0.0, f32::max);
    let resp = by_hand::area(ui, vec2(width + gap::S * 2.0, CONTROL), Sense::click(), state);
    states::choice(&p, resp.rect, State::of(&resp, false));
    states::focus_ring(ui, &resp);
    let ink = if unsaved.is_empty() { TEXT_MUTED } else { TEXT_SECONDARY };
    p.text(resp.rect.center(), egui::Align2::CENTER_CENTER, state, font, ink);
    resp.on_hover_ui(|ui| tip::card(ui, state, &Fixed::Save.keys(), &about, ""))
}

/// The search: looks like a field, and opens the real one. Without `words` it is an icon like those beside it.
fn search_field(ui: &mut Ui, words: bool) -> Response {
    let about = "Finds modules, files and everything Kiln can do";
    if !words {
        return Button::icon(Icon::Search, "Search").tip(about).keys(Fixed::Search.keys()).show(ui);
    }
    let resp = by_hand::area(ui, vec2(SEARCH, CONTROL), Sense::click(), "Search");
    let (p, rect) = (ui.painter(), resp.rect);
    p.rect_filled(rect, ROUND, if resp.hovered() { HOVER } else { BAR });
    states::focus_ring(ui, &resp);
    Icon::Search.draw(p, rect.left_center() + vec2(gap::S + ICON / 2.0, 0.0), TEXT_SECONDARY);
    let at = rect.left_center() + vec2(gap::S * 2.0 + ICON, 0.0);
    p.text(at, egui::Align2::LEFT_CENTER, "Search Kiln", FontId::proportional(text::BODY), TEXT_SECONDARY);
    keys::draw(p, rect.right_center() - vec2(gap::S, 0.0), &Fixed::Search.keys(), TEXT_MUTED);
    tip::titled(resp, "Search", about)
}
