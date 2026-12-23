//! What Paint's Brushes dock (`brush_library.rs`) stands on (QA-0008): the brushes in the shared brush library
//! ("Mine", `gfx::brush::library`, which the Brushes module edits too), sample strokes, the footer, picking a brush.

use super::Paint;
use super::buf::PixBuf;
use super::soft;
use super::tools::Tool;
use crate::gfx::brush::settings::key;
use crate::gfx::brush::{kiln, library, model::Brush};
use crate::modules::{Level, notify};
use eframe::egui;
use std::path::PathBuf;

const PREVIEW_W: usize = 96;
const PREVIEW_H: usize = 24;
/// The largest brush size a preview draws at; bigger brushes are drawn at this size so the stroke fits.
const PREVIEW_SIZE_MAX: f32 = 16.0;
/// Seconds before the armed Delete button acts, so the second click of a double click on the cross does not delete.
const CONFIRM_DELAY: f64 = 0.5;
/// The name field of the save form.
const NAME_FIELD_W: f32 = 200.0;
pub(super) const FAVOURITES: &str = "Favourites";
pub(super) const MINE: &str = "Mine";
pub(super) const LIBRARY_HINT: &str = "Drag tiles to reorder. The star keeps a brush in Favourites.";

/// The brushes in the shared library ("Mine"), listed again when the Brushes module saves or deletes one.
/// `armed` is the brush whose delete button was pressed once, and when: a second press, not part of a double
/// click, deletes its file; picking a brush or Escape disarms it.
pub struct Mine {
    pub list: Vec<(PathBuf, Brush)>,
    rev: u64,
    pub(super) armed: Option<(PathBuf, f64)>,
}

/// What a stroke of `tool` with `brush` lays down: what the brush paints for the Brush tool, colour for every other
/// tool (the eraser's brush only lifts paint, whatever its own "Paints with" says).
pub(super) fn paints_of(tool: Tool, brush: &Brush) -> soft::Paints {
    if tool == Tool::Brush { soft::Paints::of(brush) } else { soft::Paints::Colour }
}

/// The brush `uuid` as it is stored: in Mine, else built in.
pub(super) fn stored(mine: &Mine, uuid: &str) -> Option<Brush> {
    mine.list.iter().map(|(_, b)| b).chain(kiln::builtins()).find(|b| b.uuid == uuid).cloned()
}

pub fn load_mine() -> Mine {
    Mine { list: library::list(), rev: library::revision(), armed: None }
}

/// A sample S-shaped stroke with the brush, pressure rising then falling, in `colour` on a clear `w` x `h` picture,
/// the brush at its own size up to `size_max`. The pen leans over with the pressure, so a brush that follows tilt
/// (QA-0145) shows it too.
pub fn preview_pixels(brush: &Brush, colour: [u8; 3], [w, h]: [usize; 2], size_max: f32) -> PixBuf {
    let mut b = PixBuf::new(w as i32, h as i32, vec![0; w * h * 4]);
    let mut brush = brush.clone();
    brush.vals.set(key::SIZE, brush.vals.num(key::SIZE).min(size_max));
    brush.vals.set(key::STABILIZE, 0.0);
    let margin = size_max / 2.0;
    let point = |t: f32| {
        let x = margin + t * (w as f32 - 2.0 * margin);
        let y = h as f32 / 2.0 + (t * std::f32::consts::TAU).sin() * (h as f32 / 2.0 - margin / 2.0).max(1.0);
        (x, y)
    };
    let pressure = |t: f32| (t * std::f32::consts::PI).sin().max(0.2);
    // Smudge and Blur carry no paint, so their sample stroke drags across two stripes of colour.
    if crate::gfx::brush::engine::carries_no_paint(&brush) {
        for y in 0..h {
            for x in 0..w {
                let stripe = (y * 4 / h) % 2 == 0;
                b.put(x as i32, y as i32, if stripe { [236, 120, 70, 255] } else { [70, 130, 210, 255] });
            }
        }
    }
    b.begin();
    let mut s = soft::Stroke::new(&brush, point(0.0), colour, colour, false, false, &soft::Group::new());
    s.dab(&mut b, point(0.0), pressure(0.0), None);
    const STEPS: usize = 48;
    for k in 1..=STEPS {
        let t = k as f32 / STEPS as f32;
        s.lean(crate::platform::tablet::Lean { tilt: pressure(t), az: std::f32::consts::FRAC_PI_4 * 3.0 });
        // The sample speeds up to the middle and slows down again, so a brush that follows speed shows it.
        s.pace(crate::gfx::brush::live::FAST_HAND * pressure(t));
        s.move_to(&mut b, point(t), pressure(t), None, false);
    }
    s.finish(&mut b, None);
    b.end();
    b
}

