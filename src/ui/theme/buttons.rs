//! Buttons by the job they do, and the entries of a menu (until `ui::menu`, docs/refactor.md 2.4).
use super::*;

/// Space between a label and the key caps of its shortcut.
const KEYS_GAP: f32 = SPACE_L;

/// The width a shortcut adds after a label: the gap and its key caps, or nothing.
pub(super) fn keys_room(p: &egui::Painter, keys: &str) -> f32 {
    if keys.is_empty() { 0.0 } else { KEYS_GAP + crate::theme::keycaps_width(p, keys) }
}

/// An entry of the editor's right-click menu: icon (none for an empty id), label and the shortcut on the right. Greyed when it does not apply.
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
    look::row(p, rect, look::State::row(false, resp.hovered() && enabled));
    let tint = glyph_tint(glyph_id);
    if !glyph_id.is_empty() {
        glyph(p, glyph_id, rect.left_center() + vec2(14.0, 0.0), if enabled { tint } else { a(tint, 60) });
    }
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

/// What a button is for. That decides its look: a screen never picks a button's colour or height.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    /// The one filled button of a screen.
    Main,
    /// A button with a fill at rest.
    Normal,
    /// Bare until hovered or chosen: bars, side actions, Cancel beside a main button.
    Quiet,
}

/// Room between a button's edge and what is on it, and between its icon and its label.
const PAD: f32 = size::GAP_M;
const ICON_GAP: f32 = size::GAP_S;

/// What is on a drawn button. `text` may end in a shortcut ("Duplicate  Ctrl+D", drawn as key caps) or in "▾" (it
/// opens a list, drawn as the kit's arrow).
struct Face<'a> {
    icon: &'a str,
    /// The icon's own colour; none takes the label's.
    tint: Option<Color32>,
    text: &'a str,
    min_width: f32,
    /// Names a button that is only an icon.
    tip: &'a str,
}

/// `text` without the arrow at its end, and whether it had one. An arrow alone stays: it is the whole label.
pub(super) fn split_arrow(text: &str) -> (&str, bool) {
    match text.trim_end().strip_suffix(['▾', '▼']).map(str::trim_end) {
        Some(t) if !t.is_empty() => (t, true),
        _ => (text, false),
    }
}

/// Every button with an icon, a main or a quiet look is drawn here: one height, one font, everything on one line.
fn drawn(ui: &mut egui::Ui, job: Job, selected: bool, face: Face) -> egui::Response {
    let (text, arrow) = split_arrow(face.text);
    let (text, keys) = crate::theme::split_keys(text);
    let shown = if face.icon == "plus" { text.trim_start_matches('+').trim_start() } else { text };
    let font = egui::TextStyle::Button.resolve(ui.style());
    let gal = ui.painter().layout_no_wrap(shown.to_string(), font, Color32::PLACEHOLDER);
    let icon_w = match (face.icon.is_empty(), shown.is_empty()) {
        (true, _) => 0.0,
        (false, true) => size::ICON,
        (false, false) => size::ICON + ICON_GAP,
    };
    let arrow_w = if arrow { ICON_GAP + size::BADGE } else { 0.0 };
    let content = icon_w + gal.size().x + keys_room(ui.painter(), keys) + arrow_w;
    // An icon alone is as wide as every other icon button.
    let bare = shown.is_empty() && !arrow && keys.is_empty();
    let natural = if bare { size::ICON_BUTTON } else { content + 2.0 * PAD };
    let area = vec2(natural.max(face.min_width), ui.spacing().interact_size.y);
    let name = if text.is_empty() { face.tip } else { text };
    let (rect, resp) = if job == Job::Quiet {
        kit::hand_drawn_selected(ui, area, egui::Sense::click(), name, selected)
    } else {
        kit::hand_drawn(ui, area, egui::Sense::click(), name)
    };
    let state = look::State::of(&resp, selected);
    let p = ui.painter();
    match job {
        Job::Main => look::main(p, rect, state),
        Job::Normal => look::control(p, rect, state),
        Job::Quiet => look::choice(p, rect, state),
    }
    focus_ring(ui, &resp);
    let ink = match job {
        Job::Main => TEXT_ON_ACCENT,
        Job::Normal if state == look::State::Rest => TEXT,
        // Red text on the hover fill is only just readable: there the red icon alone keeps the warning.
        Job::Quiet if destroys(text) && state == look::State::Rest => DANGER,
        _ => state.ink(),
    };
    let mut x = rect.center().x - content / 2.0;
    let y = rect.center().y;
    if !face.icon.is_empty() {
        let tint = if state == look::State::Off { ink } else { face.tint.unwrap_or(ink) };
        glyph(p, face.icon, pos2(x + size::ICON / 2.0, y), tint);
        x += icon_w;
    }
    let text_w = gal.size().x;
    p.galley(pos2(x, y - gal.size().y / 2.0), gal, ink);
    x += text_w;
    if arrow {
        glyph_sized(p, "down", pos2(x + ICON_GAP + size::BADGE / 2.0, y), ink, size::BADGE);
    }
    if !keys.is_empty() {
        // TEXT_SECONDARY, not TEXT_MUTED: small muted text on the button fill is under 4.5:1 (design.md, Colours).
        let caps = if state == look::State::Off { TEXT_MUTED } else { TEXT_SECONDARY };
        crate::theme::keycaps(p, pos2(rect.center().x + content / 2.0, y), keys, caps);
    }
    resp
}

