use super::*;

pub fn tool_button(ui: &mut egui::Ui, id: &str, selected: bool, title: &str, shortcut: &str, desc: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, title));
    let p = ui.painter();
    let on = ui.is_enabled();
    let hot = resp.hovered() && on;
    let down = resp.is_pointer_button_down_on() && on;
    if selected {
        p.rect_filled(rect, 6.0, a(ACCENT, 30));
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, a(ACCENT, 110)), StrokeKind::Inside);
    } else if down {
        p.rect_filled(rect, 6.0, SURFACE_SELECTED);
    } else if hot {
        p.rect_filled(rect, 6.0, SURFACE_RAISED);
    }
    if resp.has_focus() {
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, TEXT), StrokeKind::Inside);
    }
    let col = if !on {
        a(TEXT_MUTED, 150)
    } else if id == "delete" {
        DANGER
    } else if selected {
        ACCENT
    } else if hot {
        TEXT
    } else {
        TEXT_SECONDARY
    };
    glyph(p, id, rect.center() - vec2(0.0, 0.5), col);
    resp.on_hover_ui(|ui| {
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

pub fn icon_text_button(ui: &mut egui::Ui, id: &str, text: &str, selected: bool, tip: &str) -> egui::Response {
    icon_text_button_min(ui, id, text, selected, tip, 0.0)
}

/// `icon_text_button` at least `min_width` wide: a menu of them stacks as equal rows, easy to hit.
/// A shortcut at the end of `text` ("Search  Ctrl+K") is drawn as key caps after the label.
pub fn icon_text_button_min(ui: &mut egui::Ui, id: &str, text: &str, selected: bool, tip: &str, min_width: f32) -> egui::Response {
    let (text, keys) = crate::theme::split_keys(text);
    let gal = ui.painter().layout_no_wrap(text.to_string(), FontId::new(crate::theme::text::BODY, semibold()), TEXT);
    let keys_w = if keys.is_empty() { 0.0 } else { GAP + crate::theme::keycaps_width(ui.painter(), keys) };
    let w = (35.0 + gal.size().x + keys_w).max(min_width);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    let p = ui.painter();
    let hot = resp.hovered();
    let down = resp.is_pointer_button_down_on();
    if selected {
        p.rect_filled(rect, 6.0, a(ACCENT, 30));
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, a(ACCENT, 110)), StrokeKind::Inside);
    } else if down {
        p.rect_filled(rect, 6.0, SURFACE_SELECTED);
    } else if hot {
        p.rect_filled(rect, 6.0, SURFACE_RAISED);
    }
    if resp.has_focus() {
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, TEXT), StrokeKind::Inside);
    }
    let col = if selected {
        ACCENT
    } else if hot {
        TEXT
    } else {
        TEXT_SECONDARY
    };
    glyph(p, id, pos2(rect.min.x + 15.0, rect.center().y - 0.5), col);
    p.text(
        pos2(rect.min.x + 28.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        FontId::new(crate::theme::text::BODY, semibold()),
        if selected { TEXT } else { col },
    );
    if !keys.is_empty() {
        crate::theme::keycaps(p, pos2(rect.min.x + 28.0 + gal.size().x + GAP, rect.center().y), keys, TEXT_MUTED);
    }
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// Padding at the chip's ends and the width of its icon cell.
const CHIP_PAD: f32 = 12.0;
const CHIP_ICON: f32 = 14.0;

/// A bordered button with a label, a state icon in the state's colour and, when `count` is above 0, that number
/// (the top bar's Git chip: the state is told by icon and colour, the tip says it in words).
pub fn icon_count_button(ui: &mut egui::Ui, label: &str, icon: &str, colour: Color32, count: usize, tip: &str) -> egui::Response {
    let font = FontId::new(crate::theme::text::BODY, semibold());
    let name = ui.painter().layout_no_wrap(label.to_string(), font.clone(), TEXT_SECONDARY);
    let number = (count > 0).then(|| ui.painter().layout_no_wrap(count.to_string(), font, colour));
    let w = CHIP_PAD + name.size().x + GAP + CHIP_ICON + number.as_ref().map_or(0.0, |n| GAP / 2.0 + n.size().x) + CHIP_PAD;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, ROW_H), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, false, format!("{label}: {tip}")));
    let p = ui.painter();
    // Same fill as every other button in the bar (SURFACE_RAISED); hover and press go lighter.
    let fill = if resp.is_pointer_button_down_on() || resp.hovered() { SURFACE_SELECTED } else { SURFACE_RAISED };
    p.rect_filled(rect, 6.0, fill);
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, if resp.has_focus() { TEXT } else { BORDER }), StrokeKind::Inside);
    let mut x = rect.min.x + CHIP_PAD;
    let y = rect.center().y;
    p.galley(pos2(x, y - name.size().y / 2.0), name.clone(), TEXT_SECONDARY);
    x += name.size().x + GAP + CHIP_ICON / 2.0;
    glyph(p, icon, pos2(x, y - 0.5), colour);
    if let Some(n) = number {
        p.galley(pos2(x + CHIP_ICON / 2.0 + GAP / 2.0, y - n.size().y / 2.0), n, colour);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
}

pub fn parse_number(text: &str) -> Option<f64> {
    let t: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '\u{2212}' => '-',
            ',' => '.',
            c => c,
        })
        .collect();
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

