//! What Kiln's window asks the program: the modules, Home, and what only the two know together.
use crate::updates::{Installed, Updates};
use crate::{modules, version};
use egui::{Context, Ui};
use kiln_backdrop::{Backdrop, HOME};
use kiln_commands::help::{Chapter, Topic};
use kiln_home::Home;
use kiln_preferences::{Preferences, SETTINGS, about::About};
use kiln_project::project::Project;
use kiln_settings::folders::Folders;
use kiln_window::{Kind, Program, Requests, ScreenKind};
use semver::Version;
use std::sync::Arc;

/// What Kiln is made with. build/credits.rs writes it.
pub const PARTS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/parts.json.gz"));

/// The program behind the window.
pub struct Kiln {
    kinds: &'static [&'static Kind],
    screens: &'static [&'static ScreenKind],
    home: Home,
    backdrop: Arc<Backdrop>,
    preferences: Arc<Preferences>,
    updates: Updates,
}

impl Kiln {
    /// With the screens of a beta or of a finished version. `installed` is the one that new versions replace. The second value is what went wrong, each in words and as the system said it.
    pub fn new(ctx: &Context, folders: &Folders, is_beta: bool, installed: Option<Installed>) -> (Kiln, Vec<(String, String)>) {
        let (kinds, screens) = (modules::all(), modules::screens(is_beta));
        let about = About { name: version::name(), version: version::VERSION, is_beta, parts: PARTS };
        let of_kinds = kinds.iter().map(|kind| (kind.id, kind.name, kind.about, kind.actions));
        let of_screens = screens.iter().map(|screen| (screen.id, screen.name, screen.about, screen.actions));
        let chapters = of_kinds.chain(of_screens);
        let chapters = [kiln_window::board()].into_iter().chain(chapters.map(|(id, title, about, actions)| Chapter {
            id,
            title,
            about,
            opens: true,
            lists: actions.to_vec(),
            topics: vec![],
        }));
        let (backdrop, no_backdrop) =
            Backdrop::share(ctx, folders, kinds.iter().filter(|kind| kind.is_plain).map(|kind| kind.id).collect());
        let (preferences, trouble) = Preferences::share(ctx, folders.clone(), about, chapters.collect());
        let (home, no_home) = Home::open(folders.clone(), version::version());
        let updates = Updates::look(ctx, installed, preferences.hears_of_betas());
        (Kiln { kinds, screens, home, backdrop, preferences, updates }, [no_backdrop, trouble, no_home].into_iter().flatten().collect())
    }
}

impl Program for Kiln {
    fn name(&self) -> &str {
        version::name()
    }
    fn version(&self) -> Version {
        version::version()
    }
    fn kinds(&self) -> &[&'static Kind] {
        self.kinds
    }
    fn screens(&self) -> &[&'static ScreenKind] {
        self.screens
    }
    fn home(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        self.home.show(ui, self.kinds, |ui| self.backdrop.home(ui), kiln);
    }
    fn make_project(&mut self, kind: &'static str) {
        if let Some(kind) = self.kinds.iter().find(|one| one.id == kind) {
            self.home.new_project_for(kind);
        }
    }
    fn settings(&self) -> Option<&'static str> {
        Some(SETTINGS.id)
    }
    fn turn_to_keys(&mut self, of: Option<&'static str>) {
        self.preferences.turn_to_keys(of);
    }
    fn behind(&mut self, ctx: &Context, of: Option<&'static str>) -> bool {
        self.backdrop.behind(ctx, of.unwrap_or(HOME))
    }
    fn closed(&mut self, kind: &'static Kind) {
        self.backdrop.closed(kind.id);
    }
    fn go_on(&mut self, ctx: &Context, kiln: &mut Requests) {
        self.preferences.go_on(ctx, kiln);
        self.home.go_on(ctx, kiln);
        self.updates.go_on(ctx, kiln, self.preferences.hears_of_betas());
    }
    fn passing(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        self.updates.show(ui, kiln);
    }
    fn set_up(&mut self, project: &Project) {
        self.home.set_up(project);
    }
    fn topics(&self, kind: Option<&'static str>) -> Vec<Topic> {
        if kind.is_none() { Topic::read(include_str!("../assets/help.txt")) } else { vec![] }
    }
}
