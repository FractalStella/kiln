//! The bar and the rail: the two chrome strips every module builds its top bars, tool bars, status bars and tool
//! columns from (docs/design.md, Redesign system, Layout). They own spacing, centring and overflow, so no screen
//! sets its own margins or lets a row run off its edge.
//! - A bar is one line of controls in three slots: left, centre and right. Every item sits on one centred line, the
//!   left and right margins are the same, and the centre slot is centred in the bar (so in the window, for a full
//!   width bar) whenever it fits between the other two. When the slots do not fit, the bar wraps onto more lines; it
//!   never cuts an item.
//! - The strips a bar sits in are flush with the window, without a frame of their own: `module_bar` at the top of every
//!   module, `tool_strip` for a tool's options under it, `status_bar` along the bottom, `edge_bar` for a footer.
//! - A rail is one column of square buttons with the same margin on both sides; when it is too short it scrolls with
//!   a floating scrollbar, so the margins stay equal.
use super::size;
use eframe::egui::{self, Rect, pos2, vec2};

/// What the layout check (tests/unit/modules/panel_check.rs) reads: each bar, rail and panel header drawn this
/// frame, with the rectangles of what is in it.
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct Probe {
    pub kind: &'static str,
    pub id: String,
    /// The strip the items must stay inside.
    pub outer: Rect,
    /// (role, rectangle) of each slot, button or tab.
    pub items: Vec<(&'static str, Rect)>,
}

#[cfg(test)]
thread_local! {
    /// What the bars, rails and dock headers drew this frame, for the layout check (tests/unit/modules/panel_check.rs).
    /// One list per thread: tests draw side by side, and one must not read what another drew.
    pub static PROBES: std::cell::RefCell<Vec<Probe>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub fn probe(kind: &'static str, id: &str, outer: Rect, items: Vec<(&'static str, Rect)>) {
    PROBES.with_borrow_mut(|l| l.push(Probe { kind, id: id.to_string(), outer, items }));
}

/// A bar slot: draws its items left to right.
pub type Slot<'a> = Box<dyn FnOnce(&mut egui::Ui) + 'a>;

/// The three slots of a bar; a missing slot takes no room.
#[derive(Default)]
pub struct Slots<'a> {
    pub left: Option<Slot<'a>>,
    pub centre: Option<Slot<'a>>,
    pub right: Option<Slot<'a>>,
}

/// The widths each slot measured on the last frame, to place them before they are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Widths {
    left: f32,
    centre: f32,
    right: f32,
}

/// Where each slot goes in a bar `inner` wide (inside the margins), from the widths they measured: (left start,
/// centre start, right start), or None when they do not fit on one line. A slot not measured yet is 0 wide; a
/// missing centre slot is negative. Pure, so it is tested without a window.
pub fn place(inner: Rect, w: (f32, f32, f32)) -> Option<(f32, Option<f32>, f32)> {
    let (l, c, r) = w;
    let has_centre = c >= 0.0;
    let c = c.max(0.0);
    let gap = size::GAP_L;
    let gaps = |n: usize| gap * n.saturating_sub(1) as f32;
    let used = [l, c, r].iter().filter(|x| **x > 0.0).count();
    if l + c + r + gaps(used) > inner.width() + 0.5 {
        return None;
    }
    let right = inner.right() - r;
    let centre = has_centre.then(|| {
        let ideal = inner.center().x - c / 2.0;
        let lo = inner.left() + l + if l > 0.0 { gap } else { 0.0 };
        let hi = right - c - if r > 0.0 { gap } else { 0.0 };
        ideal.clamp(lo, hi.max(lo))
    });
    Some((inner.left(), centre, right))
}

/// The right slot, laid out from the bar's end leftwards: add its main action first so it ends up right-most (the
/// order every Kiln bar used before this widget).
fn line_from_end(ui: &mut egui::Ui, rect: Rect, slot: Slot) -> (f32, Rect) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
    child.spacing_mut().item_spacing.x = size::GAP_S;
    slot(&mut child);
    let r = child.min_rect();
    ((rect.right() - r.left()).max(0.0), r)
}

