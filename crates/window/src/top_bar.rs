//! The top bar: from the left Home, the menu, the tabs of the open modules and the project; from the right the main action
//! of the module, help, settings, the search, the buttons to other modules, undo and the file; in between what the module
//! puts there. The right side is measured first and always keeps its room, so nothing overlaps: what has no room left of it
//! goes into menus.
use crate::module::{Request, Requests};
use crate::open::{OpenId, Opened};
use crate::window::{KilnWindow, NO_SETTINGS};
use egui::{Align, Color32, FontId, Layout, Painter, Pos2, Rect, Response, Sense, Ui, UiBuilder, pos2, vec2};
use kiln_commands::{Action, ActionList, Fixed};
use kiln_controls::menu::Item;
use kiln_controls::{Button, by_hand, tabs, text as words, tip};
use kiln_look::colours::*;
use kiln_look::sizes::{CONTROL, ICON, ICON_BUTTON, ROUND, gap, text};
use kiln_look::{Icon, State, keys, see_through, states};
use kiln_project::list::Projects;

/// From this width on the search shows its words. A laptop keeps that room for the tabs.
const SEARCH_WORDS_FROM: f32 = 1440.0;
const SEARCH: f32 = 190.0;
/// From this width on the file has room for its state, and the project for a long name.
const WIDE_FROM: f32 = 1100.0;
/// From this width on Home and the project have their names beside their icons.
const NAMES_FROM: f32 = 720.0;
/// From this width on the file shows in the bar.
const FILE_FROM: f32 = 900.0;
const FILE: f32 = 200.0;
const FILE_NARROW: f32 = 112.0;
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
        let shown = self.open.shown().filter(|opened| !opened.away).map(|opened| opened.id);
        let right = self.right(ui, bar, shown, false);
        let left = self.left(ui, bar, right);
        let project = self.project_width(ui, bar.width());
        let free = right - left - project - gap::L;
        // The middle gets what the open tab leaves it.
        let least = self.least_tabs(ui);
        let middle = shown.map_or(0.0, |id| {
            let place = Rect::from_min_max(pos2(left + least + project + gap::L, bar.top()), pos2(right - gap::L, bar.bottom()));
            self.middle(ui, place, bar.center().x, id)
        });
        let tabs = (free - middle).max(least.min(free)).max(0.0);
        let tabs = Rect::from_min_max(pos2(left, bar.top() + gap::S), pos2(left + tabs, bar.bottom()));
        let end = self.tabs_end(ui, tabs);
        self.module_tabs(ui, tabs);
        let place = Rect::from_min_size(pos2(end + gap::S, bar.top()), vec2(project, bar.height()));
        self.project_menu(ui, place, bar.width());
    }

    /// Draws the bar over the window of one open file: the same, without what is about all of Kiln.
    pub(crate) fn own_bar(&mut self, ui: &mut Ui, bar: Rect, id: OpenId) {
        ui.painter().rect_filled(bar, 0.0, see_through::fill(ui.ctx(), PANEL_HEADER));
        let right = self.right(ui, bar, Some(id), true);
        let left = bar.left() + gap::M;
        let place = Rect::from_min_max(pos2(left, bar.top()), pos2(right, bar.bottom()));
        let mut row = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Center)).id_salt("kiln_left"));
        let menu = self.main_menu(&mut row, Some(id));
        self.middle(ui, Rect::from_min_max(pos2(menu.right() + gap::L, bar.top()), place.max), bar.center().x, id);
    }

    /// Home and the menu. Gives where they end.
    fn left(&mut self, ui: &mut Ui, bar: Rect, right: f32) -> f32 {
        let place = Rect::from_min_max(pos2(bar.left() + gap::M, bar.top()), pos2(right, bar.bottom()));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Center)).id_salt("kiln_left"));
        ui.spacing_mut().item_spacing.x = gap::S;
        let is_home = self.open.shown().is_none();
        let home = if bar.width() < NAMES_FROM { Button::icon(Icon::Flame, "Kiln") } else { Button::quiet("Kiln").with_icon(Icon::Flame) };
        let home = home.chosen(is_home).tip("Home: your modules and recent files (Alt+Home)");
        if home.show(&mut ui).clicked() {
            self.run(Request::Home, &ui.ctx().clone(), None);
        }
        let about = self.open.shown().map(|opened| opened.id);
        self.main_menu(&mut ui, about).right() + gap::M
    }

    /// Everything at the right end, for the open file `about`. Gives where it begins.
    fn right(&mut self, ui: &mut Ui, bar: Rect, about: Option<OpenId>, own: bool) -> f32 {
        let place = bar.shrink2(vec2(gap::M, 0.0));
        let layout = Layout::right_to_left(Align::Center);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(place).layout(layout).id_salt("kiln_right"));
        let ui = &mut ui;
        ui.spacing_mut().item_spacing.x = gap::S;
        let ctx = ui.ctx().clone();
        let mut asked = None;
        let before = ui.cursor().right();
        if let Some(id) = about {
            self.ask_module(id, &ctx, |module, kiln| module.end(ui, kiln));
        }
        if ui.cursor().right() < before {
            ui.add_space(gap::M);
        }
        if Button::icon(Icon::Help, "Help").tip("Help and shortcuts").keys(Fixed::Help.keys()).show(ui).clicked() {
            asked = Some(Request::Help);
        }
        if own {
            let back = Button::icon(Icon::PopOut, "Move back").tip("Moves it back into Kiln's window").keys(Fixed::OwnWindow.keys());
            if back.show(ui).clicked() {
                asked = Some(Request::OwnWindow);
            }
        } else {
            let gear = Button::icon(Icon::Gear, "Settings").tip("The look, the keys, updates and all else").keys(Fixed::Settings.keys());
            if gear.on_if(self.program.settings().is_some()).why_off(NO_SETTINGS).show(ui).clicked() {
                asked = Some(Request::Settings);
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
        if let Some(opened) = about.and_then(|id| self.open.get(id)) {
            ui.add_space(gap::M);
            for redo in [true, false] {
                if undo_button(ui, opened, redo).clicked() {
                    asked = Some(if redo { Request::Redo } else { Request::Undo });
                }
            }
            // Without room for it, the tab of the file says the same.
            if opened.kind.files.is_some() && (own || bar.width() >= FILE_FROM) {
                ui.add_space(gap::M);
                let is_saving = self.saving.iter().any(|saving| saving.id == opened.id);
                let path = opened.file.as_ref().map(|file| self.path_words(file));
                if file_place(ui, opened, is_saving, path, bar.width() >= WIDE_FROM).clicked() {
                    asked = Some(Request::Save);
                }
            }
        }
        if !own {
            let mut kiln = Requests::new(self.project.as_ref(), None, false);
            self.program.passing(ui, &mut kiln);
            let taken = kiln.taken();
            self.answer(taken, &ctx, about);
        }
        let left = ui.min_rect().left();
        if let Some(request) = asked {
            self.run(request, &ctx, about);
        }
        left
    }

    /// A button that leads to a module: its icon, and how much waits there.
    fn place_button(&self, ui: &mut Ui, place: &crate::window::Place) -> Response {
        let name = self.kind(place.kind).map_or(place.kind, |kind| kind.name);
        let is_open = self.open.shown().is_some_and(|opened| opened.kind.id == place.kind);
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

    /// Lets the module draw its part, in the middle of the bar when there is room for that. Gives the room it took.
    fn middle(&mut self, ui: &mut Ui, place: Rect, centre: f32, id: OpenId) -> f32 {
        if place.width() < MIDDLE_LEAST {
            return 0.0;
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
        self.ask_module(id, &ctx, |module, kiln| module.middle(&mut inside, kiln));
        let took = inside.min_rect().width();
        if (took - self.middle).abs() > 0.5 {
            self.middle = took;
            ctx.request_discard("the middle of the top bar has another width");
        }
        if took == 0.0 || !fits { 0.0 } else { place.right() - left + gap::L }
    }

    /// The menu with everything Kiln and the module `about` can do.
    fn main_menu(&mut self, ui: &mut Ui, about: Option<OpenId>) -> Rect {
        let mut asked = None;
        let button = Button::icon(Icon::Menu, "Menu").tip("Files, undo, and all that the open module can do");
        let shown = button.menu(ui, |ui| {
            let opened = about.and_then(|id| self.open.get(id));
            Item::new("File").sub(ui, |ui| self.file_menu(ui, opened, &mut asked));
            Item::new("Edit").on_if(opened.is_some()).why_off("Nothing is open").sub(ui, |ui| {
                if let Some(opened) = opened {
                    for redo in [false, true] {
                        if undo_item(opened, redo).show(ui).clicked() {
                            asked = Some(if redo { Request::Redo } else { Request::Undo });
                        }
                    }
                    // Actions that a module calls Edit stand in this one.
                    for (list, _, actions) in groups(opened).filter(|(_, name, _)| *name == EDIT) {
                        ui.separator();
                        action_rows(ui, opened, list, actions, &mut asked);
                    }
                }
            });
            if let Some(opened) = opened {
                action_menus(ui, opened, &mut asked);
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
            self.run(request, &ui.ctx().clone(), about);
        }
        shown.response.rect
    }

    /// The menu File.
    fn file_menu(&self, ui: &mut Ui, opened: Option<&Opened>, asked: &mut Option<Request>) {
        let files = opened.filter(|opened| opened.kind.files.is_some());
        let none = "Open a module that works on files first";
        let new = files.map(|opened| Request::New(opened.kind.id));
        let own = if opened.is_some_and(|opened| opened.away) { "Move back into Kiln's window" } else { "Move into its own window" };
        let file = files.and_then(|opened| opened.file.as_deref());
        let unsaved = self.open.all().iter().any(Opened::is_unsaved);
        let single = files.map_or(Err(none), |_| self.can_be_single(file));
        let rows = [
            ("New file", Icon::Plus, Some(Fixed::New), new, none),
            ("Open…", Icon::Folder, Some(Fixed::Open), Some(Request::ChooseFile), ""),
            ("Save", Icon::Save, Some(Fixed::Save), files.map(|_| Request::Save), none),
            ("Save as…", Icon::Save, Some(Fixed::SaveAs), files.map(|_| Request::SaveAs), none),
            ("Save all", Icon::Save, Some(Fixed::SaveAll), unsaved.then_some(Request::SaveAll), "Everything is saved"),
            ("Save a copy as one file…", Icon::Export, None, single.ok().map(|_| Request::SaveSingle), single.err().unwrap_or_default()),
            ("Rename…", Icon::Rename, None, file.map(|_| Request::Rename), if files.is_some() { "Save it first" } else { none }),
            (own, Icon::PopOut, Some(Fixed::OwnWindow), opened.map(|_| Request::OwnWindow), "Open a module first"),
            ("Close", Icon::Close, Some(Fixed::Close), opened.map(|_| Request::Close), "Nothing is open"),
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
        let kind = files.map(|opened| opened.kind);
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
            let about = "A filled-in file that shows what this module can do";
            if Item::new("Open an example").icon(Icon::Sparkle).tip(about).show(ui).clicked() {
                *asked = Some(Request::Example(kind.id));
            }
        }
    }

    /// Where the tabs end that `tabs` has room for: the project stands right after them.
    fn tabs_end(&self, ui: &Ui, tabs: Rect) -> f32 {
        tabs.left() + self.tabs_width(ui, tabs.width()).min(tabs.width())
    }

    /// The name on the button of the project.
    fn project_name(&self, bar: f32) -> String {
        let most = if bar >= WIDE_FROM { PROJECT } else { PROJECT_NARROW };
        let Some(project) = &self.project else { return "No project".into() };
        let name = &project.about.name;
        if name.chars().count() <= most { name.clone() } else { name.chars().take(most - 1).chain(['…']).collect() }
    }

    /// Whether there is room for the dot in the project's colour.
    fn has_dot(&self, bar: f32) -> bool {
        self.project.is_some() && bar >= WIDE_FROM
    }

    /// The room for that button.
    fn project_width(&self, ui: &Ui, bar: f32) -> f32 {
        if bar < NAMES_FROM {
            return ICON_BUTTON;
        }
        let marks = if self.has_dot(bar) { 2.0 } else { 1.0 };
        kiln_controls::button::width(ui, &self.project_name(bar)) + marks * (ICON + gap::M)
    }

    /// The projects of this computer, to change to one.
    fn project_menu(&mut self, ui: &mut Ui, place: Rect, bar: f32) {
        let name = self.project_name(bar);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Center)).id_salt("kiln_project"));
        let own = self.project.as_ref().map(|project| project.folder.clone());
        let about = match &self.project {
            Some(project) => format!("{} in {}", project.about.name, project.folder.display()),
            None => "Files are not in a project. Choose one here, or make one on Home".into(),
        };
        let (mut asked, mut sets_up) = (None, false);
        let mut button = if bar < NAMES_FROM { Button::icon(Icon::Folder, name) } else { Button::quiet(name) }.tip(about);
        if self.has_dot(bar) {
            let ink = self.project_colour;
            button = button.drawn(move |p, at, _| draw_dot(p, at, ink));
        }
        button.menu(&mut ui, |ui| {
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
            let settings = Item::new("Project settings…").icon(Icon::Gear).on_if(own.is_some()).why_off("No project is open");
            sets_up = settings.show(ui).clicked();
            if Item::new("Close the project").icon(Icon::Close).on_if(own.is_some()).why_off("No project is open").show(ui).clicked() {
                asked = Some(Request::Project(None));
            }
        });
        if let Some(project) = self.project.as_ref().filter(|_| sets_up) {
            self.program.set_up(project);
        }
        if let Some(request) = asked {
            self.run(request, &ui.ctx().clone(), None);
        }
    }
}

/// The dot in the colour of a project.
fn draw_dot(p: &Painter, at: Pos2, ink: Color32) {
    p.circle_filled(at, ICON / 4.0, ink);
}

/// A group of what a module can do: its list, its name, and those of its actions that a click can do.
type Group = (&'static ActionList, &'static str, Vec<&'static Action>);

/// The groups that a menu can show.
fn groups(opened: &Opened) -> impl Iterator<Item = Group> + use<> {
    let lists = if opened.broke.is_some() { &[] } else { opened.kind.actions };
    let can = |action: &&'static Action| action.mouse.is_none() && !action.held;
    let of =
        move |list: &'static ActionList| list.groups.iter().map(move |(name, actions)| (list, *name, actions.iter().filter(can).collect()));
    lists.iter().flat_map(move |list| of(list)).filter(|(_, _, actions): &Group| !actions.is_empty())
}

/// A submenu for each group of what a module can do, under a line.
fn action_menus(ui: &mut Ui, opened: &Opened, asked: &mut Option<Request>) {
    for (i, (list, name, actions)) in groups(opened).filter(|(_, name, _)| *name != EDIT).enumerate() {
        if i == 0 {
            ui.separator();
        }
        Item::new(name).sub(ui, |ui| action_rows(ui, opened, list, actions, asked));
    }
}

/// A row for each action, ticked or greyed as the module says.
fn action_rows(ui: &mut Ui, opened: &Opened, list: &ActionList, actions: Vec<&'static Action>, asked: &mut Option<Request>) {
    for action in actions {
        let now = opened.peek(|module| module.now(action.id));
        let mut on = now.on.unwrap_or_default();
        let item = if now.on.is_some() {
            Item::tick(&mut on, action.name).keys(list.keys(ui.ctx(), action.id)).tip(action.tip)
        } else {
            list.as_item(ui.ctx(), action.id)
        };
        if item.on_if(now.off.is_none()).why_off(now.off.unwrap_or_default()).show(ui).clicked() {
            *asked = Some(Request::Run(opened.kind.id, list.id, action.id));
        }
    }
}

/// The icon, the name and the keys of Undo, or of Redo.
fn undo_look(redo: bool) -> (Icon, &'static str, String) {
    if redo { (Icon::Redo, "Redo", Fixed::Redo.keys()) } else { (Icon::Undo, "Undo", Fixed::Undo.keys()) }
}

/// Undo or Redo in the bar. Its tip names the step.
fn undo_button(ui: &mut Ui, opened: &Opened, redo: bool) -> Response {
    let (icon, name, keys) = undo_look(redo);
    let next = opened.next_step(redo);
    let why = format!("Nothing to {}", name.to_lowercase());
    Button::icon(icon, name).keys(keys).on_if(next.is_some()).tip(next.unwrap_or_default()).why_off(why).show(ui)
}

/// Undo or Redo in the menu, with the name of the step.
fn undo_item(opened: &Opened, redo: bool) -> Item<'static> {
    let (icon, name, keys) = undo_look(redo);
    let next = opened.next_step(redo);
    let why = format!("Nothing to {}", name.to_lowercase());
    let words = next.as_ref().map_or(name.into(), |step| format!("{name} {step}"));
    Item::new(words).icon(icon).keys(keys).on_if(next.is_some()).why_off(why)
}

/// The name of the open file and whether it is saved. A click saves it. In a narrow window only the name shows.
fn file_place(ui: &mut Ui, opened: &Opened, is_saving: bool, path: Option<String>, wide: bool) -> Response {
    let (state, about) = match (is_saving, opened.is_unsaved()) {
        (true, _) => ("Saving…", "It is being written"),
        (_, true) => ("Unsaved", "It has changes that are not saved. Click to save them"),
        (_, false) if opened.file.is_none() => ("", "Nothing was done in it yet"),
        _ => ("Saved", "Everything is saved"),
    };
    let p = ui.painter().clone();
    let small = FontId::proportional(text::SMALL);
    // Room for the longest state, so the name stays where it is when it is saved.
    let state_w = if wide {
        gap::M + ["Saving…", "Unsaved"].map(|word| words::width(&p, word, small.clone())).into_iter().fold(0.0, f32::max)
    } else {
        0.0
    };
    let room = if wide { FILE } else { FILE_NARROW } - state_w - gap::S * 2.0;
    let name = opened.name();
    let line = words::one_line(
        &p,
        &words::cut_middle(&p, &name, &FontId::proportional(text::BODY), room),
        FontId::proportional(text::BODY),
        TEXT_SECONDARY,
        room,
    );
    let size = vec2(line.size().x + state_w + gap::S * 2.0, CONTROL);
    let resp = by_hand::area(ui, size, Sense::click(), format!("{name} {state}").trim());
    states::choice(&p, resp.rect, State::of(&resp, false));
    states::focus_ring(ui, &resp);
    let at = pos2(resp.rect.left() + gap::S, resp.rect.center().y);
    let end = at.x + line.size().x;
    p.galley(pos2(at.x, at.y - line.size().y / 2.0), line, TEXT_SECONDARY);
    if wide {
        p.text(pos2(end + gap::M, at.y), egui::Align2::LEFT_CENTER, state, small, TEXT_MUTED);
    }
    resp.on_hover_ui(|ui| tip::card(ui, &path.unwrap_or(name), &Fixed::Save.keys(), about, ""))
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