pub fn drag_value<'a, N: egui::emath::Numeric>(v: &'a mut N) -> egui::DragValue<'a> {
    egui::DragValue::new(v).custom_parser(parse_number)
}

pub fn slider<'a, N: egui::emath::Numeric>(v: &'a mut N, range: std::ops::RangeInclusive<N>) -> egui::Slider<'a> {
    egui::Slider::new(v, range).custom_parser(parse_number)
}

pub fn color_rgb(ui: &mut egui::Ui, c: &mut [f32; 3]) -> egui::Response {
    let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut b = [to(c[0]), to(c[1]), to(c[2])];
    let r = ui.color_edit_button_srgb(&mut b);
    if r.changed() {
        *c = [b[0] as f32 / 255.0, b[1] as f32 / 255.0, b[2] as f32 / 255.0];
    }
    r
}

pub fn color_rgba(ui: &mut egui::Ui, c: &mut [f32; 4]) -> egui::Response {
    let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut b = egui::Color32::from_rgba_unmultiplied(to(c[0]), to(c[1]), to(c[2]), to(c[3]));
    let r = egui::color_picker::color_edit_button_srgba(ui, &mut b, egui::color_picker::Alpha::OnlyBlend);
    if r.changed() {
        let u = b.to_srgba_unmultiplied();
        *c = [u[0] as f32 / 255.0, u[1] as f32 / 255.0, u[2] as f32 / 255.0, u[3] as f32 / 255.0];
    }
    r
}

pub const EXPORT_WIDTH: f32 = 300.0;

pub fn export_window(button: &egui::Response, add: impl FnOnce(&mut egui::Ui)) {
    egui::Popup::menu(button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(EXPORT_WIDTH);
        section(ui, "Export");
        add(ui);
    });
}

pub fn main_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.to_string()).strong().color(TEXT)).fill(ACCENT_FILL)
}

/// The icon a button label asks for, so plain text buttons still get one.
pub fn infer_glyph(text: &str) -> &'static str {
    let t = text.trim().to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.starts_with(w) || t.contains(&format!(" {w}")));
    if has(&["github", "git "]) || t == "git" {
        "git"
    } else if has(&["sign in", "who are you", "account", "log in"]) {
        "user"
    } else if has(&["team", "people", "person"]) {
        "team"
    } else if has(&["search", "find"]) {
        "search"
    } else if t.starts_with('+') || has(&["new", "create", "add", "make"]) {
        "plus"
    } else if has(&["clone", "pull", "install", "download", "import"]) {
        "import"
    } else if has(&["publish", "push", "share", "export", "ship"]) {
        "export"
    } else if has(&["check", "verify", "validate"]) {
        "check"
    } else if has(&["fix"]) {
        "sparkle"
    } else if has(&["outline", "symbols"]) {
        "menu"
    } else if has(&["save", "apply", "update", "commit", "confirm"]) {
        "check"
    } else if has(&["reset", "revert", "restore"]) {
        "undo"
    } else if has(&["merge"]) {
        "merge"
    } else if t == "cut" || t.starts_with("cut ") {
        "knife"
    } else if t == "up" || t == "move up" {
        "up"
    } else if t == "down" || t == "move down" {
        "down"
    } else if t == "none" || t == "clear selection" {
        "close"
    } else if has(&["collapse"]) {
        "up"
    } else if has(&["expand"]) {
        "down"
    } else if has(&["deselect"]) {
        "close"
    } else if has(&["clear"]) {
        "close"
    } else if has(&["input"]) {
        "import"
    } else if has(&["undo"]) {
        "undo"
    } else if has(&["redo"]) {
        "redo"
    } else if has(&["copy", "duplicate", "paste"]) {
        "duplicate"
    } else if has(&["rename"]) {
        "pen"
    } else if has(&["settings", "preferences", "options"]) {
        "gear"
    } else if has(&["help", "about", "shortcuts"]) {
        "help"
    } else if has(&["close", "quit", "exit"]) {
        "close"
    } else if has(&["debug"]) {
        "step_over"
    } else if has(&["format", "terminal"]) {
        "text"
    } else if has(&["play", "run"]) {
        "play"
    } else if has(&["stop"]) {
        "stop"
    } else if has(&["restart", "try again", "reload", "refresh", "retry"]) {
        "loop"
    } else if has(&["open", "go to", "show", "choose"]) {
        "open"
    } else if has(&["delete", "remove"]) {
        "delete"
    } else if has(&["no thanks", "not now", "not me", "later"]) {
        "close"
    } else if has(&["ok", "done", "got it", "finish", "keep", "use", "submit", "stage", "evaluate", "accept"]) {
        "check"
    } else if has(&["throw away", "drop", "clean up", "clean"]) {
        "delete"
    } else if has(&["browse", "pick", "look inside", "look through", "link"]) {
        "open"
    } else if has(&["load", "fetch", "bring", "i already have", "put back", "put the"]) {
        "import"
    } else if has(&[
        "write",
        "upload",
        "send",
        "png",
        "jpg",
        "gif",
        "webp",
        "pdf",
        "pptx",
        "docx",
        "csv",
        "svg",
        "obj",
        "fbx",
        "vrm",
        "wav",
        "sf2",
        "json file",
        "markdown",
        "plain text",
        "word document",
        "web page",
        "spreadsheet",
        "powerpoint",
        "zip",
        "(.",
    ]) {
        "export"
    } else if has(&["edit", "change", "override", "rename", "comment", "label"]) {
        "pen"
    } else if has(&["ungroup", "group"]) {
        "group"
    } else if has(&["fold", "unfold"]) {
        "up"
    } else if has(&["flip", "mirror", "symmetrize", "swap"]) {
        "mirror"
    } else if has(&["rotate", "turn"]) {
        "rotate"
    } else if has(&["lock", "unlock"]) {
        "lock"
    } else if has(&["hide", "show", "visible", "display"]) {
        "eye"
    } else if has(&["select", "pick all"]) {
        "select"
    } else if has(&["resize", "scale", "fit", "zoom", "frame", "focus", "normalize", "normalise"]) {
        "fit"
    } else if has(&["move", "to front", "to back", "send backward", "bring forward", "distribute"]) {
        "move"
    } else if has(&["tidy", "arrange", "pack", "grid", "align", "sort", "height gradient", "insert"]) {
        "grid"
    } else if has(&["key"]) {
        "key"
    } else if has(&["preview", "listen", "test", "simulate", "play", "start layer", "loop"]) {
        "play"
    } else if has(&["measure"]) {
        "measure"
    } else if has(&[
        "random",
        "reroll",
        "shuffle",
        "suggest",
        "glass",
        "fill",
        "hue-shifted",
        "shade ramp",
        "default colour",
        "colours",
        "flat color",
        "re-skin",
    ]) {
        "sparkle"
    } else if has(&["bake", "build", "generate", "upgrade", "convert"]) {
        "build"
    } else if has(&["extrude"]) {
        "extrude"
    } else if has(&["dissolve", "subdivide", "smooth", "flatten"]) {
        "subdiv"
    } else if has(&["connect", "unlink", "detach", "parent", "follow"]) {
        "linked"
    } else if has(&["pin"]) {
        "pivot"
    } else if has(&["cylinder", "sphere", "3d text", "placeholder", "blockout", "empty brush"]) {
        "cube"
    } else if has(&["text", "indent", "trim"]) {
        "text"
    } else if has(&["back", "home", "prev"]) {
        "left"
    } else if has(&["next"]) {
        "right"
    } else if has(&["stash", "archive", "keep in library", "libraries", "asset library", "library"]) {
        "library"
    } else if has(&["report", "online", "docs", "about", "help"]) {
        "help"
    } else if has(&[
        "plugins",
        "input map",
        "games in",
        "set ",
        "switch",
        "toggle",
        "auto",
        "automatic",
        "change projects",
        "setup",
        "set up",
    ]) {
        "gear"
    } else if has(&["start tracking", "fetch submodules", "history", "rewrite history", "stash changes"]) {
        "git"
    } else if has(&["shader", "material", "surface", "visual shader", "edit the shader"]) {
        "shaders"
    } else if has(&["replace", "draw", "skin", "font info"]) {
        "pen"
    } else if has(&["reimport", "from project", "from view"]) {
        "import"
    } else if has(&["ignore", "none", "(none)"]) {
        "close"
    } else if has(&["unpin"]) {
        "pivot"
    } else if has(&["to floor", "to start", "shift", "match", "mesh deform"]) {
        "move"
    } else if has(&["script", "picture", "code tools", "plan the work", "deadline"]) {
        "create"
    } else if t.ends_with(" git") {
        "git"
    } else {
        ""
    }
}