fn line(ui: &mut egui::Ui, rect: Rect, slot: Slot) -> (f32, Rect) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.spacing_mut().item_spacing.x = size::GAP_S;
    let x0 = child.cursor().left();
    slot(&mut child);
    ((child.min_rect().right() - x0).max(0.0), child.min_rect())
}

/// Added to the bar's width for a slot that takes several lines, so `place` never takes it for one that fits.
const WIDER: f32 = 1.0;

/// The two ends of a `folding_bar`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
    Left,
    /// Laid out from the bar's end: add the right-most control first.
    Right,
}

/// A bar that never wraps: `draw` gets the end to draw and a fold, 0 with every label out, up to `folds - 1` with
/// everything in icons and menus. The first fold that fits is used. `content` names what is in the bar now (the tool
/// buttons of this selection): widths are kept for each, so a bar opens up again when its content gets shorter.
pub fn folding_bar(
    ui: &mut egui::Ui,
    id: &str,
    content: impl std::hash::Hash + std::fmt::Debug,
    height: f32,
    folds: usize,
    mut draw: impl FnMut(&mut egui::Ui, End, usize),
) {
    let key = egui::Id::unique(("kiln_folding_bar", id, content));
    // The width of (left, right) at each fold; 0 is not drawn yet, so it counts as fitting and is measured now.
    let mut widths: Vec<(f32, f32)> = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    widths.resize(folds.max(1), (0.0, 0.0));
    let full = ui.available_rect_before_wrap();
    let inner = Rect::from_min_max(pos2(full.left() + size::INSET, full.top()), pos2(full.right() - size::INSET, full.top() + height));
    let fits = |w: &(f32, f32)| w.0 + w.1 + size::GAP_L <= inner.width() + 0.5;
    let fold = widths.iter().position(fits).unwrap_or(widths.len() - 1);
    let (right_w, _right) = line_from_end(ui, inner, Box::new(|ui| draw(ui, End::Right, fold)));
    let room = Rect::from_min_max(inner.min, pos2((inner.right() - right_w - size::GAP_L).max(inner.left()), inner.bottom()));
    // In a window too narrow even for the last fold the left end is cut, never drawn over the right one.
    let clip = ui.clip_rect();
    ui.set_clip_rect(clip.intersect(Rect::from_x_y_ranges(clip.left()..=room.right(), clip.y_range())));
    let (left_w, _left) = line(ui, room, Box::new(|ui| draw(ui, End::Left, fold)));
    ui.set_clip_rect(clip);
    let now = (left_w, right_w);
    if !fits(&now) && fold + 1 < widths.len() {
        crate::ui::pointer::discard_pass(ui.ctx(), "a bar folded to fit");
    }
    #[cfg(test)]
    if fits(&now) {
        let used = Rect::from_min_size(full.min, vec2(full.width(), height));
        probe("bar", id, used, vec![("left", _left), ("right", _right)]);
    }
    widths[fold] = now;
    ui.data_mut(|d| d.insert_temp(key, widths));
    ui.advance_cursor_after_rect(Rect::from_min_size(full.min, vec2(full.width(), height)));
}

