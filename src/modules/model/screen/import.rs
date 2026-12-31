//! Bringing in models from files of other programs.
use super::{Modelling, keys};
use crate::{
    formats::{
        import::convert,
        mesh::{obj, ply, stl},
    },
    modules::{
        Level,
        model::doc::{import::Imported, sheets::Normals, work::Mode},
        notify, notify_brief, notify_detail,
    },
    ui::{
        background::{self, Pending},
        files::{self, Dialog},
    },
};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

/// The action that asks for a file, and the question that its window answers.
pub const ASK: &str = "import";
/// The files that it reads.
const READS: [&str; 8] = ["glb", "gltf", "vrm", "fbx", "dae", "obj", "stl", "ply"];

struct Reading {
    file: String,
    began: Instant,
    slot: Option<Pending<anyhow::Result<Imported>>>,
}

/// Files that are being read.
#[derive(Default)]
pub struct Importing {
    files: Vec<Reading>,
    /// The scene as it was when they were asked for, but for what they added.
    scene: u64,
}
impl Importing {
    /// For the bottom line: most files are read before anyone could read the words.
    pub fn words(&self, ctx: &egui::Context) -> Option<String> {
        let first = self.files.first()?;
        let waited = first.began.elapsed();
        if waited < background::SLOW {
            ctx.request_repaint_after(background::SLOW - waited);
            return None;
        }
        let more = match self.files.len() - 1 {
            0 => String::new(),
            n => format!(", {n} more to go"),
        };
        Some(format!("Importing {}…{more}", first.file))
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
            if self.importing.files.is_empty() {
                self.importing.scene = self.work.revision();
            }
            let slot = Some(background::start(move || read(&file)));
            self.importing.files.push(Reading { file: file_name(path), began: Instant::now(), slot });
        }
        is_ours
    }
    /// Adds the files that have been read, each as one step of undo.
    pub(super) fn take_imports(&mut self) {
        for path in files::take_many(ASK).unwrap_or_default() {
            if !self.import(&path) {
                notify(
                    Level::Warn,
                    format!("Model cannot import {}. It reads {}", file_name(&path), READS.map(|e| format!(".{e}")).join(", ")),
                );
            }
        }
        // Adding one would break off what the mouse holds.
        if self.held.is_some() || self.work.is_going_on() {
            return;
        }
        let failed = |file: &str, why: String| {
            let advice = format!("Could not import {file}. Export it again as .glb from the program it was made in, and import that");
            notify_detail(Level::Error, advice, Some(why));
        };
        for mut one in std::mem::take(&mut self.importing.files) {
            match background::done(&mut one.slot) {
                None => self.importing.files.push(one),
                Some(Some(Ok(read))) => self.take_import(&one.file, read),
                Some(Some(Err(why))) => failed(&one.file, format!("{why:#}")),
                Some(None) => failed(&one.file, "Reading it broke off".into()),
            }
        }
    }
    fn take_import(&mut self, file: &str, read: Imported) {
        self.give_up();
        // Who went on working meanwhile keeps their mode, selection and view.
        let is_waited_for = self.mode() == Mode::Object && self.work.revision() == self.importing.scene;
        let paintings = &mut self.view.paintings;
        self.work.change("Import a file", |state| {
            let new = state.doc.take_in(read.doc);
            for (theirs, skin) in &read.skins {
                if let Some(id) = new.sheets.get(theirs) {
                    paintings.add(*id, skin);
                    if let Some(sheet) = state.doc.sheet_mut(*id) {
                        sheet.under = skin.normal.clone().map(Normals::new);
                    }
                }
            }
            if is_waited_for {
                state.selection.set(new.roots);
            }
        });
        let mut words = format!("Imported {file}");
        if is_waited_for {
            self.importing.scene = self.work.revision();
            let bounds = self.bounds(true);
            self.view.frame(bounds);
        } else {
            words += ", it is in the scene list";
        }
        if read.left_out.is_empty() {
            notify_brief(words);
        } else {
            notify(Level::Warn, format!("{words}. Left out: {}", read.left_out.join("; ")));
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/import/tests.rs"]
mod tests;