pub fn primary_button(ui: &mut egui::Ui, glyph_id: &str, text: &str, tip: &str) -> egui::Response {
    let glyph_id = if glyph_id.is_empty() { infer_glyph(text) } else { glyph_id };
    let shown: &str = if glyph_id == "plus" { text.trim_start_matches('+').trim_start() } else { text };
    let gal = ui.painter().layout_no_wrap(shown.to_string(), FontId::new(crate::theme::text::BODY, semibold()), TEXT);
    let gw = if glyph_id.is_empty() { 0.0 } else { 22.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(gal.size().x + 24.0 + gw, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let p = ui.painter();
    let on = ui.is_enabled();
    let fill = if !on {
        a(ACCENT_FILL, 90)
    } else if resp.is_pointer_button_down_on() {
        ACCENT_FILL
    } else if resp.hovered() {
        ACCENT
    } else {
        ACCENT_FILL
    };
    p.rect_filled(rect, 6.0, fill);
    p.line_segment([rect.left_top() + vec2(6.0, 0.5), rect.right_top() + vec2(-6.0, 0.5)], Stroke::new(1.0, a(ACCENT, 120)));
    if !glyph_id.is_empty() {
        glyph(p, glyph_id, pos2(rect.min.x + 16.0, rect.center().y - 0.5), TEXT);
    }
    p.galley(pos2(rect.min.x + 12.0 + gw, rect.center().y - gal.size().y / 2.0), gal, TEXT);
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

pub fn destroys(label: &str) -> bool {
    [
        "Delete",
        "Remove",
        "Discard",
        "Clear all",
        "Clear this",
        "Clear keys",
        "Clear palette",
        "Erase",
        "Uninstall",
        "Sign out",
        "Reset all",
        "Reset hard",
        "Empty the",
        "Wipe",
        "Forget",
        "Cancel the merge",
    ]
    .iter()
    .any(|w| label.starts_with(w))
}

pub fn danger(text: &str) -> egui::RichText {
    egui::RichText::new(text).color(DANGER)
}

/// The colour of an inferred icon: green for making, teal for moving files, red for removing.
pub fn glyph_tint(id: &str) -> Color32 {
    match id {
        "plus" | "check" => SUCCESS,
        "import" | "export" => INFO,
        "open" | "search" => GROUP_6,
        "loop" => WARNING,
        "delete" | "stop" => DANGER,
        "play" => SUCCESS,
        "pen" => GROUP_1,
        "sparkle" => DECORATION,
        "linked" | "layers" => INFO,
        "text" | "step_over" | "step_into" | "step_out" => GROUP_6,
        "git" => GROUP_2,
        "user" | "team" => DECORATION,
        _ => TEXT_SECONDARY,
    }
}

/// A flat icon button in its own colour, for toolbars: Continue green, Stop red and so on. Greyed when the group is disabled.
pub fn tinted_icon_button(ui: &mut egui::Ui, id: &str, tint: Color32, title: &str, shortcut: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), title));
    let on = ui.is_enabled();
    let p = ui.painter();
    if resp.is_pointer_button_down_on() && on {
        p.rect_filled(rect, 6.0, a(tint, 60));
    } else if resp.hovered() && on {
        p.rect_filled(rect, 6.0, a(tint, 36));
    }
    if resp.has_focus() {
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, TEXT), StrokeKind::Inside);
    }
    glyph(p, id, rect.center(), if on { tint } else { a(tint, 70) });
    resp.on_hover_text(if shortcut.is_empty() { title.to_string() } else { format!("{title}  ({shortcut})") })
}

