//! Paint's drop-down panels under the tool bar (owner 2026-12-16, mockup paint-redesign/docks/brush_dropdown.png):
//! the brush settings under the brush button, and the gradient's stops and the symmetry's settings under their buttons.
//! Each is a pop-out: pinned, it is a panel that floats beside the canvas or docks. The brush settings are the one
//! brush editor (`gfx::brush::editor::panel`), which the Brushes module shows too; here stand only its header and what
//! is Paint's own: the smooth eraser, the locks and the canvas paper.

use super::letters::{PANELS, TEXT};
use super::tool_kit::ToolKit;
use super::tools::Opts;
use super::{Paint, Tool, actions, docks};
use crate::gfx::brush::editor::{self, panel};
use crate::gfx::brush::settings::{Key, key};
use crate::theme::{self, size};
use crate::ui::dock::host::Host;
use crate::ui::dock::popout::Popout;
use crate::ui::gradient;
use eframe::egui::{self, Rect, Sense, vec2};

/// The drop-downs by their names in the dock tree (`docks::PANELS`), where they are once pinned.
pub(super) const BRUSH: &str = "brush";
pub(super) const GRADIENT: &str = "gradient";
pub(super) const SYMMETRY: &str = "symmetry";

fn popout<'a>(host: &'a Host<'a>, panel: &'a str) -> Popout<'a> {
    Popout { host, panel, width: if panel == BRUSH { size::DROP_WIDE } else { size::DROP_NARROW } }
}

/// `add` in a list that scrolls, as tall as a drop-down gets in this window.
fn in_room(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let room = ui.ctx().content_rect().bottom() - ui.cursor().top() - size::GAP_L;
    egui::ScrollArea::vertical().max_height(DROP_H.min(room.max(least_brush_body()))).show(ui, add);
}

/// The header's stroke sample, drawn this tall.
const SAMPLE_H: f32 = 44.0;
/// How many rows of settings stay in view in the lowest window.
const LEAST_ROWS: f32 = 4.0;
/// The brush settings' height as a drop-down: the everyday settings and the pen's curve whole. The rest scrolls.
const DROP_H: f32 = 620.0;
/// The gradient's two-colour strip.
const STRIP_H: f32 = 18.0;

/// What the smooth eraser takes from its brush: it has no picture, colour or paint of its own.
const ERASER: [Key; 12] = [
    key::SIZE,
    key::OPACITY,
    key::FLOW,
    key::HARDNESS,
    key::STABILIZE,
    key::STAB_MODE,
    key::STAB_RADIUS,
    key::STAB_MASS,
    key::STAB_DRAG,
    key::SIZE_DYN,
    key::OPACITY_DYN,
    // How long the Fade input of the two takes.
    key::FADE_STEPS,
];

/// What is Paint's own in the shared brush editor.
struct BrushHost<'a> {
    kit: &'a mut ToolKit,
    opts: &'a mut Opts,
    eraser: bool,
}

impl panel::Host for BrushHost<'_> {
    fn owner(&self) -> &'static str {
        "paint"
    }
    fn shows(&self, id: Key) -> bool {
        !self.eraser || ERASER.contains(&id)
    }
    fn hint(&self, id: Key) -> Option<String> {
        match id {
            key::SIZE => Some(format!(
                "{} and {} change it{}",
                actions::keys(&actions::SMALLER),
                actions::keys(&actions::BIGGER),
                actions::hold_hint()
            )),
            key::OPACITY => {
                let [first, .., last] = &actions::OPACITY;
                Some(format!("{} to {} set it", actions::keys(first), actions::keys(last)))
            }
            _ => None,
        }
    }
    fn locked(&self, secs: &[&str]) -> Option<bool> {
        (!self.eraser).then(|| secs.iter().all(|s| self.kit.is_locked(s)))
    }
    fn lock(&mut self, secs: &[&str], on: bool) {
        for s in secs {
            self.kit.lock(s, on);
        }
    }
    fn after(&mut self, ui: &mut egui::Ui, group: &str) {
        if group == panel::GRAIN {
            paper_rows(ui, self.opts);
        }
    }
}