/// Draws a bar of `height` (one line; it grows by lines when it wraps) over the width left in `ui`, with `INSET`
/// margins at both ends. `id` keeps the slot widths between frames.
pub fn bar(ui: &mut egui::Ui, id: &str, height: f32, slots: Slots) {
    let key = egui::Id::unique(("kiln_bar_widths", id));
    let last: Widths = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let full = ui.available_rect_before_wrap();
    let inner = Rect::from_min_max(pos2(full.left() + size::INSET, full.top()), pos2(full.right() - size::INSET, full.top() + height));
    let mut now = Widths::default();
    let centre_w = if slots.centre.is_some() { last.centre } else { -1.0 };
    let fits = place(inner, (last.left, centre_w, last.right));
    // What each slot drew: the right slot starts after it, and the test probe checks it.
    let mut drawn: Vec<(&'static str, Rect)> = Vec::new();
    let used = match fits {
        Some((lx, cx, rx)) => {
            if let Some(s) = slots.left {
                let (w, r) = line(ui, Rect::from_min_max(pos2(lx, inner.top()), pos2(inner.right(), inner.bottom())), s);
                now.left = w;
                drawn.push(("left", r));
            }
            if let (Some(s), Some(cx)) = (slots.centre, cx) {
                let (w, r) = line(ui, Rect::from_min_max(pos2(cx, inner.top()), pos2(inner.right(), inner.bottom())), s);
                now.centre = w;
                drawn.push(("centre", r));
            }
            if let Some(s) = slots.right {
                // The right slot gets all the room after what is drawn before it, so a field that fills the room it is
                // given (Jams' link field) is not squeezed to last frame's width.
                let before = drawn.iter().map(|(_, r)| r.right()).fold(inner.left(), f32::max);
                let from = if drawn.is_empty() { inner.left() } else { (before + size::GAP_L).min(rx) };
                let (w, r) = line_from_end(ui, Rect::from_min_max(pos2(from.max(inner.left()), inner.top()), inner.max), s);
                now.right = w;
                drawn.push(("right", r));
            }
            // A slot taller than the bar (a fixed-height button) makes the bar taller instead of spilling out.
            drawn.iter().map(|(_, r)| r.height()).fold(height, f32::max)
        }
        None => {
            // Wrapped: each slot on its own line, the right one at the end of the last line when it fits there.
            let mut y = inner.top();
            // What is still free on the last line drawn: the right slot goes there when it fits.
            let mut free = Rect::NOTHING;
            // A slot that takes several lines is wider than what it drew: remembering that width would put it back on
            // one line, where it does not fit, on every second frame.
            let mut row = |ui: &mut egui::Ui, s: Slot, whole: f32| -> f32 {
                let r = Rect::from_min_max(pos2(inner.left(), y), pos2(inner.right(), y + height));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
                child.spacing_mut().item_spacing = vec2(size::GAP_S, size::GAP_S);
                let x0 = child.cursor().left();
                let inner_ui = child.horizontal_wrapped(|ui| {
                    ui.set_min_height(height);
                    s(ui);
                    ui.cursor()
                });
                free = Rect::from_x_y_ranges(inner_ui.inner.left()..=inner.right(), inner_ui.inner.y_range());
                let w = inner_ui.response.rect.right() - x0;
                let lines = inner_ui.response.rect.height().max(height);
                y += lines;
                if lines > height { w.max(whole) } else { w.max(0.0) }
            };
            if let Some(s) = slots.left {
                now.left = row(ui, s, last.left);
            }
            if let Some(s) = slots.centre {
                now.centre = row(ui, s, last.centre);
            }
            if let Some(s) = slots.right {
                let shares = last.right > 0.0 && last.right + size::GAP_L <= free.width() && free.height().is_finite();
                let line = Rect::from_min_max(pos2(inner.left(), y), pos2(inner.right(), y + height));
                let r = if shares { free } else { line };
                let layout = egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(layout));
                child.spacing_mut().item_spacing = vec2(size::GAP_S, size::GAP_S);
                s(&mut child);
                let got = child.min_rect();
                // On several lines its width says nothing: it asks for a line of its own next time, and is measured there.
                let one_line = got.height() <= height.max(if shares { free.height() } else { 0.0 }) + 0.5;
                now.right = if one_line { (inner.right() - got.left()).max(0.0) } else { inner.width() + WIDER };
                // A right slot that drew nothing takes no line of its own.
                if now.right > 0.0 && !shares {
                    y += got.height().max(height);
                }
            }
            y - inner.top()
        }
    };
    ui.advance_cursor_after_rect(Rect::from_min_size(full.min, vec2(full.width(), used)));
    #[cfg(test)]
    if fits.is_some() && now == last {
        probe("bar", id, Rect::from_min_size(full.min, vec2(full.width(), used)), drawn);
    }
    if now != last {
        ui.data_mut(|d| d.insert_temp(key, now));
        // The slots are placed from these widths: draw again at once so the first frame is not off.
        if (now.left - last.left).abs() + (now.centre - last.centre).abs() + (now.right - last.right).abs() > 0.5 {
            crate::ui::pointer::discard_pass(ui.ctx(), "a bar's slots changed width");
        }
    }
}

