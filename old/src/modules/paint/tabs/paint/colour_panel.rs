//! Paint's Colour dock (QA-0006): a big colour wheel with the two colours small in its corner, the values and the hex
//! under it, then the palette and the folded sliders, as in the usual paint programs. Swatches and Sliders were tabs of their own; they are sections here.
//! The corner pair is Paint's only one (owner 2026-12-16: no second picker in a popover).

use super::{Doc, Paint, actions};
use crate::theme::{BORDER_WIDTH, GROUP_2, GROUP_4, SPACE_XS, size};
use crate::ui::colour::wheel::{self, Shape};
use crate::ui::colour::{self, Press, SWATCH_ROUND, Swatches, swatch};
use eframe::egui::{self, Rect, UiBuilder, Vec2, vec2};

/// The swatches and buttons in the corners the round wheel leaves free.
const CORNER: f32 = size::ICON_BUTTON;
/// The second colour looks out from under the brush colour: this much down and to the right, a little smaller.
const SECOND_OFFSET: f32 = 14.0;
const SECOND_SIDE: f32 = 20.0;
/// The wheel keeps this size while the column has room for every dock; the dock is then never shorter than what shows it
/// whole (`least_body`).
const WHEEL_MIN: f32 = 128.0;
/// In a column too short for its docks the wheel gives way down to this, so the brush list beside it stays open
/// (`tight_body`). The buttons in its corners still fit beside it.
const WHEEL_TIGHT: f32 = 88.0;
/// The palette's swatches are about this size; their size is worked out so a row fills the dock width.
const PALETTE_SWATCH: f32 = 24.0;
pub(super) const PALETTE_GAP: f32 = SPACE_XS;
/// A row of palette swatches; a swatch grows a little to fill its row.
const PALETTE_ROW: f32 = PALETTE_SWATCH + PALETTE_GAP * 2.0;
/// The least the dock shows under the wheel: the row of values, the colour history and one row of the palette.
const UNDER_WHEEL_LEAST: f32 = size::GAP_M + size::CONTROL + RECENT_BLOCK + PALETTE_ROW;
/// The colour history's one row, with the gap over it.
const RECENT_BLOCK: f32 = PALETTE_GAP + PALETTE_ROW;
/// The history icon at the start of that row.
const RECENT_MARK: f32 = size::ICON + size::GAP_S;
/// What it can show under the wheel, the most first: the second palette row and the folded Sliders section, the second
/// row alone, the least. The wheel gives way to the most that leaves it WHEEL_MIN, so nothing is cut in half.
const UNDER_WHEEL: [f32; 3] =
    [UNDER_WHEEL_LEAST + PALETTE_ROW + crate::theme::SECTION_ROW, UNDER_WHEEL_LEAST + PALETTE_ROW, UNDER_WHEEL_LEAST];
/// The corner swatches sit inside their ring: the selected edge and a border of room.
const RING_INSET: f32 = size::SELECTED_EDGE + BORDER_WIDTH;
/// The wheel-shape button's mark: a little heavier than a border so the small shape reads.
const SHAPE_MARK: f32 = 1.5;
/// The second swatch swaps it with the brush colour, as X does.
const SECOND_COLOUR_TIP: &str = "Second colour (right mouse). Click to swap it with the brush colour";

/// The wheel's side: the dock's width, or what a dock `height` tall leaves above the rest, so a short dock never cuts it
/// (PA-25); never under WHEEL_TIGHT.
pub(super) fn wheel_size(width: f32, height: f32) -> f32 {
    let room = UNDER_WHEEL.iter().map(|under| height - under).find(|room| *room >= WHEEL_MIN);
    width.min(room.unwrap_or(height - UNDER_WHEEL_LEAST)).max(WHEEL_TIGHT)
}

/// The least height of the Colour dock's body: the smallest wheel, whole, with the row of values and the palette.
pub(super) const fn least_body() -> f32 {
    WHEEL_MIN + UNDER_WHEEL_LEAST + size::INSET * 2.0
}

/// `least_body` in a column too short for every dock: the wheel at its tightest, and the palette a scroll away under
/// the colour history.
pub(super) const fn tight_body() -> f32 {
    WHEEL_TIGHT + UNDER_WHEEL_LEAST - PALETTE_ROW + size::INSET * 2.0
}

/// The palette swatches' size so whole swatches fill `width` in each row, near PALETTE_SWATCH.
pub(super) fn palette_swatch_size(width: f32) -> f32 {
    let cols = ((width + PALETTE_GAP) / (PALETTE_SWATCH + PALETTE_GAP)).floor().max(1.0);
    // Floored, so rounding never pushes the last swatch of a row onto the next.
    ((width - PALETTE_GAP * (cols - 1.0)) / cols).floor().max(1.0)
}

