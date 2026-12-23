use super::*;
use crate::modules::{Shared, Tab, TabCtx};
use anyhow::Context as _;

/// A module editor living inside the Engine, bound to one file of the project: edits are written back to that file a moment after you stop.
pub(super) struct Embedded {
    pub module: String,
    pub path: PathBuf,
    pub tab: Box<dyn Tab>,
    pub saved: Option<u64>,
    pub changed_at: Option<Instant>,
    pub note: String,
    pub failed: bool,
    pub probed_at: Instant,
}

impl Embedded {
    pub(super) fn unsaved(&self) -> bool {
        editor_for(&self.path).is_some_and(|(_, _, writes)| writes)
            && pending(self.failed, self.changed_at.is_some(), self.tab.revision(), self.saved)
    }
}

fn pending(failed: bool, waiting: bool, revision: Option<u64>, saved: Option<u64>) -> bool {
    failed || waiting || revision.is_some_and(|now| Some(now) != saved)
}

fn entries_stamp(entries: &[(String, Vec<u8>)]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut sorted: Vec<&(String, Vec<u8>)> = entries.iter().collect();
    sorted.sort();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    sorted.hash(&mut hasher);
    hasher.finish()
}

fn stamp_tab(tab: &dyn Tab, cx: &mut TabCtx) -> Option<u64> {
    tab.revision().or_else(|| Some(entries_stamp(&tab.save_entries(cx))))
}

pub(super) struct EmbedHost {
    pub gpu: crate::gpu::Gpu,
    pub rs: egui_wgpu::RenderState,
    pub shared: Shared,
}

/// Which module edits a file: (module title, tab id, writes back).
pub(super) fn editor_for(path: &Path) -> Option<(String, &'static str, bool)> {
    editors_for(path).into_iter().next()
}