/// An entry of the editor's right-click menu: icon, label and the shortcut on the right. Greyed when it does not apply.
pub fn editor_entry(ui: &mut egui::Ui, glyph_id: &str, label: &str, keys: &str, enabled: bool) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(crate::theme::text::BODY), TEXT);
    let keys_gal = ui.painter().layout_no_wrap(keys.to_string(), FontId::proportional(crate::theme::text::SMALL), TEXT_MUTED);
    let content = 30.0 + gal.size().x + if keys.is_empty() { 0.0 } else { 28.0 + keys_gal.size().x } + 10.0;
    let (rect, resp) =
        ui.allocate_exact_size(vec2(content.max(260.0), 24.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let p = ui.painter();
    if resp.hovered() && enabled {
        p.rect_filled(rect, 4.0, SURFACE_RAISED);
    }
    let tint = glyph_tint(glyph_id);
    glyph(p, glyph_id, rect.left_center() + vec2(14.0, 0.0), if enabled { tint } else { a(tint, 60) });
    p.galley(pos2(rect.min.x + 30.0, rect.center().y - gal.size().y / 2.0), gal, if enabled { TEXT } else { a(TEXT, 90) });
    if !keys.is_empty() {
        p.galley(pos2(rect.max.x - 8.0 - keys_gal.size().x, rect.center().y - keys_gal.size().y / 2.0), keys_gal, TEXT_MUTED);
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
        return ui.add(egui::Button::new(text).shortcut_text(keys).min_size(vec2(min_width, 0.0)));
    }
    btn_drawn(ui, id, glyph_tint(id), text, keys, min_width)
}

/// `btn` with the icon and its colour named, for a label the icon cannot be read from ("New to making games?").
pub fn btn_icon(ui: &mut egui::Ui, id: &str, tint: Color32, text: &str) -> egui::Response {
    let (text, keys) = crate::theme::split_keys(text);
    btn_drawn(ui, id, tint, text, keys, 0.0)
}

fn btn_drawn(ui: &mut egui::Ui, id: &str, tint: Color32, text: &str, keys: &str, min_width: f32) -> egui::Response {
    let shown: &str = if id == "plus" { text.trim_start_matches('+').trim_start() } else { text };
    let pad = ui.spacing().button_padding;
    let gal = egui::WidgetText::from(shown).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let keys_w = if keys.is_empty() { 0.0 } else { GAP * 2.0 + crate::theme::keycaps_width(ui.painter(), keys) };
    let size =
        vec2((gal.size().x + 22.0 + keys_w + pad.x * 2.0).max(min_width), (gal.size().y + pad.y * 2.0).max(ui.spacing().interact_size.y));
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let visuals = ui.style().interact(&resp).clone();
    let p = ui.painter();
    p.rect_filled(rect.expand(visuals.expansion), visuals.corner_radius, visuals.weak_bg_fill);
    p.rect_stroke(rect.expand(visuals.expansion), visuals.corner_radius, visuals.bg_stroke, StrokeKind::Inside);
    let on = ui.is_enabled();
    glyph(p, id, pos2(rect.min.x + pad.x + 9.0, rect.center().y), if on { tint } else { a(tint, 70) });
    let text_pos = pos2(rect.min.x + pad.x + 22.0, rect.center().y - gal.size().y / 2.0);
    p.galley(text_pos, gal, visuals.text_color());
    if !keys.is_empty() {
        let w = crate::theme::keycaps_width(p, keys);
        crate::theme::keycaps(p, pos2(rect.max.x - pad.x - w, rect.center().y), keys, TEXT_MUTED);
    }
    resp
}

/// An on/off choice drawn as an outlined chip: off is quiet, on is tinted with a tick. Filled orange stays for the one main action of a screen.
pub fn chip_toggle(ui: &mut egui::Ui, on: &mut bool, text: &str) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(
        text.to_string(),
        FontId::proportional(crate::theme::text::BODY),
        if *on { TEXT } else { TEXT_SECONDARY },
    );
    let pad = ui.spacing().button_padding;
    let size = vec2(gal.size().x + 30.0 + pad.x, (gal.size().y + pad.y * 2.0).max(ui.spacing().interact_size.y));
    let (rect, mut resp) = ui.allocate_exact_size(size, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), *on, text));
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let p = ui.painter();
    let fill = if *on {
        a(ACCENT, 38)
    } else if resp.hovered() {
        SURFACE_RAISED
    } else {
        SURFACE
    };
    p.rect_filled(rect, 6.0, fill);
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, if *on { a(ACCENT, 170) } else { BORDER }), StrokeKind::Inside);
    if *on {
        glyph(p, "check", pos2(rect.min.x + 14.0, rect.center().y), ACCENT);
    } else {
        p.circle_stroke(pos2(rect.min.x + 14.0, rect.center().y), 4.5, Stroke::new(1.2, TEXT_MUTED));
    }
    p.galley(pos2(rect.min.x + 26.0, rect.center().y - gal.size().y / 2.0), gal, if *on { TEXT } else { TEXT_SECONDARY });
    resp
}

