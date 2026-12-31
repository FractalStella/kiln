//! Makes the files of a save on a thread and says when they are done, for the interface. Writing them into the game is
//! `send` in `game/`.

use crate::{ui::files::layout, workspace};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub struct ForgeFile {
    pub kind: &'static str,
    pub name: String,
    pub bytes: Vec<u8>,
    later: Option<Box<dyn FnOnce() -> Vec<u8> + Send>>,
    many: Option<Many>,
    /// None: the file goes into the game project, in the folder for its `kind`.
    /// Some: a folder the user chose (a Godot folder, an export target), written as is.
    pub to: Option<PathBuf>,
}
type Many = Box<dyn FnOnce() -> anyhow::Result<Vec<(String, Vec<u8>)>> + Send>;
impl ForgeFile {
    pub fn new(kind: &'static str, name: impl Into<String>, bytes: Vec<u8>) -> ForgeFile {
        ForgeFile { kind, name: name.into(), bytes, later: None, many: None, to: None }
    }
    pub fn later(kind: &'static str, name: impl Into<String>, make: impl FnOnce() -> Vec<u8> + Send + 'static) -> ForgeFile {
        ForgeFile { kind, name: name.into(), bytes: vec![], later: Some(Box::new(make)), many: None, to: None }
    }
    pub fn set(kind: &'static str, make: impl FnOnce() -> anyhow::Result<Vec<(String, Vec<u8>)>> + Send + 'static) -> ForgeFile {
        ForgeFile { kind, name: String::new(), bytes: vec![], later: None, many: Some(Box::new(make)), to: None }
    }
    pub fn expand(files: Vec<ForgeFile>) -> anyhow::Result<Vec<ForgeFile>> {
        let mut out = Vec::with_capacity(files.len());
        for mut file in files {
            match file.many.take() {
                Some(make) => out
                    .extend(make()?.into_iter().map(|(name, bytes)| ForgeFile::new(file.kind, name, bytes).to_folder_opt(file.to.clone()))),
                None => out.push(file),
            }
        }
        Ok(out)
    }
    /// Sends the file to a folder the user chose instead of the game project.
    pub fn to_folder(self, dir: impl Into<PathBuf>) -> ForgeFile {
        self.to_folder_opt(Some(dir.into()))
    }
    fn to_folder_opt(mut self, to: Option<PathBuf>) -> ForgeFile {
        self.to = to;
        self
    }
    pub fn make(&mut self) {
        if let Some(make) = self.later.take() {
            self.bytes = make();
        }
    }
}

pub fn picture(shared: &crate::modules::Shared, id: Option<u32>, stem: &str) -> Option<ForgeFile> {
    let texture = shared.texture(id?)?;
    let (w, h, pixels, tags) = (texture.w, texture.h, texture.rgba.clone(), texture.tags);
    let name = crate::util::text::file_name(&texture.name, "");
    Some(ForgeFile::later("textures", format!("{stem} {name}.png"), move || {
        crate::imgfmt::png_tagged(w, h, &pixels, tags).unwrap_or_default()
    }))
}

pub struct Job {
    pub project: PathBuf,
    pub game: PathBuf,
    pub source: PathBuf,
    pub files: Vec<ForgeFile>,
    pub commit_outputs: bool,
    pub tell: bool,
    /// Add-ons the exporting modules rely on (`suite::Module::kit`), passed on to `Done`.
    pub kit: Vec<&'static str>,
}
pub struct Done {
    pub game: PathBuf,
    pub tell: bool,
    pub kit: Vec<&'static str>,
    pub name: String,
    pub result: anyhow::Result<Report>,
}
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
static QUEUE: std::sync::Mutex<Option<std::sync::mpsc::Sender<Job>>> = std::sync::Mutex::new(None);
static FINISHED: std::sync::Mutex<Vec<Done>> = std::sync::Mutex::new(Vec::new());
static WAITING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn locked() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn waiting() -> usize {
    WAITING.load(std::sync::atomic::Ordering::SeqCst)
}
pub fn finished() -> Vec<Done> {
    FINISHED.lock().map(|mut f| std::mem::take(&mut *f)).unwrap_or_default()
}
fn run(mut job: Job) {
    let name = job.source.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let files = std::mem::take(&mut job.files);
        job.files = crate::ui::background::aside(|| {
            let mut files = ForgeFile::expand(files)?;
            files.iter_mut().for_each(ForgeFile::make);
            anyhow::Ok(files)
        })?;
        job.files.retain(|f| !f.bytes.is_empty());
        apply(&job.project, &job.game, &job.source, &job.files, job.commit_outputs)
    }))
    .unwrap_or_else(|_| Err(anyhow::anyhow!("making the files hit an internal error")));
    if let Ok(mut f) = FINISHED.lock() {
        f.push(Done { game: job.game.clone(), tell: job.tell, kit: std::mem::take(&mut job.kit), name, result });
    }
}
pub fn queue(job: Job) {
    if cfg!(test) {
        run(job);
        return;
    }
    WAITING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let Ok(mut slot) = QUEUE.lock() else { return };
    let sender = slot.get_or_insert_with(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        std::thread::spawn(move || {
            for job in rx {
                run(job);
                WAITING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                if let Some(c) = crate::ui::files::ctx() {
                    c.request_repaint();
                }
            }
        });
        tx
    });
    let _ = sender.send(job);
}
/// Writes files headed to folders the user chose (`ForgeFile::to`), in the
/// background, each with a safe save. A missing folder or a failed file is reported;
/// `tell` also reports success.
pub fn write_to_folders(files: Vec<ForgeFile>, tell: bool) {
    if files.is_empty() {
        return;
    }
    in_background(move || {
        use crate::modules::{Level, notify};
        let files = match ForgeFile::expand(files) {
            Ok(f) => f,
            Err(e) => {
                return notify(Level::Error, format!("The export after saving failed: {e:#}. Your work is saved; save again to retry"));
            }
        };
        let mut done: Vec<PathBuf> = vec![];
        for mut f in files {
            let Some(dir) = f.to.clone() else { continue };
            if !dir.is_dir() {
                notify(
                    Level::Warn,
                    format!("Export skipped: {} no longer exists. Choose the folder again in the module's export settings", dir.display()),
                );
                continue;
            }
            crate::ui::background::aside(|| f.make());
            match crate::util::files::save_file(dir.join(&f.name), &f.bytes) {
                Ok(()) => {
                    if !done.contains(&dir) {
                        done.push(dir);
                    }
                }
                Err(e) => notify(
                    Level::Error,
                    format!("Could not export {} to {}: {e:#}. Check the folder can be written to, then save again", f.name, dir.display()),
                ),
            }
        }
        if tell {
            for d in done {
                notify(Level::Info, format!("Exported to {}", d.display()));
            }
        }
    });
}

pub fn in_background(work: impl FnOnce() + Send + 'static) {
    struct Counted;
    impl Drop for Counted {
        fn drop(&mut self) {
            WAITING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            if let Some(c) = crate::ui::files::ctx() {
                c.request_repaint();
            }
        }
    }
    WAITING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let counted = Counted;
    std::thread::spawn(move || {
        let _counted = counted;
        let _one_at_a_time = locked();
        work();
    });
}
pub use crate::ui::background::{Pending, done};
/// `background::start`, one at a time with the exports.
pub fn start<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Pending<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    in_background(move || {
        let _ = tx.send(work());
    });
    rx
}
pub fn wait() {
    for _ in 0..600 {
        if waiting() == 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/project/auto_export/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/project/auto_export/set_tests.rs"]
mod set_tests;
