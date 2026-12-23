//! What the one search holds and what a picked row does. Ranking and drawing are `ui::search`.
use super::*;
use crate::ui::actions::Action;
use crate::ui::key_list::{KeyList, Runs};
use crate::ui::search::{self, Answer, Entry, Mark, Source, Stars};
use crate::workspace::Ask;

/// What a picked row does.
pub(super) enum Cmd {
    /// A tab of the module on screen.
    Tab(usize),
    Module(usize),
    Home,
    New,
    Open,
    Save,
    SaveAs,
    Help,
    Prefs,
    About,
    Messages,
    Usage,
    ControlNames,
    NewProject,
    ProjectSettings,
    Clone,
    ImportGame,
    AddFolder,
    Recover,
    File(PathBuf),
    /// A `Tab::run_command` id of a module's tab, which is opened first when it is not on screen.
    Run {
        module: &'static Module,
        tab: &'static str,
        id: String,
    },
    Action {
        module: &'static Module,
        tab: &'static str,
        list: &'static KeyList,
        action: &'static Action,
    },
}

pub(super) struct Item {
    pub(super) entry: Entry,
    pub(super) cmd: Cmd,
    star: Option<&'static Stars>,
}

fn item(entry: Entry, cmd: Cmd) -> Item {
    Item { entry, cmd, star: None }
}

/// The project's own commands, found from anywhere.
pub(super) fn project_items() -> Vec<Item> {
    [
        ("New project", "plus", "create", Cmd::NewProject),
        ("Project settings", "gear", "rename folder", Cmd::ProjectSettings),
        ("Clone from Git", "import", "download", Cmd::Clone),
        ("Import a Godot project", "import", "game", Cmd::ImportGame),
        ("Add a folder as a project", "plus", "existing open", Cmd::AddFolder),
        ("Recover unsaved work", "history", "autosave crash restore", Cmd::Recover),
    ]
    .into_iter()
    .map(|(name, icon, words, cmd)| item(Entry::new(name, "Project").icon(icon).words(words), cmd))
    .collect()
}

/// "Go to file (Ctrl+P)" as its name and keys.
fn split_bracket(label: &str) -> (&str, &str) {
    label.strip_suffix(')').and_then(|l| l.rsplit_once(" (")).filter(|(_, keys)| theme::is_shortcut(keys)).unwrap_or((label, ""))
}

/// The rows of one tab: the commands it lists without being opened, those it tells of itself, and the actions of
/// `lists`. A name already listed is not listed again.
pub(super) fn tab_items(
    module: &'static Module,
    tab: &'static str,
    source: Option<&'static Source>,
    told: Vec<(String, String)>,
    lists: &[&'static KeyList],
    far: bool,
) -> Vec<Item> {
    let title = tab_title(tab);
    let mut names = std::collections::HashSet::new();
    let mut out = Vec::new();
    let mut add = |mut entry: Entry, cmd: Cmd, star: Option<&'static Stars>| {
        entry.far = far;
        out.push(Item { entry, cmd, star });
    };
    let run = |id: String| Cmd::Run { module, tab, id };
    if let Some(source) = source {
        for c in (source.list)() {
            if !c.tool {
                names.insert(c.name.to_lowercase());
            }
            let kind = if c.tool { format!("{title} tool") } else { title.to_string() };
            let stars = source.stars.filter(|_| c.star);
            let mut entry = Entry::new(c.name, kind).icon(c.icon).keys(c.keys);
            entry.star = stars.map(|s| (s.has)(&entry.name));
            add(entry, run(c.id), stars);
        }
    }
    for (id, label) in told {
        let (name, keys) = split_bracket(&label);
        if names.insert(name.to_lowercase()) {
            add(Entry::new(name, title).icon(theme::action_icon(name)).keys(keys), run(id), None);
        }
    }
    // A list whose tab asks the keymap itself (Forge) has its commands among those it tells of.
    for list in lists.iter().copied().filter(|l| l.runs != Runs::ByKeymap) {
        for action in list.actions().filter(|a| a.in_palette) {
            if names.insert(action.label.to_lowercase()) {
                let keys = crate::ui::keymap::keys_label(list.id, action).unwrap_or_default();
                let entry = Entry::new(action.label, title).icon(theme::action_icon(action.label)).keys(keys);
                add(entry, Cmd::Action { module, tab, list, action }, None);
            }
        }
    }
    out
}

