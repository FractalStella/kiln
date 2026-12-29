//! Asks where in the project a file goes. It suggests the folder for its kind, and remembers the one that was used last.
//! From there the user can also save anywhere on the computer.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use egui::{Context, Label, RichText, Ui};
use kiln_base::files::slashed;
use kiln_base::text::file_name;
use kiln_controls::choice::{self, Choice};
use kiln_controls::dialog::Buttons;
use kiln_controls::{Dialog, Field, Property, dialog, message};
use kiln_game::folders::{Kind, Places, kind};
use kiln_look::colours::{TEXT, WARNING};
use kiln_look::sizes::{ROW_TALL, gap};
use kiln_project::project::Project;
use kiln_settings::kept;
use serde::{Deserialize, Serialize};

use crate::choose::{Asked, Choose, free, with_end};

/// What the user said.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// Write it here. The folder is there already.
    Save(PathBuf),
    Cancel,
}

/// The folder that was used last for a type of file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Last {
    /// The one of a kind, so that it moves along when the user gives that kind another folder.
    Kind(String),
    Folder(String),
}

/// The question. A module keeps it while it is open, and shows it in every frame.
#[derive(Debug)]
pub struct SaveInto {
    /// The system's window, which also says what is asked for.
    choose: Choose,
    /// None without a project: then there is only the system's window.
    project: Option<Project>,
    module: String,
    kinds: Vec<&'static Kind>,
    /// Read when it is first drawn, since that takes the disk.
    open: Option<Open>,
    is_own: bool,
    is_folder: bool,
    asked: Option<Asked>,
}

/// The question about the project, while it is open.
#[derive(Clone, Debug)]
struct Open {
    places: Places,
    /// The folders to choose from: name and folder.
    suggested: Vec<(String, String)>,
    /// The one that is chosen or typed.
    folder: String,
    /// A place whose folder could not be made, and why.
    trouble: Option<(PathBuf, String)>,
}

/// What pressing a button would do.
struct Would {
    /// The file, or the folder for one that saves a folder. None while the name or the folder cannot be used.
    path: Option<PathBuf>,
    /// There is a file with this name.
    exists: bool,
}

impl SaveInto {
    /// A question with nothing said yet about the file.
    fn new(project: Option<&Project>, module: &str, choose: Choose, is_folder: bool) -> SaveInto {
        let (project, module) = (project.cloned(), module.into());
        SaveInto { choose, project, module, kinds: vec![], open: None, is_own: false, is_folder, asked: None }
    }

    /// Asks where a file goes. `title` says what happens ("Export the picture") and is the title of the window, `name` is
    /// filled in.
    pub fn file(project: Option<&Project>, module: &str, title: &str, name: &str) -> SaveInto {
        Self::new(project, module, Choose::save(title, name), false)
    }

    /// Asks for a folder, for an export of several files.
    pub fn folder(project: Option<&Project>, module: &str, title: &str) -> SaveInto {
        Self::new(project, module, Choose::folder(title), true)
    }

    /// The type of the file: `types("Pictures", &["png", "jpg"])`. The first ending is added to a name that has none.
    pub fn types(mut self, name: &str, ends: &[&str]) -> SaveInto {
        self.choose = self.choose.types(name, ends);
        self
    }

    /// The kinds of folder that suit it (`kiln_game::folders::KINDS`), the best first.
    pub fn kinds(mut self, keys: &[&str]) -> SaveInto {
        self.kinds = keys.iter().filter_map(|key| kind(key)).collect();
        self
    }

    /// It is the module's own file, which the user goes on working in, and no export.
    pub fn own_file(mut self) -> SaveInto {
        self.is_own = true;
        self
    }

    /// Starts in this folder, such as the one of the file that is open. One outside the project changes nothing.
    pub fn starts_in(mut self, folder: &Path) -> SaveInto {
        self.choose = self.choose.starts_in(folder);
        self
    }

    /// Draws the question and gives the answer once. After it, it is over.
    pub fn show(&mut self, ctx: &Context) -> Option<Answer> {
        if self.asked.is_some() {
            return self.ask_system_window();
        }
        let Some(project) = self.project.clone() else {
            self.asked = Some(self.choose.clone().ask(ctx));
            return None;
        };
        let mut open = self.open.take().unwrap_or_else(|| self.opened(&project));
        let answer = self.dialog(ctx, &mut open);
        let answer = match answer {
            None => None,
            Some(Said::Cancel) => Some(Answer::Cancel),
            Some(Said::Elsewhere) => {
                self.asked = Some(self.elsewhere(&open.places).ask(ctx));
                None
            }
            Some(Said::Here(path)) => {
                self.remember(&project, &open);
                Some(Answer::Save(path))
            }
        };
        self.open = Some(open);
        answer
    }

