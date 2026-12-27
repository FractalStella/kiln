use super::*;
use crate::gfx::rig2d::{ext::Source, source::*};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

struct Watch {
    path: String,
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<(u64, anyhow::Result<ImpDoc>)>,
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub struct SyncState {
    watch: Option<Watch>,
    pick_rx: Option<mpsc::Receiver<Option<PathBuf>>>,
    busy: bool,
}

fn spawn_watch(ctx: &egui::Context, src: &Source) -> Watch {
    let (tx, rx) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let (p, mut known, opts, ctx, st) = (PathBuf::from(&src.path), src.mtime, src.opts, ctx.clone(), stop.clone());
    std::thread::spawn(move || {
        let mut seen: Option<u64> = None;
        loop {
            std::thread::sleep(Duration::from_millis(400));
            if st.load(Ordering::Relaxed) {
                break;
            }
            let Some(m) = mtime(&p) else {
                seen = None;
                continue;
            };
            if m == known {
                seen = None;
                continue;
            }
            if seen != Some(m) {
                seen = Some(m);
                continue;
            }
            seen = None;
            known = m;
            let r = import::open(&p, &opts);
            if st.load(Ordering::Relaxed) || tx.send((m, r)).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    Watch { path: src.path.clone(), stop, rx }
}

impl Rig2d {
    pub(super) fn sync_tick(&mut self, ctx: &egui::Context) {
        if self.doc.as_ref().is_some_and(|d| !d.ext.rigx.switches.is_empty()) && self.doc.as_mut().is_some_and(|d| d.sync_switches()) {
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
            self.commit();
        }
        if let Some(rx) = &self.qa.sync.pick_rx {
            match rx.try_recv() {
                Ok(p) => {
                    self.qa.sync.pick_rx = None;
                    if let Some(p) = p {
                        self.link_source_file(p);
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.qa.sync.pick_rx = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let src = self.doc.as_ref().and_then(|d| d.ext.source.clone());
        match &src {
            Some(s) => {
                if self.qa.sync.watch.as_ref().is_none_or(|w| w.path != s.path) {
                    self.qa.sync.watch = Some(spawn_watch(ctx, s));
                }
            }
            None => self.qa.sync.watch = None,
        }
        if self.loading.is_some() || self.drag.is_some() {
            return;
        }
        let Some(w) = &self.qa.sync.watch else { return };
        match w.rx.try_recv() {
            Ok((m, Ok(imp))) => {
                self.qa.sync.busy = false;
                self.apply_sync(imp, m);
            }
            Ok((m, Err(e))) => {
                self.qa.sync.busy = false;
                if let Some(s) = self.doc.as_mut().and_then(|d| d.ext.source.as_mut()) {
                    s.mtime = m;
                }
                self.status = format!("The source file changed but could not be read: {e}");
            }
            Err(_) => {}
        }
    }
    pub(super) fn link_source_file(&mut self, path: PathBuf) {
        if !syncable(&path) {
            self.status = "Only layered files can be linked: .clip, .psd or .psb".into();
            return;
        }
        let Some(doc) = self.doc.as_mut() else { return };
        let p = canon(&path);
        let same = doc.ext.source.as_ref().is_some_and(|s| s.path == p.to_string_lossy());
        doc.ext.source = Some(Source { path: p.to_string_lossy().into(), mtime: 0, first: !same, opts: self.opts });
        if !same {
            doc.ext.src_keys = keys(doc).into_iter().collect();
            doc.ext.src_skip.clear();
        }
        self.commit();
        self.qa.sync.watch = None;
        self.qa.sync.busy = true;
        self.status = format!(
            "Linked to {}: reading it now; from now on saving it updates the rig",
            p.file_name().unwrap_or_default().to_string_lossy()
        );
    }
    pub(super) fn unlink_source(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            d.ext.source = None;
            d.ext.src_keys.clear();
            d.ext.src_skip.clear();
        }
        self.qa.sync.watch = None;
        self.commit();
        self.status = "Source file unlinked: the rig no longer follows it".into();
    }
    pub(super) fn source_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Live source file").small().color(crate::theme::TEXT_MUTED));
        let Some(doc) = &self.doc else {
            crate::theme::note(ui, crate::theme::Tone::Gold, "Open a .clip or .psd: Kiln follows it while you paint");
            return;
        };
        match doc.ext.source.clone() {
            Some(s) => {
                let name = Path::new(&s.path).file_name().map_or(s.path.clone(), |n| n.to_string_lossy().to_string());
                ui.label(format!("Following {name}")).on_hover_text(&s.path);
                let missing = !Path::new(&s.path).exists();
                ui.label(
                    egui::RichText::new(if missing {
                        "The file is missing: link it again"
                    } else if self.qa.sync.busy {
                        "Reading…"
                    } else {
                        "Saving it in your painting app updates the layers here (bones, weights and keys stay)"
                    })
                    .small()
                    .color(if missing { crate::theme::WARNING } else { crate::theme::TEXT_MUTED }),
                );
                ui.horizontal(|ui| {
                    if crate::theme::btn(ui, "Change…").clicked() {
                        self.pick_source(ui.ctx());
                    }
                    if crate::theme::btn(ui, "Unlink").on_hover_text("Stop following the file").clicked() {
                        self.unlink_source();
                    }
                });
            }
            None => {
                if crate::theme::btn_any(ui, "Link source file…")
                    .on_hover_text("Pick the .clip / .psd this rig was made from: its layers update whenever you save it")
                    .clicked()
                {
                    self.pick_source(ui.ctx());
                }
            }
        }
    }
    fn pick_source(&mut self, ctx: &egui::Context) {
        if self.qa.sync.pick_rx.is_none() {
            self.qa.sync.pick_rx = Some(crate::modules::dialog_thread(ctx, || {
                crate::ui::files::Dialog::new().add_filter("Layered images", &["clip", "psd", "psb"]).pick_file()
            }));
        }
    }

    fn apply_sync(&mut self, imp: ImpDoc, m: u64) {
        let Some(doc) = self.doc.as_mut() else { return };
        let done = doc.sync_with(&self.gpu, imp);
        if let Some(s) = doc.ext.source.as_mut() {
            s.mtime = m;
            s.first = false;
        }
        self.status = format!("Synced with the source file: {} layer(s) updated, {} new", done.updated, done.added);
        if done.refitted > 0 {
            self.status +=
                &crate::pl(format!(", {} mesh(es) refitted to the new shape (weights and deform keys carried over)", done.refitted));
        }
        if done.left_out > 0 {
            self.status += &crate::pl(format!(" · left out {} layer(s) of the file (not in this rig)", done.left_out));
        }
        self.changed();
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/sync/tests.rs"]
mod tests;
