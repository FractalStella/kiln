//! What the search finds and the help says, from the modules.
use crate::module::{Kind, Request};
use crate::window::{BOARD, BOARD_ID, KilnWindow, Who};
use egui::Context;
use kiln_commands::Fixed;
use kiln_commands::help::{After, Chapter};
use kiln_commands::search::{Done, Entry};
use kiln_look::Icon;
use kiln_look::colours::{GROUPS, TEXT_SECONDARY};
use kiln_nodes::board::{Item, Place};
use kiln_settings::favourites::Group;
use kiln_work::board::Thing;

/// The favourite modules, among other favourites of Kiln.
const MODULES: Group = Group { kind: "module", project: None };

/// What the user calls the big canvas.
const BOARD_NAME: &str = "Big canvas";

/// The big canvas in the help, the keys and the wallpapers, where it stands beside the modules.
pub fn board() -> Chapter {
    let about = "All modules of the project on one canvas. Each has a group there, and wires join what is in them.";
    Chapter { id: BOARD_ID, title: BOARD_NAME, about, opens: false, lists: BOARD.to_vec(), topics: vec![] }
}

impl KilnWindow {
    /// Everything the search finds now, and what picking it does.
    fn entries(&self, ctx: &Context) -> Vec<(Entry, Request)> {
        let place = self.over;
        let here = self.here(place);
        let entry = |name: &str, kind: &str| Entry { name: name.into(), kind: kind.into(), ..Entry::default() };
        let grey = |icon| Some((icon, TEXT_SECONDARY));
        let mut all: Vec<(Entry, Request)> = Vec::new();
        for kind in self.program.kinds() {
            let favourite = self.favourites.as_ref().map(|favourites| favourites.has(MODULES, kind.id));
            let icon = Some((kind.icon, kind.colour));
            all.push((Entry { icon, words: kind.about.into(), favourite, ..entry(kind.name, "Module") }, Request::Show(kind.id)));
        }
        for screen in self.program.screens() {
            let icon = Some((screen.icon, screen.colour));
            let keys = if self.program.settings() == Some(screen.id) { Fixed::Settings.keys() } else { String::new() };
            all.push((Entry { icon, keys, words: screen.about.into(), ..entry(screen.name, "Kiln") }, Request::Show(screen.id)));
        }
        let new = match here {
            Some(Who::Module(id)) => self.kind(id).filter(|kind| kind.files.is_some()).map(|kind| Request::New(kind.id)),
            _ => None,
        };
        let (is_open, closes) = (self.open.is_some(), self.closes(place));
        let has_board = is_open && self.alone().is_none();
        let kilns = [
            (Fixed::New, Icon::Plus, new),
            (Fixed::Open, Icon::Folder, self.opens_files().then_some(Request::ChooseFile)),
            (Fixed::Save, Icon::Save, is_open.then_some(Request::Save)),
            (Fixed::NewView, Icon::PopOut, is_open.then_some(Request::NewView)),
            (Fixed::Close, Icon::Close, closes.then_some(Request::Close)),
            (Fixed::Fullscreen, Icon::Expand, Some(Request::Fullscreen)),
            (Fixed::Messages, Icon::Info, Some(Request::Messages)),
            (Fixed::Help, Icon::Help, Some(Request::Help)),
        ];
        for (key, icon, request) in kilns {
            if let Some(request) = request {
                all.push((Entry { icon: grey(icon), keys: key.keys(), ..entry(key.name(), "Kiln") }, request));
            }
        }
        let parts = self
            .document_here(place)
            .filter(|_| has_board)
            .into_iter()
            .flat_map(|(_, kind)| kind.parts.iter().map(move |part| (kind, part)));
        for (kind, part) in parts {
            let icon = Some((kind.icon, kind.colour));
            all.push((Entry { icon, words: part.tip.into(), ..entry(part.name, kind.name) }, Request::Part(part.id)));
        }
        if has_board {
            all.push((Entry { icon: grey(Icon::Board), ..entry(BOARD_NAME, "Kiln") }, Request::Canvas));
        }
        let board = has_board.then_some((Who::Board, BOARD_ID, BOARD_NAME));
        let modules = self.program.kinds().iter().map(|kind| (Who::Module(kind.id), kind.id, kind.name));
        let screens = self.program.screens().iter().map(|screen| (Who::Screen(screen.id), screen.id, screen.name));
        for (who, id, name) in board.into_iter().chain(modules).chain(screens) {
            let is_here = here == Some(who) || (who == Who::Board && self.shows_canvas(place));
            for list in self.lists(id) {
                for action in list.actions().filter(|action| action.in_search && action.mouse.is_none() && !action.held) {
                    if is_here && self.now(who, action.id, place).off.is_some() {
                        continue;
                    }
                    let (icon, keys) = (action.icon.and_then(grey), list.keys(ctx, action.id));
                    let entry = Entry { icon, keys, words: action.tip.into(), far: !is_here, ..entry(action.name, name) };
                    all.push((entry, Request::Run(id, list.id, action.id)));
                }
            }
        }
        all.extend(self.things());
        for file in &self.remembered.recent {
            let icon = self.program.kinds().iter().find(|kind| kind.opens(file)).map(|kind| (kind.icon, kind.colour));
            let folder = file.parent().map(|folder| self.path_words(folder)).unwrap_or_default();
            let kind = if folder.is_empty() { "File".into() } else { format!("File in {folder}") };
            all.push((Entry { icon, ..entry(&crate::files::name_of(file), &kind) }, Request::Open(file.clone())));
        }
        all.extend(self.program.found());
        all
    }

