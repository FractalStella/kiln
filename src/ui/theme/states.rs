//! Empty, loading, error, offline and missing-file states, one widget for all modules (docs/design.md, Redesign system;
//! mockup M-States). Each says what happened, offers one clear action (the first button is the filled one), and never
//! blocks the rest of Kiln.
use super::*;

pub const UI_SCALE_MIN: f32 = 0.9;
pub const UI_SCALE_MAX: f32 = 1.5;
const BADGE: f32 = 52.0;
const NOTE_BADGE: f32 = 36.0;
const CARD_W: f32 = 460.0;
const SKELETON_ROW: f32 = 22.0;

pub fn clamp_scale(z: f32) -> f32 {
    if z.is_finite() { z.clamp(UI_SCALE_MIN, UI_SCALE_MAX) } else { 1.0 }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StateKind {
    Empty,
    /// An empty part of a screen whose main action is elsewhere: its first button is not filled.
    EmptyPart,
    Loading,
    Error,
    Offline,
    Missing,
}

impl StateKind {
    pub fn glyph(self) -> &'static str {
        match self {
            StateKind::Empty | StateKind::EmptyPart => "star",
            StateKind::Loading => "sync",
            StateKind::Error => "warning",
            StateKind::Offline => "wire",
            StateKind::Missing => "linked",
        }
    }
    pub fn ink(self) -> Color32 {
        match self {
            StateKind::Empty | StateKind::EmptyPart => GROUP_3,
            StateKind::Loading => INFO,
            StateKind::Error => DANGER,
            StateKind::Offline => TEXT_SECONDARY,
            StateKind::Missing => GROUP_1,
        }
    }
}

/// A centred state card in `rect`: round badge, title, body, buttons (the first is filled, but for `EmptyPart`; `Some(i)` when clicked), then a
/// small note, and optional monospace `details` for an error. `glyph_id` overrides the badge symbol (empty: the kind's).
pub fn state_card(
    ui: &mut egui::Ui,
    rect: Rect,
    kind: StateKind,
    glyph_id: &str,
    title: &str,
    body: &str,
    buttons: &[&str],
    note: &str,
    details: &str,
) -> Option<usize> {
    let mut out = None;
    let w = CARD_W.min(rect.width() - 24.0).max(120.0);
    let r = Rect::from_center_size(rect.center(), vec2(w, rect.height().min(260.0 + if details.is_empty() { 0.0 } else { 80.0 })));
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
        ui.vertical_centered(|ui| {
            let id = if glyph_id.is_empty() { kind.glyph() } else { glyph_id };
            let (hole, _) = ui.allocate_exact_size(vec2(BADGE, BADGE), egui::Sense::hover());
            ui.painter().circle_filled(hole.center(), BADGE / 2.0, BAR);
            glyph(ui.painter(), id, hole.center(), kind.ink());
            ui.add_space(super::size::GAP_M);
            ui.label(egui::RichText::new(title).size(text::HEADING).color(TEXT));
            if !body.is_empty() {
                ui.add_space(super::size::GAP_S);
                ui.label(egui::RichText::new(body).color(TEXT_SECONDARY));
            }
            ui.add_space(super::size::GAP_L);
            // Centred on the width measured last frame (QA-0004); the title is in the id so two cards in one panel do not share it.
            let row_id = ui.make_persistent_id(("state_card_row", title));
            let known: Option<f32> = ui.data(|d| d.get_temp(row_id));
            let row = ui.horizontal(|ui| {
                let left = ui.min_rect().left();
                ui.add_space(((ui.available_width() - known.unwrap_or(0.0)) / 2.0).max(0.0));
                let start = ui.cursor().left() - left;
                for (i, b) in buttons.iter().enumerate() {
                    let clicked = if i == 0 && kind != StateKind::EmptyPart {
                        primary_button(ui, "", b, "").clicked()
                    } else if infer_glyph(b).is_empty() {
                        ui.add(crate::theme::kit::Button::new(egui::RichText::new(*b).strong()).min_size(vec2(0.0, 30.0))).clicked()
                    } else {
                        quiet_button(ui, b, "").clicked()
                    };
                    if clicked {
                        out = Some(i);
                    }
                }
                ui.min_rect().width() - start
            });
            if known.is_none_or(|k| (k - row.inner).abs() > 0.5) {
                ui.data_mut(|d| d.insert_temp(row_id, row.inner));
                crate::ui::pointer::discard_pass(ui.ctx(), "state card buttons measured: centring them");
            }
            if !note.is_empty() {
                ui.add_space(super::size::GAP_M);
                ui.label(egui::RichText::new(note).size(text::SMALL).color(TEXT_MUTED));
            }
            let open_id = ui.make_persistent_id(("state_card_details", title));
            let mut open: bool = ui.data(|d| d.get_temp(open_id)).unwrap_or(false);
            if !details.is_empty() {
                ui.add_space(super::size::GAP_M);
                if quiet_button(ui, if open { "Hide details" } else { "Details" }, "The message as the system gave it").clicked() {
                    open = !open;
                    ui.data_mut(|d| d.insert_temp(open_id, open));
                }
            }
            if !details.is_empty() && open {
                ui.add_space(super::size::GAP_S);
                egui::Frame::new().fill(BAR).inner_margin(8.0).corner_radius(3.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new(details).monospace().size(text::SMALL).color(TEXT_SECONDARY));
                });
            }
        });
    });
    out
}