// A kit button that can be off: greyed out, and its disabled tooltip still shows.
// sbtn_on (spacing.rs) is the plain small egui button for dense rows; this one has the kit look.
pub fn btn_if(ui: &mut egui::Ui, enabled: bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| btn_any(ui, text)).inner
}

/// `btn` for anything that can become button text: plain text gets its icon, styled text stays as styled.
pub fn btn_any(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    match text.into() {
        egui::WidgetText::Text(plain) => btn(ui, &plain),
        other => ui.button(other),
    }
}

/// A menu entry with its icon and colour, drawn from the label: Open is blue, Save green, Delete red.
/// A shortcut at the end of `text` ("Paste   Ctrl+V") is drawn as key caps on the right.
pub fn menu_item(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let (text, keys) = crate::theme::split_keys(text);
    let id = if destroys(text) { "delete" } else { infer_glyph(text) };
    let ink = if destroys(text) { DANGER } else { TEXT };
    let gal = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(crate::theme::text::BODY), ink);
    let keys_w = if keys.is_empty() { 0.0 } else { GAP * 3.0 + crate::theme::keycaps_width(ui.painter(), keys) };
    let content = gal.size().x + 40.0 + keys_w;
    // Content width only: a justified menu layout stretches it to the menu, and a popup never grows to the screen.
    let (rect, resp) = ui.allocate_exact_size(vec2(content, 24.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let on = ui.is_enabled();
    let p = ui.painter();
    if resp.hovered() && on {
        p.rect_filled(rect, 4.0, SURFACE_RAISED);
    }
    let tint = if id.is_empty() { a(TEXT_MUTED, 90) } else { glyph_tint(id) };
    if id.is_empty() {
        p.circle_filled(rect.left_center() + vec2(14.0, 0.0), 2.0, tint);
    } else {
        glyph(p, id, rect.left_center() + vec2(14.0, 0.0), if on { tint } else { a(tint, 70) });
    }
    // Red text on the hover fill is too faint (DANGER on SURFACE_RAISED is 2.8:1): the red icon keeps the warning.
    let gal = if ink == DANGER && resp.hovered() && on {
        p.layout_no_wrap(text.to_string(), FontId::proportional(crate::theme::text::BODY), TEXT)
    } else {
        gal
    };
    p.galley(pos2(rect.min.x + 30.0, rect.center().y - gal.size().y / 2.0), gal, if on { ink } else { a(ink, 110) });
    if !keys.is_empty() {
        let w = crate::theme::keycaps_width(p, keys);
        crate::theme::keycaps(p, pos2(rect.max.x - GAP - w, rect.center().y), keys, if on { TEXT_MUTED } else { a(TEXT_MUTED, 110) });
    }
    resp
}

/// A picture of how a Control stretches inside its parent: the outline is the parent, the filled part is the Control.
pub fn stretch_symbol(painter: &egui::Painter, rect: egui::Rect, preset: i64, colour: Color32) {
    let (w, h) = (rect.width(), rect.height());
    let band = 0.34;
    let part = match preset {
        9 => egui::Rect::from_min_size(rect.min, vec2(w * band, h)),
        10 => egui::Rect::from_min_size(rect.min, vec2(w, h * band)),
        11 => egui::Rect::from_min_size(pos2(rect.right() - w * band, rect.top()), vec2(w * band, h)),
        12 => egui::Rect::from_min_size(pos2(rect.left(), rect.bottom() - h * band), vec2(w, h * band)),
        13 => egui::Rect::from_center_size(rect.center(), vec2(w, h * band)),
        14 => egui::Rect::from_center_size(rect.center(), vec2(w * band, h)),
        _ => rect,
    };
    painter.rect_filled(part.shrink(1.0), 1.5, a(colour, 200));
    painter.rect_stroke(rect, 2.0, egui::Stroke::new(1.3, colour), egui::StrokeKind::Inside);
}

/// A button that shows a stretch preset as a picture.
pub fn stretch_button(ui: &mut egui::Ui, preset: i64, colour: Color32, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let p = ui.painter();
    p.rect_filled(rect, 5.0, if resp.hovered() { a(colour, 48) } else { SURFACE_SUNKEN });
    stretch_symbol(p, rect.shrink2(vec2(8.0, 6.0)), preset, colour);
    resp.on_hover_text(tip)
}

/// A sub-menu entry with its own icon and colour: "Add scene" opens the kinds of scene.
pub fn sub_menu(ui: &mut egui::Ui, text: &str, glyph_id: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(crate::theme::text::BODY), TEXT);
    let (rect, resp) = ui.allocate_exact_size(vec2(gal.size().x + 62.0, 24.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 4.0, SURFACE_RAISED);
    }
    glyph(p, glyph_id, rect.left_center() + vec2(14.0, 0.0), glyph_tint(glyph_id));
    p.galley(pos2(rect.min.x + 30.0, rect.center().y - gal.size().y / 2.0), gal, TEXT);
    p.text(
        rect.right_center() - vec2(10.0, 0.0),
        egui::Align2::CENTER_CENTER,
        "›",
        FontId::proportional(crate::theme::text::BODY),
        TEXT_MUTED,
    );
    egui::containers::menu::SubMenu::new().show(ui, &resp, add);
    resp
}

