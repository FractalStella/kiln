//! Kiln's look for egui itself: what egui draws on its own (text, scroll bars, selections) gets Kiln's colours and sizes.
use crate::colours::*;
use crate::sizes::{BORDER, FOCUS_RING, ROUND, TOOLTIP_DELAY, gap, text};
use crate::states::{OFF_ALPHA, State};
use crate::{Density, fonts, see_through};
use egui::epaint::Shadow;
use egui::style::{NumberFormatter, ScrollStyle, WidgetVisuals};
use egui::{Color32, Context, CornerRadius, FontFamily, FontId, Frame, Margin, Stroke, Style, TextStyle, Theme, Visuals};

/// Gives egui Kiln's look. Call it once, when a window opens.
pub fn apply(ctx: &Context) {
    fonts::load(ctx, true);
    ctx.set_theme(Theme::Dark);
    // Asked before the style is open: egui holds it, and asking then would wait for ever.
    let (panel, density) = (see_through::fill(ctx, DOCK), Density::of(ctx));
    ctx.all_styles_mut(|style| {
        texts(style);
        spacing(style);
        behaviour(style);
        visuals(&mut style.visuals);
        style.visuals.panel_fill = panel;
        density.set(style);
    });
}

/// A card: a panel's colour, a thin edge and a soft shadow.
pub fn card() -> Frame {
    Frame::new()
        .fill(DOCK)
        .inner_margin(Margin::same(10))
        .outer_margin(Margin::same(4))
        .corner_radius(ROUND)
        .stroke(Stroke::new(BORDER, faded(TEXT, 34)))
        .shadow(card_shadow())
}

/// The shadow under a card or a panel that floats.
pub fn card_shadow() -> Shadow {
    Shadow { offset: [0, 4], blur: 16, spread: 0, color: faded(SHADOW, 100) }
}

/// The font of each kind of text.
fn texts(style: &mut Style) {
    style.text_styles = [
        (TextStyle::Heading, FontId::new(text::BODY, fonts::medium())),
        (TextStyle::Body, FontId::new(text::BODY, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(text::BODY, fonts::medium())),
        (TextStyle::Small, FontId::new(text::SMALL, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(text::BODY, FontFamily::Monospace)),
    ]
    .into();
    style.number_formatter = NumberFormatter::new(|value, decimals| {
        let written = egui::emath::format_with_decimals_in_range(value, decimals);
        // "-0.00" is zero.
        match written.strip_prefix(['-', '\u{2212}']) {
            Some(rest) if rest.chars().all(|c| matches!(c, '0' | '.')) => rest.to_string(),
            _ => written,
        }
    });
}

/// The room egui keeps, but for what the density decides.
fn spacing(style: &mut Style) {
    let spacing = &mut style.spacing;
    spacing.icon_width = 15.0;
    spacing.icon_width_inner = 10.0;
    spacing.slider_width = 160.0;
    spacing.combo_height = 320.0;
    spacing.indent = gap::XL;
    spacing.menu_margin = Margin::same(6);
    spacing.window_margin = Margin::same(gap::L as i8);
    // The bar lies in a margin that is always there, so a list keeps its width when it grows past its room.
    let (bar_width, bar_inner_margin, bar_outer_margin) = (10.0, 3.0, 1.0);
    spacing.scroll = ScrollStyle {
        floating: true,
        bar_width,
        floating_width: bar_width,
        floating_allocated_width: 0.0,
        bar_inner_margin,
        bar_outer_margin,
        content_margin: Margin { right: (bar_width + bar_inner_margin + bar_outer_margin) as i8, ..Margin::ZERO },
        handle_min_length: 28.0,
        foreground_color: false,
        dormant_background_opacity: 0.5,
        active_background_opacity: 0.8,
        interact_background_opacity: 1.0,
        dormant_handle_opacity: 1.0,
        active_handle_opacity: 1.0,
        interact_handle_opacity: 1.0,
        ..spacing.scroll
    };
}

/// How easy things are to grab, and how long egui waits.
fn behaviour(style: &mut Style) {
    style.animation_time = 0.15;
    let interaction = &mut style.interaction;
    interaction.interact_radius = 8.0;
    interaction.resize_grab_radius_side = 8.0;
    interaction.resize_grab_radius_corner = 14.0;
    interaction.tooltip_delay = TOOLTIP_DELAY;
    interaction.selectable_labels = false;
}

/// The colours of what egui draws, in the same states as `crate::states`.
fn visuals(v: &mut Visuals) {
    *v = Visuals::dark();
    v.window_fill = DOCK;
    v.extreme_bg_color = BAR;
    v.text_edit_bg_color = Some(FIELD);
    v.faint_bg_color = BAR;
    v.code.bg_color = BAR;
    v.window_stroke = Stroke::new(BORDER, SEPARATOR);
    v.window_corner_radius = CornerRadius::from(ROUND);
    v.menu_corner_radius = CornerRadius::same(3);
    v.window_shadow = Shadow { offset: [0, 12], blur: 32, spread: 0, color: faded(SHADOW, 120) };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: faded(SHADOW, 110) };
    v.hyperlink_color = INFO;
    v.warn_fg_color = WARNING;
    v.error_fg_color = DANGER;
    v.weak_text_color = Some(TEXT_MUTED);
    v.disabled_alpha = OFF_ALPHA;
    v.text_cursor.stroke = Stroke::new(2.0, ACCENT);
    v.selection.bg_fill = SELECTED;
    v.selection.stroke = Stroke::new(FOCUS_RING, TEXT);
    let set = |to: &mut WidgetVisuals, fill: Color32, edge: Stroke, ink: Stroke| {
        to.bg_fill = fill;
        to.weak_bg_fill = fill;
        to.bg_stroke = edge;
        to.fg_stroke = ink;
        to.corner_radius = CornerRadius::from(ROUND);
        to.expansion = 0.0;
    };
    let w = &mut v.widgets;
    set(&mut w.noninteractive, DOCK, Stroke::new(BORDER, SEPARATOR), Stroke::new(1.0, TEXT_SECONDARY));
    // No edge here: egui would give it to fields and numbers too. A button draws its own (`states::control_edge`).
    set(&mut w.inactive, State::Rest.control_fill(), Stroke::NONE, Stroke::new(1.0, TEXT));
    set(&mut w.hovered, State::Hover.control_fill(), Stroke::NONE, Stroke::new(1.5, TEXT));
    // Pressed and key focus share egui's active look: this edge is the focus ring of what egui draws itself.
    set(&mut w.active, State::Pressed.control_fill(), Stroke::new(FOCUS_RING, TEXT), Stroke::new(1.5, TEXT));
    set(&mut w.open, State::Selected.control_fill(), Stroke::NONE, Stroke::new(1.0, TEXT));
}
