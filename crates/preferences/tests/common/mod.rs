//! The settings as Kiln shows them, in folders of their own.
#![allow(dead_code)]
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, Ui, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use flate2::{Compression, write::GzEncoder};
use kiln_backdrop::Backdrop;
use kiln_commands::help::Chapter;
use kiln_commands::{Action, ActionList, Keys};
use kiln_preferences::about::About;
use kiln_preferences::{Page, Preferences, SETTINGS};
use kiln_saving::choose::answer_with;
use kiln_settings::folders::Folders;
use kiln_window::{Asks, Request, Requests, Screen};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;

pub const WIDE: Vec2 = vec2(1100.0, 700.0);

static DRAWING: ActionList = ActionList {
    id: "draw",
    title: "Draw",
    groups: &[("Tools", &[Action::new("pen", "Pen").key(Modifiers::NONE, Key::P), Action::new("line", "Line")])],
};
static BOARD: ActionList = ActionList { id: "board", title: "Board", groups: &[("Cards", &[Action::new("card", "Add a card")])] };

/// The open settings.
#[derive(Default)]
pub struct State {
    pub screen: Option<Box<dyn Screen>>,
    pub shared: Option<Arc<Preferences>>,
    pub trouble: Option<(String, String)>,
    /// Something else is on the screen.
    pub is_hidden: bool,
    /// All that was asked for.
    pub asked: Vec<Request>,
    /// All that was said, without details.
    pub said: Vec<String>,
}

pub struct Settings {
    pub harness: Harness<'static, State>,
    pub folders: Folders,
    /// What the system's window for files answers.
    pub files: Arc<Mutex<Vec<PathBuf>>>,
}

/// Three parts, packed as Kiln packs them.
fn about() -> About {
    let parts = serde_json::json!([
        {"name": "Inter", "licence": "OFL-1.1", "text": "The font of the text."},
        {"name": "egui 0.38", "licence": "MIT OR Apache-2.0", "text": "Draws the interface."},
        {"name": "png 0.18", "licence": "MIT", "text": "Reads pictures."},
    ]);
    let mut packed = GzEncoder::new(vec![], Compression::fast());
    packed.write_all(parts.to_string().as_bytes()).unwrap();
    About { name: "Kiln Beta", version: "1.2.3-beta.4", is_beta: true, parts: packed.finish().unwrap().leak() }
}

pub fn open(folder: &TempDir, page: Page) -> Settings {
    open_sized(folder.path(), page, WIDE)
}

pub fn open_sized(folder: &Path, page: Page, size: Vec2) -> Settings {
    let folders = Folders::inside(folder);
    let files = Arc::new(Mutex::new(vec![]));
    let (own, answers) = (folders.clone(), files.clone());
    // No project of the user is counted.
    kiln_project::list::Projects::change(&folders.state, |list| list.home = Some(own.state.with_file_name("projects"))).unwrap();
    let draw = move |ui: &mut Ui, state: &mut State| {
        if state.screen.is_none() {
            let ctx = ui.ctx();
            let answers = answers.clone();
            answer_with(ctx, move |_| std::mem::take(&mut *answers.lock().unwrap()));
            Keys::open(&own).unwrap().value.share(ctx);
            let chapter = |id, title, list| Chapter { id, title, about: "", opens: true, lists: vec![list], topics: vec![] };
            let modules = vec![chapter("draw", "Draw", &DRAWING), chapter("board", "Board", &BOARD)];
            // One module is for judging colours.
            assert!(Backdrop::share(ctx, &own, vec!["draw"]).1.is_none());
            let (shared, trouble) = Preferences::share(ctx, own.clone(), about(), modules);
            (state.shared, state.trouble) = (Some(shared), trouble);
            let mut screen = (SETTINGS.make)(ctx);
            screen.run(SETTINGS.actions[0].get(page.id()), &mut Requests::new(None));
            state.screen = Some(screen);
        }
        let mut kiln = Requests::new(None);
        state.shared.as_ref().unwrap().go_on(ui.ctx(), &mut kiln);
        let screen = state.screen.as_mut().unwrap();
        if state.is_hidden {
            screen.hidden(ui.ctx(), &mut kiln)
        } else {
            screen.show(ui, &mut kiln)
        }
        let Asks { asked, said, .. } = kiln.taken();
        state.asked.extend(asked);
        state.said.extend(said.into_iter().map(|(_, words, _)| words));
    };
    let harness = Harness::builder().with_size(size).with_step_dt(0.05).with_context_setup(kiln_look::apply);
    let mut settings = Settings { harness: harness.build_ui_state(draw, State::default()), folders, files };
    settings.steps();
    settings
}

impl Settings {
    pub fn steps(&mut self) {
        self.harness.run_steps(5);
    }
    /// Clicks the control with this name. The words of its row next to it can be the same.
    pub fn click(&mut self, name: &str) {
        let is_control = |node: &egui_kittest::Node<'_>| node.accesskit_node().role() != Role::Label;
        let found: Vec<_> = self.harness.query_all_by_label(name).filter(is_control).collect();
        assert_eq!(found.len(), 1, "controls with the name {name:?}");
        found[0].click();
        drop(found);
        self.steps();
    }
    pub fn shows(&self, words: &str) -> bool {
        self.harness.query_all_by_label_contains(words).next().is_some()
    }
    /// Draws until `is_done`, because work on a thread takes its time.
    pub fn wait(&mut self, what: &str, is_done: impl Fn(&Settings) -> bool) {
        for _ in 0..500 {
            self.steps();
            if is_done(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("it never came: {what}");
    }
    pub fn wait_for(&mut self, words: &str) {
        self.wait(words, |settings| settings.shows(words));
    }
    pub fn wait_said(&mut self, words: &str) {
        self.wait(words, |settings| settings.harness.state().said.iter().any(|said| said.contains(words)));
    }
    pub fn type_in(&mut self, words: &str) {
        self.harness.event(Event::Text(words.into()));
        self.steps();
    }
    pub fn key(&mut self, key: Key) {
        self.harness.key_press(key);
        self.steps();
    }
    pub fn preferences(&self) -> Arc<Preferences> {
        self.harness.state().shared.clone().unwrap()
    }
    /// Whether the page is the one that shows.
    pub fn is_on(&self, page: Page) -> bool {
        self.harness.state().screen.as_ref().unwrap().now(page.id()).on == Some(true)
    }
}