/// An empty list or panel: the same picture, sentence and help line as a state card, without buttons.
pub fn empty_note(ui: &mut egui::Ui, glyph_id: &str, title: &str, body: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(super::size::GAP_M);
        let (hole, _) = ui.allocate_exact_size(vec2(NOTE_BADGE, NOTE_BADGE), egui::Sense::hover());
        ui.painter().circle_filled(hole.center(), NOTE_BADGE / 2.0, BAR);
        glyph(ui.painter(), glyph_id, hole.center(), StateKind::Empty.ink());
        ui.add_space(super::size::GAP_S);
        ui.add(egui::Label::new(egui::RichText::new(title).color(TEXT)).wrap());
        if !body.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(body).color(TEXT_SECONDARY)).wrap());
        }
        ui.add_space(super::size::GAP_M);
    });
}

pub fn offline_state(ui: &mut egui::Ui, rect: Rect, what_waits: &str) -> bool {
    let body = format!("No network. {what_waits} wait; everything else in Kiln works as usual.");
    state_card(
        ui,
        rect,
        StateKind::Offline,
        "",
        "Online extras are off",
        &body,
        &["Check again"],
        "Saving and exporting are not affected",
        "",
    ) == Some(0)
}

/// Returns 0 for the filled "Find file…" button, 1 for "Leave blank".
pub fn missing_file_state(ui: &mut egui::Ui, rect: Rect, file: &str, used_in: &str, last_seen: &str) -> Option<usize> {
    let title = format!("{file} was moved or deleted");
    let body = format!("{used_in} Find it to keep the links, or leave them blank.");
    let note = if last_seen.is_empty() { String::new() } else { format!("Last seen at {last_seen}") };
    state_card(ui, rect, StateKind::Missing, "folder", &title, &body, &["Find file…", "Leave blank"], &note, "")
}

pub fn error_state(ui: &mut egui::Ui, rect: Rect, title: &str, what_to_do: &str, details: &str) -> Option<usize> {
    state_card(ui, rect, StateKind::Error, "", title, what_to_do, &["Try again"], "", details)
}

/// Skeleton rows with a title line, an optional progress bar (`fraction`) and a Cancel button; true when Cancel is clicked.
pub fn loading_state(ui: &mut egui::Ui, title: &str, detail: &str, fraction: Option<f32>, rows: usize) -> bool {
    let mut cancel = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).color(TEXT));
        ui.label(egui::RichText::new(detail).size(text::SMALL).color(TEXT_MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            cancel = quiet_button(ui, "Cancel", "Stop loading").clicked();
        });
    });
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), egui::Sense::hover());
    ui.painter().rect_filled(bar, 1.5, SEPARATOR);
    if let Some(f) = fraction {
        let mut done = bar;
        done.set_width(bar.width() * f.clamp(0.0, 1.0));
        ui.painter().rect_filled(done, 1.5, TEXT_SECONDARY);
    }
    ui.add_space(super::size::GAP_M);
    for i in 0..rows {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), SKELETON_ROW), egui::Sense::hover());
        let long = 0.35 + 0.5 * (((i * 7 + 3) % 10) as f32 / 10.0);
        let mut line = Rect::from_min_size(row.min + vec2(28.0, 6.0), vec2((row.width() - 90.0) * long, 10.0));
        line.set_width(line.width().max(20.0));
        ui.painter().rect_filled(Rect::from_min_size(row.min + vec2(0.0, 2.0), vec2(18.0, 18.0)), 3.0, CONTROL);
        ui.painter().rect_filled(line, 5.0, CONTROL);
    }
    cancel
}
