//! A slider drawn as one bar filled up to its value, its name on the left and the value on the right, the way
//! painting apps show brush settings (QA-0126). Press or drag anywhere on it to set the value, hold Shift to move it
//! slowly, double-click to type a number (Enter keeps it, Escape cancels).

use super::{BAR, CONTROL, CONTROL_HOVER, ROW_H, SLIDER_FILL, TEXT, TEXT_SECONDARY, a, glyph, parse_number};
use eframe::egui::{self, Color32, FontId, Rect, Sense, vec2};
use std::ops::RangeInclusive;

/// Room for the icon in front of the bar.
const ICON_W: f32 = 22.0;
/// The bar's corner and the gap between its edge and its words.
const CORNER: f32 = 4.0;
const TEXT_PAD: f32 = 8.0;
/// How much of the bar's fill is the accent, at rest and while dragged.
/// With Shift held, dragging the whole bar moves the value by this part of its range.
const FINE: f32 = 0.1;
/// The thin form: the track's height, its gap above the row's bottom edge and how strong its fill is at rest.
const TRACK_H: f32 = 3.0;
const TRACK_GAP: f32 = super::SPACE_XS;
const THIN_FILL_ALPHA: u8 = 200;

pub struct BarSlider<'a> {
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    label: &'a str,
    icon: Option<(&'a str, Color32)>,
    suffix: &'a str,
    decimals: usize,
    log: bool,
    thin: bool,
}

impl<'a> BarSlider<'a> {
    pub fn new(value: &'a mut f32, range: RangeInclusive<f32>, label: &'a str) -> Self {
        BarSlider { value, range, label, icon: None, suffix: "", decimals: 0, log: false, thin: false }
    }
    /// An icon in front of the bar, in its group's colour.
    pub fn icon(mut self, id: &'a str, tint: Color32) -> Self {
        self.icon = Some((id, tint));
        self
    }
    /// The unit after the value (" px", " %").
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }
    /// Spreads small values over more of the bar (sizes from 1 to 500 px). Needs a range above zero.
    pub fn logarithmic(mut self) -> Self {
        self.log = *self.range.start() > 0.0;
        self
    }

    /// The quiet form for docks (Clip Studio style): the name and value on the row, a thin track under them, no filled bar.
    pub fn thin(mut self) -> Self {
        self.thin = true;
        self
    }

    fn to_t(&self, v: f32) -> f32 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        if hi <= lo {
            return 0.0;
        }
        let t = if self.log { (v / lo).ln() / (hi / lo).ln() } else { (v - lo) / (hi - lo) };
        t.max(0.0).min(1.0)
    }
    fn from_t(&self, t: f32) -> f32 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let t = t.max(0.0).min(1.0);
        let v = if self.log { lo * (hi / lo).powf(t) } else { lo + (hi - lo) * t };
        let step = 10f32.powi(-(self.decimals as i32));
        ((v / step).round() * step).max(lo).min(hi)
    }
}

