use super::*;

impl Shell {
    pub(super) fn open_linked(&mut self, path: PathBuf, tab: Option<&str>, ctx: &egui::Context) {
        #[cfg(not(feature = "m-engine"))]
        let _ = (path, tab, ctx);
        #[cfg(feature = "m-engine")]
        self.open_linked_file(path, tab, ctx);
    }

    #[cfg(feature = "m-engine")]
    fn open_linked_file(&mut self, path: PathBuf, tab: Option<&str>, ctx: &egui::Context) {
        let editors = crate::modules::forge::tabs::forge::editors_for(&path);
        let Some((_, tab_id, _)) = editors.iter().find(|e| tab.is_none_or(|t| t == e.1)).cloned() else { return };
        let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&tab_id) && suite::built(m.id)) else {
            notify(Level::Warn, "Kiln has no module for this kind of file");
            return;
        };
        let m = self.last_file_of(m);
        let already = self.links.get(m.id) == Some(&path);
        let busy = !already && self.module_dirty(m.id);
        self.switch_to(Some(m));
        if busy {
            notify(Level::Warn, format!("{} has unsaved work. Save or close it, then open the file again", m.title));
            return;
        }
        self.ensure_built(m);
        let Some(i) = self.tabs_of(m).into_iter().find(|i| self.tabs[*i].id() == tab_id) else { return };
        self.cur = i;
        if already {
            return;
        }
        let gpu = self.gpu.clone();
        let mut cx = TabCtx { gpu: &gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.016 };
        if self.tabs[i].open(&path, crate::modules::OpenAs::InPlace, &mut cx) {
            self.links.insert(m.id, path);
            self.mark_clean_soon();
        } else {
            notify(Level::Warn, format!("{} could not open that file", m.title));
        }
        ctx.request_repaint();
    }

    pub(super) fn save_linked(&mut self) -> Option<bool> {
        let m = self.module?;
        let path = self.links.get(m.id).cloned()?;
        #[cfg(not(feature = "m-engine"))]
        {
            let _ = path;
            None
        }
        #[cfg(feature = "m-engine")]
        self.save_linked_file(path)
    }

    #[cfg(feature = "m-engine")]
    fn save_linked_file(&mut self, path: PathBuf) -> Option<bool> {
        let here = self.tabs[self.cur].id();
        if !crate::modules::forge::tabs::forge::editors_for(&path).iter().any(|(_, tab, writes)| *tab == here && *writes) {
            notify(Level::Info, "This kind of file cannot be written back. Use the module's Export instead");
            return Some(false);
        }
        if let Err(e) = keep_copy(&path) {
            notify(Level::Error, format!("Not saved, because a copy of the old file could not be kept: {e}"));
            return Some(false);
        }
        let i = self.cur;
        let gpu = self.gpu.clone();
        let mut cx = TabCtx { gpu: &gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.016 };
        match crate::modules::forge::tabs::forge::write_back(self.tabs[i].as_mut(), &mut cx, &path) {
            Ok(_) => {
                self.mark_clean_soon();
                let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                notify(Level::Success, format!("Saved to the game: {name}"));
                Some(true)
            }
            Err(e) => {
                notify(Level::Error, format!("Could not save to the game: {e}"));
                Some(false)
            }
        }
    }

    pub(super) fn link_bar(&mut self, ui: &mut egui::Ui) {
        let Some(m) = self.module else { return };
        let Some(path) = self.links.get(m.id).cloned() else { return };
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let (mut save, mut back, mut drop) = (false, false, false);
        theme::tool_row(ui, "kiln_linked_file", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(format!("Editing {name} from your game")).color(theme::ACCENT))
                    .on_hover_text(path.display().to_string());
                save = theme::primary_button(ui, "", "Save to game", "").on_hover_text("Ctrl+S").clicked();
                back = crate::theme::btn(ui, "Back to Forge").clicked();
                drop =
                    crate::theme::btn(ui, "Stop editing the game file").on_hover_text("Ctrl+S saves a normal module file again").clicked();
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

// Only the engine's linked-file saving keeps copies.
#[cfg(feature = "m-engine")]
const COPIES_KEPT: usize = 10;

#[cfg(feature = "m-engine")]
fn keep_copy(path: &std::path::Path) -> std::io::Result<()> {
    if !path.is_file() {
        return Ok(());
    }
    let Some(game) = path.ancestors().skip(1).find(|a| a.join(crate::project::godot::GAME_FILE).is_file()) else { return Ok(()) };
    let relative = path.strip_prefix(game).unwrap_or(path).to_string_lossy().replace(['/', '\\'], "__");
    let folder = game.join(".kiln").join("before-edit").join(relative);
    std::fs::create_dir_all(&folder)?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    std::fs::copy(path, folder.join(format!("{stamp}-{name}")))?;
    let mut old: Vec<PathBuf> = std::fs::read_dir(&folder)?.flatten().map(|e| e.path()).collect();
    old.sort();
    for extra in old.iter().take(old.len().saturating_sub(COPIES_KEPT)) {
        let _ = std::fs::remove_file(extra);
    }
    Ok(())
}
