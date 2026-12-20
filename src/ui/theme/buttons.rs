use super::*;

/// Space between a label and the key caps of its shortcut.
const KEYS_GAP: f32 = SPACE_L;

/// The width a shortcut adds after a label: the gap and its key caps, or nothing.
pub(super) fn keys_room(p: &egui::Painter, keys: &str) -> f32 {
    if keys.is_empty() { 0.0 } else { KEYS_GAP + crate::theme::keycaps_width(p, keys) }
}

/// An entry of the editor's right-click menu: icon, label and the shortcut on the right. Greyed when it does not apply.
pub fn editor_entry(ui: &mut egui::Ui, glyph_id: &str, label: &str, keys: &str, enabled: bool) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::proportional(crate::theme::text::BODY),
        if enabled { TEXT } else { a(TEXT, 90) },
    );
    let keys_w = if crate::theme::is_shortcut(keys) {
        keys_room(ui.painter(), keys)
    } else if keys.is_empty() {
        0.0
    } else {
        KEYS_GAP + ui.painter().layout_no_wrap(keys.to_string(), FontId::proportional(crate::theme::text::SMALL), TEXT_MUTED).size().x
    };
    let content = 30.0 + gal.size().x + keys_w + 10.0;
    let (rect, resp) =
        ui.allocate_exact_size(vec2(content.max(260.0), 24.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let p = ui.painter();
    if resp.hovered() && enabled {
        p.rect_filled(rect, 4.0, CONTROL);
    }
    let tint = glyph_tint(glyph_id);
    glyph(p, glyph_id, rect.left_center() + vec2(14.0, 0.0), if enabled { tint } else { a(tint, 60) });
    p.galley(pos2(rect.min.x + 30.0, rect.center().y - gal.size().y / 2.0), gal, TEXT);
    let ink = if enabled { TEXT_SECONDARY } else { TEXT_MUTED };
    if crate::theme::is_shortcut(keys) {
        crate::theme::keycaps(p, pos2(rect.max.x - SPACE_M, rect.center().y), keys, ink);
    } else if !keys.is_empty() {
        // Words in it ("F12  or  Ctrl+click") would look like keys as caps: plain text instead.
        p.text(
            pos2(rect.max.x - SPACE_M, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            keys,
            FontId::proportional(crate::theme::text::SMALL),
            ink,
        );
    }
    resp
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
        let b = egui::Button::new(text);
        // shortcut_text("") still adds a spacer and widens the button: only give it a real shortcut.
        let b = if keys.is_empty() { b } else { b.shortcut_text(keys) };
        crate::ui::usage::seen(ui, text);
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
    crate::ui::usage::seen(ui, text);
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
            if destroys(label) || !keys.is_empty() { btn(ui, &plain) } else { ui.button(other) }
        }
    }
}

/// A menu entry with its icon and colour, drawn from the label: Open is blue, Save green, Delete red.
/// A shortcut at the end of `text` ("Paste   Ctrl+V") is drawn as key caps on the right.
pub fn menu_item(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let (label, _) = crate::theme::split_keys(text);
    let id = if destroys(label) { "delete" } else { infer_glyph(label) };
    let tint = if id.is_empty() { a(TEXT_MUTED, 90) } else { glyph_tint(id) };
    menu_item_icon(ui, id, tint, text)
}

/// `menu_item` with the icon and its colour named, for labels the icon cannot be read from ("Clip to layer below").
pub fn menu_item_icon(ui: &mut egui::Ui, id: &str, tint: Color32, text: &str) -> egui::Response {
    let (text, keys) = crate::theme::split_keys(text);
    let body = FontId::proportional(crate::theme::text::BODY);
    let content = ui.painter().layout_no_wrap(text.to_string(), body.clone(), TEXT).size().x + 40.0 + keys_room(ui.painter(), keys);
    // Content width only: a justified menu layout stretches it to the menu, and a popup never grows to the screen.
    let (rect, resp) = ui.allocate_exact_size(vec2(content, 24.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    crate::ui::usage::seen(ui, text);
    let on = ui.is_enabled();
    let p = ui.painter();
    if resp.hovered() && on {
        p.rect_filled(rect, 4.0, CONTROL);
    }
    if id.is_empty() {
        p.circle_filled(rect.left_center() + vec2(14.0, 0.0), 2.0, tint);
    } else {
        glyph(p, id, rect.left_center() + vec2(14.0, 0.0), if on { tint } else { a(tint, 70) });
    }
    // Red text on the hover fill is too faint (DANGER on CONTROL is 2.8:1): the red icon keeps the warning.
    let ink = if destroys(text) && !(resp.hovered() && on) { DANGER } else { TEXT };
    let gal = p.layout_no_wrap(text.to_string(), body, if on { ink } else { a(ink, 110) });
    p.galley(pos2(rect.min.x + 30.0, rect.center().y - gal.size().y / 2.0), gal, ink);
    if !keys.is_empty() {
        let caps = if resp.hovered() && on { TEXT_SECONDARY } else { TEXT_MUTED };
        crate::theme::keycaps(p, pos2(rect.max.x - SPACE_M, rect.center().y), keys, if on { caps } else { a(TEXT_MUTED, 110) });
    }
    resp
}
