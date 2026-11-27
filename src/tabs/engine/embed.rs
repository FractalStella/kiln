use super::*;
use crate::tabs::{Shared, Tab, TabCtx};

/// A module editor living inside the Engine, bound to one file of the project: edits are written back to that file a moment after you stop.
pub(super) struct Embedded { pub module: String, pub path: PathBuf, pub tab: Box<dyn Tab>, pub saved: Option<u64>, pub changed_at: Option<Instant>, pub note: String }

pub(super) struct EmbedHost { pub gpu: crate::gpu::Gpu, pub rs: egui_wgpu::RenderState, pub shared: Shared }

/// Which module edits a file: (module title, tab id, writes back).
pub(super) fn editor_for(path: &Path) -> Option<(String, &'static str, bool)> {
    let ext: String = path.extension().and_then(|e| e.to_str())?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => return Some(("Pixel".into(), "pixel", true)),
        "gif" | "webp" => return Some(("Pixel".into(), "pixel", false)),
        "wav" | "ogg" | "mp3" | "flac" => return Some(("Foley".into(), "foley", false)),
        "kdlg" => return Some(("Story".into(), "dialogue", true)),
        _ => {}
    }
    crate::suite::MODULES.iter().find(|m| m.ext == ext).and_then(|m| m.tabs.first().map(|t| (m.title.to_string(), *t, true)))
}

impl Engine {
    pub(super) fn asset_has_editor(path: &Path) -> bool { editor_for(path).is_some() }

    pub(super) fn open_asset(&mut self, path: PathBuf) -> bool {
        if crate::suite::MODULES.iter().any(|m| !m.ext.is_empty() && path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(m.ext))) { crate::tabs::request_open_file(&path); return true; }
        let Some((title, tab_id, _)) = editor_for(&path) else { notify(Level::Info, "Kiln has no editor for this kind of file"); return false };
        if let Some(i) = self.emb.iter().position(|e| e.path == path) { self.center = 1 + self.open_files.len() + i; return true; }
        let Some(host) = self.emb_host.as_mut() else { notify(Level::Warn, "The editors are not ready yet: try again in a moment"); return false };
        let mut tab: Box<dyn Tab> = crate::shell::make_tab_id(tab_id, &host.gpu, &host.rs);
        let is_doc = crate::suite::MODULES.iter().any(|m| path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(m.ext)));
        let ok: bool = { let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: 0.016 };
            if is_doc { match crate::project::read_zip(&path) { Ok(entries) => { tab.load_entries(&entries, &mut cx); true } Err(e) => { notify(Level::Error, format!("Could not open {}: {e}", path.display())); false } } } else { tab.open_path_active(&path, &mut cx) } };
        if !ok { notify(Level::Warn, format!("{title} could not open {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())); return false; }
        let saved = tab.revision();
        self.emb.push(Embedded { module: title, path, tab, saved, changed_at: None, note: String::new() });
        self.center = self.open_files.len() + self.emb.len(); true
    }

    pub(super) fn close_embedded(&mut self, i: usize) { if i < self.emb.len() { self.save_embedded(i); self.emb.remove(i); self.center = if self.xf.station == forge::Station::Code && !self.open_files.is_empty() { self.open_files.len() } else { 0 }; } }

    /// Writes the editor's result back to its file: a PNG for a sprite, the `.kdlg` for a dialogue, the module document for a document.
    pub(super) fn save_embedded(&mut self, i: usize) {
        let Some(host) = self.emb_host.as_mut() else { return }; let Some(e) = self.emb.get_mut(i) else { return };
        let Some((_, _, writes)) = editor_for(&e.path) else { return }; if !writes { e.note = "read only here (use Send to game from the module)".into(); e.saved = e.tab.revision(); e.changed_at = None; return; }
        let ext: String = e.path.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        let result: Result<usize, String> = if ext == "png" { e.tab.assets().iter().flat_map(|p| (p.files)()).find(|f| f.0.ends_with(".png") && f.0 != "pixel_sheet.png").map(|f| std::fs::write(&e.path, &f.1).map(|_| f.1.len()).map_err(|er| er.to_string())).unwrap_or(Err("the editor has nothing to save yet".into())) }
            else if ext == "kdlg" { e.tab.assets().iter().flat_map(|p| (p.files)()).find(|f| f.0.ends_with(".kdlg")).map(|f| std::fs::write(&e.path, &f.1).map(|_| f.1.len()).map_err(|er| er.to_string())).unwrap_or(Err("no dialogue to save yet".into())) }
            else { let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: 0.016 }; let mut entries = e.tab.save_entries(&mut cx); entries.insert(0, ("manifest.json".into(), crate::project::manifest())); crate::project::write_zip(&e.path, &entries).map(|_| entries.len()).map_err(|er| er.to_string()) };
        match result { Ok(_) => { e.note = format!("saved {}", chrono_free_now()); self.files_at = Instant::now() - Duration::from_secs(60); } Err(er) => { e.note = format!("could not save: {er}"); notify(Level::Warn, e.note.clone()); } }
        e.saved = e.tab.revision(); e.changed_at = None;
    }

    pub(super) fn draw_embedded(&mut self, ui: &mut egui::Ui, index: usize) {
        let Some(host) = self.emb_host.as_mut() else { return }; let Some(e) = self.emb.get_mut(index) else { return };
        let name: String = e.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| { ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("{} editing {name}", e.module)).color(theme::EMBER_HI).size(12.0));
            ui.label(egui::RichText::new(if e.note.is_empty() { "changes are saved back to the file a moment after you stop".to_string() } else { e.note.clone() }).color(theme::BONE3).size(11.5));
        }); });
        let mut cx = TabCtx { gpu: &host.gpu, rs: &host.rs, shared: &mut host.shared, dt: ui.ctx().input(|i| i.stable_dt) };
        e.tab.ui(ui, &mut cx);
        let rev = e.tab.revision(); if rev != e.saved { e.changed_at.get_or_insert_with(Instant::now); ui.ctx().request_repaint_after(Duration::from_millis(400)); }
        if e.changed_at.is_some_and(|t| t.elapsed() > Duration::from_millis(900)) { self.save_embedded_next = Some(index); }
    }
}

fn chrono_free_now() -> String { let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0); format!("{:02}:{:02}:{:02}", (s / 3600) % 24, (s / 60) % 60, s % 60) }
