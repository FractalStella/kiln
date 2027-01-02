//! The canvases on the board: the picture of each, and its name above it.
use super::comments::Typed;
use super::laid::{LaidItem, NAME};
use super::look::BESIDE;
use super::view::{BoardView, Frame, adds};
use super::{Desk, Sheet, Thing};
use crate::canvas::View;
use egui::{Align2, CursorIcon, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};
use kiln_controls::text::one_line;
use kiln_controls::{by_hand, menu, tip};
use kiln_look::colours::{ACCENT, BACKGROUND, BAR, CONTROL_EDGE, SELECTED, SEPARATOR, TEXT};
use kiln_look::fonts::medium;
use kiln_look::sizes::{BORDER, ICON_BUTTON, ROUND, SELECTED_EDGE, gap, text};
use kiln_nodes::board::Place;

/// A picture smaller than this on screen shows no name, or the names would lie over other things.
const LEAST: f32 = 64.0;

/// Where a canvas that lies at `at` stands in the work area, as its module sees it. A mirrored one is mirrored where it lies.
fn own_view(rect: Rect, at: Rect, zoom: f32, flip: bool) -> View {
    let middle = (rect.center() - at.min) / zoom;
    let middle = if flip { pos2(at.width() / zoom - middle.x, middle.y) } else { middle.to_pos2() };
    View { flip, ..View::new(rect, middle, zoom) }
}

/// Lets a module draw a canvas of the board in `at`, mirrored or not. `clip` is the part of it that can be seen.
pub(super) fn draw(
    ui: &mut Ui,
    desk: &mut Desk,
    place: Place,
    (at, clip): (Rect, Rect),
    flip: bool,
    (tool, is_open): (Option<Response>, bool),
) {
    let zoom = at.width() / desk.face.size(place).x.max(1.0);
    let sheet = Sheet { view: own_view(ui.clip_rect(), at, zoom, flip), at, tool, is_open, is_full: false };
    draw_sheet(ui, desk, place, &sheet, clip);
}

fn draw_sheet(ui: &mut Ui, desk: &mut Desk, place: Place, sheet: &Sheet, clip: Rect) {
    let mut inside = ui.new_child(UiBuilder::new().max_rect(sheet.at).id_salt((place, "drawn")));
    inside.set_clip_rect(clip.intersect(ui.clip_rect()));
    desk.face.draw(&mut inside, place, sheet);
}

impl BoardView {
    pub(super) fn show_canvases(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame) {
        for LaidItem { place, at } in &frame.laid.canvases {
            // The one in focus is drawn over everything.
            if frame.focus != Some(*place) && at.with_min_y(at.top() - NAME).intersects(frame.area) {
                self.show_canvas(ui, desk, frame, *place, *at);
            }
        }
        // A name is wider than a small canvas. Of two that would lie on each other one shows: that of the canvas in use, and
        // then that of the one under the pointer.
        let is_near = |at: Rect| frame.pointer.is_some_and(|p| at.with_min_y(at.top() - NAME).contains(p));
        let mut all: Vec<&LaidItem> = frame.laid.canvases.iter().filter(|item| frame.focus != Some(item.place)).collect();
        all.sort_by_key(|item| (self.open != Some(item.place), !is_near(item.at)));
        let mut taken = vec![];
        for LaidItem { place, at } in all {
            if at.with_min_y(at.top() - NAME).intersects(frame.area) {
                self.show_name(ui, desk, frame, *place, *at, &mut taken);
            }
        }
    }

    pub(super) fn show_canvas(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame, place: Place, at: Rect) {
        self.saw(place);
        let clip = at.intersect(frame.area);
        if clip.is_positive() {
            let tool = self.enter(ui, desk, frame, place, clip);
            draw(ui, desk, place, (at, clip), self.flipped.contains(&place), (tool, self.open == Some(place)));
        }
        let (edge, width) = match (self.picked.contains(&Thing::Item(place)), self.open == Some(place)) {
            (true, _) => (ACCENT, SELECTED_EDGE),
            // Bright while undo and the tools are about it.
            (_, true) => (if self.in_hand { ACCENT } else { CONTROL_EDGE }, SELECTED_EDGE),
            _ => (SEPARATOR, BORDER),
        };
        ui.painter().rect_stroke(at, 0.0, Stroke::new(width, edge), StrokeKind::Outside);
    }

    /// What a press on a canvas does: the user is in it from then on, and its tool has the pointer at once. With Shift, one
    /// that the user is not in is picked instead.
    fn enter(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame, place: Place, clip: Rect) -> Option<Response> {
        let name = desk.whole().name(place);
        let hit = by_hand::at(ui, clip, frame.id.with((place, "canvas")), Sense::click_and_drag(), &name);
        if frame.moves_view {
            return None;
        }
        let picks = adds(ui) && self.open != Some(place);
        if picks && hit.clicked() {
            self.pick(Thing::Item(place), true);
        }
        // A very quick click is over before its first frame.
        let is_pressed = hit.clicked() || (hit.is_pointer_button_down_on() && ui.input(|i| i.pointer.any_pressed()));
        if !picks && is_pressed {
            self.go_into(Some(place));
            self.picked.clear();
        }
        (self.open == Some(place)).then_some(hit)
    }