    /// Looks at the project once: the folders to suggest, and the one to begin with.
    fn opened(&self, project: &Project) -> Open {
        let places = Places::of(project);
        let folder = self.first_folder(project, &places);
        let mut suggested: Vec<_> = self.kinds.iter().map(|kind| (kind.label.to_string(), places.folder(kind))).collect();
        suggested.extend(places.own_kinds().map(|(name, folder)| (name.to_string(), folder.to_string())));
        suggested.push(("Project folder".into(), String::new()));
        // One that is not of a kind can be chosen again too, after another one.
        if !suggested.iter().any(|(_, at)| *at == folder) {
            suggested.insert(0, (folder.clone(), folder.clone()));
        }
        Open { places, suggested, folder, trouble: None }
    }

    /// The answer of the system's window. Cancelled there, the user is back at the question about the project.
    fn ask_system_window(&mut self) -> Option<Answer> {
        let chosen = Asked::answer(&mut self.asked)?;
        match chosen.into_iter().next() {
            Some(path) => Some(Answer::Save(path)),
            None => self.project.is_none().then_some(Answer::Cancel),
        }
    }

    /// The question of the system's window, which starts in the project with the name that was typed.
    fn elsewhere(&self, places: &Places) -> Choose {
        let start = self.choose.folder.clone().unwrap_or_else(|| places.project.clone());
        self.choose.clone().starts_in(&start)
    }

    /// The endings the file may have.
    fn ends(&self) -> Vec<&str> {
        self.choose.types.iter().flat_map(|(_, ends)| ends).map(String::as_str).collect()
    }

    /// Under which name the last folder is kept: each type of file of a module has its own.
    fn memory(&self) -> String {
        let end = if self.is_folder { "a folder" } else { self.ends().first().copied().unwrap_or_default() };
        format!("{} {end}", self.module)
    }

    /// The folder it begins with: where the module says, where the last one went, or the one for its kind.
    fn first_folder(&self, project: &Project, places: &Places) -> String {
        let asked = self.choose.folder.as_deref().and_then(|folder| places.name_of(folder));
        // Module files on top of the project would lie between everything else.
        if let Some(asked) = asked.filter(|folder| !(self.is_own && folder.is_empty())) {
            return asked;
        }
        let last = memory_file(project).and_then(|file| kept::load::<BTreeMap<String, Last>>(&file)).ok();
        let last = last.and_then(|mut all| all.value.remove(&self.memory())).and_then(|last| match last {
            Last::Kind(key) => self.kinds.iter().find(|kind| kind.key == key).map(|kind| places.folder(kind)),
            Last::Folder(folder) => places.inside(&folder).map(|_| folder),
        });
        last.or_else(|| self.kinds.first().map(|kind| places.folder(kind))).unwrap_or_default()
    }

    /// Notes the folder for the next time. Without that note it only suggests another one, so trouble is no reason to stop.
    fn remember(&self, project: &Project, open: &Open) {
        // As the project names it, whatever way it was typed.
        let folder = open.places.inside(&open.folder).and_then(|folder| open.places.name_of(&folder)).unwrap_or_default();
        let kind = self.kinds.iter().find(|kind| open.places.folder(kind) == folder);
        let last = kind.map_or_else(|| Last::Folder(folder.clone()), |kind| Last::Kind(kind.key.into()));
        let _ = memory_file(project).and_then(|file| {
            kept::change(&file, |all: &mut BTreeMap<String, Last>| {
                all.insert(self.memory(), last);
            })
        });
    }

