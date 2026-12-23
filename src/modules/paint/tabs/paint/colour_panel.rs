//! Paint's Colour dock (QA-0006): a big colour wheel, the two colours and the hex under it, then the palette and the
//! folded sliders, as in the usual paint programs. Swatches and Sliders were tabs of their own; they are sections here.
//! The tool column's swatches show this dock (owner 2026-12-16: no second picker in a popover).

use super::{Doc, Paint, ops};
use crate::theme::colour_wheel::{self, Shape};
use crate::theme::{BORDER_WIDTH, SPACE_XS, size};
use crate::theme::{GROUP_2, GROUP_4};
use crate::ui::egui_util::rgb as c32;
use eframe::egui;

/// The colour row's swatches and buttons; the hex field takes the rest of the row.
const SWATCH: f32 = 28.0;
/// The wheel is never smaller than this; the dock is never shorter than what shows it whole (`least_body`).
const WHEEL_MIN: f32 = 140.0;
/// The palette's swatches are about this size; their size is worked out so a row fills the dock width.
const PALETTE_SWATCH: f32 = 24.0;
pub(super) const PALETTE_GAP: f32 = SPACE_XS;
/// A row of palette swatches; a swatch grows a little to fill its row.
const PALETTE_ROW: f32 = PALETTE_SWATCH + PALETTE_GAP * 2.0;
/// The least the dock shows under the wheel: the colour row and one row of the palette.
const UNDER_WHEEL_LEAST: f32 = size::GAP_M + SWATCH + PALETTE_ROW;
/// What it can show under the wheel, the most first: the second palette row and the folded Sliders section, the second
/// row alone, the least. The wheel gives way to the most that leaves it WHEEL_MIN, so nothing is cut in half.
const UNDER_WHEEL: [f32; 3] =
    [UNDER_WHEEL_LEAST + PALETTE_ROW + crate::theme::SECTION_ROW, UNDER_WHEEL_LEAST + PALETTE_ROW, UNDER_WHEEL_LEAST];
/// The colour row's swatches sit inside their ring: the selected edge and a border of room.
const RING_INSET: f32 = size::SELECTED_EDGE + BORDER_WIDTH;
/// The wheel-shape button's mark: a little heavier than a border so the small shape reads.
const SHAPE_MARK: f32 = 1.5;
/// The second swatch swaps it with the brush colour, as X does.
pub(super) const SECOND_COLOUR_TIP: &str = "Second colour (right mouse). Click to swap it with the brush colour (X)";
/// One square of the checkerboard that shows the transparent colour.
const CHECK: f32 = 5.0;
const SWATCH_ROUND: f32 = 3.0;

/// A colour swatch, or a checkerboard when the colour is set to transparent (QA-0045).
pub(super) fn swatch(p: &egui::Painter, rect: egui::Rect, colour: [u8; 3], clear: bool) {
    // Swatches never show the background picture (docs/design.md); only the swatch is backed, not the panel.
    if let Some(fill) = crate::wallpaper::solid_fill(crate::wallpaper::Solid::Swatches) {
        p.rect_filled(rect, SWATCH_ROUND, fill);
    }
    if clear {
        crate::ui::canvas2d::checker_with(p, rect, CHECK, crate::theme::TEXT_MUTED, crate::theme::CONTROL);
    } else {
        p.rect_filled(rect, SWATCH_ROUND, c32(colour));
        // A thin light edge on dark colours and a dark one on light colours, so the swatch shows on the dark dock (QA-0159).
        let lum = (0.299 * f32::from(colour[0]) + 0.587 * f32::from(colour[1]) + 0.114 * f32::from(colour[2])) / 255.0;
        let edge = if lum < 0.5 { crate::theme::a(crate::theme::TEXT, 140) } else { crate::theme::a(crate::theme::SHADOW, 110) };
        p.rect_stroke(rect, SWATCH_ROUND, egui::Stroke::new(BORDER_WIDTH, edge), egui::StrokeKind::Inside);
    }
}

