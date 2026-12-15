//! Paint's Brushes panel (QA-0008): the built-in brushes by group, each with a sample stroke, and the brushes in
//! the brush library ("Mine", `gfx::brush::library`), which the Brushes module edits too. Docked above the layers, like the sub tool panel of the usual paint programs.

use super::Paint;
use super::buf::PixBuf;
use super::soft;
use super::tools::Tool;
use crate::gfx::brush::{kiln, library, model::Brush};
use eframe::egui;
use std::path::PathBuf;

const PREVIEW_W: usize = 96;
const PREVIEW_H: usize = 24;
/// The brush list never gets shorter than this, however small the dock.
const LIST_MIN_H: f32 = 120.0;
/// Room under the list for the footer; an error line, while there is one, takes `size::ROW` more.
const FOOTER_ROOM: f32 = crate::theme::size::FOOTER;
/// The largest brush size a preview draws at; bigger brushes are drawn at this size so the stroke fits.
const PREVIEW_SIZE_MAX: f32 = 16.0;
/// Seconds before the armed Delete button acts, so the second click of a double click on the cross does not delete.
const CONFIRM_DELAY: f64 = 0.5;
/// The name field of the save form.
const NAME_FIELD_W: f32 = 200.0;
pub(super) const FAVOURITES: &str = "Favourites";
pub(super) const MINE: &str = "Mine";
const LIBRARY_HINT: &str = "Drag tiles to reorder. The star keeps a brush in Favourites.";