/// What a preview depends on, short of the picture bytes.
fn preview_key(b: &Brush) -> String {
    format!("{}|{:?}|{:?}", b.uuid, b.vals, b.pics.iter().map(|p| (&p.builtin, p.png.len())).collect::<Vec<_>>())
}

impl Paint {
    pub(super) fn mine_ids(&self) -> std::collections::HashSet<String> {
        self.brushes.brushes_mine.list.iter().map(|(_, b)| b.uuid.clone()).collect()
    }

    /// Lists Mine again when the library changed, and follows the current brush: one saved in the Brushes module
    /// replaces Paint's copy, unless Paint holds changes to it, which stay with a "Changed in Brushes" offer (QA-0241).
    pub(super) fn refresh_mine(&mut self) {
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

    /// Every brush: the painter's own (Mine) then the built-in ones.
    pub(super) fn all_brushes(&self) -> Vec<Brush> {
        self.brushes.brushes_mine.list.iter().map(|(_, b)| b.clone()).chain(kiln::builtins().iter().cloned()).collect()
    }

    /// Save the current brush and show the library's folder on the left, Delete of the current brush, when it is
    /// one of Mine, in red at the right.
    pub(super) fn brush_footer(&mut self, ui: &mut egui::Ui) {
        use crate::theme::size;
        let now = ui.input(|i| i.time);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.brushes.brushes_mine.armed = None;
        }
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), size::FOOTER),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = size::GAP_S;
                let uuid = self.kit.brush().uuid.clone();
                let stored = self.brush_original(&uuid).filter(|_| self.brushes.brushes_mine.list.iter().any(|(_, b)| b.uuid == uuid));
                if let Some(stored) = &stored {
                    let tweaked = stored != self.kit.brush();
                    let tip = format!("Save the changes to {} in Mine, where the Brushes module sees them", stored.name);
                    if crate::theme::icon_btn_tinted(ui, tweaked, "check", crate::theme::SUCCESS, &tip).clicked() {
                        let b = self.kit.brush().clone();
                        if let Err(e) = library::save(&b) {
                            notify(Level::Error, format!("Could not save the brush: {e:#}"));
                        }
                        self.kit.saved(b);
                        self.brushes.brushes_mine = load_mine();
                    }
                }
                if self.kit.changed_outside().is_some() {
                    let tip = "Changed in Brushes: take the new version, dropping the changes made here";
                    if crate::theme::icon_btn_tinted(ui, true, "sync", crate::theme::WARNING, tip).clicked() {
                        self.kit.take_changed_outside();
                    }
                }
                let save_tip = if stored.is_some() {
                    "Save as a new brush in Mine"
                } else {
                    "Save brush: keep the current brush in Mine, the brush library the Brushes module shares"
                };
                let save = crate::theme::icon_btn_tinted(ui, true, "plus", crate::theme::SUCCESS, save_tip);
                egui::Popup::from_toggle_button_response(&save)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| self.save_brush_form(ui));
                let folder = library::dir();
                let tip = "Show the brush library's folder in the file manager";
                if crate::theme::icon_btn_tinted(ui, folder.is_some(), "folder", crate::theme::GROUP_2, tip).clicked()
                    && let Some(d) = folder
                {
                    let shown = std::fs::create_dir_all(&d).and_then(|_| crate::platform::open_target::open_target(&d.to_string_lossy()));
                    if let Err(e) = shown {
                        notify(Level::Error, format!("Could not open {}: {e}", d.display()));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let uuid = self.kit.brush().uuid.clone();
                    let mine =
                        self.brushes.brushes_mine.list.iter().find(|(_, b)| b.uuid == uuid).map(|(p, b)| (p.clone(), b.name.clone()));
                    // Deleting removes the file for the Brushes module too and cannot be undone: it takes two presses.
                    let armed = self.brushes.brushes_mine.armed.clone().filter(|(p, _)| mine.as_ref().is_some_and(|(m, _)| m == p));
                    match (&mine, armed) {
                        (Some((path, name)), Some((_, since))) => {
                            if crate::theme::btn_icon(ui, "delete", crate::theme::DANGER, "Delete for good")
                                .on_hover_text(format!("Delete {name} from the brush library for good"))
                                .clicked()
                                && now - since > CONFIRM_DELAY
                            {
                                match library::remove(path) {
                                    Ok(_) => {
                                        self.brushes.brushes_mine = load_mine();
                                        self.reset_after_delete();
                                    }
                                    // The brush is still there: Paint keeps drawing with it.
                                    Err(e) => {
                                        notify(Level::Error, format!("Could not delete the brush: {e:#}"));
                                        self.brushes.brushes_mine.armed = None;
                                    }
                                }
                            }
                        }
                        (Some((path, name)), None) => {
                            let tip = format!("Delete {name} from the brush library (asks again)");
                            if crate::theme::icon_btn_tinted(ui, true, "delete", crate::theme::DANGER, &tip).clicked() {
                                self.brushes.brushes_mine.armed = Some((path.clone(), now));
                            }
                        }
                        (None, _) => {
                            let tip = "Delete: only your own brushes (Mine) can be deleted";
                            crate::theme::icon_btn_tinted(ui, false, "delete", crate::theme::DANGER, tip);
                        }
                    }
                });
            },
        );
    }

    /// The current brush was just deleted from Mine: Paint keeps drawing with the default brush.
    fn reset_after_delete(&mut self) {
        let gone = self.kit.brush().uuid.clone();
        self.kit.deleted(&gone);
        self.brushes.brush_shelf.favourites.retain(|u| *u != gone);
    }

    /// The name field and Save button of the footer's plus.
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
        let mut b = self.kit.brush().clone();
        b.uuid = same.unwrap_or_else(crate::gfx::brush::model::new_uuid);
        b.name = name;
        b.group.clear();
        b.note.clear();
        if b.author == "Kiln" {
            b.author.clear();
        }
        self.brushes.brush_name.clear();
        if let Err(e) = library::save(&b) {
            notify(Level::Error, format!("Could not save the brush: {e:#}"));
        }
        self.kit.saved(b);
        self.brushes.brushes_mine = load_mine();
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
        self.brushes.brushes_mine.armed = None;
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
        self.brush_preview_sized(ctx, brush, [PREVIEW_W, PREVIEW_H], PREVIEW_SIZE_MAX)
    }

    pub(super) fn brush_preview_cached(&self, brush: &Brush, size: [usize; 2]) -> Option<egui::TextureHandle> {
        self.brushes.brush_previews.get(&format!("{size:?}|{}", preview_key(brush)))
    }
    /// The drop-down's sample of `brush` when it was made already.
    pub(super) fn brush_preview_ready(&self, brush: &Brush) -> Option<egui::TextureHandle> {
        self.brush_preview_cached(brush, [PREVIEW_W, PREVIEW_H])
    }

    pub(super) fn brush_preview_sized(
        &mut self,
        ctx: &egui::Context,
        brush: &Brush,
        size: [usize; 2],
        size_max: f32,
    ) -> egui::TextureHandle {
        let key = format!("{size:?}|{}", preview_key(brush));
        if let Some(t) = self.brushes.brush_previews.get(&key) {
            return t;
        }
        let ink = crate::theme::TEXT;
        let b = preview_pixels(brush, [ink.r(), ink.g(), ink.b()], size, size_max);
        let img = egui::ColorImage::from_rgba_unmultiplied(size, &b.px);
        let t = ctx.load_texture(format!("paint_brush_{}", self.brushes.brush_previews.made), img, egui::TextureOptions::LINEAR);
        self.brushes.brush_previews.put(key, t.clone());
        t
    }
}

