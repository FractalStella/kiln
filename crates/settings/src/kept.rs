//! Small files with choices. All are read and saved in this one way:
//! - A damaged file is kept under another name, and the user must be told.
//! - A file is read again before it changes, by one Kiln at a time, so that two open Kilns do not undo each other's changes.
//! - What a newer Kiln wrote and this one does not know stays in the file.

use std::fs::{self, File};
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use kiln_base::files::save_json;
use kiln_base::text::free_name;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// The file that a Kiln holds while it changes one beside it.
pub(crate) const LOCK: &str = ".lock";
/// Part of the name of a file that could not be read.
pub(crate) const DAMAGED: &str = " (damaged ";

/// What was read from a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded<T> {
    pub value: T,
    /// Where the old file is, when it could not be read and this began anew. The user must be told.
    pub damaged: Option<PathBuf>,
}

/// Reads a file. Everything has its default when there is none.
pub fn load<T: Serialize + DeserializeOwned + Default>(file: &Path) -> Result<Loaded<T>> {
    match fs::read(file) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(value) => Ok(Loaded { value, damaged: None }),
            Err(_) => change(file, |_| ()),
        },
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(Loaded { value: T::default(), damaged: None }),
        Err(why) => Err(why),
    }
}

/// Changes a file and gives what is in it now. Nothing is written when nothing changed. `change` must not change another file
/// in the same folder: it would wait for itself.
pub fn change<T: Serialize + DeserializeOwned + Default>(file: &Path, change: impl FnOnce(&mut T)) -> Result<Loaded<T>> {
    change_or(file, T::default, change)
}

/// The same, with other values to go on with when the file is damaged.
fn change_or<T: Serialize + DeserializeOwned + Default>(
    file: &Path,
    instead: impl FnOnce() -> T,
    change: impl FnOnce(&mut T),
) -> Result<Loaded<T>> {
    // Free again when it goes out of scope.
    let _held = hold(file.parent().unwrap_or(Path::new("")))?;
    let mut damaged = None;
    let mut written = Value::Null;
    let mut before = plain(&T::default())?;
    let mut value = match fs::read(file) {
        Ok(bytes) => match serde_json::from_slice::<T>(&bytes) {
            Ok(value) => {
                written = serde_json::from_slice(&bytes)?;
                before = plain(&value)?;
                value
            }
            Err(_) => {
                damaged = Some(put_aside(file)?);
                instead()
            }
        },
        Err(why) if why.kind() == ErrorKind::NotFound => T::default(),
        // It is there, so an empty one must not take its place.
        Err(why) => return Err(why),
    };
    change(&mut value);
    let mut new = plain(&value)?;
    if new != before {
        keep_unknown(&written, &before, &mut new);
        save_json(file, &new)?;
    }
    Ok(Loaded { value, damaged })
}

/// A file with choices that all of Kiln shares while it is open.
#[derive(Debug)]
pub struct Kept<T> {
    file: PathBuf,
    value: Mutex<Arc<T>>,
    /// Held during a change, so that `get` never waits for the disk.
    changing: Mutex<()>,
}

impl<T: Clone + Serialize + DeserializeOwned + Default> Kept<T> {
    /// Reads the file. Everything has its default when there is none.
    pub fn open(file: PathBuf) -> Result<Loaded<Kept<T>>> {
        let Loaded { value, damaged } = load(&file)?;
        Ok(Loaded { value: Kept { file, value: Mutex::new(Arc::new(value)), changing: Mutex::new(()) }, damaged })
    }

    /// What is chosen now. It does not read the file, so every frame can call it.
    pub fn get(&self) -> Arc<T> {
        self.value().clone()
    }

    /// Changes the choices and saves them. When that fails, nothing changed. It writes to the disk, so a slider calls it when
    /// the user lets go. `change` must not change another file in the same folder: it would wait for itself.
    pub fn change(&self, change: impl FnOnce(&mut T)) -> Result<()> {
        let _alone = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let known = self.get();
        // What was chosen is still known here, so a file that got damaged loses nothing.
        let now = change_or(&self.file, || (*known).clone(), change)?;
        *self.value() = Arc::new(now.value);
        Ok(())
    }

    /// Reads the file again, after something else wrote it, such as an import. Gives where the old file is when it was damaged.
    pub fn look_again(&self) -> Result<Option<PathBuf>> {
        let _alone = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let now = load(&self.file)?;
        *self.value() = Arc::new(now.value);
        Ok(now.damaged)
    }

    /// The value, to put a new one in its place.
    fn value(&self) -> MutexGuard<'_, Arc<T>> {
        self.value.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Waits until no other Kiln changes files in this folder, and keeps them out until the result is dropped.
pub(crate) fn hold(folder: &Path) -> Result<File> {
    fs::create_dir_all(folder)?;
    let lock = File::options().write(true).create(true).truncate(false).open(folder.join(LOCK))?;
    lock.lock()?;
    Ok(lock)
}

/// The value as it is in the file. Through text, because a number such as 0.1 gets more digits on the direct way.
fn plain(value: &impl Serialize) -> Result<Value> {
    Ok(serde_json::from_slice(&serde_json::to_vec(value)?)?)
}

/// Puts what this Kiln did not understand back in: what was `written`, and is not in what it read of that (`known`). Not
/// inside lists, because there is no telling which item is which.
fn keep_unknown(written: &Value, known: &Value, new: &mut Value) {
    let (Value::Object(written), Value::Object(known), Value::Object(new)) = (written, known, new) else { return };
    for (name, value) in written {
        match (known.get(name), new.get_mut(name)) {
            (None, None) => _ = new.insert(name.clone(), value.clone()),
            (Some(known), Some(new)) => keep_unknown(value, known, new),
            _ => {}
        }
    }
}

/// Gives a damaged file a free name beside it.
fn put_aside(file: &Path) -> Result<PathBuf> {
    let part = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, extension) = (part(file.file_stem()), part(file.extension()));
    let name = free_name(1, |n| format!("{stem}{DAMAGED}{n}).{extension}"), |name| file.with_file_name(name).exists());
    let aside = file.with_file_name(name);
    fs::rename(file, &aside)?;
    Ok(aside)
}