    /// The name above a canvas: what it is moved and picked by, with its two buttons while it is in use.
    /// `taken` is where others are already.
    pub(super) fn show_name(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame, place: Place, at: Rect, taken: &mut Vec<Rect>) {
        let strip = Rect::from_min_size(pos2(at.left(), at.top() - NAME), vec2(at.width(), NAME));
        let is_near = frame.pointer.is_some_and(|p| at.union(strip).contains(p));
        let has_buttons = self.open == Some(place) || frame.focus == Some(place) || (is_near && at.width() > 6.0 * ICON_BUTTON);
        let is_small = at.width().min(at.height() * 1.5) < LEAST;
        if self.is_typing(Typed::Canvas(place)) || (is_small && !is_near && !has_buttons) {
            return;
        }
        let buttons = if has_buttons { 2.0 * (ICON_BUTTON + gap::XS) + gap::S } else { 0.0 };
        let name = desk.whole().name(place);
        let room = (at.width() - buttons - 2.0 * gap::M).max(LEAST);
        let words = one_line(ui.painter(), &name, FontId::new(text::BODY, medium()), TEXT, room);
        // In sight also when the corner of the canvas is not. In focus it never leaves, as it is the way out.
        let size = vec2(words.size().x + 2.0 * gap::M, NAME - gap::XS);
        let all = vec2(size.x + buttons, NAME);
        let mut corner = frame.area.min.min(at.max - all).max(strip.min);
        if frame.focus == Some(place) {
            corner = corner.min(frame.area.max - all).max(frame.area.min);
        }
        let pill = Rect::from_min_size(corner, size);
        let whole = Rect::from_min_size(corner, all);
        if taken.iter().any(|other| other.intersects(whole)) {
            return;
        }
        taken.push(whole);
        let thing = Thing::Item(place);
        let hit = by_hand::at(ui, pill, frame.id.with((place, "name")), Sense::click_and_drag(), &format!("Name of {name}"));
        let fill = if self.picked.contains(&thing) { SELECTED } else { BAR };
        ui.painter().rect_filled(pill, ROUND, fill);
        ui.painter().galley(Align2::CENTER_CENTER.anchor_size(pill.center(), words.size()).min, words, TEXT);
        if frame.focus.is_none() {
            self.use_thing(ui, desk, frame, thing, &hit);
            if hit.double_clicked() {
                self.start_typing(Typed::Canvas(place), name.clone());
            }
            self.show_menu(desk, thing, &hit);
            tip::titled(hit.on_hover_cursor(CursorIcon::Grab), &name, "Drag to move it. Double-click to rename it");
        } else {
            menu::right_click(&hit, |ui| self.room_items(ui, place));
        }
        if has_buttons {
            let room = Rect::from_min_size(pill.right_top() + vec2(gap::S, 0.0), vec2(buttons, NAME));
            let mut row = ui.new_child(
                UiBuilder::new().max_rect(room).id_salt((place, "buttons")).layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            row.spacing_mut().item_spacing.x = gap::XS;
            self.canvas_buttons(&mut row, place);
        }
    }

    /// One canvas in the whole work area.
    pub(super) fn show_full(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame, place: Place) {
        let rect = frame.view.rect;
        ui.painter().rect_filled(rect, ROUND, BACKGROUND);
        self.in_hand = true;
        self.saw_only(place);
        let name = desk.whole().name(place);
        let hit = by_hand::at(ui, rect, frame.id.with((place, "full")), Sense::click_and_drag(), &name);
        let at = frame.view.part_to_screen(Rect::from_min_size(Pos2::ZERO, desk.face.size(place)));
        let sheet = Sheet { view: frame.view, at, tool: (!frame.moves_view).then_some(hit), is_open: true, is_full: true };
        draw_sheet(ui, desk, place, &sheet, frame.area);
        self.view_buttons(ui, frame);
        if self.alone {
            return;
        }
        let corner = rect.min + Vec2::splat(BESIDE);
        let words = one_line(ui.painter(), &name, FontId::new(text::BODY, medium()), TEXT, rect.width() * 0.5);
        let pill = Rect::from_min_size(corner, vec2(words.size().x + ICON_BUTTON + 3.0 * gap::M, ICON_BUTTON + gap::S));
        ui.painter().rect_filled(pill, ROUND, BAR);
        // What lies beside the button is not the canvas.
        by_hand::at(ui, pill, frame.id.with("full name"), Sense::click_and_drag(), &format!("Name of {name}"));
        ui.painter().galley(pos2(pill.left() + gap::M, pill.center().y - words.size().y * 0.5), words, TEXT);
        let button = Rect::from_center_size(pos2(pill.right() - gap::S - ICON_BUTTON * 0.5, pill.center().y), Vec2::splat(ICON_BUTTON));
        let mut row =
            ui.new_child(UiBuilder::new().max_rect(button).id_salt("full button").layout(egui::Layout::left_to_right(egui::Align::Center)));
        self.canvas_buttons(&mut row, place);
    }
}