/// The most brush samples kept: every setting a slider passes through made one, and none was let go (B17).
pub(super) const PREVIEWS_KEPT: usize = 400;

/// Brush samples by brush setting and size, the least recently shown let go past `PREVIEWS_KEPT`.
#[derive(Default)]
pub(super) struct Previews {
    map: std::collections::HashMap<String, (egui::TextureHandle, std::cell::Cell<u64>)>,
    /// Counts lookups: each entry keeps the count of its last one.
    clock: std::cell::Cell<u64>,
    /// Samples made so far (names their textures).
    pub made: u64,
}

impl Previews {
    pub fn get(&self, key: &str) -> Option<egui::TextureHandle> {
        let (t, used) = self.map.get(key)?;
        self.clock.set(self.clock.get() + 1);
        used.set(self.clock.get());
        Some(t.clone())
    }
    pub fn put(&mut self, key: String, t: egui::TextureHandle) {
        if self.map.len() >= PREVIEWS_KEPT {
            // A quarter at once, so a full cache is not sorted on every new sample.
            let mut ages: Vec<u64> = self.map.values().map(|(_, u)| u.get()).collect();
            ages.sort_unstable();
            let cut = ages[PREVIEWS_KEPT / 4];
            self.map.retain(|_, (_, u)| u.get() > cut);
        }
        self.clock.set(self.clock.get() + 1);
        self.map.insert(key, (t, std::cell::Cell::new(self.clock.get())));
        self.made += 1;
    }
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.map.len()
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/brush_panel/tests.rs"]
mod tests;
