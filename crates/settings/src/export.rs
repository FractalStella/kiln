//! Takes the user's settings to another computer, in a zip file. It has `settings/`, and `library/` if the user wants. They may
//! give it to others, so nothing private is in it (see `folders`).

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Error, ErrorKind, Result, Write, copy};
use std::path::{Path, PathBuf};

use kiln_base::files::{UNFINISHED, WORK, files_in, has_ext, save_json, save_with, slashed};
use kiln_base::text::file_name;
use serde_json::Value;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::favourites::{self, with_projects_of};
use crate::folders::Folders;
use crate::kept::{DAMAGED, hold};

const SETTINGS: &str = "settings";
const LIBRARY: &str = "library";
/// The folder for an import, beside `settings/`: only on the same disk can files change places.
const IMPORT: &str = "import";
/// In it: the files that come, those that they replaced, and the list of all that come.
const NEW: &str = "new";
const OLD: &str = "old";
const LIST: &str = "list.json";

/// A file in an export.
#[derive(Clone, Debug, PartialEq)]
pub struct Coming {
    /// Its path, which begins with `settings/` or `library/`.
    pub path: PathBuf,
    /// Whether the user has such a file, which it would replace.
    pub is_there: bool,
}

impl Folders {
    /// Writes the user's settings into a zip file. When it fails there is none, and an older one stays.
    pub fn export(&self, zip: &Path, with_library: bool) -> Result<()> {
        let is_whole = |file: &Path| has_ext(file, &["json"]) && !file.file_name().unwrap_or_default().to_string_lossy().contains(DAMAGED);
        let mut files = files_in(&self.settings, |_| false, is_whole);
        if with_library {
            files.extend(files_in(&self.library, |name| name.ends_with(UNFINISHED) || name.starts_with(WORK), |file| file != zip));
        }
        if files.is_empty() {
            return Err(Error::new(ErrorKind::NotFound, "There are no settings to export"));
        }
        save_with(zip, |out| {
            let mut writer = ZipWriter::new(out);
            for file in &files {
                let path = match file.strip_prefix(&self.settings) {
                    Ok(inside) => Path::new(SETTINGS).join(inside),
                    Err(_) => Path::new(LIBRARY).join(file.strip_prefix(&self.library).unwrap_or(file)),
                };
                let name = slashed(&path);
                if !works_everywhere(&name) {
                    return Err(bad(format!("Other systems do not accept the name of {}", file.display())));
                }
                writer.start_file(name, SimpleFileOptions::default().large_file(true))?;
                if path.starts_with(SETTINGS) {
                    let mut value = read_json(file)?;
                    if is_favourites(&path) {
                        value = with_projects_of(value, &Value::Null);
                    }
                    writer.write_all(&serde_json::to_vec_pretty(&value)?)?;
                } else {
                    copy(&mut File::open(file)?, &mut writer)?;
                }
            }
            writer.finish()?;
            Ok(())
        })
    }

    /// Lists what an export would bring, to show it before `import`. An error when it is no export of Kiln.
    pub fn look_into(&self, zip: &Path) -> Result<Vec<Coming>> {
        let zip = ZipArchive::new(File::open(zip)?)?;
        let names = zip.file_names().collect::<std::result::Result<Vec<_>, _>>()?;
        let names: Vec<_> = names.iter().map(|name| &**name).filter(|name| !name.ends_with('/')).collect();
        let is_ours = |name: &&str| match name.split_once('/') {
            Some((SETTINGS, inside)) => has_ext(Path::new(inside), &["json"]),
            Some((folder, _)) => folder == LIBRARY,
            None => false,
        };
        // Windows takes two names that differ only in capitals for the same file.
        let mut seen = HashSet::new();
        let is_alone = names.iter().all(|name| seen.insert(name.to_lowercase()));
        let has_settings = names.iter().any(|name| name.starts_with(SETTINGS));
        if !is_alone || !has_settings || !names.iter().all(|name| is_ours(name) && works_everywhere(name)) {
            return Err(bad("This file has no settings of Kiln".into()));
        }
        Ok(names.iter().map(|name| Coming { path: name.into(), is_there: self.place(Path::new(name)).exists() }).collect())
    }

