//! Buttons by the job they do, and the entries of a menu (until `ui::menu`, docs/refactor.md 2.4).
use super::*;

/// Space between a label and the key caps of its shortcut.
const KEYS_GAP: f32 = SPACE_L;

/// The width a shortcut adds after a label: the gap and its key caps, or nothing.
pub(super) fn keys_room(p: &egui::Painter, keys: &str) -> f32 {
    if keys.is_empty() { 0.0 } else { KEYS_GAP + crate::theme::keycaps_width(p, keys) }
}

/// What a button is for. That decides its look: a screen never picks a button's colour or height.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    /// The one filled button of a screen.
    Main,
    /// `Main` for what removes something for good.
    Danger,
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

/// How wide a button with an icon and this name is, for a place that must stay when the button is not there.
pub fn button_width(ui: &egui::Ui, text: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let name = ui.painter().layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER);
    size::ICON + ICON_GAP + name.size().x + 2.0 * PAD
}

/// Every button with an icon, a main or a quiet look is drawn here: one height, one font, everything on one line.
fn drawn(ui: &mut egui::Ui, job: Job, selected: bool, face: Face) -> egui::Response {
    let (text, arrow) = split_arrow(face.text);
    let (text, keys) = crate::theme::split_keys(text);
    let own = crate::ui::key_list::shown(keys);
    let keys = own.as_deref().unwrap_or(keys);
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
        Job::Danger => look::danger(p, rect, state),
        Job::Normal => look::control(p, rect, state),
        Job::Quiet => look::choice(p, rect, state),
    }
    focus_ring(ui, &resp);
    let ink = match job {
        Job::Main | Job::Danger if state != look::State::Off => TEXT_ON_ACCENT,
        Job::Normal if state == look::State::Rest => TEXT,
        // Red text on the hover fill is only just readable: there the red icon alone keeps the warning.
        Job::Quiet if destroys(text) && state == look::State::Rest => DANGER,
        _ => state.ink(),
    };
    let mut x = rect.center().x - content / 2.0;
    let y = rect.center().y;
    if !face.icon.is_empty() {
        let tint = if state == look::State::Off || matches!(job, Job::Main | Job::Danger) {
            ink
        } else if destroys(text) {
            DANGER
        } else {
            icon_ink(face.icon, ink)
        };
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
    if tip.is_empty() { resp } else { resp.on_hover_text(crate::ui::key_list::shown_tip(tip)) }
}

/// The longest label drawn on one line; a longer one goes to `kit::Button`, which wraps where room is short.
const ONE_LINE: usize = 30;

/// The ordinary button of every dialog and panel, with an icon when its label says what it does.
/// A shortcut at the end of `text` ("Duplicate   Ctrl+D") is drawn as key caps on the right, not as part of the label.
pub fn btn(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let (label, keys) = crate::theme::split_keys(text);
    let id = action_icon(text);
    if id.is_empty() || label.chars().count() > ONE_LINE {
        let own = crate::ui::key_list::shown(keys);
        let keys = own.as_deref().unwrap_or(keys);
        let b = kit::Button::new(label);
        // shortcut_text("") still adds a spacer and widens the button: only give it a real shortcut.
        return ui.add(if keys.is_empty() { b } else { b.shortcut_text(keys) });
    }
    btn_icon(ui, id, text)
}

/// `btn` with the icon and its colour named, for a label the icon cannot be read from ("New to making games?").
pub fn btn_icon(ui: &mut egui::Ui, id: &str, text: &str) -> egui::Response {
    btn_icon_wide(ui, id, text, 0.0)
}

/// `btn_icon` at least `min_width` wide, so a row or stack of buttons shares the width evenly.
pub fn btn_icon_wide(ui: &mut egui::Ui, id: &str, text: &str, min_width: f32) -> egui::Response {
    drawn(ui, Job::Normal, false, Face { icon: id, text, min_width, tip: "" })
}

/// `btn` that can be off: greyed out, and its disabled tooltip still shows.
pub fn btn_if(ui: &mut egui::Ui, enabled: bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    // Not in a child `Ui` of its own: in a row that wraps, that child would get only what is left of the line.
    ui.add_enabled(enabled, |ui: &mut egui::Ui| btn_any(ui, text))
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
    let icon = if id.is_empty() { action_icon(text) } else { id };
    with_tip(drawn(ui, Job::Main, false, Face { icon, text, min_width: 0.0, tip }), tip)
}

/// `primary_button` at least `min_width` wide, for one that stands in a column with `btn_icon_wide`.
pub fn primary_button_wide(ui: &mut egui::Ui, text: &str, tip: &str, min_width: f32) -> egui::Response {
    with_tip(drawn(ui, Job::Main, false, Face { icon: action_icon(text), text, min_width, tip }), tip)
}

/// `primary_button` as wide as the longest label it has shown, for one whose label changes while the user types: what
/// stands beside it stays in its place. One for each `ui`.
pub fn primary_button_steady(ui: &mut egui::Ui, id: &str, text: &str, tip: &str) -> egui::Response {
    let icon = if id.is_empty() { action_icon(text) } else { id };
    let key = ui.scope_id().with("steady_width");
    let min_width = kit::steady::width(ui, key, 0.0);
    let resp = drawn(ui, Job::Main, false, Face { icon, text, min_width, tip });
    kit::steady::keep(ui, key, resp.rect.width(), min_width);
    with_tip(resp, tip)
}

