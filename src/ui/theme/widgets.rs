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
        p.rect_filled(rect, 6.0, SELECTED);
    } else if hot {
        p.rect_filled(rect, 6.0, CONTROL);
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
    steady_tip(resp, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(title).font(FontId::new(body(ui), semibold())).color(TEXT));
            if !shortcut.is_empty() {
                ui.label(egui::RichText::new(shortcut).monospace().color(TEXT_MUTED));
            }
        });
        if !desc.is_empty() {
            ui.label(egui::RichText::new(desc).small().color(TEXT_SECONDARY));
        }
    })
}

/// A tooltip that opens after the usual delay over one control, even while the pointer keeps moving a little.
/// egui's own tooltips now do the same for a pen (`ui::pointer::steady_hover` hides its shiver from egui), so this only
/// adds what egui's do not: no tip over a control whose menu is open or while a button is down (QA-0155).
pub fn steady_tip(resp: egui::Response, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let key = resp.id.with("steady_tip");
    let ctx = resp.ctx.clone();
    // A control whose own menu is open shows no tip: it would sit over the menu or push it off screen (QA-0155).
    let menu_open = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&resp));
    if !resp.hovered() || menu_open || ctx.input(|i| i.pointer.any_down()) {
        ctx.data_mut(|d| d.remove::<f64>(key));
        return resp;
    }
    let now = ctx.input(|i| i.time);
    let start = ctx.data_mut(|d| *d.get_temp_mut_or(key, now));
    let wait = f64::from(ctx.global_style().interaction.tooltip_delay) - (now - start);
    if wait > 0.0 {
        ctx.request_repaint_after_secs(wait as f32);
    } else {
        resp.show_tooltip_ui(add);
    }
    resp
}

pub fn icon_text_button(ui: &mut egui::Ui, id: &str, text: &str, selected: bool, tip: &str) -> egui::Response {
    icon_text_button_min(ui, id, text, selected, tip, 0.0)
}

/// `icon_text_button` at least `min_width` wide: a menu of them stacks as equal rows, easy to hit.
/// A shortcut at the end of `text` ("Search  Ctrl+K") is drawn as key caps at the right end.
pub fn icon_text_button_min(ui: &mut egui::Ui, id: &str, text: &str, selected: bool, tip: &str, min_width: f32) -> egui::Response {
    let (text, keys) = crate::theme::split_keys(text);
    let gal = ui.painter().layout_no_wrap(text.to_string(), FontId::new(body(ui), semibold()), TEXT);
    let keys_w = super::buttons::keys_room(ui.painter(), keys);
    // With no words the button is a square icon button: the icon sits in its middle, with no room kept for a label.
    let bare = text.is_empty() && keys.is_empty();
    let w = if bare { 30.0f32.max(min_width) } else { (35.0 + gal.size().x + keys_w).max(min_width) };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), egui::Sense::click());
    // A bare icon button is named by its tooltip, for screen readers and for feature usage.
    let name = if text.is_empty() { tip } else { text };
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, name));
    let p = ui.painter();
    let hot = resp.hovered();
    let down = resp.is_pointer_button_down_on();
    if selected {
        p.rect_filled(rect, 6.0, a(ACCENT, 30));
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, a(ACCENT, 110)), StrokeKind::Inside);
    } else if down {
        p.rect_filled(rect, 6.0, SELECTED);
    } else if hot {
        p.rect_filled(rect, 6.0, CONTROL);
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
    let at = if bare { rect.center().x } else { rect.min.x + 15.0 };
    glyph(p, id, pos2(at, rect.center().y - 0.5), col);
    p.text(
        pos2(rect.min.x + 28.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        FontId::new(body(ui), semibold()),
        if selected { TEXT } else { col },
    );
    if !keys.is_empty() {
        // TEXT_SECONDARY, not TEXT_MUTED: small muted text on the hover fill is under 4.5:1 (design.md, Colours).
        crate::theme::keycaps(p, pos2(rect.max.x - SPACE_M, rect.center().y), keys, TEXT_SECONDARY);
    }
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// Padding at the chip's ends and the width of its icon cell.
const CHIP_PAD: f32 = 12.0;
const CHIP_ICON: f32 = 14.0;

/// A bordered button with a label, a state icon in the state's colour and, when `count` is above 0, that number
/// (the top bar's Git chip: the state is told by icon and colour, the tip says it in words).
pub fn icon_count_button(ui: &mut egui::Ui, label: &str, icon: &str, colour: Color32, count: usize, tip: &str) -> egui::Response {
    let font = FontId::new(body(ui), semibold());
    let name = ui.painter().layout_no_wrap(label.to_string(), font.clone(), TEXT_SECONDARY);
    let number = (count > 0).then(|| ui.painter().layout_no_wrap(count.to_string(), font, colour));
    let w = CHIP_PAD + name.size().x + GAP + CHIP_ICON + number.as_ref().map_or(0.0, |n| GAP / 2.0 + n.size().x) + CHIP_PAD;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, ROW_H), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, false, format!("{label}: {tip}")));
    let p = ui.painter();
    // Same fill as every other button in the bar (CONTROL); hover and press go lighter.
    let fill = if resp.is_pointer_button_down_on() || resp.hovered() { SELECTED } else { CONTROL };
    p.rect_filled(rect, 6.0, fill);
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, if resp.has_focus() { TEXT } else { SEPARATOR }), StrokeKind::Inside);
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

