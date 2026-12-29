//! The system's own window to choose a file or a folder. It is open beside Kiln, which goes on.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{Context, Id};
use kiln_base::text::numbered_name;
use kiln_system::background::{self, Job};

/// What the user is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    File,
    Files,
    Folder,
    /// A name and a place for a file that Kiln writes.
    Save,
}

/// The question, before it is asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Choose {
    pub what: What,
    /// The title of the window.
    pub title: String,
    /// The name that is filled in.
    pub name: String,
    /// The types to choose from: "Pictures" with "png" and "jpg".
    pub types: Vec<(String, Vec<String>)>,
    /// The folder it starts in: a module that has a project open gives one of its folders. Without one the system chooses.
    /// Some Linux desktops ignore it.
    pub folder: Option<PathBuf>,
}

/// A question that is open. Whoever asked keeps it; without it, the answer goes nowhere.
#[derive(Debug)]
pub struct Asked(Option<Job<Vec<PathBuf>>>);

/// Answers in place of the system's window.
type Instead = Arc<dyn Fn(&Choose) -> Vec<PathBuf> + Send + Sync>;

impl Choose {
    /// A question with only its title.
    fn new(what: What, title: impl Into<String>) -> Choose {
        Choose { what, title: title.into(), name: String::new(), types: vec![], folder: None }
    }

    /// Asks for a file.
    pub fn file(title: impl Into<String>) -> Choose {
        Self::new(What::File, title)
    }

    /// Asks for one or more files.
    pub fn files(title: impl Into<String>) -> Choose {
        Self::new(What::Files, title)
    }

    /// Asks for a folder.
    pub fn folder(title: impl Into<String>) -> Choose {
        Self::new(What::Folder, title)
    }

    /// Asks where to save a file, with a name filled in. The first of its types ends the name when the user wrote none.
    pub fn save(title: impl Into<String>, name: impl Into<String>) -> Choose {
        Choose { name: name.into(), ..Self::new(What::Save, title) }
    }

    /// Adds a type of file: `types("Pictures", &["png", "jpg"])`.
    pub fn types(mut self, name: &str, ends: &[&str]) -> Choose {
        self.types.push((name.into(), ends.iter().map(|end| end.to_string()).collect()));
        self
    }

    /// Starts in this folder.
    pub fn starts_in(mut self, folder: &Path) -> Choose {
        self.folder = Some(folder.into());
        self
    }

    /// Opens the window.
    pub fn ask(self, ctx: &Context) -> Asked {
        let instead: Option<Instead> = ctx.data(|d| d.get_temp(instead_key()));
        let wake = ctx.clone();
        Asked(Some(background::start(
            move || wake.request_repaint(),
            move || {
                let mut chosen = instead.map_or_else(|| self.in_system_window(), |instead| instead(&self));
                if let (What::Save, Some(path)) = (self.what, chosen.first_mut()) {
                    *path = self.ended(path);
                }
                chosen
            },
        )))
    }

    /// The path with the ending of its type. The window did not ask about the file that this new name may already have, so
    /// that one is never replaced.
    fn ended(&self, path: &Path) -> PathBuf {
        let ends: Vec<&str> = self.types.iter().flat_map(|(_, ends)| ends).map(String::as_str).collect();
        let named = with_end(&name_of(path), &ends);
        if named == name_of(path) { path.into() } else { free(&path.with_file_name(named)) }
    }

    /// Asks in the system's window, and waits for it.
    fn in_system_window(&self) -> Vec<PathBuf> {
        let mut window = rfd::FileDialog::new().set_title(&self.title).set_file_name(&self.name);
        for (name, ends) in &self.types {
            window = window.add_filter(name, ends);
        }
        if let Some(folder) = &self.folder {
            window = window.set_directory(folder);
        }
        match self.what {
            What::File => window.pick_file().into_iter().collect(),
            What::Files => window.pick_files().unwrap_or_default(),
            What::Folder => window.pick_folder().into_iter().collect(),
            What::Save => window.save_file().into_iter().collect(),
        }
    }
}

impl Asked {
    /// Empties `asked` when the user has answered, and gives what they chose: nothing when they cancelled. Call it in every
    /// frame while a question is open.
    pub fn answer(asked: &mut Option<Asked>) -> Option<Vec<PathBuf>> {
        let answer = background::take(&mut asked.as_mut()?.0)?;
        *asked = None;
        Some(answer.unwrap_or_default())
    }
}

/// Shows words in a window of the system, and waits until the user closed it: for when Kiln has no window to say it in.
pub fn tell(title: &str, words: &str) {
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title(title).set_description(words).show();
}

/// From now on, `instead` answers and no window opens: for tests and pictures.
pub fn answer_with(ctx: &Context, instead: impl Fn(&Choose) -> Vec<PathBuf> + Send + Sync + 'static) {
    let instead: Instead = Arc::new(instead);
    ctx.data_mut(|d| d.insert_temp(instead_key(), instead));
}

/// Where [`answer_with`] keeps its function.
fn instead_key() -> Id {
    Id::unique("kiln_choose_instead")
}

/// The last part of a path.
fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// A name with the first of these endings, unless it already has one of them.
pub(crate) fn with_end(name: &str, ends: &[&str]) -> String {
    let small = name.to_lowercase();
    match ends.first() {
        Some(first) if !ends.iter().any(|end| small.ends_with(&format!(".{}", end.to_lowercase()))) => format!("{name}.{first}"),
        _ => name.into(),
    }
}

/// The path, or the first free one with a number when there is a file: `hero_2.png`.
pub(crate) fn free(path: &Path) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let named = |stem: &str| match path.extension() {
        Some(end) => path.with_file_name(format!("{stem}.{}", end.to_string_lossy())),
        None => path.with_file_name(stem),
    };
    named(&numbered_name(&stem, "_", |stem| named(stem).exists()))
}
