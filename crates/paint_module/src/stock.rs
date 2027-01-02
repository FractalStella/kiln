//! The brushes that the user can pick from: their own ones, which are in Kiln's library and the same in every project, and those
//! that Kiln comes with. With their order and the favourites.
use egui::Context;
use kiln_brushes::library::{Library, Own, Shelf};
use kiln_brushes::{Brush, packs};
use kiln_nodes::id::Id;
use kiln_settings::favourites::{Favourites, Group};
use kiln_settings::kept::{Kept, Loaded};
use kiln_window::{Level, Requests, folders_of, version_of};
use std::io;
use std::path::PathBuf;

/// The favourites: brushes belong to who paints, and not to a project.
const GROUP: Group = Group { kind: "brush", project: None };

/// See the top of the file.
#[derive(Default)]
pub(crate) struct Stock {
    library: Option<Library>,
    own: Vec<Own>,
    shelf: Option<Kept<Shelf>>,
    favourites: Option<Favourites>,
    /// Where the library is, to show it to the user.
    pub folder: Option<PathBuf>,
    was_read: bool,
    /// Counts what changed in the list, its order or the favourites.
    pub version: u64,
}

/// What was read of a small file. What went wrong is told.
fn told<T>(read: io::Result<Loaded<T>>, what: &str, kiln: &mut Requests) -> Option<T> {
    match read {
        Ok(Loaded { value, damaged }) => {
            if let Some(old) = damaged {
                let words = format!("{what} could not be read, so Kiln starts without it. The old file is kept");
                kiln.say_more(Level::Warning, words, old.display().to_string());
            }
            Some(value)
        }
        Err(why) => {
            kiln.say_more(Level::Error, format!("{what} could not be read"), why.to_string());
            None
        }
    }
}

impl Stock {
    /// Reads all of it, once.
    pub fn open(&mut self, ctx: &Context, kiln: &mut Requests) {
        if std::mem::replace(&mut self.was_read, true) {
            return;
        }
        let Some(folders) = folders_of(ctx) else { return };
        self.shelf = told(Shelf::open(&folders), "The order of your brushes", kiln);
        self.favourites = told(Favourites::open(&folders, "paint"), "Your favourite brushes", kiln);
        self.library = version_of(ctx).map(|version| Library::new(&folders, version));
        self.folder = self.library.as_ref().map(|library| library.folder().to_path_buf());
        self.read_own(kiln);
        // What was wrong is told once, and not again each time a brush is saved.
        for own in self.own.iter().filter(|own| !own.wrongs.is_empty()) {
            let wrongs: Vec<String> = own.wrongs.iter().map(|wrong| format!("{}: {}", wrong.at, wrong.says)).collect();
            kiln.say_more(Level::Warning, format!("Something in the brush {} is damaged", own.brush.name), wrongs.join("\n"));
        }
    }

    fn read_own(&mut self, kiln: &mut Requests) {
        self.version += 1;
        let Some(library) = &self.library else { return };
        match library.list() {
            Ok(listed) => {
                for file in &listed.unread {
                    kiln.say_more(Level::Warning, "One of your brushes could not be read", format!("{}: {}", file.at, file.says));
                }
                self.own = listed.brushes;
            }
            Err(why) => kiln.say_more(Level::Error, "Your brushes could not be read", why.to_string()),
        }
    }

    /// A brush as it is stored, without what was changed while painting.
    pub fn stored(&self, id: &str) -> Option<&Brush> {
        self.own(id).map(|own| &own.brush).or_else(|| packs::find(id))
    }
    pub fn own(&self, id: &str) -> Option<&Own> {
        self.own.iter().find(|own| own.brush.id == id)
    }
    /// The user's own brush with this name.
    pub fn named(&self, name: &str) -> Option<&Brush> {
        self.own.iter().map(|own| &own.brush).find(|brush| brush.name == name)
    }
    /// Every brush, in the user's order.
    pub fn all(&self) -> Vec<&Brush> {
        let mut all: Vec<&Brush> = self.own.iter().map(|own| &own.brush).chain(packs::all()).collect();
        if let Some(shelf) = &self.shelf {
            shelf.get().arrange(&mut all);
        }
        all
    }

    pub fn is_favourite(&self, id: &str) -> bool {
        self.favourites.as_ref().is_some_and(|favourites| favourites.has(GROUP, id))
    }
    pub fn set_favourite(&mut self, id: &str, on: bool, kiln: &mut Requests) {
        self.version += 1;
        if let Some(Err(why)) = self.favourites.as_ref().map(|favourites| favourites.set(GROUP, id, on)) {
            kiln.say_more(Level::Error, "The favourite could not be saved", why.to_string());
        }
    }
    /// Moves the brush at one place of the list `shown` to another.
    pub fn move_to(&mut self, shown: &[String], from: usize, to: usize, kiln: &mut Requests) {
        let all: Vec<String> = self.all().into_iter().map(|brush| brush.id.clone()).collect();
        self.version += 1;
        if let Some(Err(why)) = self.shelf.as_ref().map(|shelf| shelf.change(|shelf| shelf.move_to(&all, shown, from, to))) {
            kiln.say_more(Level::Error, "The order of the brushes could not be saved", why.to_string());
        }
    }

    /// Saves a brush among the user's own. False when that failed.
    pub fn save(&mut self, brush: &Brush, kiln: &mut Requests) -> bool {
        let Some(library) = &self.library else { return false };
        if let Err(why) = library.save(brush) {
            kiln.say_more(Level::Error, format!("The brush {} could not be saved", brush.name), why.to_string());
            return false;
        }
        self.read_own(kiln);
        true
    }
    /// Deletes one of the user's own brushes. False when that failed.
    pub fn remove(&mut self, id: &str, kiln: &mut Requests) -> bool {
        let Some(library) = &self.library else { return false };
        if let Err(why) = library.remove(id) {
            kiln.say_more(Level::Error, "The brush could not be deleted", why.to_string());
            return false;
        }
        if self.is_favourite(id) {
            self.set_favourite(id, false, kiln);
        }
        if let Some(shelf) = &self.shelf {
            // A pin that stays shows nothing, so this is no reason to trouble the user.
            _ = shelf.change(|shelf| shelf.unpin(id));
        }
        self.read_own(kiln);
        true
    }
}

/// A brush of the user's own made from another one, with nothing left of the pack that it came from.
pub(crate) fn own_brush(from: &Brush, id: Option<String>, name: String) -> Brush {
    let is_kilns = packs::find(&from.id).is_some();
    Brush {
        id: id.unwrap_or_else(|| Id::random().to_string()),
        name,
        pack: String::new(),
        group: String::new(),
        note: String::new(),
        author: if is_kilns { String::new() } else { from.author.clone() },
        ..from.clone()
    }
}
