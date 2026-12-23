use super::*;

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
    let state = look::State::of(&resp, false);
    look::control(p, rect, state);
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
    crate::theme::kit::settings_menu(button, |ui| {
        ui.set_width(EXPORT_WIDTH);
        section(ui, "Export");
        add(ui);
    });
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
    p.rect_filled(rect, 5.0, if resp.hovered() { a(colour, 48) } else { CONTROL });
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
    let config = crate::theme::kit::settings_menu_config();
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
    crate::theme::kit::settings_menu(&r, |ui| {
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

/// The tooltip of an icon-only button: `tip`, or the icon's name in sentence case when no tip was given.
pub fn icon_tip(id: &str, tip: &str) -> String {
    if !tip.trim().is_empty() {
        return tip.to_string();
    }
    let words = id.replace(['_', '-'], " ");
    let mut c = words.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

pub fn icon_menu(ui: &mut egui::Ui, id: &str, tip: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::InnerResponse<()> {
    let r = icon_btn(ui, id, tip);
    crate::theme::kit::settings_menu(&r, |ui| {
        ui.set_min_width(160.0);
        add(ui);
    });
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
    look::choice(p, rect, look::State::of(&resp, open));
    let col = if open || resp.hovered() { TEXT } else { TEXT_SECONDARY };
    glyph(p, glyph_id, rect.left_center() + vec2(14.0, 0.0), glyph_tint(glyph_id));
    p.galley(pos2(rect.min.x + 30.0, rect.center().y - gal.size().y / 2.0), gal, col);
    let c = pos2(rect.max.x - 11.0, rect.center().y + 0.5);
    p.line_segment([c + vec2(-3.0, -1.5), c + vec2(0.0, 1.5)], Stroke::new(1.0, TEXT_MUTED));
    p.line_segment([c + vec2(0.0, 1.5), c + vec2(3.0, -1.5)], Stroke::new(1.0, TEXT_MUTED));
    crate::theme::kit::settings_menu(&resp, |ui| {
        ui.set_min_width(180.0);
        add(ui);
    });
    resp
}

/// A menu in a menu bar: the name with its icon, opening a menu of entries (Image, Filter, View, World, Camera).
pub fn icon_menu_text(ui: &mut egui::Ui, id: &str, text: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let r = icon_text_button(ui, id, text, false, &format!("{text} menu"));
    crate::theme::kit::settings_menu(&r, |ui| {
        ui.set_min_width(160.0);
        add(ui);
    });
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

/// The height a `section_row` takes with the room around it.
pub const SECTION_ROW: f32 = SECTION_ABOVE + SECTION_H + SECTION_BELOW;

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

/// The body text size where `ui` is, so the kit widgets follow the type scale of the screen they are on.
fn body(ui: &egui::Ui) -> f32 {
    ui.style().text_styles.get(&egui::TextStyle::Body).map_or(crate::theme::text::BODY, |f| f.size)
}
