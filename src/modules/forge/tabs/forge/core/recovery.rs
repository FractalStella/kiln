use super::*;
use crate::ui::dialog::{Answer, Dialog};

const EVERY: Duration = Duration::from_secs(30);

pub(super) fn copy_res(scene: &str) -> String {
    format!("res://.kiln/recovery/{}", scene.trim_start_matches("res://").replace('/', "__"))
}

fn on_disk(project: &Path, res: &str) -> PathBuf {
    project.join(res.trim_start_matches("res://"))
}

fn newer_copy(project: &Path, scene: &str) -> bool {
    let when = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    match (when(on_disk(project, &copy_res(scene))), when(on_disk(project, scene))) {
        (Some(copy), Some(saved)) => copy > saved,
        _ => false,
    }
}

impl Engine {
    /// The kept copy is about to be opened: nothing may replace or delete it.
    fn restoring(&self) -> bool {
        self.xf.x.open_waiting.as_ref().is_some_and(|waiting| waiting.copy.is_some())
    }

    pub(super) fn forget_recovery(&mut self) {
        if self.restoring() {
            return;
        }
        let (Some(project), Some(scene)) = (self.project(), self.scene.as_ref().map(|s| s.path.clone())) else { return };
        let _ = std::fs::remove_file(on_disk(&project, &copy_res(&scene)));
    }

    pub(super) fn recovery_tick(&mut self, ctx: &egui::Context) {
        let Some(project) = self.project() else { return };
        if !self.host.as_ref().is_some_and(|h| h.is_ready()) {
            return;
        }
        let Some((scene, dirty)) = self.scene.as_ref().map(|s| (s.path.clone(), s.dirty)) else { return };
        if self.recovery_seen != scene {
            self.recovery_seen = scene.clone();
            self.recovery_at = Instant::now();
            self.recovery_offer = (!dirty && newer_copy(&project, &scene)).then(|| scene.clone());
        }
        if dirty && self.recovery_offer.is_none() && self.xf.x.open_waiting.is_none() {
            if self.recovery_at.elapsed() >= EVERY && !(self.playing && inproc()) {
                self.recovery_at = Instant::now();
                self.call("recovery_save", json!([copy_res(&scene)]), Rk::Quiet);
            }
            ctx.request_repaint_after(EVERY);
        }
        let Some(offer) = self.recovery_offer.clone().filter(|o| *o == scene) else { return };
        let form = Dialog::new("Restore unsaved changes?");
        let form = if dirty { form.main("Restore and lose the edits").destroys() } else { form.main("Restore") };
        let form = form.cancel("Later").other("Throw away", "Delete the kept copy");
        let answer = form.show(ctx, |ui, _| {
            ui.label(format!(
                "Changes to {} were kept before the engine or Kiln stopped. Restoring does not save over the scene until you save.",
                offer.rsplit('/').next().unwrap_or(&offer)
            ));
            if dirty {
                ui.label("The scene was edited since. Restoring loses those edits.");
            }
        });
        match answer {
            Answer::Main => {
                self.recovery_offer = None;
                self.recovery_at = Instant::now();
                self.call("recovery_open", json!([offer.clone(), copy_res(&offer)]), Rk::Open(offer));
            }
            Answer::Other(_) => {
                self.recovery_offer = None;
                self.forget_recovery();
            }
            // The copy stays until the scene changes again. It has already when there are edits, which are kept in the same place.
            Answer::Cancel => {
                self.recovery_offer = None;
                if dirty {
                    if let Ok(at) = crate::project::keep_copy(&project, &on_disk(&project, &copy_res(&scene))) {
                        notify(Level::Info, format!("The older changes are in {}", at.display()));
                    }
                }
            }
            Answer::Waiting => {}
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/recovery/tests.rs"]
mod tests;
