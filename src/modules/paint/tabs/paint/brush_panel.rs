//! What Paint's Brushes dock (`brush_library.rs`) stands on (QA-0008): the brushes in the shared brush library
//! ("Mine", `gfx::brush::library`, which the Brushes module edits too), what is done to the current brush, picking a brush.

use super::Paint;
use super::soft;
use super::tools::Tool;
use crate::gfx::brush::{kiln, library, model::Brush};
use crate::modules::{Level, notify};
use eframe::egui;
use std::path::PathBuf;

const PREVIEW_W: usize = 96;
const PREVIEW_H: usize = 24;
/// The largest brush size a preview draws at; bigger brushes are drawn at this size so the stroke fits.
const PREVIEW_SIZE_MAX: f32 = 16.0;
/// The name field of the save form.
const NAME_FIELD_W: f32 = 200.0;
pub(super) const FAVOURITES: &str = "Favourites";
pub(super) const MINE: &str = "Mine";
pub(super) const LIBRARY_HINT: &str = "Drag tiles to reorder. The star keeps a brush in Favourites.";

/// The brushes in the shared library ("Mine"), listed again when the Brushes module saves or deletes one.
pub struct Mine {
    pub list: Vec<(PathBuf, Brush)>,
    rev: u64,
}

/// What a stroke of `tool` with `brush` lays down: what the brush paints for the Brush tool, colour for every other
/// tool (the eraser's brush only lifts paint, whatever its own "Paints with" says).
pub(super) fn paints_of(tool: Tool, brush: &Brush) -> soft::Paints {
    if tool == Tool::Brush { soft::Paints::of(brush) } else { soft::Paints::Colour }
}

/// The brush `uuid` as it is stored: in Mine, else built in (also one from before the packs, `kiln::retired`).
pub(super) fn stored(mine: &Mine, uuid: &str) -> Option<Brush> {
    mine.list.iter().map(|(_, b)| b).find(|b| b.uuid == uuid).or_else(|| kiln::find(uuid)).cloned()
}

/// The painter's own brushes (Mine), the built-in ones, then those from before the packs that the painter keeps in
/// Favourites or in the tool column.
fn listed(mine: &Mine, shelf: &library::Shelf) -> Vec<Brush> {
    let kept = kiln::retired().iter().filter(|b| shelf.is_favourite(&b.uuid) || shelf.is_pinned(&b.uuid));
    mine.list.iter().map(|(_, b)| b).chain(kiln::builtins()).chain(kept).cloned().collect()
}

/// `b` as a brush of the user's own, stored under `uuid` as `name`: nothing left of the pack it came from.
fn own_brush(mut b: Brush, uuid: String, name: String) -> Brush {
    b.uuid = uuid;
    b.name = name;
    b.pack.clear();
    b.group.clear();
    b.note.clear();
    if b.author == "Kiln" {
        b.author.clear();
    }
    b
}

pub fn load_mine() -> Mine {
    Mine { list: library::list(), rev: library::revision() }
}

impl Paint {
    pub(super) fn mine_ids(&self) -> std::collections::HashSet<String> {
        self.brushes.brushes_mine.list.iter().map(|(_, b)| b.uuid.clone()).collect()
    }

    /// Lists Mine again when the library changed, and follows the current brush: one saved in the Brushes module
    /// replaces Paint's copy, unless Paint holds changes to it, which stay with a "Changed in Brushes" offer (QA-0241).
    pub(super) fn refresh_mine(&mut self) {
        self.brushes.brush_shelf.refresh();
        if self.brushes.brushes_mine.rev == library::revision() {
            return;
        }
        let uuid = self.kit.brush().uuid.clone();
        let before = self.brush_original(&uuid);
        self.brushes.brushes_mine = load_mine();
        if let (Some(before), Some(now)) = (before, self.brush_original(&uuid)) {
            self.kit.stored_changed(&before, now);
        }
    }

    /// Every brush the Brushes dock lists.
    pub(super) fn all_brushes(&self) -> Vec<Brush> {
        listed(&self.brushes.brushes_mine, &self.brushes.brush_shelf)
    }

    /// The end of the Brushes header, from the right: the menu of what is done to the current brush now and then, Save
    /// as a new brush, and, only when the Brushes module changed the brush, its new version.
    pub(super) fn brush_tools(&mut self, ui: &mut egui::Ui) {
        crate::ui::menu::more(ui, "Current brush", |ui| self.brush_menu(ui));
        let save = crate::theme::icon_btn(ui, "save", "Save as a new brush in Mine, the brush library the Brushes module shares");
        crate::ui::menu::of(&save).stays_open().show(|ui| self.save_brush_form(ui));
        if self.kit.changed_outside().is_some() {
            let tip = "Changed in Brushes: take the new version, dropping the changes made here";
            if crate::theme::icon_btn(ui, "sync", tip).clicked() {
                self.kit.take_changed_outside();
            }
        }
    }