/// A status-bar item: an icon in its role colour, then small text (counts of errors and warnings, the caret place).
pub fn status_item(ui: &mut egui::Ui, icon: &str, colour: Color32, text: &str) -> egui::Response {
    let font = FontId::proportional(crate::theme::text::SMALL);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, TEXT_SECONDARY);
    let w = size::ICON + size::GAP_S + galley.size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, size::CONTROL), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let p = ui.painter();
    glyph(p, icon, pos2(rect.left() + size::ICON / 2.0, rect.center().y), colour);
    p.galley(pos2(rect.left() + size::ICON + size::GAP_S, rect.center().y - galley.size().y / 2.0), galley, TEXT_SECONDARY);
    resp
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

pub fn drag_value<'a, N: egui::emath::Numeric>(v: &'a mut N) -> crate::theme::kit::DragValue<'a> {
    crate::theme::kit::DragValue::new(v).custom_parser(parse_number)
}

pub fn slider<'a, N: egui::emath::Numeric>(v: &'a mut N, range: std::ops::RangeInclusive<N>) -> crate::theme::kit::Slider<'a> {
    crate::theme::kit::Slider::new(v, range).custom_parser(parse_number)
}

/// A slider over a 0 to 1 value that shows and types percentages (0.35 reads 35 %). True when it changed.
pub fn percent_slider(ui: &mut egui::Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) -> bool {
    let mut pct = *value * 100.0;
    let (lo, hi) = (*range.start() * 100.0, *range.end() * 100.0);
    let changed = ui
        .add(
            slider(&mut pct, lo..=hi)
                .text(label)
                .custom_formatter(|n, _| format!("{n:.0}%"))
                .custom_parser(|s| s.trim().trim_end_matches('%').parse::<f64>().ok()),
        )
        .changed();
    if changed {
        *value = pct / 100.0;
    }
    changed
}

pub fn color_rgb(ui: &mut egui::Ui, c: &mut [f32; 3]) -> egui::Response {
    let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut b = [to(c[0]), to(c[1]), to(c[2])];
    let r = crate::theme::kit::color_edit_button_srgb(ui, &mut b);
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
    close_menu_on_background_press(&button.ctx, button);
}