    /// Takes the settings out of an export. What it does not have stays as it is, and `undo_import` brings back what it
    /// replaced. When it fails, nothing changed. What Kiln has open must look again after it.
    pub fn import(&self, zip: &Path, with_library: bool) -> Result<()> {
        let mut coming = self.look_into(zip)?;
        coming.retain(|file| with_library || file.path.starts_with(SETTINGS));
        let work = self.work();
        let _alone = self.hold_import()?;
        // An import that was stopped halfway leaves this folder.
        if self.can_undo_import() && work.join(NEW).exists() {
            self.put_back()?;
        }
        if let Err(why) = unpack(zip, &coming, &work.join(NEW)) {
            // The import before this one can still be undone.
            let _ = fs::remove_dir_all(work.join(NEW));
            let _ = fs::remove_dir(work);
            return Err(why);
        }
        let _held = self.hold_settings()?;
        // From here on the one before this cannot be undone any more.
        if self.can_undo_import() {
            fs::remove_file(work.join(LIST))?;
        }
        if work.join(OLD).exists() {
            fs::remove_dir_all(work.join(OLD))?;
        }
        let paths: Vec<_> = coming.iter().map(|file| (slashed(&file.path), file.is_there)).collect();
        save_json(work.join(LIST), &paths)?;
        let done = coming.iter().try_for_each(|file| self.replace(&file.path));
        match done {
            Ok(()) => fs::remove_dir_all(work.join(NEW)),
            Err(why) => self.put_back().and(Err(why)),
        }
    }

    /// Puts a file that was unpacked in its place, and keeps the one that was there.
    fn replace(&self, path: &Path) -> Result<()> {
        let work = self.work();
        let (new, old, place) = (work.join(NEW).join(path), work.join(OLD).join(path), self.place(path));
        if place.is_dir() {
            return Err(bad(format!("There is a folder where this file must go: {}", place.display())));
        }
        if place.exists() {
            if is_favourites(path) {
                save_json(&new, &with_projects_of(read_json(&new)?, &read_json(&place)?))?;
            }
            fs::create_dir_all(old.parent().unwrap_or(&work))?;
            fs::rename(&place, old)?;
        }
        fs::create_dir_all(place.parent().unwrap_or(&work))?;
        fs::rename(new, place)
    }

    /// Whether there is an import that can be undone.
    pub fn can_undo_import(&self) -> bool {
        self.work().join(LIST).exists()
    }

    /// Brings back the settings from before the last import. What was changed in the same files since then is lost.
    pub fn undo_import(&self) -> Result<()> {
        let _alone = self.hold_import()?;
        let _held = self.hold_settings()?;
        self.put_back()
    }

    /// Keeps other imports out until the result is dropped.
    fn hold_import(&self) -> Result<File> {
        hold(self.settings.parent().unwrap_or(&self.settings))
    }

    /// Keeps all changes of settings out until the result is dropped.
    fn hold_settings(&self) -> Result<[File; 2]> {
        Ok([hold(&self.settings)?, hold(&self.settings.join(favourites::FOLDER))?])
    }

    /// Puts each file of an import back, however far it came.
    fn put_back(&self) -> Result<()> {
        let work = self.work();
        let paths: Vec<(PathBuf, bool)> = serde_json::from_slice(&fs::read(work.join(LIST))?)?;
        for (path, was_there) in paths {
            let (place, old) = (self.place(&path), work.join(OLD).join(&path));
            // When this is stopped halfway, doing it again finishes it: what is back already stays.
            if old.exists() {
                fs::rename(old, place)?;
            } else if !was_there && place.exists() && !work.join(NEW).join(&path).exists() {
                fs::remove_file(&place)?;
            }
        }
        fs::remove_dir_all(work)
    }

    /// Where a file of an export goes.
    fn place(&self, path: &Path) -> PathBuf {
        match path.strip_prefix(SETTINGS) {
            Ok(inside) => self.settings.join(inside),
            Err(_) => self.library.join(path.strip_prefix(LIBRARY).unwrap_or(path)),
        }
    }

    /// The folder for an import.
    fn work(&self) -> PathBuf {
        self.settings.with_file_name(IMPORT)
    }
}

/// Unpacks what comes, and checks that the settings can be read.
fn unpack(zip: &Path, coming: &[Coming], folder: &Path) -> Result<()> {
    if folder.exists() {
        fs::remove_dir_all(folder)?;
    }
    let mut archive = ZipArchive::new(File::open(zip)?)?;
    for file in coming {
        let new = folder.join(&file.path);
        fs::create_dir_all(new.parent().unwrap_or(folder))?;
        copy(&mut archive.by_name(&slashed(&file.path))?, &mut File::create(&new)?)?;
        if file.path.starts_with(SETTINGS) {
            read_json(&new)?;
        }
    }
    Ok(())
}

/// Reads a file with settings. A damaged one is an error that names it.
fn read_json(file: &Path) -> Result<Value> {
    serde_json::from_slice(&fs::read(file)?).map_err(|why| bad(format!("{} is damaged: {why}", file.display())))
}

/// Tells whether every system accepts a path, so that it also cannot lead out of its folder.
fn works_everywhere(path: &str) -> bool {
    path.split('/').all(|part| !part.is_empty() && file_name(part, "") == part)
}

/// An error about what is in a file.
fn bad(why: String) -> Error {
    Error::new(ErrorKind::InvalidData, why)
}

/// Tells whether a file of an export has favourites.
fn is_favourites(path: &Path) -> bool {
    path.strip_prefix(SETTINGS).is_ok_and(|inside| inside.starts_with(favourites::FOLDER))
}