    /// The canvases and groups of the project.
    fn things(&self) -> Vec<(Entry, Request)> {
        let Some(open) = &self.open else { return vec![] };
        let mut all = vec![];
        for (document, board) in &open.boards {
            let (within, icon) = match open.documents.get(document) {
                Some(one) => (open.name(*document), Some((one.kind.icon, one.kind.colour))),
                None => (BOARD_NAME.into(), Some((Icon::Group, TEXT_SECONDARY))),
            };
            let entry = |name: &str, what: &str, icon| Entry {
                name: name.into(),
                kind: format!("{what} in {within}"),
                words: within.clone(),
                icon,
                ..Entry::default()
            };
            for id in board.canvases.keys() {
                all.push((entry(&board.name(Item::Canvas(*id)), "Canvas", icon), Request::Go(Thing::Item(Place::canvas(*document, *id)))));
            }
            // The group of a module is found by the name of the module.
            for (id, group) in board.groups.iter().filter(|(_, group)| group.module.is_none() && open.alone.is_none()) {
                let icon = Some((Icon::Group, GROUPS[usize::from(group.colour) % GROUPS.len()]));
                all.push((entry(&group.name, "Group", icon), Request::Go(Thing::Group(*document, *id))));
            }
        }
        all
    }

    /// Draws the search while it is open.
    pub(crate) fn show_search(&mut self, ctx: &Context) {
        let Some(mut search) = self.search.take() else { return };
        let (entries, requests): (Vec<Entry>, Vec<Request>) = self.entries(ctx).into_iter().unzip();
        match search.show(ctx, &entries) {
            Some(Done::Picked(i)) => self.run(requests[i].clone(), ctx, self.over),
            Some(Done::Closed) => {}
            Some(Done::Starred(i)) => {
                if let (Some(favourites), Request::Show(kind)) = (&self.favourites, &requests[i])
                    && let Err(e) = favourites.set(MODULES, kind, entries[i].favourite != Some(true))
                {
                    self.fail("The favourite was not saved", e);
                }
                self.search = Some(search);
            }
            None => self.search = Some(search),
        }
    }

    /// The help of a module.
    fn chapter(&self, kind: &'static Kind) -> Chapter {
        let topics = self.program.topics(Some(kind.id));
        Chapter { id: kind.id, title: kind.name, about: kind.about, opens: true, lists: kind.actions.to_vec(), topics }
    }

    /// Draws the help while it is open.
    pub(crate) fn show_help(&mut self, ctx: &Context) {
        let Some(mut help) = self.help.take() else { return };
        let kiln = Chapter { id: "kiln", title: "Kiln", about: "", opens: false, lists: vec![], topics: self.program.topics(None) };
        let board = Chapter { topics: self.program.topics(Some(BOARD_ID)), ..board() };
        let screens = self.program.screens().iter().map(|screen| {
            let topics = self.program.topics(Some(screen.id));
            Chapter { id: screen.id, title: screen.name, about: screen.about, opens: true, lists: screen.actions.to_vec(), topics }
        });
        let modules = self.program.kinds().iter().map(|kind| self.chapter(kind));
        let modules: Vec<Chapter> = [board].into_iter().chain(modules).chain(screens).collect();
        match help.show(ctx, &kiln, &modules, self.program.settings().is_some()) {
            None => self.help = Some(help),
            Some(After::Close) => {}
            Some(After::Open(BOARD_ID)) => self.run(Request::Canvas, ctx, None),
            Some(After::Open(id)) => self.run(Request::Show(id), ctx, None),
            Some(After::ChangeKeys(of)) => {
                self.program.turn_to_keys(of);
                self.run(Request::Settings, ctx, None);
            }
        }
    }
}
