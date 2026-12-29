//! Places that scroll.
use crate::{Button, by_hand};
use egui::{Id, Margin, Rect, RichText, ScrollArea, Sense, Ui, Vec2};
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

/// The bar of a view that scrolls itself (a timeline), drawn like the bars egui draws. `seen` of `all` is in view, from
/// `at` on; it lies along the longer side of `rect`. True when it moved `at`.
pub fn bar(ui: &Ui, id: Id, rect: Rect, name: &str, at: &mut f32, seen: f32, all: f32) -> bool {
    let along = usize::from(rect.height() > rect.width());
    let most = (all - seen).max(0.0);
    let before = *at;
    *at = at.min(most).max(0.0);
    let length = rect.size()[along];
    let style = ui.spacing().scroll;
    let share = if all > 0.0 { (seen / all).min(1.0) } else { 1.0 };
    let handle_length = (length * share).max(style.handle_min_length).min(length);
    let room = length - handle_length;
    let mut handle = rect;
    handle.min[along] += if most > 0.0 { *at / most * room } else { 0.0 };
    handle.max[along] = handle.min[along] + handle_length;
    let track = by_hand::at(ui, rect, id, Sense::click_and_drag(), name);
    let went: Vec2 = track.drag_delta();
    if track.dragged() && room > 0.0 {
        *at = (*at + went[along] / room * most).min(most).max(0.0);
    } else if track.clicked()
        && let Some(press) = track.interact_pointer_pos()
    {
        // A click beside the handle goes one view on, or back.
        if press[along] < handle.min[along] {
            *at = (*at - seen).max(0.0);
        } else if press[along] > handle.max[along] {
            *at = (*at + seen).min(most);
        }
    }
    let widgets = &ui.visuals().widgets;
    let over = track.hovered() && ui.input(|i| i.pointer.latest_pos().is_some_and(|p| handle.contains(p)));
    let look = match (track.is_pointer_button_down_on(), over) {
        (true, _) => &widgets.active,
        (_, true) => &widgets.hovered,
        _ => &widgets.inactive,
    };
    let ground = if track.hovered() || track.dragged() { style.interact_background_opacity } else { style.active_background_opacity };
    ui.painter().rect_filled(rect, look.corner_radius, ui.visuals().extreme_bg_color.gamma_multiply(ground));
    ui.painter().rect_filled(handle, look.corner_radius, look.bg_fill);
    *at != before
}
