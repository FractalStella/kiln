//! Places that scroll.
use crate::Button;
use egui::{Margin, RichText, ScrollArea, Ui};
use kiln_look::Icon;
use kiln_look::colours::TEXT_MUTED;
use kiln_look::sizes::{FOOTER, gap, text::SMALL};

/// How much of the view a click on the arrows of [`list_with_buttons`] goes past.
const PAGE: f32 = 0.8;

/// Call it before a `ScrollArea` that scrolls sideways, also when it scrolls down too: its bars then take room of their
/// own. Without it a bar lies in the margin every list keeps for it at the right, and the one below would cover the
/// content. It counts for the rest of `ui`: give the area a `ui.scope` of its own when other lists follow it.
pub fn bars_beside(ui: &mut Ui) {
    let scroll = &mut ui.spacing_mut().scroll;
    scroll.floating = false;
    scroll.content_margin = Margin::ZERO;
}

/// The room of a list that scrolls down, `width` wide, that ends `gap` before its scroll bar.
pub fn beside_bar(ui: &Ui, width: f32, gap: f32) -> f32 {
    let bar = &ui.spacing().scroll;
    (width - bar.bar_width - bar.bar_inner_margin - bar.bar_outer_margin - gap).max(0.0)
}

/// A list at most `height` high with buttons under it to go through it, for a long list worked with a pen.
pub fn list_with_buttons<R>(ui: &mut Ui, id: &str, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let key = ui.scope_id().with(("scroll_to", id));
    let mut area = ScrollArea::vertical().id_salt(id).max_height((height - FOOTER - gap::XS).max(40.0)).auto_shrink([false, true]);
    if let Some(to) = ui.data_mut(|d| d.remove_temp::<f32>(key)) {
        area = area.vertical_scroll_offset(to);
    }
    let out = area.show(ui, add);
    let (at, end) = (out.state.clamped_offset().y, (out.content_size.y - out.inner_rect.height()).max(0.0));
    if end <= 1.0 {
        return out.inner;
    }
    let page = out.inner_rect.height() * PAGE;
    let (up, down) = (at > 0.5, at < end - 0.5);
    let ways = [
        (Icon::Top, "To the top", up, 0.0),
        (Icon::Up, "Scroll up", up, (at - page).max(0.0)),
        (Icon::Down, "Scroll down", down, (at + page).min(end)),
        (Icon::Bottom, "To the end", down, end),
    ];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap::XS;
        for (icon, name, on, to) in ways {
            let why = if to < at || !up { "Already at the top" } else { "Already at the end" };
            if Button::icon(icon, name).on_if(on).why_off(why).show(ui).clicked() {
                ui.data_mut(|d| d.insert_temp(key, to));
                ui.ctx().request_repaint();
            }
        }
        ui.label(RichText::new(format!("{:.0}%", at / end * 100.0)).size(SMALL).color(TEXT_MUTED));
    });
    out.inner
}
