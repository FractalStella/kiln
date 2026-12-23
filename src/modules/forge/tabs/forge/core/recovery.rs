use super::*;
use crate::ui::window;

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
    pub(super) fn forget_recovery(&mut self) {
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
        if dirty && self.recovery_offer.is_none() {
            if self.recovery_at.elapsed() >= EVERY && !(self.playing && inproc()) {
                self.recovery_at = Instant::now();
                self.call("recovery_save", json!([copy_res(&scene)]), Rk::Quiet);
            }
            ctx.request_repaint_after(EVERY);
        }
        let Some(offer) = self.recovery_offer.clone().filter(|o| *o == scene) else { return };
        let mut choice = None;
        window::Modal::new(egui::Id::unique("engine_recovery")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.heading("Restore unsaved changes?");
            ui.label(format!(
                "Changes to {} were kept before the engine or Kiln stopped. Restoring does not save over the scene until you save.",
                offer.rsplit('/').next().unwrap_or(&offer)
            ));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if crate::theme::primary_button(ui, "", "Restore", "").clicked() {
                    choice = Some(true);
                }
                if crate::theme::btn(ui, "Throw away").clicked() {
                    choice = Some(false);
                }
            });
        });
        match choice {
            Some(true) => {
                self.recovery_offer = None;
                self.recovery_at = Instant::now();
                self.call("recovery_open", json!([offer.clone(), copy_res(&offer)]), Rk::Open(offer));
            }
            Some(false) => {
                self.recovery_offer = None;
                self.forget_recovery();
            }
            None => {}
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/recovery/tests.rs"]
mod tests;
