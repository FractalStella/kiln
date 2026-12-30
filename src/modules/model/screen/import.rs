//! Bringing in models from files of other programs.
use super::{Modelling, keys};
use crate::{
    formats::{
        import::convert,
        mesh::{obj, ply, stl},
    },
    modules::{
        Level,
        model::doc::{import::Imported, work::Mode},
        notify, notify_brief,
    },
    ui::{
        background::{self, Pending},
        files::{self, Dialog},
    },
};
use std::path::{Path, PathBuf};

/// The action that asks for a file, and the question that its window answers.
pub const ASK: &str = "import";
/// The files that it reads.
const READS: [&str; 8] = ["glb", "gltf", "vrm", "fbx", "dae", "obj", "stl", "ply"];

/// Files that are being read.
#[derive(Default)]
pub struct Importing(Vec<(String, Option<Pending<anyhow::Result<Imported>>>)>);
impl Importing {
    /// For the bottom line.
    pub fn words(&self) -> Option<String> {
        self.0.first().map(|(file, _)| format!("Opening {file}…"))
    }
}

fn ending(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
/// Kiln's engine turns the file into a .glb first.
fn converted(path: &Path) -> anyhow::Result<Imported> {
    let glb = convert::to_glb(path)?;
    let bytes = std::fs::read(&glb);
    // Best effort: it lies in the folder for temporary files.
    let _ = std::fs::remove_file(&glb);
    Imported::from_gltf(&bytes?, path.parent())
}
fn read(path: &Path) -> anyhow::Result<Imported> {
    let stem = path.file_stem().map_or_else(|| "Object".into(), |s| s.to_string_lossy().into_owned());
    let named = |part| Imported::from_parts(vec![crate::formats::mesh::Part { name: stem.clone(), ..part }], &[]);
    Ok(match ending(path).as_str() {
        "fbx" | "dae" => converted(path)?,
        "obj" => {
            let file = obj::open(path, &stem)?;
            let mut read = Imported::from_parts(file.parts, &file.materials);
            read.left_out.extend(file.missing.iter().map(|m| format!("the materials of {m}, which is not beside it")));
            read
        }
        "stl" => named(stl::read(&std::fs::read(path)?, 1.0)?),
        "ply" => named(ply::read(&std::fs::read(path)?)?),
        _ => Imported::from_gltf(&std::fs::read(path)?, path.parent())?,
    })
}

impl Modelling {
    pub(super) fn ask_import(&self) {
        files::pick_many(ASK, || Dialog::new().for_module(Some(keys::TAB)).add_filter("3D models", &READS));
    }
    /// Starts to read a file. False when it is not one that Model reads.
    pub(super) fn import(&mut self, path: &Path) -> bool {
        let is_ours = READS.contains(&ending(path).as_str());
        if is_ours {
            let file: PathBuf = path.into();
            self.importing.0.push((file_name(path), Some(background::start(move || read(&file)))));
        }
        is_ours
    }
    /// Adds the files that have been read, each as one step of undo.
    pub(super) fn take_imports(&mut self) {
        for path in files::take_many(ASK).unwrap_or_default() {
            if !self.import(&path) {
                notify(Level::Warn, format!("Model does not read {}", file_name(&path)));
            }
        }
        // Adding one would break off what the mouse holds.
        if self.held.is_some() || self.work.is_going_on() {
            return;
        }
        for (file, mut slot) in std::mem::take(&mut self.importing.0) {
            match background::done(&mut slot) {
                None => self.importing.0.push((file, slot)),
                Some(Some(Ok(read))) => self.take_import(&file, read),
                Some(Some(Err(why))) => notify(Level::Error, format!("Could not open {file}: {why:#}")),
                Some(None) => notify(Level::Error, format!("Could not open {file}: reading it broke off")),
            }
        }
    }
    fn take_import(&mut self, file: &str, read: Imported) {
        self.give_up();
        self.work.change("Import a file", |state| {
            state.set_mode(Mode::Object);
            let new = state.doc.take_in(read.doc);
            state.selection.set(new);
        });
        let bounds = self.bounds(true);
        self.view.frame(bounds);
        if read.left_out.is_empty() {
            notify_brief(format!("Added {file}"));
        } else {
            notify(Level::Warn, format!("Added {file}. Left out: {}", read.left_out.join("; ")));
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/import/tests.rs"]
mod tests;