impl Paint {
    /// Wires a tool bar button to the drop-down `panel`: a click opens it under the button, a second click closes it.
    pub(super) fn drop_button(&mut self, r: &egui::Response, panel: &str) {
        let host = docks::host(&r.ctx);
        // Gradients has a tab beside Colour: its button brings that to the front and never shuts it.
        if panel == GRADIENT {
            popout(&host, panel).home_button(r, docks::default_tree);
        } else {
            popout(&host, panel).button(r, docks::default_tree);
        }
    }

    pub(super) fn drop_open(&self, ctx: &egui::Context, panel: &str) -> bool {
        let host = docks::host(ctx);
        if panel == GRADIENT { popout(&host, panel).in_view_now(ctx) } else { popout(&host, panel).is_open(ctx, docks::default_tree) }
    }

    /// The open drop-down, drawn after the tool bar.
    pub(super) fn drops_ui(&mut self, ctx: &egui::Context) {
        let host = docks::host(ctx);
        popout(&host, BRUSH).show(ctx, docks::default_tree, |ui| {
            let room = ui.ctx().content_rect().bottom() - ui.cursor().top() - size::GAP_L;
            let tall = DROP_H.min(room.max(least_brush_body()));
            ui.allocate_ui(vec2(ui.available_width(), tall), |ui| self.brush_drop(ui));
        });
        popout(&host, GRADIENT).show(ctx, docks::default_tree, |ui| self.gradient_drop(ui));
        popout(&host, SYMMETRY).show(ctx, docks::default_tree, |ui| self.symmetry_rows(ui));
        popout(&host, TEXT).show(ctx, docks::default_tree, |ui| in_room(ui, |ui| self.text_drop(ui)));
        popout(&host, PANELS).show(ctx, docks::default_tree, |ui| in_room(ui, |ui| self.panel_drop(ui)));
    }

    /// The settings of the brush the current tool draws with (the smooth eraser has its own, `ToolKit`), filling `ui`:
    /// a header, then the shared brush editor.
    pub(super) fn brush_drop(&mut self, ui: &mut egui::Ui) {
        let eraser = self.tool == Tool::Eraser;
        let reset = self.brush_drop_header(ui, eraser);
        // A copy: the editor also changes the kit's locks while it draws the brush.
        let mut brush = self.tool_brush().clone();
        let mut host = BrushHost { kit: &mut self.kit, opts: &mut self.opts, eraser };
        panel::panel(ui, &mut brush, &mut self.brushes.brush_editor, &mut host);
        *self.kit.brush_for_mut(self.tool) = brush;
        if reset {
            self.reset_brush();
        }
    }