pub fn main_button(text: &str) -> crate::theme::kit::Button<'static> {
    crate::theme::kit::Button::new(egui::RichText::new(text.to_string()).strong().color(TEXT)).fill(ACCENT_FILL)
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
    } else if has(&["resize", "transform", "scale", "fit", "zoom", "frame", "focus", "normalize", "normalise"]) {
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
    let gal = ui.painter().layout_no_wrap(shown.to_string(), FontId::new(body(ui), semibold()), TEXT);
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
    focus_ring(ui, &resp);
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
        "folder" => GROUP_2,
        "loop" => WARNING,
        "delete" | "stop" | "record" => DANGER,
        "play" => SUCCESS,
        "pen" => GROUP_1,
        "sparkle" => DECORATION,
        "linked" | "layers" => INFO,
        "mirror" | "mirror_h" | "radial" | "kaleido" | "wrap" => GROUP_7,
        "paper" => GROUP_3,
        "pressure" => GROUP_5,
        "measure" => GROUP_6,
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

/// An on/off choice drawn as an outlined chip: off is quiet, on is tinted with a tick. Filled orange stays for the one main action of a screen.
pub fn chip_toggle(ui: &mut egui::Ui, on: &mut bool, text: &str) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(body(ui)), if *on { TEXT } else { TEXT_SECONDARY });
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
        CONTROL
    } else {
        DOCK
    };
    p.rect_filled(rect, 6.0, fill);
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, if *on { a(ACCENT, 170) } else { SEPARATOR }), StrokeKind::Inside);
    if *on {
        glyph(p, "check", pos2(rect.min.x + 14.0, rect.center().y), ACCENT);
    } else {
        p.circle_stroke(pos2(rect.min.x + 14.0, rect.center().y), 4.5, Stroke::new(1.2, TEXT_MUTED));
    }
    p.galley(pos2(rect.min.x + 26.0, rect.center().y - gal.size().y / 2.0), gal, if *on { TEXT } else { TEXT_SECONDARY });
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
    p.rect_filled(rect, 5.0, if resp.hovered() { a(colour, 48) } else { FIELD });
    stretch_symbol(p, rect.shrink2(vec2(8.0, 6.0)), preset, colour);
    resp.on_hover_text(tip)
}

/// A sub-menu entry with its own icon and colour: "Add scene" opens the kinds of scene. The › sits at the menu's right
/// edge (the justified row, not the text's width), so every row's arrow lines up.
pub fn sub_menu(ui: &mut egui::Ui, text: &str, glyph_id: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    sub_menu_with(ui, text, glyph_id, egui::containers::menu::SubMenu::new(), add)
}

/// A `sub_menu` that a click inside does not close (a list to pick from, where a click may become a double-click);
/// a click outside, Esc or `ui.close()` still close it.
pub fn sub_menu_open(ui: &mut egui::Ui, text: &str, glyph_id: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let config = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    sub_menu_with(ui, text, glyph_id, egui::containers::menu::SubMenu::new().config(config), add)
}

fn sub_menu_with(
    ui: &mut egui::Ui,
    text: &str,
    glyph_id: &str,
    menu: egui::containers::menu::SubMenu,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let gal = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(body(ui)), TEXT);
    let (_, resp) = ui.allocate_exact_size(vec2(gal.size().x + 62.0, 24.0), egui::Sense::click());
    let rect = resp.rect;
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 4.0, CONTROL);
    }
    glyph(p, glyph_id, rect.left_center() + vec2(14.0, 0.0), glyph_tint(glyph_id));
    p.galley(pos2(rect.min.x + 30.0, rect.center().y - gal.size().y / 2.0), gal, TEXT);
    p.text(rect.right_center() - vec2(10.0, 0.0), egui::Align2::CENTER_CENTER, "›", FontId::proportional(body(ui)), TEXT_MUTED);
    menu.show(ui, &resp, add);
    resp
}

/// A menu's entries, scrolling when they would run past the bottom of the window, so a long right-click menu opened
/// low on a small screen keeps its last entries reachable above the status bar.
pub fn fit_menu<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let room = (ui.ctx().content_rect().bottom() - ui.next_widget_position().y - 36.0).max(120.0);
    egui::ScrollArea::vertical().id_salt("fit_menu").max_height(room).show(ui, add).inner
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
        let r = ui
            .add(crate::theme::kit::Button::new(egui::RichText::new(text).color(ink)).frame_when_inactive(false).min_size(vec2(0.0, 28.0)));
        return if tip.is_empty() { r } else { r.on_hover_text(tip) };
    }
    let shown: &str = if id == "plus" { text.trim_start_matches('+').trim_start() } else { text };
    let gal = ui.painter().layout_no_wrap(shown.to_string(), FontId::proportional(body(ui)), ink);
    let (rect, r) = ui.allocate_exact_size(vec2(gal.size().x + 34.0, 28.0), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let p = ui.painter();
    if r.hovered() {
        p.rect_filled(rect, 6.0, CONTROL);
    }
    let tint = if ui.is_enabled() { glyph_tint(id) } else { glyph_tint(id).gamma_multiply(0.5) };
    glyph(p, id, pos2(rect.min.x + 14.0, rect.center().y - 0.5), tint);
    p.galley(
        pos2(rect.min.x + 27.0, rect.center().y - gal.size().y / 2.0),
        gal,
        if ui.is_enabled() { ink } else { ink.gamma_multiply(0.5) },
    );
    focus_ring(ui, &r);
    if tip.is_empty() { r } else { r.on_hover_text(tip) }
}