/// The tip of a button, when it has one.
fn with_tip(resp: egui::Response, tip: &str) -> egui::Response {
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// The icon a label asks for: a red bin when it removes something.
fn icon_of(text: &str) -> &'static str {
    let (text, _) = crate::theme::split_keys(text);
    if destroys(text) { "delete" } else { infer_glyph(text) }
}

/// The longest label drawn on one line; a longer one goes to `kit::Button`, which wraps where room is short.
const ONE_LINE: usize = 30;

/// The ordinary button of every dialog and panel, with an icon when its label says what it does.
/// A shortcut at the end of `text` ("Duplicate   Ctrl+D") is drawn as key caps on the right, not as part of the label.
pub fn btn(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let (label, keys) = crate::theme::split_keys(text);
    let id = icon_of(text);
    if id.is_empty() || label.chars().count() > ONE_LINE {
        let b = kit::Button::new(label);
        // shortcut_text("") still adds a spacer and widens the button: only give it a real shortcut.
        return ui.add(if keys.is_empty() { b } else { b.shortcut_text(keys) });
    }
    btn_icon(ui, id, glyph_tint(id), text)
}

/// `btn` with the icon and its colour named, for a label the icon cannot be read from ("New to making games?").
pub fn btn_icon(ui: &mut egui::Ui, id: &str, tint: Color32, text: &str) -> egui::Response {
    btn_icon_wide(ui, id, tint, text, 0.0)
}

/// `btn_icon` at least `min_width` wide, so a row or stack of buttons shares the width evenly.
pub fn btn_icon_wide(ui: &mut egui::Ui, id: &str, tint: Color32, text: &str, min_width: f32) -> egui::Response {
    drawn(ui, Job::Normal, false, Face { icon: id, tint: Some(tint), text, min_width, tip: "" })
}

/// `btn` that can be off: greyed out, and its disabled tooltip still shows.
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
            if destroys(label) || !keys.is_empty() { btn(ui, &plain) } else { ui.add(kit::Button::new(other)) }
        }
    }
}

/// `btn` without an inferred icon, for dense rows. Old name: new code uses `btn`.
pub fn sbtn(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add(kit::Button::new(text))
}

/// `sbtn` with less room at its ends, for one or two characters. Old name: new code uses `icon_btn`.
// Never wrap this in ui.scope: a scope takes the rest of the row, so horizontal_wrapped rows stop wrapping.
pub fn small(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    let padding = ui.spacing().button_padding.x;
    ui.spacing_mut().button_padding.x = size::GAP_S;
    let response = ui.add(kit::Button::new(text).min_size(vec2(size::CONTROL, 0.0)));
    ui.spacing_mut().button_padding.x = padding;
    response
}

/// The one filled button of a screen or dialog: its main action. An empty `id` takes the icon from the label.
pub fn primary_button(ui: &mut egui::Ui, id: &str, text: &str, tip: &str) -> egui::Response {
    let icon = if id.is_empty() { infer_glyph(text) } else { id };
    with_tip(drawn(ui, Job::Main, false, Face { icon, tint: None, text, min_width: 0.0, tip }), tip)
}

/// `primary_button` that can be off: say why with `on_disabled_hover_text`.
pub fn primary_button_if(ui: &mut egui::Ui, enabled: bool, id: &str, text: &str) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| primary_button(ui, id, text, "")).inner
}

/// A button without a fill at rest, for what stands beside the main action.
pub fn quiet_button(ui: &mut egui::Ui, text: &str, tip: &str) -> egui::Response {
    let id = icon_of(text);
    let resp = if text.chars().count() > ONE_LINE {
        ui.add(kit::Button::new(text).frame_when_inactive(false))
    } else {
        drawn(ui, Job::Quiet, false, Face { icon: id, tint: Some(glyph_tint(id)), text, min_width: 0.0, tip })
    };
    with_tip(resp, tip)
}

/// A quiet button of a bar with its icon named, that can be the chosen one. With no `text` it is the icon alone.
pub fn icon_text_button(ui: &mut egui::Ui, id: &str, text: &str, selected: bool, tip: &str) -> egui::Response {
    with_tip(drawn(ui, Job::Quiet, selected, Face { icon: id, tint: None, text, min_width: 0.0, tip }), tip)
}

/// An icon button that draws its own symbol, for what has no glyph: `draw` gets the middle and the ink. `selected`
/// lights it, for one that is on.
pub fn symbol_button(ui: &mut egui::Ui, selected: bool, name: &str, draw: impl FnOnce(&Painter, Pos2, Color32)) -> egui::Response {
    let area = vec2(size::ICON_BUTTON, ui.spacing().interact_size.y);
    symbol_in(ui, area, selected, name, draw)
}