    /// The stroke sample, the brush's name (and "edited" once changed), Reset and Open in Brushes.
    /// True when Reset was pressed.
    fn brush_drop_header(&mut self, ui: &mut egui::Ui, eraser: bool) -> bool {
        let ctx = ui.ctx().clone();
        let brush = self.tool_brush().clone();
        // While a slider is held the last sample stays: one is made on release, not one per value passed (B17).
        let texture = match (self.brush_preview_ready(&brush), &self.brushes.brush_sample) {
            (Some(t), _) => t,
            (None, Some(last)) if ctx.input(|i| i.pointer.any_down()) => last.clone(),
            _ => self.brush_preview(&ctx, &brush),
        };
        self.brushes.brush_sample = Some(texture.clone());
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), SAMPLE_H), Sense::hover());
        // The sample is an exact picture of the brush: drawn on the field colour, never over the wallpaper.
        ui.painter().rect_filled(rect, size::GAP_S, theme::BAR);
        let t = texture.size_vec2();
        let scale = ((SAMPLE_H - 2.0 * size::GAP_S) / t.y).min((rect.width() - 2.0 * size::GAP_M) / t.x);
        let img = Rect::from_center_size(rect.center(), t * scale);
        ui.painter().image(texture.id(), img, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), theme::NO_TINT);
        resp.on_hover_text(format!("{}: the current brush", brush.name));
        let mine = &self.brushes.brushes_mine;
        let changed = !eraser && self.kit.edited(&|id| super::brush_panel::stored(mine, id));
        let mut reset = false;
        ui.horizontal(|ui| {
            let name = if eraser { "Eraser" } else { brush.name.as_str() };
            ui.add(egui::Label::new(egui::RichText::new(name).size(theme::text::BODY).strong().color(theme::TEXT)).truncate());
            if changed {
                ui.label(egui::RichText::new("edited").color(theme::TEXT_MUTED));
            }
            if eraser {
                return;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::icon_btn(ui, "open", "Open in Brushes: the same settings, with a big preview and a pad to try it on").clicked() {
                    crate::gfx::brush::library::send_to_editor(self.kit.brush());
                    crate::modules::request_tab("brushes");
                }
                reset = theme::icon_btn_if(ui, changed, "reset", "Reset the brush to how it is saved").clicked();
            });
        });
        reset
    }

    /// The gradient's stops: the two colours' strip with Add stops, or the multi-stop editor with Two colours, then
    /// the preset gradients.
    pub(super) fn gradient_drop(&mut self, ui: &mut egui::Ui) {
        let ends = (self.paint_colour(1), self.paint_colour(2));
        let o = &mut self.opts;
        theme::section(ui, "Gradient");
        if o.gstops.len() >= 2 {
            let view = gradient::Editor { stops: &o.gstops, preview: None, min: 2, ordered: false };
            if let Some(edit) = gradient::editor(ui, egui::Id::unique("paint_gradient_stops"), &view) {
                gradient::apply(&mut o.gstops, edit);
            }
            if theme::icon_text_button(ui, "swap", "Two colours", false, "Back to the brush and second colour").clicked() {
                o.gstops.clear();
            }
        } else {
            let (s, e) = super::gradient::ends(o.gmode, ends.0, ends.1);
            let two = [gradient::Stop { at: 0.0, col: s }, gradient::Stop { at: 1.0, col: e }];
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), STRIP_H), Sense::hover());
            gradient::strip(&ui.painter_at(rect), rect, &two);
            if theme::icon_text_button(ui, "plus", "Add stops", false, "Edit the gradient with several colours").clicked() {
                o.gstops = two.to_vec();
            }
        }
        theme::section(ui, "Presets");
        gradient::preset_row(ui, &mut o.gstops, false);
    }
}

/// The canvas's paper texture (QA-0206): on or off, which grain, its size and depth. Shared by every brush, so it
/// sits under the brush's own grain.
fn paper_rows(ui: &mut egui::Ui, o: &mut Opts) {
    theme::section(ui, "Paper (every brush)");
    ui.horizontal(|ui| {
        theme::kit::switch(ui, &mut o.paper, "Paper", "Paper texture: every brush stroke catches on it");
    });
    if !o.paper {
        return;
    }
    editor::pictures::grain_picker(ui, &mut o.paper_kind);
    let (lo, hi) = super::tools::PAPER_SCALE;
    theme::slider_row(ui, "Paper size", "How big the paper's grain is", false, theme::slider(&mut o.paper_scale, lo..=hi).suffix(" %"));
    theme::slider_row(
        ui,
        "Paper depth",
        "How deep the paper's valleys are",
        false,
        theme::slider(&mut o.paper_depth, 0.0..=100.0).suffix(" %"),
    );
}

/// The least height of the brush settings docked: the header and a few rows.
pub(super) fn least_brush_body() -> f32 {
    SAMPLE_H + size::HEADER + LEAST_ROWS * size::ROW
}