impl Shell {
    pub(super) fn palette_window(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.palette.take() else { return };
        let mut items = self.search_items(ctx, !state.query.trim().is_empty());
        let entries: Vec<Entry> = items.iter().map(|i| i.entry.clone()).collect();
        match search::show(ctx, &mut state, &entries) {
            Answer::None => self.palette = Some(state),
            Answer::Close => {}
            Answer::Star(i) => {
                if let Some(stars) = items[i].star {
                    (stars.toggle)(&items[i].entry.name);
                    ctx.request_repaint();
                }
                self.palette = Some(state);
            }
            Answer::Pick(i) => {
                let picked = items.swap_remove(i);
                self.run_picked(picked.cmd, ctx);
            }
        }
    }

    /// Everything the search can find now; files only once something is typed.
    fn search_items(&mut self, ctx: &egui::Context, typed: bool) -> Vec<Item> {
        let mut out = Vec::new();
        if self.module.is_some() {
            for i in self.scope() {
                out.push(item(Entry::new(tab_title(self.tabs[i].id()), "Tab").words("workspace"), Cmd::Tab(i)));
            }
        }
        for (k, m) in suite::MODULES.iter().enumerate() {
            if suite::built(m.id) && self.module.map(|x| suite::base_id(x.id)) != Some(m.id) {
                let mut entry = Entry::new(m.title, "Module").words(m.tagline);
                entry.mark = Mark::Module(suite::colour_of(m.id).unwrap_or(theme::TEXT_MUTED));
                out.push(item(entry, Cmd::Module(k)));
            }
        }
        let shell = |name: &str, kind: &str, icon: &'static str, keys: &str, words: &str, cmd: Cmd| {
            item(Entry::new(name, kind).icon(icon).keys(keys).words(words), cmd)
        };
        if let Some(m) = self.module {
            out.push(shell("Home", "Module", "", "", "back to the wall", Cmd::Home));
            if !m.ext.is_empty() {
                out.push(shell("New", "File", "plus", "Ctrl+N", "", Cmd::New));
                out.push(shell("Save", "File", "save", "Ctrl+S", "", Cmd::Save));
                out.push(shell("Save as…", "File", "save", "Ctrl+Shift+S", "copy", Cmd::SaveAs));
            }
        }
        out.push(shell("Open…", "File", "folder", "Ctrl+O", "load", Cmd::Open));
        out.extend(project_items());
        out.push(shell("Settings", "Kiln", "gear", "Ctrl+,", "preferences options", Cmd::Prefs));
        if let Some(k) = suite::MODULES.iter().position(|m| m.id == "customize") {
            out.push(shell("Looks and storage", "Kiln", "gear", "", "theme wallpaper customise", Cmd::Module(k)));
        }
        out.push(shell("Help and shortcuts", "Kiln", "help", "F1", "keys", Cmd::Help));
        out.push(shell("Messages", "Kiln", "note", "Ctrl+Shift+M", "errors log", Cmd::Messages));
        out.push(shell("Feature usage", "Kiln", "chart", "", "statistics", Cmd::Usage));
        // Debug overlay: betas only, like Preferences > Debug.
        if crate::update::is_preview(crate::update::VERSION) {
            let label = if crate::ui::usage::names_shown() { "Hide control names" } else { "Show control names" };
            out.push(shell(label, "Kiln", "eye", "", "debug", Cmd::ControlNames));
        }
        out.push(shell("About Kiln", "Kiln", "info", "", "version licences", Cmd::About));
        self.module_items(ctx, &mut out);
        if typed {
            self.file_items(&mut out);
        }
        out
    }

    /// The commands of every module: what the tab on screen answers now, and what the others can be asked for.
    fn module_items(&self, ctx: &egui::Context, out: &mut Vec<Item>) {
        let mut far = Vec::new();
        for m in suite::MODULES.iter().filter(|m| suite::built(m.id)) {
            let open = self.module.filter(|x| suite::base_id(x.id) == m.id);
            let module = open.unwrap_or(m);
            let tabs = self.tabs_of(module);
            for &tab in m.tabs {
                let index = tabs.iter().copied().find(|&i| self.tabs[i].id() == tab);
                let built = index.filter(|&i| !self.tabs[i].placeholder());
                let current = open.is_some() && index == Some(self.cur);
                let source = crate::modules::key_lists::commands_of(tab);
                let told = match built {
                    Some(i) if source.is_none() => self.tabs[i].commands(),
                    _ => vec![],
                };
                let lists: Vec<&'static KeyList> = match built {
                    Some(i) if current => self.tabs[i].key_lists(ctx).to_vec(),
                    // Only the list a tab answers as soon as it is opened.
                    _ => crate::modules::key_lists::of(tab).iter().copied().filter(|l| l.id == tab).collect(),
                };
                let items = tab_items(module, tab, source, told, &lists, !current);
                if current { out.extend(items) } else { far.extend(items) }
            }
        }
        out.extend(far);
    }

    /// The project's own files first, so any of them can be found by name, opened before or not, then recent ones.
    fn file_items(&mut self, out: &mut Vec<Item>) {
        let mut seen: Vec<PathBuf> = vec![];
        let mut add = |path: PathBuf, m: &Module, kind: &str, seen: &mut Vec<PathBuf>| {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let entry = Entry::new(name, kind).icon("folder").words(m.title);
            seen.push(path.clone());
            out.push(item(entry, Cmd::File(path)));
        };
        if let Some(folder) = self.ws.current.clone() {
            for (_, path, m) in self.project_files(&folder) {
                add(path, m, "Project file", &mut seen);
            }
        }
        for (mid, list) in &self.prefs.recent_by {
            let Some(m) = suite::module(mid) else { continue };
            for p in list {
                let path = PathBuf::from(p);
                if path.exists() && self.ws.owner(&path) == self.ws.current.as_deref() && !seen.contains(&path) {
                    add(path, m, "Recent file", &mut seen);
                }
            }
        }
    }

    /// Brings a module's tab on screen and answers where it is.
    fn show_tab_of(&mut self, module: &'static Module, tab: &str) -> Option<usize> {
        if self.module.map(|m| m.id) != Some(module.id) {
            self.switch_to(Some(module));
        }
        let i = self.tabs_of(module).into_iter().find(|&i| self.tabs[i].id() == tab)?;
        // A sheet lies over the module on screen, which keeps its tab.
        if !suite::is_panel(module.id) {
            self.cur = i;
        }
        Some(i)
    }

    pub(super) fn run_picked(&mut self, cmd: Cmd, ctx: &egui::Context) {
        ctx.request_repaint();
        match cmd {
            Cmd::Tab(i) => self.cur = i,
            Cmd::Module(k) => self.switch_to(Some(&suite::MODULES[k])),
            Cmd::Home => self.switch_to(None),
            Cmd::New => self.request(Act::New, ctx),
            Cmd::Open => self.open_dialog(ctx),
            Cmd::Save => {
                self.save_project(ctx, false);
            }
            Cmd::SaveAs => {
                self.save_project(ctx, true);
            }
            Cmd::Help => self.info = Some(Info::help()),
            Cmd::Prefs => self.info = Some(Info::Prefs),
            Cmd::About => self.open_about(),
            Cmd::Messages => self.messages_open = true,
            Cmd::Usage => self.info = Some(Info::Usage),
            Cmd::ControlNames => toggle_control_names(),
            Cmd::NewProject => self.project_ask(Ask::New, ctx),
            Cmd::Clone => self.project_ask(Ask::FromGit, ctx),
            Cmd::ImportGame => self.project_ask(Ask::ImportGodot, ctx),
            Cmd::AddFolder => self.project_ask(Ask::AddFolder, ctx),
            Cmd::ProjectSettings => match self.ws.current.clone() {
                Some(folder) => self.project_ask(Ask::Settings(folder), ctx),
                None => notify(Level::Info, "Open or make a project first"),
            },
            Cmd::Recover => {
                self.recover = self.data_dir.as_deref().map_or_else(Vec::new, leftovers);
                if self.recover.is_empty() {
                    notify(Level::Info, "There is no unsaved work to recover");
                }
            }
            Cmd::File(path) => self.open_file(path, ctx),
            Cmd::Run { module, tab, id } => {
                if let Some(i) = self.show_tab_of(module, tab) {
                    self.tabs[i].run_command(&id);
                }
            }
            Cmd::Action { module, tab, list, action } => {
                let Some(i) = self.show_tab_of(module, tab) else { return };
                match list.runs {
                    Runs::ByShell => {
                        let mut cx = cx!(self, 0.0);
                        self.tabs[i].run(action, &mut cx);
                    }
                    _ => crate::ui::key_list::ask(ctx, list, action),
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/shell/search/tests.rs"]
mod tests;
