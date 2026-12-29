//! What the search finds and the help says, from the modules.
use crate::module::{Kind, Request};
use crate::window::KilnWindow;
use egui::Context;
use kiln_commands::Fixed;
use kiln_commands::help::{After, Chapter};
use kiln_commands::search::{Done, Entry};
use kiln_look::Icon;
use kiln_look::colours::TEXT_SECONDARY;
use kiln_settings::favourites::Group;

/// The favourite modules, among other favourites of Kiln.
const MODULES: Group = Group { kind: "module", project: None };

impl KilnWindow {
    /// Everything the search finds now, and what picking it does.
    fn entries(&self, ctx: &Context) -> Vec<(Entry, Request)> {
        let here = self.over.and_then(|id| self.open.get(id)).or_else(|| self.open.shown());
        let entry = |name: &str, kind: &str| Entry { name: name.into(), kind: kind.into(), ..Entry::default() };
        let grey = |icon| Some((icon, TEXT_SECONDARY));
        let mut all: Vec<(Entry, Request)> = Vec::new();
        for kind in self.program.kinds() {
            let favourite = self.favourites.as_ref().map(|favourites| favourites.has(MODULES, kind.id));
            let icon = Some((kind.icon, kind.colour));
            all.push((Entry { icon, words: kind.about.into(), favourite, ..entry(kind.name, "Module") }, Request::Show(kind.id)));
        }
        let kilns = [
            (Fixed::New, Icon::Plus, here.filter(|opened| opened.kind.files.is_some()).map(|opened| Request::New(opened.kind.id))),
            (Fixed::Open, Icon::Folder, Some(Request::ChooseFile)),
            (Fixed::Save, Icon::Save, here.filter(|opened| opened.kind.files.is_some()).map(|_| Request::Save)),
            (Fixed::SaveAs, Icon::Save, here.filter(|opened| opened.kind.files.is_some()).map(|_| Request::SaveAs)),
            (Fixed::SaveAll, Icon::Save, Some(Request::SaveAll)),
            (Fixed::Close, Icon::Close, here.map(|_| Request::Close)),
            (Fixed::OwnWindow, Icon::PopOut, here.map(|_| Request::OwnWindow)),
            (Fixed::Fullscreen, Icon::Expand, Some(Request::Fullscreen)),
            (Fixed::Settings, Icon::Gear, self.program.settings().map(|_| Request::Settings)),
            (Fixed::Messages, Icon::Info, Some(Request::Messages)),
            (Fixed::Help, Icon::Help, Some(Request::Help)),
        ];
        for (key, icon, request) in kilns {
            // Settings that are a module are in the list already.
            if key == Fixed::Settings && all.iter().any(|(entry, _)| entry.name == key.name()) {
                continue;
            }
            if let Some(request) = request {
                all.push((Entry { icon: grey(icon), keys: key.keys(), ..entry(key.name(), "Kiln") }, request));
            }
        }
        for kind in self.program.kinds() {
            let module = here.filter(|opened| opened.kind.id == kind.id && opened.broke.is_none());
            for list in kind.actions {
                for action in list.actions().filter(|action| action.in_search && action.mouse.is_none() && !action.held) {
                    if module.is_some_and(|opened| opened.peek(|module| module.now(action.id)).off.is_some()) {
                        continue;
                    }
                    let icon = action.icon.and_then(grey);
                    let keys = list.keys(ctx, action.id);
                    let far = module.is_none();
                    let entry = Entry { icon, keys, words: action.tip.into(), far, ..entry(action.name, kind.name) };
                    all.push((entry, Request::Run(kind.id, list.id, action.id)));
                }
            }
        }
        for file in &self.remembered.recent {
            let icon = self.program.kinds().iter().find(|kind| kind.opens(file)).map(|kind| (kind.icon, kind.colour));
            let folder = file.parent().map(|folder| self.path_words(folder)).unwrap_or_default();
            let kind = if folder.is_empty() { "File".into() } else { format!("File in {folder}") };
            all.push((Entry { icon, ..entry(&crate::files::name_of(file), &kind) }, Request::Open(file.clone())));
        }
        all.extend(self.program.found());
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
        Chapter { id: kind.id, title: kind.name, about: kind.about, lists: kind.actions.to_vec(), topics }
    }

    /// Draws the help while it is open.
    pub(crate) fn show_help(&mut self, ctx: &Context) {
        let Some(mut help) = self.help.take() else { return };
        let kiln = Chapter { id: "kiln", title: "Kiln", about: "", lists: vec![], topics: self.program.topics(None) };
        let modules: Vec<Chapter> = self.program.kinds().iter().map(|kind| self.chapter(kind)).collect();
        match help.show(ctx, &kiln, &modules, self.program.settings().is_some()) {
            None => self.help = Some(help),
            Some(After::Close) => {}
            Some(After::Open(kind)) => self.run(Request::Show(kind), ctx, None),
            Some(After::ChangeKeys(of)) => {
                self.program.turn_to_keys(of);
                self.run(Request::Settings, ctx, None);
            }
        }
    }
}