// Never wrap this in ui.scope: a scope takes the rest of the row, so horizontal_wrapped rows stop wrapping.
pub fn small(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    let padding = ui.spacing().button_padding;
    ui.spacing_mut().button_padding = vec2(6.0, 2.0);
    let response = ui.add(crate::theme::kit::Button::new(text).min_size(vec2(20.0, 20.0)));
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
    let items: Vec<(T, &str, &str, &str)> = items.iter().map(|(v, t, tip)| (*v, "", *t, *tip)).collect();
    segmented_icons(ui, value, &items)
}

/// `segmented` with an icon on each choice, `(value, glyph, label, tip)`: the icon in its colour sits before the
/// label, and a choice with an empty label is the icon alone (the tip names it). The chosen one is lit in its icon's
/// colour (docs/design.md: icons and colour over plain text).
pub fn segmented_icons<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str, &str, &str)]) -> bool {
    const ICON_W: f32 = 18.0;
    let font = FontId::new(body(ui), semibold());
    let extra = |g: &str, t: &str| match (g.is_empty(), t.is_empty()) {
        (true, _) => 22.0,
        (false, true) => 6.0 + ICON_W,
        (false, false) => 22.0 + ICON_W,
    };
    let natural: Vec<f32> =
        items.iter().map(|(_, g, t, _)| ui.painter().layout_no_wrap(t.to_string(), font.clone(), TEXT).size().x + extra(*g, *t)).collect();
    let avail: f32 = ui.available_width();
    let room: f32 = (avail - 4.0).max(40.0);
    let shown: Vec<String> =
        items
            .iter()
            .zip(&natural)
            .map(|((_, g, t, _), w)| {
                if *w > room && avail > 60.0 {
                    elide(ui.painter(), t, &font, (room - extra(*g, *t)).max(14.0), false)
                } else {
                    t.to_string()
                }
            })
            .collect();
    let mut ws: Vec<f32> = shown
        .iter()
        .zip(items)
        .map(|(t, (_, g, label, _))| ui.painter().layout_no_wrap(t.clone(), font.clone(), TEXT).size().x + extra(*g, *label))
        .collect();
    let mut places = segmented_rows(&ws, if avail > 60.0 { room } else { f32::INFINITY });
    if places.last().is_some_and(|p| p.2 > 0) {
        places = even_rows(&mut ws, &places, room);
    }
    let rows = places.last().map_or(1, |p| p.2 + 1);
    let wide = places.iter().map(|(i, x, _)| x + ws[*i]).fold(0.0f32, f32::max);
    let (rect, _) = ui.allocate_exact_size(vec2(wide + 4.0, rows as f32 * 24.0 + 4.0), egui::Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, 7.0, BACKGROUND);
    p.rect_stroke(rect, 7.0, Stroke::new(1.0, SEPARATOR), StrokeKind::Inside);
    let mut changed = false;
    for (i, (v, g, t, tip)) in items.iter().enumerate() {
        let (_, x, row) = places[i];
        let r = Rect::from_min_size(pos2(rect.min.x + 2.0 + x, rect.min.y + 2.0 + row as f32 * 24.0), vec2(ws[i], 24.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", i, *t, *g)), egui::Sense::click());
        let on = *value == *v;
        let name = if t.is_empty() { *tip } else { *t };
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
        let accent_col = if g.is_empty() {
            let named = infer_glyph(t);
            label_tint(t).unwrap_or(if named.is_empty() { ACCENT } else { glyph_tint(named) })
        } else {
            // An icon without a colour of its own lights in the accent, as a plain choice does.
            Some(glyph_tint(g)).filter(|c| *c != TEXT_SECONDARY).unwrap_or(ACCENT)
        };
        if on {
            p.rect_filled(r, 5.0, CONTROL);
            p.rect_stroke(r, 5.0, Stroke::new(1.0, a(accent_col, 150)), StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(pos2(r.left() + 6.0, r.bottom() - 3.0), vec2(r.width() - 12.0, 2.0)), 1.0, accent_col);
        } else if resp.hovered() {
            p.rect_filled(r, 5.0, DOCK);
        }
        let ink = if on || resp.hovered() { TEXT } else { TEXT_SECONDARY };
        if g.is_empty() {
            p.text(r.center(), egui::Align2::CENTER_CENTER, &shown[i], font.clone(), ink);
        } else if t.is_empty() {
            glyph(&p, g, r.center(), if on { accent_col } else { ink });
        } else {
            let gal = p.layout_no_wrap(shown[i].clone(), font.clone(), ink);
            let left = r.center().x - (ICON_W + gal.size().x) / 2.0;
            glyph(&p, g, pos2(left + ICON_W / 2.0 - 1.0, r.center().y), if on { accent_col } else { ink });
            p.galley(pos2(left + ICON_W, r.center().y - gal.size().y / 2.0), gal, ink);
        }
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

/// Closes the menu opened from `resp` when the pointer presses the plain background (QA-0261). egui leaves a menu open
/// when a click outside closes one of its submenus (File, Edit...): the menu only sees a click while no submenu is open.
/// Every top-level menu here calls it after showing its popup.
pub fn close_menu_on_background_press(ctx: &egui::Context, resp: &egui::Response) {
    if pressed_outside_windows(ctx) && egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(resp)) {
        egui::Popup::close_all(ctx);
    }
}

pub fn more_menu(ui: &mut egui::Ui, tip: &str, add: impl FnOnce(&mut egui::Ui)) {
    let r = tool_button(ui, "menu", false, if tip.is_empty() { "More" } else { tip }, "", "");
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(220.0);
        add(ui);
    });
    close_menu_on_background_press(ui.ctx(), &r);
}

/// Gives a control an accessible name (screen readers and UI tests): the name is the label that sits next to it.
pub fn named(resp: egui::Response, label: &str) -> egui::Response {
    let id = resp.id;
    resp.ctx.accesskit_node_builder(id, |n| n.set_label(label));
    resp
}

pub fn icon_btn(ui: &mut egui::Ui, id: &str, tip: &str) -> egui::Response {
    icon_btn_drawn(ui, id, None, tip)
}

/// `icon_btn` whose icon keeps its own colour (a panel footer: create actions in their colour, Delete red), greyed
/// with its tooltip still showing when `enabled` is false.
pub fn icon_btn_tinted(ui: &mut egui::Ui, enabled: bool, id: &str, tint: Color32, tip: &str) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| icon_btn_drawn(ui, id, Some(tint), tip)).inner
}