/// The colour of well-known kinds of things, so a tab named "Sounds" is green wherever it appears.
pub fn label_tint(text: &str) -> Option<Color32> {
    let t = text.trim().to_lowercase();
    Some(match t.as_str() {
        "pictures" | "images" | "sprites" | "paint" => GROUP_1,
        "scenes" | "scene" | "stage" => ACCENT,
        "models" | "3d" | "meshes" => GROUP_6,
        "sounds" | "audio" | "music" => SUCCESS,
        "scripts" | "code" => INFO,
        "shaders" | "materials" => GROUP_8,
        "saved" | "favourites" | "favorites" => WARNING,
        "2d" => GROUP_6,
        _ => return None,
    })
}

pub fn quiet_button(ui: &mut egui::Ui, text: &str, tip: &str) -> egui::Response {
    let ink = if destroys(text) { DANGER } else { TEXT };
    let id = if destroys(text) { "delete" } else { infer_glyph(text) };
    if id.is_empty() || text.chars().count() > 34 {
        let r = ui.add(egui::Button::new(egui::RichText::new(text).color(ink)).frame_when_inactive(false).min_size(vec2(0.0, 28.0)));
        return if tip.is_empty() { r } else { r.on_hover_text(tip) };
    }
    let shown: &str = if id == "plus" { text.trim_start_matches('+').trim_start() } else { text };
    let gal = ui.painter().layout_no_wrap(shown.to_string(), FontId::proportional(crate::theme::text::BODY), ink);
    let (rect, r) = ui.allocate_exact_size(vec2(gal.size().x + 34.0, 28.0), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let p = ui.painter();
    if r.hovered() {
        p.rect_filled(rect, 6.0, SURFACE_RAISED);
    }
    let tint = if ui.is_enabled() { glyph_tint(id) } else { glyph_tint(id).gamma_multiply(0.5) };
    glyph(p, id, pos2(rect.min.x + 14.0, rect.center().y - 0.5), tint);
    p.galley(
        pos2(rect.min.x + 27.0, rect.center().y - gal.size().y / 2.0),
        gal,
        if ui.is_enabled() { ink } else { ink.gamma_multiply(0.5) },
    );
    if tip.is_empty() { r } else { r.on_hover_text(tip) }
}

// Never wrap this in ui.scope: a scope takes the rest of the row, so horizontal_wrapped rows stop wrapping.
pub fn small(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    let padding = ui.spacing().button_padding;
    ui.spacing_mut().button_padding = vec2(6.0, 2.0);
    let response = ui.add(egui::Button::new(text).min_size(vec2(20.0, 20.0)));
    ui.spacing_mut().button_padding = padding;
    response
}

pub fn segmented_rows(widths: &[f32], room: f32) -> Vec<(usize, f32, usize)> {
    let mut out = vec![];
    let (mut x, mut row) = (0.0f32, 0usize);
    for (index, width) in widths.iter().enumerate() {
        if x > 0.0 && x + width > room + 0.5 {
            row += 1;
            x = 0.0;
        }
        out.push((index, x, row));
        x += width;
    }
    out
}

fn even_rows(widths: &mut [f32], wrapped: &[(usize, f32, usize)], room: f32) -> Vec<(usize, f32, usize)> {
    let rows = wrapped.last().map_or(1, |p| p.2 + 1);
    let per = widths.len().div_ceil(rows);
    let balanced = widths.chunks(per).all(|row| row.iter().sum::<f32>() <= room + 0.5);
    let row_of: Vec<usize> = if balanced { (0..widths.len()).map(|i| i / per).collect() } else { wrapped.iter().map(|p| p.2).collect() };
    let mut out = vec![];
    let mut x = 0.0;
    for index in 0..widths.len() {
        let row = row_of[index];
        if index == 0 || row_of[index - 1] != row {
            x = 0.0;
            let mine: Vec<usize> = (index..widths.len()).take_while(|i| row_of[*i] == row).collect();
            let extra = (room - mine.iter().map(|i| widths[*i]).sum::<f32>()).max(0.0) / mine.len() as f32;
            for i in mine {
                widths[i] += extra;
            }
        }
        out.push((index, x, row));
        x += widths[index];
    }
    out
}
pub fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str, &str)]) -> bool {
    let font = FontId::new(crate::theme::text::BODY, semibold());
    let natural: Vec<f32> =
        items.iter().map(|(_, t, _)| ui.painter().layout_no_wrap(t.to_string(), font.clone(), TEXT).size().x + 22.0).collect();
    let avail: f32 = ui.available_width();
    let room: f32 = (avail - 4.0).max(40.0);
    let shown: Vec<String> = items
        .iter()
        .zip(&natural)
        .map(
            |((_, t, _), w)| {
                if *w > room && avail > 60.0 { elide(ui.painter(), t, &font, (room - 22.0).max(14.0), false) } else { t.to_string() }
            },
        )
        .collect();
    let mut ws: Vec<f32> = shown.iter().map(|t| ui.painter().layout_no_wrap(t.clone(), font.clone(), TEXT).size().x + 22.0).collect();
    let mut places = segmented_rows(&ws, if avail > 60.0 { room } else { f32::INFINITY });
    if places.last().is_some_and(|p| p.2 > 0) {
        places = even_rows(&mut ws, &places, room);
    }
    let rows = places.last().map_or(1, |p| p.2 + 1);
    let wide = places.iter().map(|(i, x, _)| x + ws[*i]).fold(0.0f32, f32::max);
    let (rect, _) = ui.allocate_exact_size(vec2(wide + 4.0, rows as f32 * 24.0 + 4.0), egui::Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, 7.0, BACKGROUND);
    p.rect_stroke(rect, 7.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
    let mut changed = false;
    for (i, (v, t, tip)) in items.iter().enumerate() {
        let (_, x, row) = places[i];
        let r = Rect::from_min_size(pos2(rect.min.x + 2.0 + x, rect.min.y + 2.0 + row as f32 * 24.0), vec2(ws[i], 24.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", i, *t)), egui::Sense::click());
        let on = *value == *v;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, *t));
        let named = infer_glyph(t);
        let accent_col = label_tint(t).unwrap_or(if named.is_empty() { ACCENT } else { glyph_tint(named) });
        if on {
            p.rect_filled(r, 5.0, SURFACE_RAISED);
            p.rect_stroke(r, 5.0, Stroke::new(1.0, a(accent_col, 150)), StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(pos2(r.left() + 6.0, r.bottom() - 3.0), vec2(r.width() - 12.0, 2.0)), 1.0, accent_col);
        } else if resp.hovered() {
            p.rect_filled(r, 5.0, SURFACE);
        }
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            &shown[i],
            font.clone(),
            if on {
                TEXT
            } else if resp.hovered() {
                TEXT
            } else {
                TEXT_SECONDARY
            },
        );
        let resp = if tip.is_empty() { resp } else { resp.on_hover_text(*tip) };
        if resp.clicked() && !on {
            *value = *v;
            changed = true;
        }
    }
    changed
}