/// The wheel's side: the dock's width, or what a dock `height` tall leaves above the rest, so a short dock never cuts it
/// (PA-25); never under WHEEL_MIN.
pub(super) fn wheel_size(width: f32, height: f32) -> f32 {
    let room = UNDER_WHEEL.iter().map(|under| height - under).find(|room| *room >= WHEEL_MIN);
    width.min(room.unwrap_or(WHEEL_MIN)).max(WHEEL_MIN)
}

/// The least height of the Colour dock's body: the smallest wheel, whole, with the colour row and the palette.
pub(super) const fn least_body() -> f32 {
    WHEEL_MIN + UNDER_WHEEL_LEAST + size::INSET * 2.0
}

/// The palette swatches' size so whole swatches fill `width` in each row, near PALETTE_SWATCH.
pub(super) fn palette_swatch_size(width: f32) -> f32 {
    let cols = ((width + PALETTE_GAP) / (PALETTE_SWATCH + PALETTE_GAP)).floor().max(1.0);
    // Floored, so rounding never pushes the last swatch of a row onto the next.
    ((width - PALETTE_GAP * (cols - 1.0)) / cols).floor().max(1.0)
}

impl Paint {
    /// The Colour dock: the wheel as big as the dock has room for, the colour row under it, then the palette (two rows
    /// of swatches by default) and the folded Sliders section (the dock cleanup's colour_dock.png mockup). Nothing sits
    /// beside the wheel; a dock near its least, opened sliders or a long palette scroll.
    pub(super) fn colour_dock(&mut self, ui: &mut egui::Ui, mut doc: Option<&mut Doc>) {
        let height = ui.available_height() - size::INSET * 2.0;
        egui::ScrollArea::vertical().id_salt("paint_colour_dock").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                // Clear of the scroll bar, which floats over the content: it covered the Sliders header's end.
                ui.set_max_width(crate::theme::beside_scrollbar(ui, ui.available_width(), 0.0));
                self.colour_panel(ui, height, doc.as_deref_mut());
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
            let (arrow, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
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

    /// The wheel and, under it, the brush and second colours, the hex, the wheel shape,
    /// transparent and the palette's Add and More.
    pub(super) fn colour_panel(&mut self, ui: &mut egui::Ui, height: f32, doc: Option<&mut Doc>) {
        let n = 1;
        let cur = self.col.c1;
        // The colour changed elsewhere (picker, palette, popover): follow it, keeping the hue when it is a grey.
        if colour_wheel::rgb_from_hsv(self.col.wheel_hsv) != cur {
            let hsv = colour_wheel::hsv_from_rgb(cur);
            self.col.wheel_hsv = if hsv[1] == 0.0 || hsv[2] == 0.0 { [self.col.wheel_hsv[0], hsv[1], hsv[2]] } else { hsv };
        }
        let side = wheel_size(ui.available_width(), height);
        ui.vertical_centered(|ui| {
            if colour_wheel::wheel(ui, &mut self.col.wheel_hsv, self.col.wheel, side) {
                self.set_color(n, colour_wheel::rgb_from_hsv(self.col.wheel_hsv));
            }
        });
        ui.add_space(size::GAP_M);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            for (second, c, name) in
                [(false, self.col.c1, "Brush colour (left mouse): the wheel edits it"), (true, self.col.c2, SECOND_COLOUR_TIP)]
            {
                let (rect, r) = crate::theme::kit::hand_drawn(ui, egui::vec2(SWATCH, SWATCH), egui::Sense::click(), name);
                // The wheel always edits the brush colour, the one the left mouse paints with; the second colour is swapped in.
                let on = !second;
                swatch(ui.painter(), rect.shrink(RING_INSET), c, self.col.clear[usize::from(second)]);
                let ring = if on { crate::theme::ACCENT } else { crate::theme::SEPARATOR };
                ui.painter().rect_stroke(
                    rect.shrink(BORDER_WIDTH),
                    size::GAP_S,
                    egui::Stroke::new(if on { size::SELECTED_EDGE } else { BORDER_WIDTH }, ring),
                    egui::StrokeKind::Inside,
                );
                if r.on_hover_text(name).clicked() && second {
                    self.swap_colors();
                }
            }
            // The hex takes what the buttons at the right leave: two swatches, then the palette's Add and More.
            let after = 2.0 * SWATCH + size::ICON_BUTTON + size::TOOL_BUTTON + 4.0 * size::GAP_S;
            let hex_w = (ui.available_width() - after).max(SWATCH);
            let hex = &mut self.col.hex1;
            let r = ui
                .add_sized(
                    egui::vec2(hex_w, SWATCH),
                    crate::theme::kit::TextEdit::singleline(hex)
                        .font(egui::FontId::monospace(crate::theme::text::BODY))
                        .align(egui::Align2::LEFT_CENTER)
                        .hint_text("#ff7a2e"),
                )
                .on_hover_text("The colour as hex");
            if r.lost_focus() {
                let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
                match hex_commit(hex, cur, enter, escape) {
                    Some(c) => self.set_color(n, c),
                    None => self.col.hex1 = ops::rgb2hex(cur),
                }
            }
            self.wheel_shape(ui);
            self.clear_button(ui);
            self.palette_tools(ui, doc);
        });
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
            let c = colour_wheel::rgb_from_hsv(self.col.wheel_hsv);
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
        let harmony: Vec<[u8; 3]> = offsets.iter().map(|o| colour_wheel::rgb_from_hsv([(hue + o).rem_euclid(1.0), sat, val])).collect();
        let (pick, _) = Self::swatches(ui, &harmony, false, true, size::CONTROL);
        if let Some((n, c)) = pick {
            self.set_color(n, c);
        }
        if !self.col.recent.is_empty() {
            ui.label(egui::RichText::new("Recent").small().color(crate::theme::TEXT_MUTED));
            let (pick, _) = Self::swatches(ui, &self.col.recent.clone(), false, true, size::ICON);
            if let Some((n, c)) = pick {
                self.set_color(n, c);
            }
        }
    }

