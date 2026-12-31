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
use kiln_window::{Kind, Program, Requests};
use std::sync::Arc;

/// What Kiln is made with. build/credits.rs writes it.
pub const PARTS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/parts.json.gz"));

/// The program behind the window.
pub struct Kiln {
    kinds: &'static [&'static Kind],
    home: Home,
    backdrop: Arc<Backdrop>,
    preferences: Arc<Preferences>,
    updates: Updates,
}

impl Kiln {
    /// With the modules of a beta or of a finished version. `installed` is the one that new versions replace. The second value is what went wrong, each in words and as the system said it.
    pub fn new(ctx: &Context, folders: &Folders, is_beta: bool, installed: Option<Installed>) -> (Kiln, Vec<(String, String)>) {
        let kinds = modules::all(is_beta);
        let about = About { name: version::name(), version: version::VERSION, is_beta, parts: PARTS };
        let chapter = |kind: &&'static Kind| Chapter {
            id: kind.id,
            title: kind.name,
            about: kind.about,
            lists: kind.actions.to_vec(),
            topics: vec![],
        };
        let (backdrop, no_backdrop) =
            Backdrop::share(ctx, folders, kinds.iter().filter(|kind| kind.is_plain).map(|kind| kind.id).collect());
        let (preferences, trouble) = Preferences::share(ctx, folders.clone(), about, kinds.iter().map(chapter).collect());
        let (home, no_home) = Home::open(folders.clone(), version::version());
        let updates = Updates::look(ctx, installed, preferences.hears_of_betas());
        (Kiln { kinds, home, backdrop, preferences, updates }, [no_backdrop, trouble, no_home].into_iter().flatten().collect())
    }
}

impl Program for Kiln {
    fn name(&self) -> &str {
        version::name()
    }
    fn kinds(&self) -> &[&'static Kind] {
        self.kinds
    }
    fn home(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        let shown: Vec<_> = self.kinds.iter().copied().filter(|kind| !modules::NOT_ON_HOME.contains(&kind.id)).collect();
        self.home.show(ui, &shown, |ui| self.backdrop.home(ui), kiln);
    }
    fn settings(&self) -> Option<&'static str> {
        Some(SETTINGS.id)
    }
    fn turn_to_keys(&mut self, of: Option<&'static str>) {
        self.preferences.turn_to_keys(of);
    }
    fn behind(&mut self, ctx: &Context, kind: Option<&'static Kind>) -> bool {
        self.backdrop.behind(ctx, kind.map_or(HOME, |kind| kind.id))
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
