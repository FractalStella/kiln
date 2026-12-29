//! What egui gets from Kiln: spacing, densities, fonts, numbers, and panels that let a picture through.
mod common;

use common::{frame, kiln, sources};
use egui::{FontFamily, FontId};
use kiln_look::colours::*;
use kiln_look::sizes::{CONTROL, gap, text};
use kiln_look::{Density, fonts, see_through};

#[test]
fn the_usual_density_has_the_sizes_of_the_guide() {
    let style = kiln().global_style();
    assert_eq!(style.spacing.item_spacing, egui::vec2(gap::M, gap::S));
    assert_eq!(style.spacing.interact_size.y, CONTROL);
    assert_eq!(style.interaction.tooltip_delay, 0.5);
}

#[test]
fn each_density_has_more_room_than_the_one_before() {
    let ctx = kiln();
    assert_eq!(Density::of(&ctx), Density::Comfortable);
    let sizes = Density::ALL.map(|density| {
        density.apply(&ctx);
        assert_eq!(Density::of(&ctx), density);
        let spacing = ctx.global_style().spacing.clone();
        (spacing.interact_size.y, spacing.item_spacing.x, spacing.button_padding.x)
    });
    assert!(sizes.windows(2).all(|pair| pair[0].0 < pair[1].0 && pair[0].1 < pair[1].1 && pair[0].2 < pair[1].2), "{sizes:?}");
    // A second window opens with the density in use.
    kiln_look::apply(&ctx);
    assert_eq!(ctx.global_style().spacing.interact_size.y, sizes[2].0);
}

#[test]
fn a_list_keeps_its_width_when_its_scroll_bar_shows() {
    let scroll = kiln().global_style().spacing.scroll;
    assert_eq!(scroll.floating_allocated_width, 0.0);
    assert!(scroll.content_margin.right as f32 >= scroll.bar_width + scroll.bar_inner_margin);
}

#[test]
fn a_number_is_never_minus_zero() {
    let style = kiln().global_style();
    let write = |value: f64| style.number_formatter.format(value, 2..=2);
    assert_eq!([write(-0.001), write(0.0), write(-0.01)].map(|text| text.replace('\u{2212}', "-")), ["0.00", "0.00", "-0.01"]);
}

#[test]
fn panels_let_a_picture_through_only_while_there_is_one() {
    let ctx = kiln();
    assert_eq!((see_through::fill(&ctx, DOCK), ctx.global_style().visuals.panel_fill), (DOCK, DOCK));
    see_through::set(&ctx, true);
    let fill = ctx.global_style().visuals.panel_fill;
    assert!(see_through::is_on(&ctx) && fill == see_through::fill(&ctx, DOCK) && fill.a() == CHROME_ALPHA);
    assert_eq!(ctx.global_style().visuals.window_fill, DOCK, "what floats stays solid");
    see_through::set(&ctx, false);
    assert_eq!(ctx.global_style().visuals.panel_fill, DOCK);
}

#[test]
fn egui_paints_nothing_in_its_own_greys() {
    let ctx = kiln();
    // A colour of egui's own look is a grey; none of Kiln's surfaces is.
    let v = &ctx.global_style().visuals;
    let widgets = [&v.widgets.noninteractive, &v.widgets.inactive, &v.widgets.hovered, &v.widgets.active, &v.widgets.open];
    let fills = widgets.iter().flat_map(|w| [w.bg_fill, w.weak_bg_fill]);
    let others =
        [v.panel_fill, v.window_fill, v.extreme_bg_color, v.faint_bg_color, v.code.bg_color, v.text_edit_bg_color(), v.selection.bg_fill];
    for colour in fills.chain(others) {
        assert!(colour.r() != colour.g() || colour.g() != colour.b(), "{colour:?}");
    }
}

/// Every family Kiln uses.
fn families() -> [FontFamily; 5] {
    [FontFamily::Proportional, FontFamily::Monospace, fonts::medium(), fonts::display(), fonts::logo()]
}

#[test]
fn every_family_has_letters_accents_symbols_and_emoji() {
    for ligatures in [true, false] {
        let ctx = kiln();
        fonts::load(&ctx, ligatures);
        frame(&ctx, |_| {});
        for family in families() {
            let font = FontId::new(text::BODY, family);
            for letter in "Kiln é ß Ж λ … × → ✓ 🎲 «»€".chars() {
                assert!(ctx.fonts_mut(|fonts| fonts.has_glyph(&font, letter)), "{letter} in {font:?}");
            }
        }
    }
}

#[test]
fn ligatures_can_be_switched_off() {
    let width = |ligatures| {
        let ctx = kiln();
        fonts::load(&ctx, ligatures);
        let mut glyphs = Vec::new();
        frame(&ctx, |ui| {
            let galley = ui.painter().layout_no_wrap("a => b != c".into(), FontId::monospace(text::BODY), TEXT);
            glyphs = galley.rows[0].glyphs.iter().map(|glyph| glyph.uv_rect.min).collect();
        });
        glyphs
    };
    assert_ne!(width(true), width(false));
}

#[test]
fn every_sign_in_the_code_can_be_drawn() {
    let ctx = kiln();
    let font = FontId::proportional(text::BODY);
    let mut missing = std::collections::BTreeSet::new();
    for (_, code) in sources() {
        // What stands between two quotes; a comment may have any sign.
        let lines = code.lines().filter(|line| !line.trim_start().starts_with("//"));
        for written in lines.flat_map(|line| line.split('"').skip(1).step_by(2)) {
            let shown = |c: &char| !c.is_ascii() && !c.is_control() && !matches!(c, '\u{fe0f}' | '\u{200d}');
            missing.extend(written.chars().filter(shown).filter(|c| !ctx.fonts_mut(|fonts| fonts.has_glyph(&font, *c))));
        }
    }
    assert!(missing.is_empty(), "these would show as empty boxes: {missing:?}");
}