/// The brushes in the shared library ("Mine"), listed again when the Brushes module saves or deletes one.
/// `armed` is the brush whose delete button was pressed once, and when: a second press, not part of a double
/// click, deletes its file; picking a brush or Escape disarms it.
pub struct Mine {
    pub list: Vec<(PathBuf, Brush)>,
    rev: u64,
    pub(super) armed: Option<(PathBuf, f64)>,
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
    brush.vals.set("size", brush.vals.num("size").min(size_max));
    brush.vals.set("stabilize", 0.0);
    let margin = size_max / 2.0;
    let point = |t: f32| {
        let x = margin + t * (w as f32 - 2.0 * margin);
        let y = h as f32 / 2.0 + (t * std::f32::consts::TAU).sin() * (h as f32 / 2.0 - margin / 2.0).max(1.0);
        (x, y)
    };
    let pressure = |t: f32| (t * std::f32::consts::PI).sin().max(0.2);
    // Smudge and Blur carry no paint, so their sample stroke drags across two stripes of colour.
    if brush.on(crate::gfx::brush::settings::KILN, "wet_on") && brush.num(crate::gfx::brush::settings::KILN, "wet_load") == 0.0 {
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
    pub(super) fn brush_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut pick = None;
        self.refresh_mine();
        let groups = self.brush_groups();
        // The mockup's category chips over the list: one picks a group, a second click on it shows them all again.
        // Wrapped rather than scrolled sideways: a scrolled row cuts a chip's name at the dock's edge.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(crate::theme::size::GAP_S, crate::theme::size::GAP_S);
            // "All" leads the row, filled while no group is picked, so one chip always shows what the list holds and
            // the row's first filled edge sits on the panel inset like the labels below.
            if category_chip(ui, "All", self.brush_chip.is_none()).clicked() {
                self.brush_chip = None;
            }
            for (name, _) in &groups {
                let on = self.brush_chip.as_deref() == Some(name.as_str());
                if category_chip(ui, name, on).clicked() {
                    self.brush_chip = (!on).then(|| name.clone());
                }
            }
        });
        if self.brush_chip.as_ref().is_some_and(|c| !groups.iter().any(|(n, _)| n == c)) {
            self.brush_chip = None;
        }
        // The list takes what the dock leaves above the footer, so it grows with the dock (QA-0214).
        let error_room = if self.brush_error.is_some() { crate::theme::size::ROW } else { 0.0 };
        let list_h = (ui.available_height() - FOOTER_ROOM - error_room - ui.spacing().item_spacing.y).max(LIST_MIN_H);
        let chip = self.brush_chip.clone();
        egui::ScrollArea::vertical().id_salt("paint_brushes").max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
            for (name, list) in groups.into_iter().filter(|(n, _)| chip.as_ref().is_none_or(|c| c == n)) {
                if chip.is_none() {
                    group_label(ui, &name);
                }
                for b in list {
                    let tip = if name == MINE || b.note.is_empty() {
                        "One of your brushes in the brush library".to_string()
                    } else {
                        b.note.clone()
                    };
                    if self.brush_row(ui, &ctx, &b, &tip) {
                        pick = Some(b);
                    }
                }
            }
        });
        if let Some(b) = pick {
            self.brushes_mine.armed = None;
            self.pick_brush(b);
            self.tool = Tool::Brush;
        }
        self.brush_footer(ui, true);
        if let Some(e) = &self.brush_error {
            ui.label(egui::RichText::new(e).color(crate::theme::DANGER));
        }
    }

    pub(super) fn mine_ids(&self) -> std::collections::HashSet<String> {
        self.brushes_mine.list.iter().map(|(_, b)| b.uuid.clone()).collect()
    }

    pub(super) fn refresh_mine(&mut self) {
        if self.brushes_mine.rev != library::revision() {
            self.brushes_mine = load_mine();
        }
    }

    /// The dock's list: Favourites first, then Mine and the built-in groups, each in the dragged order.
    fn brush_groups(&self) -> Vec<(String, Vec<Brush>)> {
        let all = self.all_brushes();
        let shelf = &self.brush_shelf;
        let mine = self.mine_ids();
        let mut out = vec![];
        let mut add = |name: &str, keep: &dyn Fn(&Brush) -> bool| {
            let list: Vec<Brush> = shelf.arrange(all.iter().filter(|b| keep(b)).collect()).into_iter().cloned().collect();
            if !list.is_empty() {
                out.push((name.to_string(), list));
            }
        };
        add(FAVOURITES, &|b| shelf.is_favourite(&b.uuid));
        add(MINE, &|b| mine.contains(&b.uuid));
        for group in kiln::GROUPS {
            add(group, &|b| !mine.contains(&b.uuid) && b.group == group);
        }
        out
    }

    /// Every brush: the painter's own (Mine) then the built-in ones.
    pub(super) fn all_brushes(&self) -> Vec<Brush> {
        self.brushes_mine.list.iter().map(|(_, b)| b.clone()).chain(kiln::builtins().iter().cloned()).collect()
    }

    /// Create actions on the left (save the current brush; in the dock also open the library), Delete of the
    /// current brush, when it is one of Mine, in red at the right.
    pub(super) fn brush_footer(&mut self, ui: &mut egui::Ui, dock: bool) {
        use crate::theme::size;
        let now = ui.input(|i| i.time);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.brushes_mine.armed = None;
        }
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), size::FOOTER),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = size::GAP_S;
                let save = crate::theme::icon_btn_tinted(
                    ui,
                    true,
                    "plus",
                    crate::theme::SUCCESS,
                    "Save the current brush in Mine: the brush library, which the Brushes module shares",
                );
                egui::Popup::from_toggle_button_response(&save)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| self.save_brush_form(ui));
                if dock {
                    if crate::theme::icon_btn_tinted(ui, true, "library", crate::theme::GROUP_1, "Brush library: every brush in big tiles")
                        .clicked()
                    {
                        // The library is the Brushes dock's Library tab (mockup Main), not a window.
                        self.show_panel("library");
                    }
                } else {
                    let folder = library::dir();
                    let tip = "Show the brush library's folder in the file manager";
                    if crate::theme::icon_btn_tinted(ui, folder.is_some(), "folder", crate::theme::GROUP_2, tip).clicked()
                        && let Some(d) = folder
                    {
                        let shown =
                            std::fs::create_dir_all(&d).and_then(|_| crate::platform::open_target::open_target(&d.to_string_lossy()));
                        self.brush_error = shown.err().map(|e| format!("Could not open {}: {e}", d.display()));
                    }
                    ui.label(egui::RichText::new(LIBRARY_HINT).size(crate::theme::text::SMALL).color(crate::theme::TEXT_MUTED));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let uuid = self.opts.brush.uuid.clone();
                    let mine = self.brushes_mine.list.iter().find(|(_, b)| b.uuid == uuid).map(|(p, b)| (p.clone(), b.name.clone()));
                    // Deleting removes the file for the Brushes module too and cannot be undone: it takes two presses.
                    let armed = self.brushes_mine.armed.clone().filter(|(p, _)| mine.as_ref().is_some_and(|(m, _)| m == p));
                    match (&mine, armed) {
                        (Some((path, name)), Some((_, since))) => {
                            if crate::theme::btn(ui, &format!("Delete {name}"))
                                .on_hover_text(format!("Delete {name} from the brush library for good"))
                                .clicked()
                                && now - since > CONFIRM_DELAY
                            {
                                self.brush_error = library::remove(path).err().map(|e| format!("Could not delete the brush: {e:#}"));
                                self.brushes_mine = load_mine();
                                self.reset_after_delete();
                            }
                        }
                        (Some((path, name)), None) => {
                            let tip = format!("Delete {name} from the brush library (asks again)");
                            if crate::theme::icon_btn_tinted(ui, true, "delete", crate::theme::DANGER, &tip).clicked() {
                                self.brushes_mine.armed = Some((path.clone(), now));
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
        let gone = self.opts.brush.uuid.clone();
        self.brush_tweaks.remove(&gone);
        self.brush_shelf.favourites.retain(|u| *u != gone);
        self.opts.brush = kiln::default_brush();
    }

    /// The name field and Save button of the footer's plus.
    fn save_brush_form(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.brush_name)
                    .id(egui::Id::unique("paint_brush_name"))
                    .hint_text("Name this brush, e.g. my_inker")
                    .desired_width(NAME_FIELD_W),
            );
            let can = !self.brush_name.trim().is_empty();
            // A name already in Mine turns the button into Replace, so replacing that brush is always a choice.
            let same = self.brushes_mine.list.iter().find(|(_, b)| b.name == self.brush_name.trim()).map(|(_, b)| b.uuid.clone());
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
        let name = self.brush_name.trim().to_string();
        let mut b = self.opts.brush.clone();
        b.uuid = same.unwrap_or_else(crate::gfx::brush::model::new_uuid);
        b.name = name;
        b.group.clear();
        b.note.clear();
        if b.author == "Kiln" {
            b.author.clear();
        }
        self.brush_name.clear();
        self.brush_error = library::save(&b).err().map(|e| format!("Could not save the brush: {e:#}"));
        self.brush_tweaks.remove(&b.uuid);
        self.opts.brush = b;
        self.brushes_mine = load_mine();
    }

    /// One brush: its sample stroke and name; lit when it is the current brush. True when clicked.
    fn brush_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, brush: &Brush, tip: &str) -> bool {
        let texture = self.brush_preview(ctx, brush);
        // By uuid: a brush with changed settings (QA-0088) is still that brush.
        let on = self.tool == Tool::Brush && self.opts.brush.uuid == brush.uuid;
        let width = (ui.available_width() - 30.0).max(PREVIEW_W as f32 + 40.0);
        let (rect, r) = ui.allocate_exact_size(egui::vec2(width, PREVIEW_H as f32 + 4.0), egui::Sense::click_and_drag());
        if r.dragged() {
            ui.scroll_with_delta(egui::vec2(0.0, r.drag_delta().y));
        }
        let p = ui.painter();
        // The active brush gets a fill and an accent bar, so a hovered row (grey only) is never mistaken for it (QA gap 10).
        if on {
            const ACTIVE_FILL_ALPHA: u8 = 45;
            const ACCENT_BAR_W: f32 = 3.0;
            p.rect_filled(rect, 4.0, crate::theme::a(crate::theme::ACCENT, ACTIVE_FILL_ALPHA));
            p.rect_filled(egui::Rect::from_min_size(rect.min, egui::vec2(ACCENT_BAR_W, rect.height())), 2.0, crate::theme::ACCENT);
        } else if r.hovered() {
            p.rect_filled(rect, 4.0, crate::theme::CONTROL);
        }
        let img = egui::Rect::from_min_size(rect.min + egui::vec2(2.0, 2.0), egui::vec2(PREVIEW_W as f32, PREVIEW_H as f32));
        p.image(texture.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), crate::theme::NO_TINT);
        p.text(
            egui::pos2(img.right() + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &brush.name,
            egui::FontId::proportional(crate::theme::text::BODY),
            if on { crate::theme::ACCENT } else { crate::theme::TEXT },
        );
        r.on_hover_text(format!("{}: {tip}. {} px", brush.name, brush.vals.num("size"))).clicked()
    }

    /// The brush as it is stored (built in or in Mine), before any change made in Paint.
    pub(super) fn brush_original(&self, uuid: &str) -> Option<Brush> {
        let mine = self.brushes_mine.list.iter().map(|(_, b)| b);
        mine.chain(kiln::builtins()).find(|b| b.uuid == uuid).cloned()
    }

    /// Makes `b` the current brush. The brush being left keeps its changed settings, so coming back to it finds
    /// them again; a brush that is back to how it is stored keeps nothing (QA-0088).
    pub(super) fn pick_brush(&mut self, b: Brush) {
        let left = self.opts.brush.clone();
        match self.brush_original(&left.uuid) {
            Some(original) if original == left => drop(self.brush_tweaks.remove(&left.uuid)),
            Some(_) => drop(self.brush_tweaks.insert(left.uuid.clone(), left)),
            None => {}
        }
        self.opts.brush = self.brush_tweaks.get(&b.uuid).cloned().unwrap_or(b);
    }

    /// Picks a tool. Smudge and Blur are brushes of the shared engine (QA-0165): their buttons and keys pick that brush.
    pub(super) fn select_tool(&mut self, t: Tool) {
        let wet = [kiln::SMUDGE, kiln::BLUR];
        let id = match t {
            Tool::Smudge => kiln::SMUDGE,
            Tool::Blur => kiln::BLUR,
            _ => {
                // The Brush button from Smudge or Blur goes back to the brush that was in use before.
                if t == Tool::Brush && wet.contains(&self.opts.brush.uuid.as_str()) {
                    let back = self.before_wet.take().and_then(|id| self.brush_original(&id)).unwrap_or_else(kiln::default_brush);
                    self.pick_brush(back);
                }
                return self.tool = t;
            }
        };
        if !wet.contains(&self.opts.brush.uuid.as_str()) {
            self.before_wet = Some(self.opts.brush.uuid.clone());
        }
        if let Some(b) = self.brush_original(id) {
            self.pick_brush(b);
        }
        self.tool = Tool::Brush;
    }

    /// Whether the tool column lights the tool `t`: Smudge and Blur are lit while their brush is the current one.
    pub(super) fn tool_lit(&self, t: Tool) -> bool {
        match t {
            Tool::Smudge => self.tool == Tool::Brush && self.opts.brush.uuid == kiln::SMUDGE,
            Tool::Blur => self.tool == Tool::Brush && self.opts.brush.uuid == kiln::BLUR,
            Tool::Brush => self.tool == Tool::Brush && ![kiln::SMUDGE, kiln::BLUR].contains(&self.opts.brush.uuid.as_str()),
            _ => self.tool == t,
        }
    }

    /// Puts the current brush back to how it is stored, forgetting its changes.
    pub(super) fn reset_brush(&mut self) {
        let uuid = self.opts.brush.uuid.clone();
        if let Some(original) = self.brush_original(&uuid) {
            self.brush_tweaks.remove(&uuid);
            self.opts.brush = original;
        }
    }

    /// The brush's sample stroke, made once per brush setting.
    pub(super) fn brush_preview(&mut self, ctx: &egui::Context, brush: &Brush) -> egui::TextureHandle {
        self.brush_preview_sized(ctx, brush, [PREVIEW_W, PREVIEW_H], PREVIEW_SIZE_MAX)
    }

    pub(super) fn brush_preview_cached(&self, brush: &Brush, size: [usize; 2]) -> Option<egui::TextureHandle> {
        self.brush_previews.get(&format!("{size:?}|{}", preview_key(brush))).cloned()
    }

    pub(super) fn brush_preview_sized(
        &mut self,
        ctx: &egui::Context,
        brush: &Brush,
        size: [usize; 2],
        size_max: f32,
    ) -> egui::TextureHandle {
        let key = format!("{size:?}|{}", preview_key(brush));
        if let Some(t) = self.brush_previews.get(&key) {
            return t.clone();
        }
        let ink = crate::theme::TEXT;
        let b = preview_pixels(brush, [ink.r(), ink.g(), ink.b()], size, size_max);
        let img = egui::ColorImage::from_rgba_unmultiplied(size, &b.px);
        let t = ctx.load_texture(format!("paint_brush_{}", self.brush_previews.len()), img, egui::TextureOptions::LINEAR);
        self.brush_previews.insert(key, t.clone());
        t
    }
}

