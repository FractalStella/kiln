use super::*;

/// Space between a label and the key caps of its shortcut.
const KEYS_GAP: f32 = SPACE_L;

/// The width a shortcut adds after a label: the gap and its key caps, or nothing.
pub(super) fn keys_room(p: &egui::Painter, keys: &str) -> f32 {
    if keys.is_empty() { 0.0 } else { KEYS_GAP + crate::theme::keycaps_width(p, keys) }
}

/// The ordinary button of every dialog and panel: with an icon and colour when its label says what it does, a plain egui button otherwise.
pub fn btn(ui: &mut egui::Ui, text: &str) -> egui::Response {
    btn_wide(ui, text, 0.0)
}

/// `btn` that is at least `min_width` wide, so a stack of buttons lines up.
/// A shortcut at the end of `text` ("Duplicate   Ctrl+D") is drawn as key caps on the right, not as part of the label.
pub fn btn_wide(ui: &mut egui::Ui, text: &str, min_width: f32) -> egui::Response {
    let (text, keys) = crate::theme::split_keys(text);
    let id = if destroys(text) { "delete" } else { infer_glyph(text) };
    if id.is_empty() || text.chars().count() > 30 {
        let b = crate::theme::kit::Button::new(text);
        // shortcut_text("") still adds a spacer and widens the button: only give it a real shortcut.
        let b = if keys.is_empty() { b } else { b.shortcut_text(keys) };
        return ui.add(b.min_size(vec2(min_width, 0.0)));
    }
    btn_drawn(ui, id, glyph_tint(id), text, keys, min_width)
}

/// `btn` with the icon and its colour named, for a label the icon cannot be read from ("New to making games?").
pub fn btn_icon(ui: &mut egui::Ui, id: &str, tint: Color32, text: &str) -> egui::Response {
    let (text, keys) = crate::theme::split_keys(text);
    btn_drawn(ui, id, tint, text, keys, 0.0)
}

/// `btn_icon` at least `min_width` wide, so a row of buttons shares the width evenly.
pub fn btn_icon_wide(ui: &mut egui::Ui, id: &str, tint: Color32, text: &str, min_width: f32) -> egui::Response {
    btn_drawn(ui, id, tint, text, "", min_width)
}

fn btn_drawn(ui: &mut egui::Ui, id: &str, tint: Color32, text: &str, keys: &str, min_width: f32) -> egui::Response {
    let shown: &str = if id == "plus" { text.trim_start_matches('+').trim_start() } else { text };
    let pad = ui.spacing().button_padding;
    let gal = egui::WidgetText::from(shown).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let size = vec2(
        (gal.size().x + 22.0 + keys_room(ui.painter(), keys) + pad.x * 2.0).max(min_width),
        (gal.size().y + pad.y * 2.0).max(ui.spacing().interact_size.y),
    );
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let visuals = ui.style().interact(&resp).clone();
    let p = ui.painter();
    let slack = ((rect.width() - (gal.size().x + 22.0 + keys_room(p, keys) + pad.x * 2.0)) / 2.0).max(0.0);
    p.rect_filled(rect.expand(visuals.expansion), visuals.corner_radius, visuals.weak_bg_fill);
    p.rect_stroke(rect.expand(visuals.expansion), visuals.corner_radius, visuals.bg_stroke, StrokeKind::Inside);
    let on = ui.is_enabled();
    glyph(p, id, pos2(rect.min.x + slack + pad.x + 9.0, rect.center().y), if on { tint } else { a(tint, 70) });
    let text_pos = pos2(rect.min.x + slack + pad.x + 22.0, rect.center().y - gal.size().y / 2.0);
    p.galley(text_pos, gal, visuals.text_color());
    if !keys.is_empty() {
        // TEXT_SECONDARY, not TEXT_MUTED: small muted text on the button fill is under 4.5:1 (design.md, Colours).
        crate::theme::keycaps(p, pos2(rect.max.x - slack - pad.x, rect.center().y), keys, if on { TEXT_SECONDARY } else { TEXT_MUTED });
    }
    resp
}

// A kit button that can be off: greyed out, and its disabled tooltip still shows.
// sbtn_on (spacing.rs) is the plain small egui button for dense rows; this one has the kit look.
pub fn btn_if(ui: &mut egui::Ui, enabled: bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| btn_any(ui, text)).inner
}

/// `btn` for anything that can become button text: plain text gets its icon, styled text stays as styled.
/// Styled text that removes something or ends in a shortcut (`danger("Delete   Del")`) goes to `btn` as plain text:
/// the red icon marks it, and red text on the button fill would be unreadable (QA-0052).
pub fn btn_any(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    match text.into() {
        egui::WidgetText::Text(plain) => btn(ui, &plain),
        other => {
            let plain = other.text().to_string();
            let (label, keys) = crate::theme::split_keys(&plain);
            if destroys(label) || !keys.is_empty() { btn(ui, &plain) } else { ui.add(super::kit::Button::new(other)) }
        }
    }
}