impl Paint {
    /// The Colour dock: the wheel as big as the dock has room for, the row of values under it, the colour history, then
    /// the palette (two rows of swatches by default) and the folded Sliders section (the dock cleanup's colour_dock.png mockup). Only the
    /// corners beside the wheel hold buttons; a dock near its least, opened sliders or a long palette scroll.
    pub(super) fn colour_dock(&mut self, ui: &mut egui::Ui, doc: Option<&mut Doc>) {
        let height = ui.available_height() - size::INSET * 2.0;
        // The view ends where the wheel left room for whole rows: with the inset under it inside the view, the top of
        // the next row of swatches looked out there.
        let view = height + size::INSET;
        let scroll = egui::ScrollArea::vertical().id_salt("paint_colour_dock").max_height(view).auto_shrink([false, false]);
        scroll.show(ui, |ui| {
            let around = egui::Margin { bottom: 0, ..egui::Margin::same(size::INSET as i8) };
            egui::Frame::NONE.inner_margin(around).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.colour_panel(ui, height);
                self.recent_row(ui);
                self.palette_rows(ui, doc);
                self.sliders_section(ui);
            });
        });
    }

    /// The Sliders section: a header that folds it, then the HSV and RGB sliders and the harmony colours.
    fn sliders_section(&mut self, ui: &mut egui::Ui) {
        let open_id = egui::Id::unique("paint_colour_sliders_open");
        let open = ui.data_mut(|d| *d.get_persisted_mut_or(open_id, false));
        let head = crate::theme::section_row(ui, egui::Sense::click(), |ui| {
            let (arrow, _) = ui.allocate_exact_size(Vec2::splat(size::ICON), egui::Sense::hover());
            crate::theme::glyph(ui.painter(), if open { "down" } else { "right" }, arrow.center(), crate::theme::TEXT_SECONDARY);
            ui.add_space(size::GAP_S);
            crate::theme::section_title(ui, "Sliders");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let what = egui::RichText::new("HSV · RGB · Harmony").size(crate::theme::text::SMALL).color(crate::theme::TEXT_MUTED);
                ui.add(egui::Label::new(what).selectable(false).truncate());
            });
        });
        let tip = if open { "Fold the sliders" } else { "Show the HSV and RGB sliders and the harmony colours" };
        if head.on_hover_text(tip).clicked() {
            ui.data_mut(|d| d.insert_persisted(open_id, !open));
        }
        if open {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = size::GAP_S;
                self.colour_details(ui);
            });
        }
    }

    /// The wheel in the middle, with the two colours, transparent and the wheel shape in its corners, and under it the
    /// values and the hex.
    fn colour_panel(&mut self, ui: &mut egui::Ui, height: f32) {
        // The colour changed elsewhere (picker, palette, tool column): follow it, keeping the hue when it is a grey.
        wheel::follow(&mut self.col.wheel_hsv, self.col.c1);
        let side = wheel_size(ui.available_width(), height);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), side), egui::Sense::hover());
        let mut part = |at: Rect, salt: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
            let mut ui = ui.new_child(UiBuilder::new().max_rect(at).id_salt(salt));
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            add(&mut ui);
        };
        let mut turned = false;
        part(Rect::from_center_size(area.center(), Vec2::splat(side)), "wheel", &mut |ui| {
            turned = wheel::wheel(ui, &mut self.col.wheel_hsv, self.col.wheel, side);
        });
        let corner = |align: egui::Align2, size: Vec2| align.align_size_within_rect(size, area);
        part(corner(egui::Align2::LEFT_TOP, Vec2::splat(SECOND_OFFSET + SECOND_SIDE)), "colours", &mut |ui| self.two_colours(ui));
        // Under the two squares, as in the accepted picture.
        let swap = Rect::from_min_size(area.min + vec2(0.0, SECOND_OFFSET + SECOND_SIDE), Vec2::splat(CORNER));
        part(swap, "swap", &mut |ui| {
            if crate::theme::icon_btn(ui, "swap", &actions::tip(&actions::SWAP)).clicked() {
                self.swap_colors();
            }
        });
        part(corner(egui::Align2::LEFT_BOTTOM, Vec2::splat(CORNER)), "clear", &mut |ui| self.clear_button(ui));
        part(corner(egui::Align2::RIGHT_TOP, Vec2::splat(CORNER)), "shape", &mut |ui| self.wheel_shape(ui));
        ui.add_space(size::GAP_M);
        let typed = colour::values(ui, &mut self.col.wheel_hsv, false);
        if turned || typed.is_some() {
            self.set_color(1, wheel::rgb_from_hsv(self.col.wheel_hsv));
        }
    }

    /// The brush colour over the second colour, small.
    fn two_colours(&mut self, ui: &mut egui::Ui) {
        let at = ui.max_rect().min;
        let front = Rect::from_min_size(at, Vec2::splat(CORNER));
        let back = Rect::from_min_size(at + Vec2::splat(SECOND_OFFSET), Vec2::splat(SECOND_SIDE));
        let ring = |ui: &egui::Ui, rect: Rect, width: f32, ink| {
            ui.painter().rect_filled(rect, size::GAP_S, crate::theme::DOCK);
            ui.painter().rect_stroke(rect, size::GAP_S, egui::Stroke::new(width, ink), egui::StrokeKind::Inside);
        };
        let second = crate::theme::kit::name(ui, ui.interact(back, ui.scope_id().with("second"), egui::Sense::click()), "Swap colours");
        ring(ui, back, BORDER_WIDTH, crate::theme::SEPARATOR);
        swatch(ui.painter(), back.shrink(RING_INSET), self.col.shown(1));
        // After the second one and clickable, so a click on the part they share is the brush colour's and does nothing.
        let first = crate::theme::kit::name(ui, ui.interact(front, ui.scope_id().with("first"), egui::Sense::click()), "Brush colour");
        ring(ui, front, size::SELECTED_EDGE, crate::theme::ACCENT);
        swatch(ui.painter(), front.shrink(RING_INSET), self.col.shown(0));
        first.on_hover_text("Brush colour (left mouse): the wheel edits it");
        if second.on_hover_text(actions::with_keys(SECOND_COLOUR_TIP, &actions::SWAP)).clicked() {
            self.swap_colors();
        }
    }

    /// Typed sliders for the brush colour in HSV and RGB (double-click a bar to type a value), the colours that go with
    /// its hue, and the recent colours (QA-0171, QA-0200).
    pub(super) fn colour_details(&mut self, ui: &mut egui::Ui) {
        let (h0, s0, v0) = (self.col.wheel_hsv[0] * 360.0, self.col.wheel_hsv[1] * 100.0, self.col.wheel_hsv[2] * 100.0);
        let (mut h, mut s, mut v) = (h0, s0, v0);
        ui.add(crate::theme::BarSlider::new(&mut h, 0.0..=360.0, "Hue").icon("sparkle", GROUP_2).in_row().suffix("°"));
        ui.add(crate::theme::BarSlider::new(&mut s, 0.0..=100.0, "Saturation").icon("fog", GROUP_2).in_row().suffix(" %"));
        ui.add(crate::theme::BarSlider::new(&mut v, 0.0..=100.0, "Value").icon("light", GROUP_2).in_row().suffix(" %"));
        if (h, s, v) != (h0, s0, v0) {
            self.col.wheel_hsv = [h / 360.0, s / 100.0, v / 100.0];
            let c = wheel::rgb_from_hsv(self.col.wheel_hsv);
            self.set_color(1, c);
        }
        crate::theme::hairline(ui);
        let cur = self.col.c1.map(f32::from);
        let [mut r, mut g, mut b] = cur;
        ui.add(crate::theme::BarSlider::new(&mut r, 0.0..=255.0, "Red").icon("paint", GROUP_4).in_row());
        ui.add(crate::theme::BarSlider::new(&mut g, 0.0..=255.0, "Green").icon("paint", GROUP_4).in_row());
        ui.add(crate::theme::BarSlider::new(&mut b, 0.0..=255.0, "Blue").icon("paint", GROUP_4).in_row());
        if [r, g, b] != cur {
            let to_byte = |x: f32| x.round().clamp(0.0, 255.0) as u8;
            self.set_color(1, [to_byte(r), to_byte(g), to_byte(b)]);
        }
        crate::theme::hairline(ui);
        ui.label(egui::RichText::new("Harmony").small().color(crate::theme::TEXT_MUTED));
        let mut scheme = self.col.harmony;
        crate::theme::segmented_icons(
            ui,
            &mut scheme,
            &[
                (0, "blend", "Pair", "Complement: the hue across the wheel"),
                (1, "scatter", "Near", "Analogous: the hues either side"),
                (2, "poly", "Triad", "Triad: three hues evenly spaced"),
                (3, "kaleido", "Split", "Split complement: the two hues beside the opposite"),
            ],
        );
        self.col.harmony = scheme;
        let offsets: &[f32] = match self.col.harmony {
            0 => &[0.5],
            1 => &[-1.0 / 12.0, 1.0 / 12.0],
            2 => &[1.0 / 3.0, 2.0 / 3.0],
            _ => &[5.0 / 12.0, 7.0 / 12.0],
        };
        let [hue, sat, val] = self.col.wheel_hsv;
        let harmony: Vec<[u8; 3]> = offsets.iter().map(|o| wheel::rgb_from_hsv([(hue + o).rem_euclid(1.0), sat, val])).collect();
        let pressed = Swatches::new(&harmony, size::CONTROL).second().show(ui);
        self.pick_swatch(pressed);
    }

    /// The colour history: the colours painted with last, newest first, one row behind a history icon. Above the palette
    /// and never folded away with the sliders; empty until the first stroke, so nothing moves when it comes.
    fn recent_row(&mut self, ui: &mut egui::Ui) {
        let end = ui.cursor().top() + RECENT_BLOCK;
        ui.add_space(PALETTE_GAP);
        let side = palette_swatch_size(ui.available_width() - RECENT_MARK);
        let fit = ((ui.available_width() - RECENT_MARK + PALETTE_GAP) / (side + PALETTE_GAP)).floor().max(1.0) as usize;
        let mut pressed = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.set_min_height(side);
            let (mark, r) = ui.allocate_exact_size(vec2(RECENT_MARK, side), egui::Sense::hover());
            let at = egui::pos2(mark.left() + size::ICON / 2.0, mark.center().y);
            crate::theme::glyph(ui.painter(), "history", at, crate::theme::TEXT_MUTED);
            r.on_hover_text("Recent colours: the ones you painted with last");
            pressed = Swatches::new(&self.col.recent[..fit.min(self.col.recent.len())], side).second().show(ui);
        });
        // The whole block `wheel_size` counts, or the top of a row of swatches looks out under the dock's last whole one.
        ui.add_space((end - ui.cursor().top()).max(0.0));
        self.pick_swatch(pressed);
    }

    fn pick_swatch(&mut self, pressed: Option<Press>) {
        match pressed {
            Some(Press::Pick(c)) => self.set_color(1, c),
            Some(Press::Second(c)) => self.set_color(2, c),
            // Only the palette's own swatches can be edited.
            Some(Press::Remove(_) | Press::Change(..) | Press::Move(..)) | None => {}
        }
    }

    /// The colour wheel's inner shape (QA-0125): one button showing the shape in use; a click switches to the other.
    fn wheel_shape(&mut self, ui: &mut egui::Ui) {
        let (rect, r) = crate::theme::kit::hand_drawn(ui, Vec2::splat(CORNER), egui::Sense::click(), "Wheel shape");
        let p = ui.painter();
        p.rect_filled(rect, size::GAP_S, if r.hovered() { crate::theme::HOVER } else { crate::theme::CONTROL });
        let mark = egui::Stroke::new(SHAPE_MARK, crate::theme::TEXT_SECONDARY);
        let c = rect.center();
        let half = size::ICON / 2.0 - SPACE_XS;
        match self.col.wheel {
            Shape::Square => {
                p.rect_stroke(Rect::from_center_size(c, Vec2::splat(half * 2.0)), 0.0, mark, egui::StrokeKind::Inside);
            }
            Shape::Triangle => {
                // Pointing right, as the wheel's triangle does (pure hue to the right).
                let pts = vec![c + vec2(half, 0.0), c + vec2(-half, -half), c + vec2(-half, half)];
                p.add(egui::Shape::closed_line(pts, mark));
            }
        }
        let tip = match self.col.wheel {
            Shape::Square => "Wheel shape: square inside the hue ring. Click for a triangle",
            Shape::Triangle => "Wheel shape: triangle inside the hue ring. Click for a square",
        };
        if r.on_hover_text(tip).clicked() {
            self.col.wheel = if self.col.wheel == Shape::Square { Shape::Triangle } else { Shape::Square };
        }
    }

    /// A checkerboard swatch beside the two colours: it sets the brush colour to transparent, so every brush
    /// and tool erases with it (QA-0045).
    fn clear_button(&mut self, ui: &mut egui::Ui) {
        let (n, on) = (1, self.col.clear[0]);
        let (rect, r) = crate::theme::kit::hand_drawn(ui, Vec2::splat(CORNER), egui::Sense::click(), "Transparent");
        swatch(ui.painter(), rect.shrink(RING_INSET), Some([0; 4]));
        let ring = if on { crate::theme::ACCENT } else { crate::theme::SEPARATOR };
        ui.painter().rect_stroke(rect.shrink(BORDER_WIDTH), SWATCH_ROUND, egui::Stroke::new(BORDER_WIDTH, ring), egui::StrokeKind::Inside);
        let tip = if on {
            "The brush colour is transparent: every brush and tool erases with it. Click to paint with the colour again"
        } else {
            "Make the brush colour transparent: every brush and tool erases with it"
        };
        if r.on_hover_text(tip).clicked() {
            if on {
                self.col.clear[0] = false;
            } else {
                self.set_clear(n);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/colour_panel/tests.rs"]
mod tests;
