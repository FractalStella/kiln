use super::*;

impl Shell {
    pub(super) fn open_linked(&mut self, path: PathBuf, ctx: &egui::Context) {
        let Some((_, tab_id, _)) = crate::tabs::engine::editor_for(&path) else { return };
        let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&tab_id) && suite::built(m.id)) else {
            notify(Level::Warn, "Kiln has no module for this kind of file");
            return;
        };
        let already = self.links.get(m.id) == Some(&path);
        let busy = !already && self.module_dirty(m.id);
        self.switch_to(Some(m));
        if busy {
            notify(Level::Warn, format!("{} has unsaved work. Save or close it, then open the file again", m.title));
            return;
        }
        self.ensure_built(m);
        let Some(i) = self.tabs.iter().position(|t| t.id() == tab_id) else { return };
        self.cur = i;
        if already {
            return;
        }
        let gpu = self.gpu.clone();
        let mut cx = TabCtx { gpu: &gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.016 };
        if self.tabs[i].open_asset_file(&path, &mut cx) {
            self.links.insert(m.id, path);
            self.mark_clean_soon();
        } else {
            notify(Level::Warn, format!("{} could not open that file", m.title));
        }
        ctx.request_repaint();
    }

    pub(super) fn save_linked(&mut self) -> bool {
        let Some(m) = self.module else { return false };
        let Some(path) = self.links.get(m.id).cloned() else { return false };
        if !crate::tabs::engine::editor_for(&path).is_some_and(|(_, _, writes)| writes) {
            notify(Level::Info, "This kind of file cannot be written back. Use the module's Export instead");
            return true;
        }
        let i = self.cur;
        let gpu = self.gpu.clone();
        let mut cx = TabCtx { gpu: &gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.016 };
        match crate::tabs::engine::write_back(self.tabs[i].as_mut(), &mut cx, &path) {
            Ok(_) => {
                self.mark_clean_soon();
                let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                notify(Level::Success, format!("Saved to the game: {name}"));
            }
            Err(e) => notify(Level::Error, format!("Could not save to the game: {e}")),
        }
        true
    }

    pub(super) fn link_bar(&mut self, ui: &mut egui::Ui) {
        let Some(m) = self.module else { return };
        let Some(path) = self.links.get(m.id).cloned() else { return };
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let (mut save, mut back, mut drop) = (false, false, false);
        egui::Panel::top("kiln_linked_file").frame(theme::bar_card()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(format!("Editing {name} from your game")).color(theme::EMBER_HI))
                    .on_hover_text(path.display().to_string());
                save = ui.add(theme::main_button("Save to game")).on_hover_text("Ctrl+S").clicked();
                back = ui.button("Back to Forge").clicked();
                drop = ui.button("Stop editing the game file").on_hover_text("Ctrl+S saves a normal module file again").clicked();
            });
        });
        if save {
            self.save_linked();
        }
        if back && let Some(forge) = suite::module("engine") {
            self.switch_to(Some(forge));
        }
        if drop {
            self.links.remove(m.id);
        }
    }
}