fn symbol_in(
    ui: &mut egui::Ui,
    area: egui::Vec2,
    selected: bool,
    name: &str,
    draw: impl FnOnce(&Painter, Pos2, Color32),
) -> egui::Response {
    let (rect, resp) = kit::hand_drawn_selected(ui, area, egui::Sense::click(), name, selected);
    let state = look::State::of(&resp, selected);
    look::choice(ui.painter(), rect, state);
    focus_ring(ui, &resp);
    draw(ui.painter(), rect.center(), state.tool_ink());
    resp
}

/// The colour of an icon that stands alone. What it does decides it, never the screen: red removes, stops or
/// records, green plays, the rest is neutral.
fn icon_ink(id: &str, ink: Color32) -> Color32 {
    match id {
        _ if ink == TEXT_MUTED => ink,
        "delete" | "stop" | "record" => DANGER,
        "play" => SUCCESS,
        _ => ink,
    }
}

/// A tool of a tool column or strip: the ember marks the one in use.
pub fn tool_button(ui: &mut egui::Ui, id: &str, selected: bool, title: &str, shortcut: &str, desc: &str) -> egui::Response {
    tool_button_drawn(ui, selected, title, shortcut, desc, |p, c, ink| {
        glyph(p, id, c, if id == "delete" { icon_ink(id, ink) } else { ink })
    })
}

/// `tool_button` that draws its own symbol.
pub fn tool_button_drawn(
    ui: &mut egui::Ui,
    selected: bool,
    title: &str,
    shortcut: &str,
    desc: &str,
    draw: impl FnOnce(&Painter, Pos2, Color32),
) -> egui::Response {
    let resp = symbol_in(ui, vec2(size::TOOL_BUTTON, size::TOOL_BUTTON_H), selected, title, draw);
    steady_tip(resp, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(title).font(FontId::new(crate::theme::text::BODY, semibold())).color(TEXT));
            if !shortcut.is_empty() {
                ui.label(egui::RichText::new(shortcut).monospace().color(TEXT_MUTED));
            }
        });
        if !desc.is_empty() {
            ui.label(egui::RichText::new(desc).small().color(TEXT_SECONDARY));
        }
    })
}

/// An icon that does something at once (close, add, delete). `tip` says what, and names it.
pub fn icon_btn(ui: &mut egui::Ui, id: &str, tip: &str) -> egui::Response {
    // An icon alone says nothing, so it always has a tip, which must open with a pen too (QA-0118); with no tip given
    // the icon's own name stands in.
    let tip = icon_tip(id, tip);
    let resp = symbol_button(ui, false, &tip, |p, c, ink| glyph(p, id, c, icon_ink(id, ink)));
    let resp = if resp.enabled() { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    steady_tip(resp, |ui| {
        ui.label(tip);
    })
}

/// `icon_btn` that can be off: greyed, with its tooltip still showing.
pub fn icon_btn_if(ui: &mut egui::Ui, enabled: bool, id: &str, tip: &str) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| icon_btn(ui, id, tip)).inner
}

/// An icon that switches a setting on or off in a bar or a row: lit in the ember while on. Flips `on` when clicked.
pub fn icon_toggle(ui: &mut egui::Ui, on: &mut bool, id: &str, tip: &str) -> egui::Response {
    let area = vec2(size::ICON_BUTTON, ui.spacing().interact_size.y);
    let (rect, mut resp) = ui.allocate_exact_size(area, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, tip));
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let state = look::State::of(&resp, *on);
    look::choice(ui.painter(), rect, state);
    focus_ring(ui, &resp);
    let resp = kit::finish(ui, resp);
    // Off is dimmer than a button's icon, so a row of them shows at a glance which are on.
    glyph(ui.painter(), id, rect.center(), if state == look::State::Rest { TEXT_MUTED } else { state.tool_ink() });
    with_tip(resp, tip)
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
    let on = ui.is_enabled();
    let p = ui.painter();
    look::row(p, rect, look::State::of(&resp, false));
    if id.is_empty() {
        p.circle_filled(rect.left_center() + vec2(14.0, 0.0), 2.0, tint);
    } else {
        glyph(p, id, rect.left_center() + vec2(14.0, 0.0), if on { tint } else { a(tint, 70) });
    }
    // Red text on the hover fill is only just readable: there the red icon alone keeps the warning.
    let ink = if destroys(text) && !(resp.hovered() && on) { DANGER } else { TEXT };
    let gal = p.layout_no_wrap(text.to_string(), body, if on { ink } else { a(ink, 110) });
    p.galley(pos2(rect.min.x + 30.0, rect.center().y - gal.size().y / 2.0), gal, ink);
    if !keys.is_empty() {
        let caps = if resp.hovered() && on { TEXT_SECONDARY } else { TEXT_MUTED };
        crate::theme::keycaps(p, pos2(rect.max.x - SPACE_M, rect.center().y), keys, if on { caps } else { a(TEXT_MUTED, 110) });
    }
    resp
}