    fn brush_menu(&mut self, ui: &mut egui::Ui) {
        use crate::ui::menu;
        let uuid = self.kit.brush().uuid.clone();
        let mine = self.brushes.brushes_mine.list.iter().find(|(_, b)| b.uuid == uuid).cloned();
        let changed = mine.as_ref().is_some_and(|(_, stored)| stored != self.kit.brush());
        let tip = "In Mine, where the Brushes module sees them";
        if menu::item_if(ui, changed, "save", "Save changes to this brush").on_hover_text(tip).clicked() {
            let b = self.kit.brush().clone();
            self.keep_brush(b);
            ui.close();
        }
        let folder = library::dir();
        if menu::item_if(ui, folder.is_some(), "open", "Open the brush folder").clicked()
            && let Some(d) = folder
        {
            let shown = std::fs::create_dir_all(&d).and_then(|_| crate::platform::open_target::open_target(&d.to_string_lossy()));
            if let Err(e) = shown {
                notify(Level::Error, format!("Could not open {}: {e}", d.display()));
            }
            ui.close();
        }
        ui.separator();
        if let Some(row) = super::pinned::copy_rows(ui) {
            self.run_brush_row(uuid.clone(), row);
            ui.close();
        }
        ui.separator();
        let Some((path, brush)) = mine else {
            menu::item_if(ui, false, "delete", "Delete this brush").on_disabled_hover_text("Only your own brushes (Mine) can be deleted");
            return;
        };
        // It removes the file for the Brushes module too and cannot be undone, so it takes a second step.
        menu::sub(ui, "delete", &format!("Delete {}", brush.name), |ui| {
            if menu::item(ui, "delete", "Delete for good").clicked() {
                match library::remove(&path) {
                    Ok(_) => {
                        self.brushes.brushes_mine = load_mine();
                        self.reset_after_delete();
                    }
                    // The brush is still there: Paint keeps drawing with it.
                    Err(e) => notify(Level::Error, format!("Could not delete the brush: {e:#}")),
                }
                ui.close();
            }
        });
    }

    /// The current brush was just deleted from Mine: Paint keeps drawing with the default brush.
    fn reset_after_delete(&mut self) {
        let gone = self.kit.brush().uuid.clone();
        self.kit.deleted(&gone);
        self.change_shelf(|s| {
            s.favourites.retain(|u| *u != gone);
            s.unpin(&gone);
        });
    }

