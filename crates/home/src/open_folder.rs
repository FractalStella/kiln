//! "Open a folder…": it opens the project of a folder, or makes one there. A game made in Godot becomes a game of Kiln, if the
//! user wants it. The disk is read and changed on threads, and all of it goes on when the user is in a module meanwhile.
use crate::home::Home;
use egui::{Context, Label, RichText, Ui};
use kiln_base::files::slashed;
use kiln_controls::choice::{self, Choice};
use kiln_controls::dialog::{Answer, Dialog};
use kiln_game::game::{FILE, adopt, godot_game_in, name_in};
use kiln_git::nested::{self, ASIDE, histories, settle};
use kiln_look::colours::TEXT_SECONDARY;
use kiln_look::sizes::gap;
use kiln_project::project::{self, Project};
use kiln_saving::Asked;
use kiln_saving::choose::Choose;
use kiln_system::background::{self, Job};
use kiln_window::{Level, Request, Requests};
use std::path::{Path, PathBuf};

/// What is said when it fails.
const FAILED: &str = "This folder could not be opened as a project";

/// How far it is.
pub(crate) enum Opening {
    /// The user picks the folder.
    Choosing(Option<Asked>),
    /// Kiln looks what is in it.
    Looking(Option<Job<Found>>),
    /// The user says what to do with its Godot game.
    Asking(PathBuf, GodotGame),
    /// Kiln makes the project.
    Making(Option<Job<project::Result<Opened>>>),
}

/// What is in a folder.
pub(crate) struct Found {
    /// The folder of the project: this one, or one around it.
    folder: PathBuf,
    /// Its game, when that was made in Godot and is not Kiln's yet.
    game: Option<GodotGame>,
}

pub(crate) struct GodotGame {
    folder: PathBuf,
    name: String,
    /// Folders in the game with a git history of their own.
    histories: Vec<PathBuf>,
    /// What to do with these.
    choice: nested::Choice,
}

/// A project that can be opened.
pub(crate) struct Opened {
    project: Project,
    /// What did not work, in words and as it was said. The project opens all the same.
    trouble: Option<(&'static str, String)>,
}

impl Home {
    /// Asks for the folder.
    pub(crate) fn ask_folder(&mut self, ctx: &Context) {
        self.opening = Some(Opening::Choosing(Some(Choose::folder("A folder to use as a project").ask(ctx))));
    }

    /// Why nothing else can be opened now. Empty when it can.
    pub(crate) fn why_busy(&self) -> &'static str {
        match self.opening {
            None => "",
            Some(Opening::Choosing(_)) => "Choose the folder first",
            Some(_) => "Kiln is opening a folder",
        }
    }

    /// Goes on with the folder, whatever the user looks at.
    pub(crate) fn open_folder(&mut self, ctx: &Context, kiln: &mut Requests) {
        let Some(now) = self.opening.take() else { return };
        self.opening = match now {
            Opening::Choosing(mut asked) => match Asked::answer(&mut asked) {
                None => Some(Opening::Choosing(asked)),
                Some(chosen) => chosen.into_iter().next().map(|folder| Opening::Looking(on_thread(ctx, move || look(&folder)))),
            },
            Opening::Looking(mut job) => match background::take(&mut job) {
                None => Some(Opening::Looking(job)),
                Some(None) => {
                    kiln.say(Level::Error, FAILED);
                    None
                }
                Some(Some(Found { folder, game: Some(game) })) => Some(Opening::Asking(folder, game)),
                Some(Some(Found { folder, game: None })) => Some(Opening::Making(on_thread(ctx, move || open(&folder, None)))),
            },
            Opening::Asking(folder, mut game) => match ask(ctx, &folder, &mut game) {
                Answer::Waiting => Some(Opening::Asking(folder, game)),
                Answer::Cancel => None,
                Answer::Main => Some(Opening::Making(on_thread(ctx, move || open(&folder, Some(&game))))),
                Answer::Other(_) => Some(Opening::Making(on_thread(ctx, move || open(&folder, None)))),
            },
            Opening::Making(mut job) => match background::take(&mut job) {
                None => Some(Opening::Making(job)),
                Some(done) => {
                    self.opened(done, kiln);
                    None
                }
            },
        };
    }