/// The filled button of a dialog whose main action removes something for good.
pub fn danger_button(ui: &mut egui::Ui, id: &str, text: &str, tip: &str) -> egui::Response {
    let icon = if id.is_empty() { action_icon(text) } else { id };
    with_tip(drawn(ui, Job::Danger, false, Face { icon, text, min_width: 0.0, tip }), tip)
}

/// `primary_button` that can be off: say why with `on_disabled_hover_text`.
pub fn primary_button_if(ui: &mut egui::Ui, enabled: bool, id: &str, text: &str) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| primary_button(ui, id, text, "")).inner
}

/// A button without a fill at rest, for what stands beside the main action.
pub fn quiet_button(ui: &mut egui::Ui, text: &str, tip: &str) -> egui::Response {
    let id = action_icon(text);
    let resp = if text.chars().count() > ONE_LINE {
        ui.add(kit::Button::new(text).frame_when_inactive(false))
    } else {
        drawn(ui, Job::Quiet, false, Face { icon: id, text, min_width: 0.0, tip })
    };
    with_tip(resp, tip)
}

/// A quiet button of a bar with its icon named, that can be the chosen one. With no `text` it is the icon alone.
pub fn icon_text_button(ui: &mut egui::Ui, id: &str, text: &str, selected: bool, tip: &str) -> egui::Response {
    with_tip(drawn(ui, Job::Quiet, selected, Face { icon: id, text, min_width: 0.0, tip }), tip)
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

/// The colour of an icon. What it does decides it, never the screen: red removes, stops or
/// records, green plays, the rest is neutral.
pub fn icon_ink(id: &str, ink: Color32) -> Color32 {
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
    let own = crate::ui::key_list::shown(shortcut);
    let shortcut = own.as_deref().unwrap_or(shortcut);
    let resp = symbol_in(ui, vec2(size::TOOL_BUTTON, size::TOOL_BUTTON_H), selected, title, draw);
    steady_tip(resp, |ui| crate::ui::tip::card(ui, title, shortcut, desc))
}

/// `tool_button` for the main tools of a strip, with its name under the icon. Only the icon takes the ember.
pub fn tool_tile(ui: &mut egui::Ui, id: &str, title: &str, selected: bool, shortcut: &str, desc: &str) -> egui::Response {
    let draw = |p: &egui::Painter, c: Pos2, ink: Color32| _ = glyph(p, id, c, icon_ink(id, ink));
    tile_of(ui, title, selected, (shortcut, desc), size::ICON, draw)
}
/// `tool_tile` with a picture in place of the icon, for tools that a picture of what they do tells apart better.
pub fn picture_tile(
    ui: &mut egui::Ui,
    picture: egui::load::SizedTexture,
    title: &str,
    selected: bool,
    shortcut: &str,
    desc: &str,
) -> egui::Response {
    let draw = |p: &egui::Painter, c: Pos2, _: Color32| {
        let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        p.image(picture.id, egui::Rect::from_center_size(c, picture.size), whole, super::NO_TINT);
    };
    tile_of(ui, title, selected, (shortcut, desc), picture.size.y, draw)
}
/// `draw` gets the middle of the place for the icon, `high` high, and its ink.
fn tile_of(
    ui: &mut egui::Ui,
    title: &str,
    selected: bool,
    (shortcut, desc): (&str, &str),
    high: f32,
    draw: impl FnOnce(&egui::Painter, Pos2, Color32),
) -> egui::Response {
    let font = egui::FontId::proportional(super::text::SMALL);
    let name = ui.painter().layout_no_wrap(title.to_owned(), font, Color32::PLACEHOLDER);
    let area = vec2((name.size().x + 2.0 * size::GAP_M).max(size::TOOL_TILE_W), size::TOOL_TILE_H);
    let (rect, resp) = kit::hand_drawn_selected(ui, area, egui::Sense::click(), title, selected);
    let state = look::State::of(&resp, selected);
    let (p, c) = (ui.painter(), rect.center());
    look::tile(p, rect, state, Color32::TRANSPARENT);
    focus_ring(ui, &resp);
    // The icon and the name stand in the middle together.
    let tall = high + size::GAP_S + name.size().y;
    draw(p, c + vec2(0.0, (high - tall) / 2.0), state.tool_ink());
    p.galley_with_override_text_color(c + vec2(-name.size().x / 2.0, tall / 2.0 - name.size().y), name, state.ink());
    steady_tip(resp, |ui| crate::ui::tip::card(ui, title, shortcut, desc))
}

/// An icon that does something at once (close, add, delete). `tip` says what, and names it.
pub fn icon_btn(ui: &mut egui::Ui, id: &str, tip: &str) -> egui::Response {
    // An icon alone says nothing, so it always has a tip, which must open with a pen too (QA-0118); with no tip given
    // the icon's own name stands in.
    let tip = icon_tip(id, tip);
    let resp = symbol_button(ui, false, &tip, |p, c, ink| glyph(p, id, c, icon_ink(id, ink)));
    let tip = crate::ui::key_list::shown_tip(&tip);
    let resp = if resp.enabled() { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    steady_tip(resp, |ui| {
        ui.label(tip);
    })
}

/// `icon_btn` that can be off: greyed, with its tooltip still showing. Its `on_disabled_hover_text` can add why.
pub fn icon_btn_if(ui: &mut egui::Ui, enabled: bool, id: &str, tip: &str) -> egui::Response {
    let resp = ui.add_enabled_ui(enabled, |ui| icon_btn(ui, id, tip)).inner;
    // In a group that is off as a whole, the group says why (`enabled_group`).
    if enabled || !ui.is_enabled() {
        return resp;
    }
    resp.on_disabled_hover_text(crate::ui::key_list::shown_tip(&icon_tip(id, tip)))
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