fn icon_btn_drawn(ui: &mut egui::Ui, id: &str, tint: Option<Color32>, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), if tip.is_empty() { id } else { tip }));
    let on = ui.is_enabled();
    let hot = resp.hovered() && on;
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.is_pointer_button_down_on() && on {
            p.rect_filled(rect, 5.0, SELECTED);
        } else if hot {
            p.rect_filled(rect, 5.0, HOVER);
        }
        glyph(
            p,
            id,
            rect.center(),
            // A disabled ui already halves its painter's opacity (egui's disabled_alpha): a plain muted icon stays
            // readable there, where a faded one vanished (Paint's layer footer).
            match tint {
                _ if !on => TEXT_MUTED,
                Some(c) => c,
                None if hot => TEXT,
                None => TEXT_SECONDARY,
            },
        );
    }
    let resp = if hot { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    // An icon alone says nothing, so it always has a tip, which must open with a pen too (QA-0118); with no tip given
    // the icon's own name stands in.
    let tip = icon_tip(id, tip);
    steady_tip(resp, |ui| {
        ui.label(tip);
    })
}

/// The tooltip of an icon-only button: `tip`, or the icon's name in sentence case when no tip was given.
pub fn icon_tip(id: &str, tip: &str) -> String {
    if !tip.trim().is_empty() {
        return tip.to_string();
    }
    let words = id.replace(['_', '-'], " ");
    let mut c = words.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// An icon that switches a setting on or off: lit in the accent colour while on. Flips `on` when clicked.
pub fn icon_toggle(ui: &mut egui::Ui, on: &mut bool, id: &str, tip: &str) -> egui::Response {
    icon_toggle_drawn(ui, on, id, ACCENT, TEXT_MUTED, tip)
}

/// `icon_toggle` in its group's colour while on (muted like `icon_toggle` while off), so a row of switches reads as groups (Paint's layer locks
/// apart from clip and reference).
pub fn icon_toggle_tinted(ui: &mut egui::Ui, on: &mut bool, id: &str, tint: Color32, tip: &str) -> egui::Response {
    icon_toggle_drawn(ui, on, id, tint, TEXT_MUTED, tip)
}

fn icon_toggle_drawn(ui: &mut egui::Ui, on: &mut bool, id: &str, lit: Color32, off: Color32, tip: &str) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, tip));
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if *on {
            p.rect_filled(rect, 5.0, a(lit, 40));
        } else if resp.hovered() {
            p.rect_filled(rect, 5.0, CONTROL);
        }
        glyph(p, id, rect.center(), if *on { lit } else { off });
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
    close_menu_on_background_press(ui.ctx(), &r);
    egui::InnerResponse::new((), r)
}