/// Every module that edits a file, the usual one first (QA-0104: pictures open in Pixel or Paint).
pub(crate) fn editors_for(path: &Path) -> Vec<(String, &'static str, bool)> {
    let Some(ext) = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()) else { return vec![] };
    let one = |title: &str, tab: &'static str, writes: bool| (title.to_string(), tab, writes);
    let mut editors: Vec<_> = match ext.as_str() {
        "png" => vec![one("Pixel", "pixel", true), one("Paint", "paint", true)],
        "gif" | "webp" => vec![one("Pixel", "pixel", false), one("Paint", "paint", false)],
        "jpg" | "jpeg" | "bmp" | "tga" => vec![one("Paint", "paint", false)],
        "wav" => vec![one("Audio", "wavedit", true)],
        "ogg" | "mp3" | "flac" => vec![one("Foley", "foley", false)],
        "kdlg" => vec![one("Story", "dialogue", true)],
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

    // Only the tests use this.
    #[cfg(test)]
    pub(super) fn open_editor_tab(&mut self, path: PathBuf) -> bool {
        let Some((title, tab_id, _)) = editor_for(&path) else {
            notify(Level::Info, "Kiln has no editor for this kind of file");
            return false;
        };
        if let Some(i) = self.emb.iter().position(|e| e.path == path) {
            self.center = 1 + i;
            return true;
        }
        let Some(host) = self.emb_host.as_mut() else {
            notify(Level::Warn, "The editors are still starting. Try again in a moment");
            return false;
        };
        let mut tab: Box<dyn Tab> = crate::shell::make_tab_id(tab_id, &host.gpu, &host.rs);
        let is_doc =
            crate::suite::MODULES.iter().any(|m| path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(m.ext)));
        let ok: bool = {
            let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: 0.016 };
            if is_doc {
                match crate::project::load_doc(&path) {
                    Ok(entries) => {
                        tab.load_entries(&entries, &mut cx);
                        true
                    }
                    Err(e) => {
                        notify(Level::Error, format!("Could not open {}: {e}", path.display()));
                        false
                    }
                }
            } else {
                tab.open(&path, crate::modules::OpenAs::InPlace, &mut cx)
            }
        };
        if !ok {
            notify(
                Level::Warn,
                format!("{title} could not open {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            );
            return false;
        }
        let saved: Option<u64> = {
            let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: 0.016 };
            stamp_tab(tab.as_ref(), &mut cx)
        };
        self.emb.push(Embedded {
            module: title,
            path,
            tab,
            saved,
            changed_at: None,
            note: String::new(),
            failed: false,
            probed_at: Instant::now(),
        });
        self.center = self.emb.len();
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
                    self.files_at = Instant::now() - Duration::from_secs(60);
                    if !self.open_asset(path.clone()) {
                        let _ = std::fs::remove_file(path);
                    }
                }
                Err(error) => notify(Level::Error, format!("{error:#}")),
            }
        }
    }

    pub(super) fn close_embedded(&mut self, i: usize) {
        if i < self.emb.len() {
            if self.emb[i].unsaved() || self.probe_embedded(i) {
                self.save_embedded(i);
            }
            if self.emb[i].failed {
                return;
            }
            self.emb.remove(i);
            self.center = 0;
        }
    }

    pub(super) fn embedded_unsaved(&self) -> Vec<PathBuf> {
        self.emb.iter().filter(|e| e.unsaved()).map(|e| e.path.clone()).collect()
    }

    pub(super) fn flush_embedded(&mut self) {
        for i in 0..self.emb.len() {
            if self.emb[i].unsaved() || self.emb[i].tab.revision().is_none() && self.probe_embedded(i) {
                self.save_embedded(i);
            }
        }
    }

    fn probe_embedded(&mut self, i: usize) -> bool {
        let Some(host) = self.emb_host.as_mut() else { return false };
        let Some(e) = self.emb.get_mut(i) else { return false };
        let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: 0.016 };
        e.probed_at = Instant::now();
        stamp_tab(e.tab.as_ref(), &mut cx) != e.saved
    }

    /// Writes the editor's result back to its file: a PNG for a sprite, the `.kdlg` for a dialogue, the module document for a document.
    pub(super) fn save_embedded(&mut self, i: usize) {
        let Some(host) = self.emb_host.as_mut() else { return };
        let Some(e) = self.emb.get_mut(i) else { return };
        let Some((_, _, writes)) = editor_for(&e.path) else { return };
        if !writes {
            e.note = "read only here (use Send to game from the module)".into();
            let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: 0.016 };
            e.saved = stamp_tab(e.tab.as_ref(), &mut cx);
            e.changed_at = None;
            return;
        }
        let result: anyhow::Result<usize> = {
            let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: 0.016 };
            write_back(e.tab.as_mut(), &mut cx, &e.path)
        };
        match result {
            Ok(_) => {
                e.failed = false;
                e.note = format!("saved {}", chrono_free_now());
                self.files_at = Instant::now() - Duration::from_secs(60);
            }
            Err(er) => {
                e.failed = true;
                e.note = format!("could not save: {er}");
                notify(Level::Warn, e.note.clone());
            }
        }
        let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: 0.016 };
        e.saved = stamp_tab(e.tab.as_ref(), &mut cx);
        e.changed_at = None;
    }

    pub(super) fn draw_embedded(&mut self, ui: &mut egui::Ui, index: usize) {
        let Some(host) = self.emb_host.as_mut() else { return };
        let Some(e) = self.emb.get_mut(index) else { return };
        let name: String = e.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{} editing {name}", e.module)).color(theme::ACCENT).size(crate::theme::text::BODY));
                ui.label(
                    egui::RichText::new(if e.note.is_empty() && e.path.extension().is_some_and(|x| x.eq_ignore_ascii_case("glb")) {
                        "changes rewrite the model file; the first original is kept beside it as .orig".to_string()
                    } else if e.note.is_empty() {
                        "changes are saved back to the file a moment after you stop".to_string()
                    } else {
                        e.note.clone()
                    })
                    .color(theme::TEXT_MUTED)
                    .size(crate::theme::text::BODY),
                );
            });
        });
        let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: ui.ctx().input(|i| i.stable_dt) };
        e.tab.ui(ui, &mut cx);
        let rev: Option<u64> = match e.tab.revision() {
            Some(now) => Some(now),
            None if e.probed_at.elapsed() > Duration::from_millis(500) => {
                e.probed_at = Instant::now();
                stamp_tab(e.tab.as_ref(), &mut cx)
            }
            None => e.saved,
        };
        if rev != e.saved {
            e.changed_at.get_or_insert_with(Instant::now);
        }
        if e.changed_at.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(400));
        }
        if e.changed_at.is_some_and(|t| t.elapsed() > Duration::from_millis(900)) {
            self.save_embedded_next = Some(index);
        }
    }
}