/// A small flat chip with the category's name (mockup Main): filled while it is the one shown.
fn category_chip(ui: &mut egui::Ui, text: &str, on: bool) -> egui::Response {
    use crate::theme::size;
    // The body size of the screen it is on (text::PANEL in docked chrome).
    let font = egui::TextStyle::Body.resolve(ui.style());
    let col = if on { crate::theme::TEXT } else { crate::theme::TEXT_SECONDARY };
    let gal = ui.painter().layout_no_wrap(text.to_string(), font, col);
    let (r, resp) = ui.allocate_exact_size(egui::vec2(gal.size().x + 2.0 * size::GAP_M, size::CONTROL), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text));
    let fill = if on {
        crate::theme::SELECTED
    } else if resp.hovered() {
        crate::theme::HOVER
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().rect_filled(r, size::GAP_S, fill);
    ui.painter().galley(r.center() - gal.size() / 2.0, gal, col);
    let tip = match (text, on) {
        ("All", _) => "Show every brush".to_string(),
        (_, true) => format!("{text}: click again to show every brush"),
        (_, false) => format!("Show only {text}"),
    };
    resp.on_hover_text(tip)
}

fn group_label(ui: &mut egui::Ui, text: &str) {
    ui.add_space(crate::theme::SPACE_S);
    ui.label(egui::RichText::new(text).size(crate::theme::text::SMALL).color(crate::theme::TEXT_MUTED));
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/brush_panel/tests.rs"]
mod tests;