/// A menu in a module's menu bar, as the redesign mockups draw it: its icon, the name and a small down chevron, quiet
/// until hovered or open (File, Edit, Image, Layer, Select, Filter, View). Inside a menu (the shell's top-bar menu,
/// where `Tab::menus` draws) it is a `sub_menu` row instead: icon, name and ›, opening to the side.
pub fn menu_text(ui: &mut egui::Ui, glyph_id: &str, text: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    if egui::containers::menu::is_in_menu(ui) {
        return sub_menu(ui, text, glyph_id, |ui| {
            ui.set_min_width(180.0);
            add(ui);
        });
    }
    let font = FontId::proportional(body(ui));
    let gal = ui.painter().layout_no_wrap(text.to_string(), font, TEXT_SECONDARY);
    let (rect, resp) = ui.allocate_exact_size(vec2(gal.size().x + 52.0, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    if open || resp.is_pointer_button_down_on() {
        p.rect_filled(rect, 5.0, SELECTED);
    } else if resp.hovered() {
        p.rect_filled(rect, 5.0, CONTROL);
    }
    let col = if open || resp.hovered() { TEXT } else { TEXT_SECONDARY };
    glyph(p, glyph_id, rect.left_center() + vec2(14.0, 0.0), glyph_tint(glyph_id));
    p.galley(pos2(rect.min.x + 30.0, rect.center().y - gal.size().y / 2.0), gal, col);
    let c = pos2(rect.max.x - 11.0, rect.center().y + 0.5);
    p.line_segment([c + vec2(-3.0, -1.5), c + vec2(0.0, 1.5)], Stroke::new(1.0, TEXT_MUTED));
    p.line_segment([c + vec2(0.0, 1.5), c + vec2(3.0, -1.5)], Stroke::new(1.0, TEXT_MUTED));
    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(180.0);
        add(ui);
    });
    close_menu_on_background_press(ui.ctx(), &resp);
    resp
}

/// A menu in a menu bar: the name with its icon, opening a menu of entries (Image, Filter, View, World, Camera).
pub fn icon_menu_text(ui: &mut egui::Ui, id: &str, text: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let r = icon_text_button(ui, id, text, false, &format!("{text} menu"));
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(160.0);
        add(ui);
    });
    close_menu_on_background_press(ui.ctx(), &r);
    r
}

