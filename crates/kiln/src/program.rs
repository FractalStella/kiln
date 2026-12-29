//! What Kiln's window asks the program: the modules, Home, and what only the two know together.
use crate::{home, modules, version};
use egui::Ui;
use kiln_commands::help::Topic;
use kiln_window::{Kind, Program, Requests};

/// The program behind the window.
pub struct Kiln {
    kinds: &'static [&'static Kind],
}

impl Kiln {
    /// With the modules of a beta or of a finished version.
    pub fn new(is_beta: bool) -> Kiln {
        Kiln { kinds: modules::all(is_beta) }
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
        let shown: Vec<_> = self.kinds.iter().copied().filter(|kind| !modules::HIDDEN.contains(&kind.id)).collect();
        home::show(ui, &shown, !self.kinds.is_empty(), kiln);
    }
    fn topics(&self, kind: Option<&'static str>) -> Vec<Topic> {
        if kind.is_none() { Topic::read(include_str!("../assets/help.txt")) } else { vec![] }
    }
}