pub fn segmented_str(ui: &mut egui::Ui, value: &mut String, items: &[(&str, &str, &str)], changed: &mut bool) {
    let mut idx = items.iter().position(|i| i.0 == value.as_str()).unwrap_or(0);
    let list: Vec<(usize, &str, &str)> = items.iter().enumerate().map(|(i, it)| (i, it.1, it.2)).collect();
    if segmented(ui, &mut idx, &list) {
        *value = items[idx].0.to_string();
        *changed = true;
    }
}

pub fn more_menu(ui: &mut egui::Ui, tip: &str, add: impl FnOnce(&mut egui::Ui)) {
    let r = tool_button(ui, "menu", false, if tip.is_empty() { "More" } else { tip }, "", "");
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(220.0);
        add(ui);
    });
}

/// Gives a control an accessible name (screen readers and UI tests): the name is the label that sits next to it.
pub fn named(resp: egui::Response, label: &str) -> egui::Response {
    let id = resp.id;
    resp.ctx.accesskit_node_builder(id, |n| n.set_label(label));
    resp
}

pub fn icon_btn(ui: &mut egui::Ui, id: &str, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), if tip.is_empty() { id } else { tip }));
    let on = ui.is_enabled();
    let hot = resp.hovered() && on;
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.is_pointer_button_down_on() && on {
            p.rect_filled(rect, 5.0, SURFACE);
        } else if hot {
            p.rect_filled(rect, 5.0, SURFACE_RAISED);
        }
        glyph(
            p,
            id,
            rect.center(),
            if !on {
                a(TEXT_MUTED, 90)
            } else if hot {
                TEXT
            } else {
                TEXT_SECONDARY
            },
        );
    }
    let resp = if hot { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// An icon that switches a setting on or off: lit in the accent colour while on. Flips `on` when clicked.
pub fn icon_toggle(ui: &mut egui::Ui, on: &mut bool, id: &str, tip: &str) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, tip));
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if *on {
            p.rect_filled(rect, 5.0, a(ACCENT, 40));
        } else if resp.hovered() {
            p.rect_filled(rect, 5.0, SURFACE_RAISED);
        }
        glyph(p, id, rect.center(), if *on { ACCENT } else { TEXT_MUTED });
    }
    resp.on_hover_text(tip)
}

pub fn icon_btn_if(ui: &mut egui::Ui, enabled: bool, id: &str, tip: &str) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| icon_btn(ui, id, tip)).inner
}

pub fn icon_menu(ui: &mut egui::Ui, id: &str, tip: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::InnerResponse<()> {
    let r = icon_btn(ui, id, tip);
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(160.0);
        add(ui);
    });
    egui::InnerResponse::new((), r)
}