/// A flush strip along an edge, as tall as its content: no outline, no gap, no drag edge.
fn strip<R>(ui: &mut egui::Ui, panel: egui::Panel, fill: egui::Color32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    panel.frame(super::flush_dock().fill(super::chrome(fill))).resizable(false).show_separator_line(false).show(ui, add).inner
}

/// A flush footer or header in the colour of the panel it belongs to (canvas tabs, a commit button).
pub fn edge_bar<R>(ui: &mut egui::Ui, id: &str, top: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    strip(ui, if top { egui::Panel::top(id) } else { egui::Panel::bottom(id) }, super::DOCK, add)
}

/// A footer of a panel's inset content (a form's fields and button), with nothing drawn around it: `edge_bar`'s dark
/// edge would make it a box.
pub fn inset_foot<R>(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let frame = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, size::GAP_M as i8));
    egui::Panel::bottom(id).frame(frame).resizable(false).show_separator_line(false).show(ui, add).inner
}

/// The strip for tools and their options: solid and fixed above the work, never floating over it.
pub fn tool_strip<R>(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    strip(ui, egui::Panel::top(egui::Id::unique(id).with("kiln_tool_strip")), super::BAR, add)
}

/// A `tool_strip` with the bar's margins around rows that place themselves (options that wrap onto more lines).
pub fn tool_row<R>(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    tool_strip(ui, id, |ui| inset_row().show(ui, add).inner)
}

/// The bar's margins, as a frame without a fill.
pub fn inset_row() -> egui::Frame {
    egui::Frame::NONE.inner_margin(egui::Margin::symmetric(size::INSET as i8, size::GAP_S as i8))
}

/// The row of buttons under a panel's list: create actions first, Delete at the right end.
pub fn footer(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let room = egui::vec2(ui.available_width(), size::FOOTER);
    ui.allocate_ui_with_layout(room, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        // The buttons are more than a narrow dock holds with a wider gap.
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        add(ui);
    });
}

/// The one bar at the top of a module, the same height in all of them. Its menus are not here but in Kiln's ☰
/// (`Tab::menus`). `right` is laid out from the end: add the main action first so it ends up right-most.
pub fn module_bar(ui: &mut egui::Ui, id: &str, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    module_bar_slots(ui, id, Slots { left: Some(Box::new(left)), centre: None, right: Some(Box::new(right)) });
}

/// `module_bar` with something in the middle (play buttons).
pub fn module_bar_slots(ui: &mut egui::Ui, id: &str, slots: Slots) {
    tool_strip(ui, id, |ui| bar(ui, id, size::BAR, slots));
}

/// The bottom line of a module, from window edge to window edge: call it before the side panels. It is always
/// `size::STATUS` high and holds facts (`fact`), each in its own place; what does not fit is cut at the end of `left`.
/// `right` is laid out from the end.
pub fn status_bar(ui: &mut egui::Ui, id: &str, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    let panel = egui::Panel::bottom(egui::Id::unique(id).with("kiln_status_bar")).exact_size(size::STATUS);
    strip(ui, panel, super::PANEL_HEADER, |ui| {
        let full = ui.max_rect();
        let inner = full.shrink2(vec2(size::INSET, 0.0));
        let slot = |ui: &mut egui::Ui, rect: Rect, layout: egui::Layout| {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            child.spacing_mut().item_spacing.x = size::GAP_L;
            child
        };
        let mut end = slot(ui, inner, egui::Layout::right_to_left(egui::Align::Center));
        right(&mut end);
        let end = end.min_rect();
        let room = Rect::from_min_max(inner.min, pos2((end.left() - size::GAP_L).max(inner.left()), inner.bottom()));
        let mut start = slot(ui, room, egui::Layout::left_to_right(egui::Align::Center));
        left(&mut start);
        #[cfg(test)]
        probe("status", id, full, vec![("left", start.min_rect().intersect(room)), ("right", end)]);
        ui.advance_cursor_after_rect(full);
    });
}

/// The widest a fact keeps its place for. A longer one (a file name) still shows whole, but gives the room back.
const FACT_HOLDS: f32 = 160.0;

