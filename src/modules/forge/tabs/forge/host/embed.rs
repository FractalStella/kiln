//! Which module opens a file of the game, how an edited file is written back, and new files of the other modules.
use super::*;
use crate::modules::{Tab, TabCtx};
use anyhow::Context as _;

/// Which module edits a file: (module title, tab id, writes back).
pub(super) fn editor_for(path: &Path) -> Option<(String, &'static str, bool)> {
    editors_for(path).into_iter().next()
}

/// Every module that edits a file, the usual one first.
pub(crate) fn editors_for(path: &Path) -> Vec<(String, &'static str, bool)> {
    let Some(ext) = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()) else { return vec![] };
    let one = |title: &str, tab: &'static str, writes: bool| (title.to_string(), tab, writes);
    let mut editors: Vec<_> = match ext.as_str() {
        "png" => vec![one("Paint", "paint", true)],
        "gif" | "webp" | "jpg" | "jpeg" | "bmp" | "tga" => vec![one("Paint", "paint", false)],
        "wav" => vec![one("Audio", "wavedit", true)],
        "ogg" | "mp3" | "flac" => vec![one("Foley", "foley", false)],
        "inkjson" => vec![one("Story", "dialogue", true)],
        "glb" => vec![one("Model", "model", true)],
        "gltf" | "obj" | "stl" | "ply" => vec![one("Model", "model", false)],
        _ => crate::suite::MODULES
            .iter()
            .find(|m| m.ext == ext)
            .and_then(|m| m.tabs.first().map(|t| (m.title.to_string(), *t, true)))
            .into_iter()
            .collect(),
    };
    editors.retain(|(_, tab, _)| crate::suite::reachable(tab));
    editors
}

impl Engine {
    pub(super) fn asset_has_editor(path: &Path) -> bool {
        editor_for(path).is_some()
    }

    pub(super) fn open_asset(&mut self, path: PathBuf) -> bool {
        self.open_asset_in(path, None)
    }

    /// Opens a file in its module; `tab` picks one of `editors_for` instead of the usual one.
    pub(super) fn open_asset_in(&mut self, path: PathBuf, tab: Option<&'static str>) -> bool {
        if crate::suite::MODULES
            .iter()
            .any(|m| !m.ext.is_empty() && path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(m.ext)))
        {
            crate::modules::request_open_file(&path);
            return true;
        }
        if editor_for(&path).is_none() {
            notify(Level::Info, "Kiln has no editor for this kind of file");
            return false;
        }
        let payload = match tab {
            Some(t) => format!("{t}\t{}", path.display()),
            None => path.display().to_string(),
        };
        crate::modules::mailbox::post("workspace", "link", payload);
        true
    }

    pub(super) fn add_editor_menu(&mut self, ui: &mut egui::Ui) {
        let Some(project) = self.project() else { return };
        let mut chosen: Option<(&'static str, &'static str)> = None;
        crate::ui::menu::sub(ui, "box", "File from a Kiln module", |ui| {
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (title, ext) in addable_editors() {
                    if crate::ui::menu::item(ui, "", &title).clicked() {
                        chosen = Some((title, ext));
                        ui.close();
                    }
                }
            });
        })
        .response
        .on_hover_text("Make a new file in this game and open it in its module’s own tab");
        if let Some((title, ext)) = chosen {
            match new_editor_file(&project, title, ext) {
                Ok(path) => {
                    self.files_at = crate::util::time::instant_ago(60);
                    if !self.open_asset(path.clone()) {
                        let _ = std::fs::remove_file(path);
                    }
                }
                Err(error) => notify(Level::Error, format!("{error:#}")),
            }
        }
    }
}

// Picks the bytes differently per type (asset_bytes for .png and .glb, forge_files
// for .wav); becomes "the file the tab exports to this path" once the
// tabs return it from export_files (docs/refactor.md, "One export on save").
pub(crate) fn write_back(tab: &mut dyn Tab, cx: &mut TabCtx, path: &Path) -> anyhow::Result<usize> {
    let ext: String = path.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext == "png" {
        // Only the picture the tab is editing: what it offers the Library (sheets, animations) may hold a .png too,
        // and must not be saved over the file.
        let bytes = tab.asset_bytes("png", cx).unwrap_or(Err(anyhow::anyhow!("there is no picture to save yet")))?;
        anyhow::ensure!(!bytes.is_empty(), "the picture could not be encoded");
        crate::util::files::save_file(path, &bytes).map(|_| bytes.len()).map_err(anyhow::Error::from)
    } else if ext == "wav" {
        tab.forge_files("sound", cx)
            .into_iter()
            .next()
            .map(|mut made| {
                made.make();
                crate::util::files::save_file(path, &made.bytes).map(|_| made.bytes.len()).map_err(anyhow::Error::from)
            })
            .unwrap_or(Err(anyhow::anyhow!("there is no sound to save")))
    } else if ext == "glb" {
        tab.asset_bytes("glb", cx).unwrap_or(Err(anyhow::anyhow!("this editor cannot write a model"))).and_then(|bytes| {
            keep_original(&path)?;
            crate::util::files::save_file(path, &bytes).map(|_| bytes.len()).map_err(anyhow::Error::from)
        })
    } else if ext == "inkjson" {
        tab.assets()
            .iter()
            .flat_map(|p| (p.files)())
            .find(|f| f.0.ends_with(".inkjson"))
            .map(|f| crate::util::files::save_file(path, &f.1).map(|_| f.1.len()).map_err(anyhow::Error::from))
            .unwrap_or(Err(anyhow::anyhow!("no dialogue to save yet")))
    } else {
        let entries = tab.save_entries(cx);
        crate::project::save_doc(&path, &entries).map(|_| entries.len())
    }
}

pub(super) fn addable_editors() -> Vec<(&'static str, &'static str)> {
    crate::suite::MODULES
        .iter()
        .filter(|m| !m.ext.is_empty() && m.id != "engine" && crate::suite::built(m.id) && !m.tabs.is_empty())
        .map(|m| (m.title, m.ext))
        .collect()
}

pub(super) fn new_editor_file(project: &Path, title: &str, ext: &str) -> anyhow::Result<PathBuf> {
    let folder = project.join("kiln").join("editors");
    std::fs::create_dir_all(&folder)?;
    let stem: String = title.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let target =
        (1..1000).map(|n| folder.join(format!("{stem}_{n}.{ext}"))).find(|p| !p.exists()).context("too many files of this kind already")?;
    crate::project::save_doc(&target, &[])?;
    Ok(target)
}

pub(super) fn keep_original(path: &Path) -> anyhow::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".orig");
    let kept = path.with_file_name(name);
    if kept.exists() || !path.exists() {
        return Ok(());
    }
    std::fs::copy(path, kept).map(|_| ()).map_err(|er| anyhow::anyhow!("could not keep a copy of the original: {er}"))
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/embed/tests.rs"]
mod tests;