// Picks the bytes differently per type (asset_bytes or assets for .png, forge_files
// for .wav, asset_bytes for .glb); becomes "the file the tab exports to this path" once the
// tabs return it from export_files (docs/refactor.md, "One export on save").
pub(crate) fn write_back(tab: &mut dyn Tab, cx: &mut TabCtx, path: &Path) -> anyhow::Result<usize> {
    let ext: String = path.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext == "png" {
        // The picture the tab is editing comes first: what it offers the Library (sheets, animations) may
        // hold a .png too, and must not be saved over the file.
        if let Some(made) = tab.asset_bytes("png", cx) {
            let bytes = made?;
            anyhow::ensure!(!bytes.is_empty(), "the picture could not be encoded");
            return crate::util::files::save_file(path, &bytes).map(|_| bytes.len()).map_err(anyhow::Error::from);
        }
        let provided = tab.assets().iter().flat_map(|p| (p.files)()).find(|f| f.0.ends_with(".png") && f.0 != "pixel_sheet.png");
        if let Some(f) = provided {
            return crate::util::files::save_file(path, &f.1).map(|_| f.1.len()).map_err(anyhow::Error::from);
        }
        if tab.id() != "pixel" {
            anyhow::bail!("there is no picture to save yet");
        }
        write_blank_like(&path)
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
    } else if ext == "kdlg" {
        tab.assets()
            .iter()
            .flat_map(|p| (p.files)())
            .find(|f| f.0.ends_with(".kdlg"))
            .map(|f| crate::util::files::save_file(path, &f.1).map(|_| f.1.len()).map_err(anyhow::Error::from))
            .unwrap_or(Err(anyhow::anyhow!("no dialogue to save yet")))
    } else {
        let entries = tab.save_entries(cx);
        crate::project::save_doc(&path, &entries).map(|_| entries.len())
    }
}

fn write_blank_like(path: &Path) -> anyhow::Result<usize> {
    let (w, h) = image::image_dimensions(path)?;
    let empty = vec![0u8; w as usize * h as usize * 4];
    let bytes = crate::imgfmt::png(w, h, &empty, image::ExtendedColorType::Rgba8)?;
    crate::util::files::save_file(path, &bytes).map(|_| bytes.len()).map_err(anyhow::Error::from)
}

pub(super) fn addable_editors() -> Vec<(&'static str, &'static str)> {
    let mut list: Vec<_> = crate::suite::reachable("pixel").then_some(("Pixel", "png")).into_iter().collect();
    list.extend(
        crate::suite::MODULES
            .iter()
            .filter(|m| !m.ext.is_empty() && m.id != "engine" && crate::suite::built(m.id) && !m.tabs.is_empty())
            .map(|m| (m.title, m.ext)),
    );
    list
}

pub(super) fn new_editor_file(project: &Path, title: &str, ext: &str) -> anyhow::Result<PathBuf> {
    let folder = project.join("kiln").join("editors");
    std::fs::create_dir_all(&folder)?;
    let stem: String = title.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let target =
        (1..1000).map(|n| folder.join(format!("{stem}_{n}.{ext}"))).find(|p| !p.exists()).context("too many files of this kind already")?;
    if ext == "png" {
        let blank = crate::imgfmt::png(32, 32, &[0u8; 32 * 32 * 4], image::ExtendedColorType::Rgba8)?;
        std::fs::write(&target, blank)?;
    } else {
        crate::project::save_doc(&target, &[])?;
    }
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

fn chrono_free_now() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{:02}:{:02}:{:02}", (s / 3600) % 24, (s / 60) % 60, s % 60)
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/embed/tests.rs"]
mod tests;
