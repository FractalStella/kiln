//! The list of a History panel: every step that can be undone, oldest first, the current one selected and the steps a
//! Redo brings back greyed, with Undo and Redo under it. A click goes to that step. The steps themselves stay with the
//! module that made them.
use crate::theme::{self, size};
use eframe::egui::{self, Sense, pos2, vec2};

/// One row: its icon, its words, and the Unix second it was done (None for the state everything started from).
pub struct Step<'a> {
    pub glyph: &'a str,
    pub text: &'a str,
    pub at: Option<i64>,
}

/// What the footer says about how far back History reaches.
fn kept_words(steps: usize) -> String {
    match steps {
        1 => "1 step kept".to_string(),
        n => crate::util::text::pl(format!("{n} step(s) kept")),
    }
}

fn row(ui: &mut egui::Ui, glyph: &str, text: &str, when: Option<&str>, current: bool, undone: bool) -> egui::Response {
    let slot = theme::look::row_slot(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current, text));
    theme::look::row_in_slot(ui, slot, r, theme::look::State::row(current, resp.hovered()));
    let (icon, words) = if undone { (theme::TEXT_MUTED, theme::TEXT_MUTED) } else { (theme::icon_ink(glyph, theme::TOOL), theme::TEXT) };
    let p = ui.painter();
    theme::glyph(p, glyph, pos2(r.left() + size::INSET + size::ICON / 2.0, r.center().y), icon);
    let right = r.right() - size::INSET;
    let when_w = when.map_or(0.0, |w| {
        let g = p.layout_no_wrap(w.to_string(), egui::FontId::proportional(theme::text::SMALL), theme::TEXT_MUTED);
        let width = g.size().x;
        p.galley(pos2(right - width, r.center().y - g.size().y / 2.0), g, theme::TEXT_MUTED);
        width + size::GAP_M
    });
    let left = r.left() + size::INSET + size::ICON + size::GAP_M;
    let room = (right - when_w - left).max(0.0);
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), egui::FontId::proportional(theme::text::BODY), words);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let g = p.layout_job(job);
    p.galley(pos2(left, r.center().y - g.size().y / 2.0), g, words);
    resp
}

/// Draws `steps` (the first is the state before any of them) with `now` as the current one, filling `ui`. `kept` is the
/// tooltip that says how far back they reach. Answers the step the user asks for.
pub fn show(ui: &mut egui::Ui, steps: &[Step], now: usize, kept: &str) -> Option<usize> {
    let time = crate::util::time::unix_now();
    let mut picked = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    let help = egui::RichText::new("Click a step to go back to it. Greyed steps are redo.");
    ui.add(egui::Label::new(help.size(theme::text::SMALL).color(theme::TEXT_MUTED)).wrap());
    ui.add_space(size::GAP_S);
    let list_h = (ui.available_height() - size::FOOTER).max(size::ROW);
    let scroll = egui::ScrollArea::vertical().max_height(list_h);
    scroll.auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, s) in steps.iter().enumerate() {
            let when = s.at.map(|at| crate::util::time::ago(at, time));
            let mut r = row(ui, s.glyph, s.text, when.as_deref(), i == now, i > now);
            if i > now {
                r = r.on_hover_text("Undone: click to redo up to here");
            } else if i == 0 {
                r = r.on_hover_text("Undo every step");
            }
            if r.clicked() && i != now {
                picked = Some(i);
            }
        }
    });
    ui.allocate_ui_with_layout(vec2(ui.available_width(), size::FOOTER), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        let back = steps.get(now).filter(|_| now > 0);
        let tip = back.map_or("Undo: nothing to undo".to_string(), |s| format!("Undo {}", s.text));
        if theme::icon_btn_if(ui, back.is_some(), "undo", &with_keys(&tip, "undo")).clicked() {
            picked = Some(now - 1);
        }
        let next = steps.get(now + 1);
        let tip = next.map_or("Redo: nothing to redo".to_string(), |s| format!("Redo {}", s.text));
        if theme::icon_btn_if(ui, next.is_some(), "redo", &with_keys(&tip, "redo")).clicked() {
            picked = Some(now + 1);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let words = kept_words(steps.len().saturating_sub(1));
            ui.label(egui::RichText::new(words).size(theme::text::SMALL).color(theme::TEXT_MUTED)).on_hover_text(kept);
        });
    });
    picked
}

/// `tip` and the keys Kiln gives `what` ("undo") in every module, in brackets after it.
fn with_keys(tip: &str, what: &str) -> String {
    match crate::ui::keymap::reserved_label(what) {
        Some(k) => format!("{tip}  ({k})"),
        None => tip.to_string(),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/history_list/tests.rs"]
mod tests;
