//! Takes the user's settings to another computer, in a zip file. It has `settings/`, and `library/` if the user wants. They may
//! give it to others, so nothing private is in it (see `folders`).

use std::fs::{self, File};
use std::io::{Error, ErrorKind, Result, Write, copy};
use std::path::{Component, Path, PathBuf};

use kiln_base::files::{files_in, save_json, save_with, slashed};
use serde_json::Value;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::favourites::{self, with_projects_of};
use crate::folders::Folders;
use crate::kept::{DAMAGED, LOCK, hold};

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
        let is_whole = |file: &Path| !file.file_name().unwrap_or_default().to_string_lossy().contains(DAMAGED);
        let mut files = files_in(&self.settings, |name| name == LOCK, is_whole);
        if with_library {
            files.extend(files_in(&self.library, |_| false, |file| file != zip));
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
                writer.start_file(slashed(&path), SimpleFileOptions::default().large_file(true))?;
                if is_favourites(&path) {
                    let file: Value = serde_json::from_slice(&fs::read(file)?)?;
                    writer.write_all(&serde_json::to_vec_pretty(&with_projects_of(file, &Value::Null))?)?;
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
        let paths: Vec<_> = names.iter().filter(|name| !name.ends_with('/')).map(|name| PathBuf::from(&**name)).collect();
        // Each path stays in one of the two folders.
        let is_ours = |path: &PathBuf| {
            path.components().all(|part| matches!(part, Component::Normal(_)))
                && path.components().count() > 1
                && (path.starts_with(SETTINGS) || path.starts_with(LIBRARY))
        };
        if !paths.iter().all(is_ours) || !paths.iter().any(|path| path.starts_with(SETTINGS)) {
            return Err(Error::new(ErrorKind::InvalidData, "This file has no settings of Kiln"));
        }
        Ok(paths.into_iter().map(|path| Coming { is_there: self.place(&path).exists(), path }).collect())
    }

    /// Takes the settings out of an export. What it does not have stays as it is, and `undo_import` brings back what it
    /// replaced. When it fails, nothing changed. What Kiln has open must look again after it.
    pub fn import(&self, zip: &Path, with_library: bool) -> Result<()> {
        let mut coming = self.look_into(zip)?;
        coming.retain(|file| with_library || file.path.starts_with(SETTINGS));
        let work = self.work();
        if let Err(why) = self.unpack(zip, &coming) {
            // The import before this one can still be undone.
            let _ = fs::remove_dir_all(work.join(NEW));
            let _ = fs::remove_dir(work);
            return Err(why);
        }
        let _held = [hold(&self.settings)?, hold(&self.settings.join(favourites::FOLDER))?];
        // From here on the one before this cannot be undone any more.
        if self.can_undo_import() {
            fs::remove_file(work.join(LIST))?;
        }
        if work.join(OLD).exists() {
            fs::remove_dir_all(work.join(OLD))?;
        }
        let paths: Vec<_> = coming.iter().map(|file| (slashed(&file.path), file.is_there)).collect();
        save_json(work.join(LIST), &paths)?;
        let done = coming.iter().try_for_each(|file| {
            let (place, old) = (self.place(&file.path), work.join(OLD).join(&file.path));
            if place.exists() {
                fs::create_dir_all(old.parent().unwrap_or(&work))?;
                fs::rename(&place, old)?;
            }
            fs::create_dir_all(place.parent().unwrap_or(&work))?;
            fs::rename(work.join(NEW).join(&file.path), place)
        });
        if done.is_err() {
            self.put_back()?;
        }
        done
    }

    /// Unpacks what comes, beside the settings, and checks that it can be read.
    fn unpack(&self, zip: &Path, coming: &[Coming]) -> Result<()> {
        let folder = self.work().join(NEW);
        if folder.exists() {
            fs::remove_dir_all(&folder)?;
        }
        let mut archive = ZipArchive::new(File::open(zip)?)?;
        for file in coming {
            let new = folder.join(&file.path);
            fs::create_dir_all(new.parent().unwrap_or(&folder))?;
            copy(&mut archive.by_name(&slashed(&file.path))?, &mut File::create(&new)?)?;
            if file.path.starts_with(SETTINGS) && file.path.extension().is_some_and(|extension| extension == "json") {
                let read = serde_json::from_slice::<Value>(&fs::read(&new)?);
                let read = read.map_err(|why| Error::new(ErrorKind::InvalidData, format!("{} is damaged: {why}", file.path.display())))?;
                if is_favourites(&file.path) {
                    let own = fs::read(self.place(&file.path)).ok().and_then(|own| serde_json::from_slice(&own).ok());
                    save_json(&new, &with_projects_of(read, &own.unwrap_or_default()))?;
                }
            }
        }
        Ok(())
    }

    /// Whether there is an import that can be undone.
    pub fn can_undo_import(&self) -> bool {
        self.work().join(LIST).exists()
    }

    /// Brings back the settings from before the last import. What was changed in the same files since then is lost.
    pub fn undo_import(&self) -> Result<()> {
        let _held = [hold(&self.settings)?, hold(&self.settings.join(favourites::FOLDER))?];
        self.put_back()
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

    fn work(&self) -> PathBuf {
        self.settings.with_file_name(IMPORT)
    }
}

/// Tells whether a file of an export has favourites.
fn is_favourites(path: &Path) -> bool {
    path.strip_prefix(SETTINGS).is_ok_and(|inside| inside.starts_with(favourites::FOLDER))
}