pub fn disclosure(ui: &mut egui::Ui, open: bool, text: egui::RichText) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (r, a0) = ui.allocate_exact_size(vec2(16.0, 20.0), egui::Sense::click());
        let b = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
        let hot = a0.hovered() || b.hovered();
        glyph(ui.painter(), if open { "down" } else { "right" }, r.center(), if hot { TEXT } else { TEXT_SECONDARY });
        a0.union(b)
    })
    .inner
}

pub fn group() -> egui::Frame {
    egui::Frame::new().fill(SURFACE).corner_radius(3).inner_margin(egui::Margin { left: 12, right: 10, top: 8, bottom: 10 })
}

pub(super) static ACCENT_OVERRIDE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn set_accent(colour: Option<Color32>) {
    ACCENT_OVERRIDE.store(colour.map_or(0, |c| u32::from_be_bytes([255, c.r(), c.g(), c.b()])), std::sync::atomic::Ordering::Relaxed);
}

pub fn accent() -> Color32 {
    let [on, r, g, b] = ACCENT_OVERRIDE.load(std::sync::atomic::Ordering::Relaxed).to_be_bytes();
    if on == 0 { ACCENT } else { Color32::from_rgb(r, g, b) }
}

pub fn section(ui: &mut egui::Ui, title: &str) {
    if ui.layout().main_dir().is_horizontal() {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (notch, _) = ui.allocate_exact_size(vec2(3.0, 12.0), egui::Sense::hover());
        ui.painter().rect_filled(notch, 1.5, accent());
        ui.add(egui::Label::new(egui::RichText::new(title).size(crate::theme::text::BODY).strong().color(TEXT_SECONDARY)).truncate());
        return;
    }
    ui.add_space(10.0);
    let w = ui.available_width();
    let galley = ui.painter().layout_no_wrap(title.to_string(), FontId::new(crate::theme::text::BODY, semibold()), TEXT_SECONDARY);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 24.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 7.0, SURFACE);
    p.line_segment([rect.left_top() + vec2(7.0, 0.5), rect.right_top() + vec2(-7.0, 0.5)], Stroke::new(1.0, a(TEXT, 18)));
    p.line_segment([rect.left_bottom() + vec2(7.0, -0.5), rect.right_bottom() + vec2(-7.0, -0.5)], Stroke::new(1.0, a(BACKGROUND, 140)));
    p.rect_filled(Rect::from_min_size(rect.left_top() + vec2(8.0, 6.0), vec2(3.0, 12.0)), 1.5, accent());
    let max_w = (w - 28.0).max(20.0);
    let shown = if galley.size().x > max_w {
        elide(p, title, &FontId::new(crate::theme::text::BODY, semibold()), max_w, false)
    } else {
        title.to_string()
    };
    p.text(
        rect.left_center() + vec2(18.0, 0.0),
        egui::Align2::LEFT_CENTER,
        shown,
        FontId::new(crate::theme::text::BODY, semibold()),
        TEXT_SECONDARY,
    );
    ui.add_space(4.0);
}

pub fn bar_row(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    left: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    let key = ui.scope_id().with(("kiln_bar_row_widths", id));
    let avail: f32 = ui.available_width();
    let (nat_l, nat_r): (f32, f32) = ui.data(|d| d.get_temp(key)).unwrap_or((0.0, 0.0));
    if nat_l + nat_r + 14.0 > avail && nat_l > 0.0 {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            left(ui);
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                right(ui);
            });
        });
        if avail > nat_l + nat_r + 14.0 {
            ui.data_mut(|d| d.remove_temp::<(f32, f32)>(key));
            ui.ctx().request_repaint();
        }
    } else {
        let mut widths: (f32, f32) = (0.0, 0.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let x0 = ui.cursor().left();
            left(ui);
            widths.0 = ui.cursor().left() - x0;
            let r = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                right(ui);
            });
            widths.1 = r.response.rect.width().min(avail);
        });
        if widths.0 + widths.1 + 14.0 > avail && widths.0 > 0.0 {
            ui.data_mut(|d| d.insert_temp(key, widths));
            ui.ctx().request_discard("a bar did not fit: wrapping it");
        }
    }
}

// `right` is laid out right to left: add the main action first so it ends up right-most.
pub fn top_bar(ui: &mut egui::Ui, id: &str, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    egui::Panel::top(egui::Id::unique(id).with("kiln_top_bar")).frame(bar_card()).show(ui, |ui| {
        heat_lines(ui, ui.max_rect().expand2(vec2(10.0, 6.0)), 0.4);
        bar_row(ui, id, left, right);
        let under = ui.min_rect().expand2(vec2(10.0, 5.0));
        ui.painter().with_clip_rect(under.expand(2.0)).rect_filled(
            Rect::from_min_max(pos2(under.left(), under.bottom() - 2.0), under.max),
            0.0,
            accent().gamma_multiply(0.75),
        );
    });
}

/// The red corner of a module or game package that is not reworked yet (`Module::reworked`, a package's
/// `"reworked"` in kiln_plugin.json), in the top-right corner of [param r].
pub fn not_reworked_corner(p: &egui::Painter, r: egui::Rect) {
    let size = 11.0;
    let tip = egui::pos2(r.right() - 3.0, r.top() + 3.0);
    p.add(egui::Shape::convex_polygon(vec![tip + egui::vec2(-size, 0.0), tip, tip + egui::vec2(0.0, size)], DANGER, egui::Stroke::NONE));
}