pub fn disclosure(ui: &mut egui::Ui, open: bool, text: egui::RichText) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (r, a0) = crate::theme::kit::hand_drawn(ui, vec2(16.0, 20.0), egui::Sense::click(), "Fold");
        let b = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
        let hot = a0.hovered() || b.hovered();
        glyph(ui.painter(), if open { "down" } else { "right" }, r.center(), if hot { TEXT } else { TEXT_SECONDARY });
        a0.union(b)
    })
    .inner
}

pub fn group() -> egui::Frame {
    egui::Frame::new().fill(DOCK).corner_radius(3).inner_margin(egui::Margin { left: 12, right: 10, top: 8, bottom: 10 })
}

pub(super) static ACCENT_OVERRIDE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn set_accent(colour: Option<Color32>) {
    ACCENT_OVERRIDE.store(colour.map_or(0, |c| u32::from_be_bytes([255, c.r(), c.g(), c.b()])), std::sync::atomic::Ordering::Relaxed);
}

pub fn accent() -> Color32 {
    let [on, r, g, b] = ACCENT_OVERRIDE.load(std::sync::atomic::Ordering::Relaxed).to_be_bytes();
    if on == 0 { ACCENT } else { Color32::from_rgb(r, g, b) }
}

/// A section header in a dock or popover: one full-width row with the title and a thin line under it that runs to
/// the panel's edges (owner 2026-12-16: no inset card, no accent mark, so headers never float and divide the panel).
pub fn section(ui: &mut egui::Ui, title: &str) {
    let font = FontId::new(body(ui), semibold());
    if ui.layout().main_dir().is_horizontal() {
        ui.add(egui::Label::new(egui::RichText::new(title).font(font).color(TEXT_SECONDARY)).truncate());
        return;
    }
    ui.add_space(SECTION_ABOVE);
    // A popup's available width is the whole screen: a full-width header would stretch the menu to it.
    let w = if egui::containers::menu::is_in_menu(ui) { ui.available_width().min(MENU_SECTION_MAX_W) } else { ui.available_width() };
    let (rect, _) = ui.allocate_exact_size(vec2(w, SECTION_H), egui::Sense::hover());
    let p = ui.painter();
    let shown = elide(p, title, &font, w, false);
    p.text(rect.left_center(), egui::Align2::LEFT_CENTER, shown, font, TEXT_SECONDARY);
    section_line(ui, rect);
    ui.add_space(SECTION_BELOW);
}

/// A section header that also holds controls (a fold arrow, buttons at its right): the same row, room and line as
/// `section`. `add` lays the row out from the left; `section_title` writes the title in the header's font. Returns
/// the row's response, which `sense` decides (a click folds a section).
pub fn section_row(ui: &mut egui::Ui, sense: egui::Sense, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    ui.add_space(SECTION_ABOVE);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), SECTION_H), sense);
    if resp.hovered() && sense.senses_click() {
        ui.painter().rect_filled(rect, size::GAP_S, HOVER);
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    add(&mut child);
    section_line(ui, rect);
    ui.add_space(SECTION_BELOW);
    resp
}

/// A section header's title inside `section_row`. Not selectable, so a click on the words reaches the row.
pub fn section_title(ui: &mut egui::Ui, title: &str) {
    let font = FontId::new(body(ui), semibold());
    ui.add(egui::Label::new(egui::RichText::new(title).font(font).color(TEXT_SECONDARY)).selectable(false).truncate());
}

/// The line under a section header. The clip rect is the panel (or scroll area) the body sits in, so the line
/// reaches past the body's inset to the panel's edges.
fn section_line(ui: &egui::Ui, rect: egui::Rect) {
    let clip = ui.clip_rect();
    let y = rect.bottom() - 0.5;
    // A menu has no panel edges to run to: the line spans its own row, or it would cross the canvas beside the popup.
    let (x0, x1) = if egui::containers::menu::is_in_menu(ui) { (rect.left(), rect.right()) } else { (clip.left(), clip.right()) };
    ui.painter().line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(BORDER_WIDTH, SEPARATOR));
}