    /// Opens the project, or says why it cannot.
    fn opened(&mut self, done: Option<project::Result<Opened>>, kiln: &mut Requests) {
        match done {
            Some(Ok(Opened { project, trouble })) => {
                if let Some((words, why)) = trouble {
                    kiln.say_more(Level::Warning, words, why);
                }
                self.change_projects(kiln, |list| list.add(&project));
                kiln.ask(Request::Project(Some(project.folder)));
            }
            Some(Err(e)) => kiln.say_more(Level::Error, FAILED, e.to_string()),
            None => kiln.say(Level::Error, FAILED),
        }
    }
}

/// Does work on a thread, and keeps Kiln open until it ended: half of it would be a damaged project.
fn on_thread<T: Send + 'static>(ctx: &Context, work: impl FnOnce() -> T + Send + 'static) -> Option<Job<T>> {
    let (wake, stay) = (ctx.clone(), background::stay_open());
    Some(background::start(
        move || wake.request_repaint(),
        move || {
            let _stay = stay;
            work()
        },
    ))
}

/// Looks for the project of a folder, and for a game made in Godot in it.
fn look(folder: &Path) -> Found {
    let folder = Project::folder_of(folder).unwrap_or(folder).to_path_buf();
    // Godot can have opened a game of Kiln and left its own file there.
    let game = godot_game_in(&folder).filter(|game| !game.join(FILE).is_file()).map(|game| GodotGame {
        name: name_in(&game).unwrap_or_else(|| name_of(&game)),
        histories: histories(&game, &folder),
        choice: nested::Choice::Keep,
        folder: game,
    });
    Found { folder, game }
}

/// Asks whether to make a Kiln game of it.
fn ask(ctx: &Context, folder: &Path, game: &mut GodotGame) -> Answer {
    let dialog = Dialog::new(format!("Make {} a Kiln game?", game.name)).id("kiln_godot_game").main("Make it a Kiln game");
    let dialog = dialog.other("Open as it is", "The folder becomes a project, and Godot can still open the game. Forge cannot");
    dialog.show(ctx, |ui, _| {
        let inside = game.folder.strip_prefix(folder).map(slashed).unwrap_or_default();
        let place = if inside.is_empty() { "This folder has a game".into() } else { format!("The folder {inside} has a game") };
        ui.add(
            Label::new(format!("{place} made in Godot. Its files stay where they are. Afterwards it opens in Forge, not in plain Godot."))
                .wrap(),
        );
        if !game.histories.is_empty() {
            history(ui, game);
        }
    })
}

/// Asks what to do with git histories inside the game.
fn history(ui: &mut Ui, game: &mut GodotGame) {
    ui.add_space(gap::M);
    let names: Vec<_> = game.histories.iter().map(|folder| name_of(folder)).collect();
    let words = format!("With a git history of its own: {}. Git cannot follow one inside another.", names.join(", "));
    ui.add(Label::new(RichText::new(words).color(TEXT_SECONDARY)).wrap());
    let fresh = format!("Git in the project keeps its files. The old history stays there as {ASIDE}");
    let choices = [
        Choice::new(nested::Choice::Keep, "Keep history").tip("Git in the project leaves that folder out"),
        Choice::new(nested::Choice::Fresh, "Start fresh history").tip(&fresh),
    ];
    choice::row(ui, &mut game.choice, &choices);
}

/// Opens the project in a folder, or makes one there. `game`: the one to make a Kiln game first.
fn open(folder: &Path, game: Option<&GodotGame>) -> project::Result<Opened> {
    let Some(game) = game else { return Ok(Opened { project: project_of(folder)?, trouble: None }) };
    adopt(&game.folder).map_err(|e| project::Error::Failed(e.to_string()))?;
    let project = project_of(folder)?;
    let settled = if game.histories.is_empty() { Ok(()) } else { settle(&game.folder, folder, game.choice) };
    let trouble = settled.err().map(|e| ("The old git history in the game is as it was", e.to_string()));
    Ok(Opened { project, trouble })
}

/// The project in exactly this folder, or a new one there, with the name of its game or else of the folder.
pub(crate) fn project_of(folder: &Path) -> project::Result<Project> {
    if Project::folder_of(folder) == Some(folder) {
        return Project::open(folder);
    }
    Project::create(folder, &name_in(folder).unwrap_or_else(|| name_of(folder)))
}

/// The name of a folder. A whole disk has none, and is its path.
fn name_of(folder: &Path) -> String {
    folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned())
}