/// One fact in a status bar. `name` tells it from the others: its place never gets narrower, so the facts after it
/// stand still while its number changes.
pub fn fact(ui: &mut egui::Ui, name: &str, text: impl Into<String>) -> egui::Response {
    fact_ink(ui, name, text, super::TEXT_SECONDARY)
}

/// `fact` in a colour that means something: a warning, an error.
pub fn fact_ink(ui: &mut egui::Ui, name: &str, text: impl Into<String>, ink: egui::Color32) -> egui::Response {
    let (galley, width, text) = fact_words(ui, name, text.into(), ink);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, size::CONTROL), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    ui.painter().galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, ink);
    resp
}

/// A fact that opens what it is about when it is clicked. Under the pointer it is underlined.
pub fn fact_button(ui: &mut egui::Ui, name: &str, text: impl Into<String>, ink: egui::Color32) -> egui::Response {
    let (galley, width, text) = fact_words(ui, name, text.into(), ink);
    let (rect, resp) = super::kit::hand_drawn(ui, vec2(width, size::CONTROL), egui::Sense::click(), &text);
    let words = Rect::from_min_size(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley.size());
    ui.painter().galley(words.min, galley, ink);
    if resp.hovered() || resp.has_focus() {
        ui.painter().hline(words.x_range(), words.bottom(), (super::BORDER_WIDTH, ink));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The words of a fact as drawn, and the width of its place.
fn fact_words(ui: &egui::Ui, name: &str, text: String, ink: egui::Color32) -> (std::sync::Arc<egui::Galley>, f32, String) {
    let galley = ui.painter().layout_no_wrap(text.clone(), egui::FontId::proportional(super::text::SMALL), ink);
    let key = ui.scope_id().with(("kiln_fact", name));
    let held: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
    let width = galley.size().x.ceil().max(held);
    ui.data_mut(|d| d.insert_temp(key, width.min(FACT_HOLDS)));
    (galley, width, text)
}

/// What to do next while a tool of several steps is running, cut to the room left (whole on hover). Everything else
/// about a tool is in its tooltip and in F1.
pub fn hint(ui: &mut egui::Ui, text: &str) -> egui::Response {
    message(ui, text, super::TEXT_MUTED)
}

/// A line that says what just happened, in a colour that means something; cut to the room left (whole on hover).
pub fn message(ui: &mut egui::Ui, text: &str, ink: egui::Color32) -> egui::Response {
    let shown = egui::RichText::new(text).size(super::text::SMALL).color(ink);
    ui.add(egui::Label::new(shown).truncate()).on_hover_text(text)
}

/// How long a message stays in a status bar.
const MESSAGE_SHOWN_SECS: f64 = 5.0;

/// Whether the message `text` of the bar `id` is still new enough to show: an old one never sits there.
pub fn message_fresh(ui: &egui::Ui, id: &str, text: &str) -> bool {
    let key = egui::Id::unique(("kiln_status_message", id));
    let now = ui.input(|i| i.time);
    let (seen, since): (String, f64) = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let since = if seen == text { since } else { now };
    ui.data_mut(|d| d.insert_temp(key, (text.to_string(), since)));
    let left = MESSAGE_SHOWN_SECS - (now - since);
    if text.is_empty() || left <= 0.0 {
        return false;
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
    true
}

fn rail_id(id: &str) -> egui::Id {
    egui::Id::unique(("kiln_rail_columns", id))
}

/// How the rail `id` lays out now: its columns and the height its buttons took in one column.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct RailFit {
    columns: usize,
    one_column: f32,
}

/// The width of a rail of `columns` buttons across: equal gaps between and outside them.
pub fn rail_w(columns: usize) -> f32 {
    columns as f32 * size::TOOL_BUTTON + (columns + 1) as f32 * size::GAP_S
}

/// How wide the rail `id` wants its column to be: one button, or two when one column did not fit its height
/// (the drawing-app habit: a short window shows the tools in two columns instead of hiding some).
pub fn rail_width(ctx: &egui::Context, id: &str) -> f32 {
    let auto = ctx.data(|d| d.get_temp::<RailFit>(rail_id(id))).map_or(1, |f| f.columns.max(1));
    rail_w(rail_chosen(ctx, id).unwrap_or(auto))
}

/// The most columns a rail can be dragged out to.
pub const RAIL_MAX_COLUMNS: usize = 3;

fn rail_chosen_id(id: &str) -> egui::Id {
    egui::Id::unique(("kiln_rail_chosen", id))
}

/// The columns the user dragged the rail `id` to (kept between runs), or None to follow the window's height.
pub fn rail_chosen(ctx: &egui::Context, id: &str) -> Option<usize> {
    ctx.data_mut(|d| d.get_persisted::<usize>(rail_chosen_id(id))).map(|c| c.clamp(1, RAIL_MAX_COLUMNS))
}

/// The columns a rail dragged to `width` holds: the nearest whole number of buttons, 1 to `RAIL_MAX_COLUMNS`.
pub fn rail_columns_for(width: f32) -> usize {
    ((width - size::GAP_S) / (size::TOOL_BUTTON + size::GAP_S)).round().clamp(1.0, RAIL_MAX_COLUMNS as f32) as usize
}

/// A module's tool column: a `rail` in its own strip at the left edge. Returns the width it took.
pub fn tool_column(ui: &mut egui::Ui, id: &str, body: impl FnOnce(&mut egui::Ui, usize)) -> f32 {
    let width = rail_width(ui.ctx(), id);
    let panel = egui::Panel::left(egui::Id::unique(id).with("kiln_tool_column")).exact_size(width).resizable(false);
    panel.frame(super::flush_dock()).show(ui, |ui| rail(ui, id, 0.0, body, |_| {}));
    width
}

/// The rail's scrollbar: the gap beside the buttons (`GAP_S`) less the 1 pt seam stroke the frame counts, so it covers
/// no button.
const RAIL_BAR: f32 = size::GAP_S - 1.0;

/// A rail: square buttons, centred with equal margins in a column `rail_width` wide. `body` adds them, told how many
/// columns there are; anything below them (`foot`) stays pinned to
/// the bottom. When even two columns do not fit, the buttons scroll with a floating scrollbar.
pub fn rail(ui: &mut egui::Ui, id: &str, foot_h: f32, body: impl FnOnce(&mut egui::Ui, usize), foot: impl FnOnce(&mut egui::Ui)) {
    let full = ui.available_rect_before_wrap();
    let top = Rect::from_min_max(full.min, pos2(full.right(), (full.bottom() - foot_h).max(full.top())));
    let key = rail_id(id);
    let mut fit: RailFit = ui.data(|d| d.get_temp(key)).unwrap_or(RailFit { columns: 1, one_column: 0.0 });
    let chosen = rail_chosen(ui.ctx(), id);
    // Columns the user dragged the rail to win over the automatic ones; one column then scrolls when it is too tall.
    let columns = chosen.unwrap_or(fit.columns.max(1));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(top).layout(egui::Layout::top_down(egui::Align::Center)));
    child.set_clip_rect(top.intersect(ui.clip_rect()));
    // The bar fits the rail's right gap with no margins of its own. The shared style's floating width (10) was left in
    // place before, which put the bar over the buttons.
    child.spacing_mut().scroll.floating = true;
    child.spacing_mut().scroll.bar_width = RAIL_BAR;
    child.spacing_mut().scroll.floating_width = RAIL_BAR;
    child.spacing_mut().scroll.bar_inner_margin = 0.0;
    child.spacing_mut().scroll.bar_outer_margin = 0.0;
    child.spacing_mut().scroll.content_margin = egui::Margin::ZERO;
    // The grip is registered before the bar, so where they overlap the bar (drawn later) takes the press and the grip
    // keeps the rest of the strip; with no bar to scroll, the grip has all of it.
    let grip = Rect::from_min_max(pos2(full.right() - size::GAP_S, full.top()), full.max);
    let resp = ui.interact(grip, egui::Id::unique(("kiln_rail_grip", id)), egui::Sense::click_and_drag());
    let out = egui::ScrollArea::vertical().id_salt(("kiln_rail", id)).auto_shrink([false, false]).show(&mut child, |ui| {
        ui.add_space(size::GAP_S);
        let start = ui.cursor().top();
        if columns == 1 {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = size::GAP_S;
                body(ui, 1);
            });
        } else {
            let w = rail_w(columns) - 2.0 * size::GAP_S;
            let x = ui.max_rect().center().x - w / 2.0;
            // Room to spare before the wrap: at exactly `w`, rounding at 140 or 150 % put every button on its own row.
            let r = Rect::from_min_size(pos2(x, start), vec2(w + size::GAP_S / 2.0, f32::INFINITY));
            let mut grid =
                ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true)));
            grid.spacing_mut().item_spacing = vec2(size::GAP_S, size::GAP_S);
            body(&mut grid, columns);
            #[cfg(test)]
            probe("rail_grid", id, full, vec![("buttons", grid.min_rect())]);
            ui.advance_cursor_after_rect(grid.min_rect());
        }
        let r = ui.min_rect();
        Rect::from_min_max(pos2(r.left(), start), r.max)
    });
    let buttons = out.inner;
    // One column that does not fit becomes two; two go back to one once one column fits again, with some slack.
    let room = top.height();
    let want = if columns == 1 {
        fit.one_column = buttons.height() + 2.0 * size::GAP_S;
        if fit.one_column > room { 2 } else { 1 }
    } else if fit.one_column > 0.0 && fit.one_column + size::BREAK_SLACK < room {
        1
    } else {
        columns
    };
    // Only while the rail follows the window: a dragged width stays, and asking for another one on every frame threw
    // every frame away, a press on anything in the window with it.
    if chosen.is_none() && want != columns {
        fit.columns = want;
        crate::ui::pointer::discard_pass(ui.ctx(), "the rail changed its columns");
    }
    ui.data_mut(|d| d.insert_temp(key, fit));
    // The right edge resizes the rail in whole columns of buttons (one is a single vertical line); a double-click
    // gives the choice back to the window's height.
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if resp.double_clicked() {
        ui.ctx().data_mut(|d| d.remove::<usize>(rail_chosen_id(id)));
        crate::ui::pointer::discard_pass(ui.ctx(), "the rail follows the window again");
    } else if resp.dragged()
        && let Some(p) = ui.ctx().pointer_latest_pos()
    {
        let want = rail_columns_for(p.x - full.left());
        if Some(want) != chosen && !(chosen.is_none() && want == columns) {
            ui.ctx().data_mut(|d| d.insert_persisted(rail_chosen_id(id), want));
            crate::ui::pointer::discard_pass(ui.ctx(), "the rail was resized");
        }
    }
    #[cfg(test)]
    probe("rail", id, top, vec![("buttons", buttons)]);
    let bottom = Rect::from_min_max(pos2(full.left(), top.bottom()), full.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bottom).layout(egui::Layout::top_down(egui::Align::Center)));
    foot(&mut child);
    ui.advance_cursor_after_rect(full);
}

/// The one type scale and control size for docked chrome (docs/design.md, Redesign system): every label, button,
/// field and row in a module's bars and docks uses `text::BODY` and `size::CONTROL`, small print `text::SMALL`.
pub fn chrome_scale(style: &mut egui::Style) {
    use egui::{FontFamily, FontId, TextStyle};
    let panel = super::text::BODY;
    style.text_styles.insert(TextStyle::Body, FontId::new(panel, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(panel, FontFamily::Name("medium".into())));
    style.text_styles.insert(TextStyle::Heading, FontId::new(panel, super::semibold()));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(panel, FontFamily::Monospace));
    style.text_styles.insert(TextStyle::Small, FontId::new(super::text::SMALL, FontFamily::Proportional));
    style.spacing.interact_size.y = size::CONTROL;
    // A little less than centring the text height: egui adds the font's line gap below the text.
    style.spacing.button_padding = vec2(size::GAP_M, (size::CONTROL - panel) / 2.0 - super::SPACE_XS);
    style.spacing.item_spacing = vec2(size::GAP_M, size::GAP_S);
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/theme/bars.rs"]
mod tests;