    /// The name field and Save button of the header's Save.
    fn save_brush_form(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut self.brushes.brush_name)
                    .id(egui::Id::unique("paint_brush_name"))
                    .hint_text("Name this brush, e.g. my_inker")
                    .desired_width(NAME_FIELD_W),
            );
            let can = !self.brushes.brush_name.trim().is_empty();
            // A name already in Mine turns the button into Replace, so replacing that brush is always a choice.
            let same =
                self.brushes.brushes_mine.list.iter().find(|(_, b)| b.name == self.brushes.brush_name.trim()).map(|(_, b)| b.uuid.clone());
            let (label, tip) = match same {
                Some(_) => ("Replace brush", "Mine has a brush with this name: replace it with the current brush (a new name keeps both)"),
                None => ("Save brush", "Keep the current brush in Mine: the brush library, which the Brushes module shares"),
            };
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            if crate::theme::enabled_group(ui, can, "Name the brush first", |ui| crate::theme::btn(ui, label))
                .inner
                .on_hover_text(tip)
                .clicked()
                || (enter && can)
            {
                self.save_brush(same);
                ui.close();
            }
        });
    }

    fn save_brush(&mut self, same: Option<String>) {
        let name = self.brushes.brush_name.trim().to_string();
        let uuid = same.unwrap_or_else(crate::gfx::brush::model::new_uuid);
        if self.keep_brush(own_brush(self.kit.brush().clone(), uuid, name)) {
            self.brushes.brush_name.clear();
        }
    }

    /// Saves a copy of the brush `uuid` to Mine, as it draws here, and picks the copy. None when it could not.
    pub(super) fn copy_brush(&mut self, uuid: &str) -> Option<Brush> {
        let b = self.kit.held(uuid).cloned().or_else(|| self.brush_original(uuid))?;
        let mine = &self.brushes.brushes_mine.list;
        let name = crate::util::text::numbered_name(&format!("{} copy", b.name), " ", |n| mine.iter().any(|(_, m)| m.name == n));
        let copy = own_brush(b, crate::gfx::brush::model::new_uuid(), name);
        if let Err(e) = library::save(&copy) {
            notify(Level::Error, format!("Could not copy the brush: {e:#}"));
            return None;
        }
        self.brushes.brushes_mine = load_mine();
        self.pick_brush(copy.clone());
        self.status = format!("Copied to Mine as {}", copy.name);
        Some(copy)
    }

    /// Writes `b` to Mine. False when that failed: the brush in use then still counts as changed, to save again.
    fn keep_brush(&mut self, b: Brush) -> bool {
        if let Err(e) = library::save(&b) {
            notify(Level::Error, format!("Could not save the brush: {e:#}"));
            return false;
        }
        self.kit.saved(b);
        self.brushes.brushes_mine = load_mine();
        true
    }

    /// The brush as it is stored (built in or in Mine), before any change made in Paint.
    pub(super) fn brush_original(&self, uuid: &str) -> Option<Brush> {
        stored(&self.brushes.brushes_mine, uuid)
    }

    /// Makes `b` the Brush tool's brush and the Brush tool the tool in use: every library brush draws with it, its
    /// brush saying how (paint, dither or copy, `live::Paints`). A tile in the Brushes dock picks this way.
    pub(super) fn pick_brush(&mut self, b: Brush) {
        let mine = &self.brushes.brushes_mine;
        self.kit.pick(b, &|id| stored(mine, id));
        self.tool = Tool::Brush;
    }

    /// Picks a tool. The Brush button, from a pinned brush, goes back to the brush in use before the pinned ones.
    pub(super) fn select_tool(&mut self, t: Tool) {
        if t == Tool::Brush && self.on_pinned_brush() {
            let mine = &self.brushes.brushes_mine;
            self.kit.back_from_pin(&|id| stored(mine, id));
        }
        self.tool = t;
    }

    /// Whether the Brush tool's brush is pinned to the column, so its own button is lit rather than the Brush button.
    pub(super) fn on_pinned_brush(&self) -> bool {
        self.brushes.brush_shelf.is_pinned(&self.kit.brush().uuid)
    }

    /// Whether the tool column lights the tool `t`: the Brush button while the brush is not a pinned one.
    pub(super) fn tool_lit(&self, t: Tool) -> bool {
        match t {
            Tool::Brush => self.tool == Tool::Brush && !self.on_pinned_brush(),
            _ => self.tool == t,
        }
    }

    /// Whether the brush `uuid` is the one drawing now, as its tile, pinned button or Quick access button shows.
    pub(super) fn brush_lit(&self, uuid: &str) -> bool {
        self.tool == Tool::Brush && self.kit.brush().uuid == uuid
    }

    /// What a stroke of the current tool lays down (`paints_of`).
    pub(super) fn paints(&self) -> soft::Paints {
        paints_of(self.tool, self.kit.brush_for(self.tool))
    }

    /// The current tool lays the brush colour: not the eraser or a copying brush.
    pub(super) fn lays_colour(&self) -> bool {
        self.tool.spec().lays_colour && !self.paints().copies()
    }

    /// The current tool's strokes repeat in the symmetry's copies: not a copying brush's, whose source would repeat.
    pub(super) fn takes_symmetry(&self) -> bool {
        self.tool.spec().symmetry && !self.paints().copies()
    }

    /// Puts the current brush back to how it is stored, forgetting its changes.
    pub(super) fn reset_brush(&mut self) {
        let mine = &self.brushes.brushes_mine;
        self.kit.reset(&|id| stored(mine, id));
    }

    /// The brush's sample stroke, made once per brush setting.
    pub(super) fn brush_preview(&mut self, ctx: &egui::Context, brush: &Brush) -> egui::TextureHandle {
        self.brushes.brush_previews.sized(ctx, brush, [PREVIEW_W, PREVIEW_H], PREVIEW_SIZE_MAX)
    }

    /// The drop-down's sample of `brush` when it was made already.
    pub(super) fn brush_preview_ready(&self, brush: &Brush) -> Option<egui::TextureHandle> {
        self.brushes.brush_previews.cached(brush, [PREVIEW_W, PREVIEW_H])
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/brush_panel/tests.rs"]
mod tests;