impl egui::Widget for BarSlider<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let width = ui.available_width();
        let (outer, mut resp) = ui.allocate_exact_size(vec2(width, ROW_H), Sense::click_and_drag());
        let bar = if self.icon.is_some() { Rect::from_min_max(outer.min + vec2(ICON_W, 0.0), outer.max) } else { outer };
        let bar = bar.shrink2(vec2(0.0, 2.0));
        let edit_id = resp.id.with("typing");
        let typing: Option<String> = ui.data(|d| d.get_temp(edit_id));
        let before = *self.value;
        if let Some(mut text) = typing {
            let edit = ui.put(
                bar,
                crate::theme::kit::TextEdit::singleline(&mut text)
                    .id(edit_id.with("box"))
                    .align(egui::Align2::RIGHT_CENTER)
                    .margin(vec2(TEXT_PAD, 2.0)),
            );
            let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
            if escape {
                ui.data_mut(|d| d.remove::<String>(edit_id));
            } else if enter || edit.lost_focus() {
                if let Some(v) = parse_number(&text) {
                    *self.value = (v as f32).max(*self.range.start()).min(*self.range.end());
                }
                ui.data_mut(|d| d.remove::<String>(edit_id));
            } else {
                ui.data_mut(|d| d.insert_temp(edit_id, text));
            }
        } else if resp.double_clicked() {
            // The first press of the double click moved the value: put it back before typing.
            if let Some(old) = ui.data(|d| d.get_temp::<f32>(edit_id.with("old"))) {
                *self.value = old;
            }
            ui.memory_mut(|m| m.request_focus(edit_id.with("box")));
            let shown = format!("{:.*}", self.decimals, *self.value);
            ui.data_mut(|d| d.insert_temp(edit_id, shown));
        } else if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on()) {
            if resp.is_pointer_button_down_on() && !resp.dragged() {
                let old = *self.value;
                ui.data_mut(|d| d.insert_temp(edit_id.with("old"), old));
            }
            let fine = ui.input(|i| i.modifiers.shift);
            let t = if fine {
                self.to_t(*self.value) + resp.drag_delta().x / bar.width().max(1.0) * FINE
            } else {
                (at.x - bar.left()) / bar.width().max(1.0)
            };
            *self.value = self.from_t(t);
        }
        // The stepper: Left and Right nudge the value by one step (Shift: ten) while the pointer is on the bar and no
        // number is being typed. The keys are taken, so a tool or canvas shortcut does not also act.
        let typing = ui.data(|d| d.get_temp::<String>(edit_id)).is_some();
        if resp.hovered() && !resp.dragged() && !typing {
            let shift = ui.input(|i| i.modifiers.shift);
            let step = 10f32.powi(-(self.decimals as i32)) * if shift { 10.0 } else { 1.0 };
            let mods = if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE };
            for (key, sign) in [(egui::Key::ArrowLeft, -1.0), (egui::Key::ArrowRight, 1.0)] {
                if ui.input_mut(|i| i.consume_key(mods, key)) {
                    *self.value = (*self.value + sign * step).max(*self.range.start()).min(*self.range.end());
                }
            }
        }
        if *self.value != before {
            resp.mark_changed();
        }
        let shown = format!("{:.*}{}", self.decimals, *self.value, self.suffix);
        resp.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), f64::from(*self.value), format!("{} {shown}", self.label)));
        if ui.is_rect_visible(outer) {
            let p = ui.painter();
            let enabled = ui.is_enabled();
            if let Some((id, tint)) = self.icon {
                glyph(p, id, egui::pos2(outer.left() + ICON_W / 2.0 - 1.0, outer.center().y), if enabled { tint } else { a(tint, 90) });
            }
            let over_bar = resp.hovered() && ui.input(|i| i.pointer.hover_pos()).is_some_and(|at| bar.contains(at));
            let hot = resp.dragged() || resp.is_pointer_button_down_on();
            if self.thin {
                if over_bar {
                    p.rect_filled(bar, CORNER, BAR);
                }
                let track = Rect::from_min_max(
                    egui::pos2(bar.left() + TEXT_PAD, bar.bottom() - TRACK_H - TRACK_GAP),
                    egui::pos2(bar.right() - TEXT_PAD, bar.bottom() - TRACK_GAP),
                );
                p.rect_filled(track, TRACK_H / 2.0, CONTROL);
                let fill = Rect::from_min_max(track.min, egui::pos2(track.left() + track.width() * self.to_t(*self.value), track.bottom()));
                p.rect_filled(fill, TRACK_H / 2.0, if hot { TEXT_SECONDARY } else { a(TEXT_SECONDARY, THIN_FILL_ALPHA) });
            } else {
                p.rect_filled(bar, CORNER, CONTROL);
                let fill = Rect::from_min_max(bar.min, egui::pos2(bar.left() + bar.width() * self.to_t(*self.value), bar.bottom()));
                p.rect_filled(fill, CORNER, SLIDER_FILL);
                if over_bar || hot {
                    p.rect_stroke(bar, CORNER, egui::Stroke::new(1.0, CONTROL_HOVER), egui::StrokeKind::Inside);
                }
            }
            if ui.data(|d| d.get_temp::<String>(edit_id)).is_none() {
                let font = FontId::proportional(super::text::BODY);
                let words = if enabled { TEXT_SECONDARY } else { a(TEXT_SECONDARY, 110) };
                let text_y = if self.thin { bar.center().y - (TRACK_H + TRACK_GAP) / 2.0 } else { bar.center().y };
                let left = egui::pos2(bar.left() + TEXT_PAD, text_y);
                let right = egui::pos2(bar.right() - TEXT_PAD, text_y);
                let value_w = p.layout_no_wrap(shown.clone(), font.clone(), TEXT).size().x;
                // The name gives way to the value in a narrow dock.
                let room = Rect::from_min_max(bar.min, egui::pos2(right.x - value_w - TEXT_PAD, bar.bottom()));
                p.with_clip_rect(room).text(left, egui::Align2::LEFT_CENTER, self.label, font.clone(), words);
                p.text(right, egui::Align2::RIGHT_CENTER, &shown, font, if enabled { TEXT } else { a(TEXT, 110) });
            }
        }
        resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/theme/bar_slider/tests.rs"]
mod tests;