    /// Where it would go, or why that cannot be.
    fn target(&self, places: &Places, folder: &str) -> Result<PathBuf, &'static str> {
        let folder = places.inside(folder).ok_or("Type a folder inside the project")?;
        if self.is_folder {
            return Ok(folder);
        }
        let name = self.choose.name.trim();
        if name.is_empty() {
            return Err("Type a name first");
        }
        if file_name(name, "") != name {
            return Err("This name does not work on every computer. Use letters, digits, spaces, - and _");
        }
        Ok(folder.join(with_end(name, &self.ends())))
    }

    /// Draws the dialog, and does what its buttons say.
    fn dialog(&mut self, ctx: &Context, open: &mut Open) -> Option<Said> {
        let mut would = Would { path: None, exists: false };
        // The module is in the id, since two of them can ask at once, each in its own window.
        let dialog = Dialog::new(&self.choose.title).id(&format!("kiln_save_into {}", self.module)).wide().room(ROW_TALL);
        let said = dialog.show(ctx, |ui, buttons| {
            would = self.rows(ui, open);
            self.name_buttons(buttons, &open.places, &would);
            // Only while the same place is asked for.
            if let Some((_, why)) = open.trouble.as_ref().filter(|(path, _)| would.path.as_ref() == Some(path)) {
                buttons.error(why);
            }
        });
        let keeps_both = match said {
            dialog::Answer::Waiting => return None,
            dialog::Answer::Cancel => return Some(Said::Cancel),
            dialog::Answer::Other(0) => return Some(Said::Elsewhere),
            dialog::Answer::Other(_) => false,
            dialog::Answer::Main => would.exists,
        };
        let asked = would.path?;
        let path = if keeps_both { free(&asked) } else { asked.clone() };
        let holds = if self.is_folder { path.as_path() } else { path.parent()? };
        match open.places.make(holds) {
            Ok(()) => Some(Said::Here(path)),
            Err(why) => {
                let why = format!("Could not make the folder {}: {why}", open.places.name_of(holds).unwrap_or_default());
                open.trouble = Some((asked, why));
                None
            }
        }
    }

    /// The name, the folder, and what that makes together.
    fn rows(&mut self, ui: &mut Ui, open: &mut Open) -> Would {
        let Open { places, suggested, folder, .. } = open;
        if !self.is_folder {
            Property::new("Name").wide().show(ui, |ui| Field::line(&mut self.choose.name, "Name").width(f32::INFINITY).show(ui));
        }
        Property::new("Folder")
            .tip("A folder of the project. Project settings say where each kind of file goes")
            .wide()
            .show(ui, |ui| Field::line(folder, "Folder").hint("The project folder itself").width(f32::INFINITY).show(ui));
        let shown = |at: &str| if at.is_empty() { "The project folder itself".to_string() } else { at.to_string() };
        let tips: Vec<String> = suggested.iter().map(|(_, at)| shown(at)).collect();
        let list = suggested.iter().zip(&tips).enumerate();
        let list: Vec<_> = list.map(|(i, ((name, _), tip))| Choice::new(Some(i), name).tip(tip)).collect();
        let mut chosen = suggested.iter().position(|(_, at)| at == folder);
        if choice::row(ui, &mut chosen, &list)
            && let Some(i) = chosen
        {
            *folder = suggested[i].1.clone();
        }
        ui.add_space(gap::S);
        let path = match self.target(places, folder) {
            Ok(path) => path,
            Err(why) => {
                message::note(ui, WARNING, why);
                return Would { path: None, exists: false };
            }
        };
        let project = places.project.file_name().unwrap_or_default().to_string_lossy();
        let shown = slashed(&Path::new(&*project).join(path.strip_prefix(&places.project).unwrap_or(&path)));
        // The project itself comes with a / at the end.
        ui.add(Label::new(RichText::new(shown.trim_end_matches('/')).monospace().color(TEXT)).wrap());
        let exists = !self.is_folder && path.exists();
        if exists {
            message::note(ui, WARNING, "A file with this name is already there.");
        } else if self.is_folder && fs::read_dir(&path).is_ok_and(|mut files| files.next().is_some()) {
            message::note(ui, WARNING, "This folder has files. Those with the same names are replaced.");
        }
        Would { path: Some(path), exists }
    }

    /// The buttons for what would happen.
    fn name_buttons(&self, buttons: &mut Buttons, places: &Places, would: &Would) {
        let holds = would.path.as_deref().and_then(|path| if self.is_folder { Some(path) } else { path.parent() });
        let is_in_game = !self.is_own && holds.is_some_and(|folder| places.is_in_game(folder));
        buttons.main(match (would.exists, is_in_game, self.is_folder) {
            (true, ..) => "Keep both",
            (_, true, _) => "Add to game",
            (_, _, true) => "Save here",
            _ => "Save",
        });
        buttons.off_when(would.path.is_none(), "This name or folder cannot be used");
        let elsewhere = if self.is_own { "Save to computer…" } else { "Export to computer…" };
        buttons.other(elsewhere, "Pick any place on this computer");
        if would.exists {
            buttons.other_destroys("Replace", "Writes over the file that is there");
        }
    }
}

/// What the dialog was closed with.
enum Said {
    Here(PathBuf),
    Elsewhere,
    Cancel,
}

/// Where the last folders are kept. They are only for this computer.
fn memory_file(project: &Project) -> std::io::Result<PathBuf> {
    Ok(project.state("saving")?.join("folders.json"))
}