    /// The colour wheel's inner shape (QA-0125): one button showing the shape in use; a click switches to the other.
    pub(super) fn wheel_shape(&mut self, ui: &mut egui::Ui) {
        let (rect, r) = crate::theme::kit::hand_drawn(ui, egui::vec2(SWATCH, SWATCH), egui::Sense::click(), "Colour swatch");
        let p = ui.painter();
        p.rect_filled(rect, size::GAP_S, if r.hovered() { crate::theme::HOVER } else { crate::theme::CONTROL });
        let mark = egui::Stroke::new(SHAPE_MARK, crate::theme::TEXT_SECONDARY);
        let c = rect.center();
        let half = size::ICON / 2.0 - SPACE_XS;
        match self.col.wheel {
            Shape::Square => {
                p.rect_stroke(egui::Rect::from_center_size(c, egui::Vec2::splat(half * 2.0)), 0.0, mark, egui::StrokeKind::Inside);
            }
            Shape::Triangle => {
                // Pointing right, as the wheel's triangle does (pure hue to the right).
                let pts = vec![c + egui::vec2(half, 0.0), c + egui::vec2(-half, -half), c + egui::vec2(-half, half)];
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
    pub(super) fn clear_button(&mut self, ui: &mut egui::Ui) {
        let (n, on) = (1, self.col.clear[0]);
        let (rect, r) = crate::theme::kit::hand_drawn(ui, egui::vec2(SWATCH, SWATCH), egui::Sense::click(), "Colour swatch");
        swatch(ui.painter(), rect.shrink(RING_INSET), [0; 3], true);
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

/// The colour a hex field sets when it loses focus with `text` in it, the colour being `cur`: Enter sets what it
/// reads, Esc nothing, and a click away only a colour that was typed, so leaving the field untouched keeps a
/// transparent brush colour transparent. None also when the text is not a colour.
pub(super) fn hex_commit(text: &str, cur: [u8; 3], enter: bool, escape: bool) -> Option<[u8; 3]> {
    if escape {
        return None;
    }
    let c = ops::hex2rgb(text)?;
    (enter || c != cur).then_some(c)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/colour_panel/tests.rs"]
mod tests;