/// The section header's row height and the room around it.
const SECTION_H: f32 = 26.0;
const SECTION_ABOVE: f32 = 6.0;
const SECTION_BELOW: f32 = 4.0;
/// The widest a section header grows inside a menu (the File menu's width, so the header fills it, never more).
pub const MENU_SECTION_MAX_W: f32 = 320.0;
/// The value box at the end of a slider row, wide enough for "100.0 %" and "2000.0 px" with the box padding (QA-0242).
pub const ROW_VALUE_W: f32 = 76.0;
/// The rail never gets narrower than this; the name column gives way first.
pub const ROW_RAIL_MIN: f32 = 48.0;

/// A dock's slider row (mockup paint-redesign/docks/brush_dropdown.png): the name left-aligned in its column, the
/// rail, then the value box, all inside the width so nothing is cut at the right edge. `strong` draws the name
/// brighter (a setting changed from its default); `help` is the tooltip on the name and the rail.
pub fn slider_row(ui: &mut egui::Ui, label: &str, help: &str, strong: bool, slider: crate::theme::kit::Slider<'_>) -> egui::Response {
    ui.horizontal(|ui| {
        let w = ui.available_width();
        let gap = ui.spacing().item_spacing.x;
        let h = ui.spacing().interact_size.y;
        let label_w = (w * 0.36).min(LABEL_W).min((w - ROW_VALUE_W - ROW_RAIL_MIN - 2.0 * gap).max(0.0));
        let col = if strong { TEXT } else { TEXT_SECONDARY };
        ui.allocate_ui_with_layout(vec2(label_w, h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(label_w);
            ui.add(egui::Label::new(egui::RichText::new(label).color(col)).truncate()).on_hover_text(help);
        });
        ui.spacing_mut().interact_size.x = ROW_VALUE_W;
        ui.spacing_mut().slider_width = (w - label_w - ROW_VALUE_W - 2.0 * gap).max(ROW_RAIL_MIN);
        ui.add(slider).on_hover_text(help)
    })
    .inner
}

pub fn bar_row(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    left: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    // The two-slot form of the shared bar (`theme::bar`): one placing and wrapping rule for every bar.
    let height = ui.spacing().interact_size.y;
    crate::theme::bar(
        ui,
        // Scoped to where it is drawn, so two bars with the same id on screen keep their own widths.
        &format!("bar_row_{:?}", ui.scope_id().with(&id)),
        height,
        crate::theme::Slots { left: Some(Box::new(left)), centre: None, right: Some(Box::new(right)) },
    );
}

// `right` is laid out right to left: add the main action first so it ends up right-most.
pub fn top_bar(ui: &mut egui::Ui, id: &str, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    // No side margin of its own: the bar keeps size::INSET at each end.
    egui::Panel::top(egui::Id::unique(id).with("kiln_top_bar")).frame(bar_card().inner_margin(egui::Margin::symmetric(0, 6))).show(
        ui,
        |ui| {
            heat_lines(ui, ui.max_rect().expand2(vec2(0.0, 6.0)), 0.4);
            bar_row(ui, id, left, right);
            let under = ui.min_rect().expand2(vec2(0.0, 5.0));
            ui.painter().with_clip_rect(under.expand(2.0)).rect_filled(
                Rect::from_min_max(pos2(under.left(), under.bottom() - 2.0), under.max),
                0.0,
                accent().gamma_multiply(0.75),
            );
        },
    );
}

/// The red corner of a module or game package that is not reworked yet (`Module::reworked`, a package's
/// `"reworked"` in kiln_plugin.json), in the top-right corner of [param r].
pub fn not_reworked_corner(p: &egui::Painter, r: egui::Rect) {
    let size = 11.0;
    let tip = egui::pos2(r.right() - 3.0, r.top() + 3.0);
    p.add(egui::Shape::convex_polygon(vec![tip + egui::vec2(-size, 0.0), tip, tip + egui::vec2(0.0, size)], DANGER, egui::Stroke::NONE));
}

/// The body text size where `ui` is: text::BODY, or text::PANEL inside docked chrome (`theme::chrome_scale`), so the
/// kit widgets follow the one type scale of the screen they are on.
fn body(ui: &egui::Ui) -> f32 {
    ui.style().text_styles.get(&egui::TextStyle::Body).map_or(crate::theme::text::BODY, |f| f.size)
}
