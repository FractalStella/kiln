//! Groups: the frame round one that is open, and the box of one that is closed.
use super::canvases::draw;
use super::comments::Typed;
use super::laid::{HEAD, LaidGroup, Owner, PICTURES, SETTING, TITLE};
use super::view::{BoardView, Frame};
use super::{Desk, Thing, WIDTH, colour};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use kiln_base::text::count;
use kiln_controls::colour::swatch;
use kiln_controls::text::one_line;
use kiln_controls::{button, by_hand, tip};
use kiln_look::colours::{ACCENT, BAR, TEXT, TEXT_MUTED, TEXT_SECONDARY, faded};
use kiln_look::fonts::medium;
use kiln_look::sizes::{BORDER, CONTROL, ICON, ROUND, ROW, SELECTED_EDGE, gap, text};
use kiln_nodes::board::Item;
use kiln_nodes::kind::Called;

/// A frame narrower than this on screen shows no title.
const LEAST: f32 = 48.0;
/// The size on screen from which what is in a card can be read.
pub(super) const READABLE: f32 = 0.6;

/// The corners of a title: those below it are not round.
pub(super) const HEAD_ROUND: CornerRadius = CornerRadius { nw: ROUND as u8, ne: ROUND as u8, sw: 0, se: 0 };

/// The colour of the edge of something, and how wide it is.
pub(super) fn edge(is_picked: bool, lands: bool, rest: Color32) -> Stroke {
    if is_picked || lands { Stroke::new(SELECTED_EDGE, ACCENT) } else { Stroke::new(BORDER, rest) }
}

/// A card that is too small to read: only its name, as large as it can be.
pub(super) fn only_name(ui: &Ui, own: Rect, scale: f32, name: &str) {
    const SMALLEST: f32 = 7.0;
    let room = own.width() - 2.0 * gap::S;
    let size = (text::SMALL / scale).min(own.height() * 0.5);
    if size * scale < SMALLEST {
        return;
    }
    let name = one_line(ui.painter(), name, FontId::new(size, medium()), TEXT, room);
    ui.painter().galley(Align2::CENTER_CENTER.anchor_size(own.center(), name.size()).min, name, TEXT);
}

/// The name beside a dot, `line` down, with the colour that it stands for.
pub(super) fn dot_words(ui: &Ui, called: &Called, line: f32, right: bool) {
    const SWATCH: f32 = gap::L;
    let has_swatch = called.colour.is_some() || called.is_gone;
    let aside = if has_swatch { SWATCH + gap::S } else { 0.0 };
    let ink = if called.is_gone { TEXT_MUTED } else { TEXT_SECONDARY };
    let words = one_line(ui.painter(), &called.name, FontId::proportional(text::SMALL), ink, WIDTH * 0.5 - gap::L - aside);
    let (align, x) = if right { (Align2::RIGHT_CENTER, WIDTH - gap::L) } else { (Align2::LEFT_CENTER, gap::L) };
    if has_swatch {
        let at = align.anchor_size(pos2(x, line), Vec2::splat(SWATCH));
        swatch(ui.painter(), at, called.colour.filter(|_| !called.is_gone).map(|[r, g, b]| [r, g, b, u8::MAX]));
    }
    let x = if right { x - aside } else { x + aside };
    ui.painter().galley(align.anchor_size(pos2(x, line), words.size()).min, words, ink);
}

impl BoardView {
    /// Whether the dragged things would land in this group.
    fn lands(&self, group: &LaidGroup) -> bool {
        self.moving.as_ref().is_some_and(|moving| moving.into == Some(group.key()))
    }

    /// The frames of the open groups, under everything else.
    pub(super) fn show_frames(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame) {
        for group in frame.laid.groups.iter().filter(|group| !group.is_closed && group.at.intersects(frame.area)) {
            let Some(own) = desk.boards.get(&group.document).and_then(|board| board.groups.get(&group.id)) else { continue };
            let (name, tint) = (own.name.clone(), colour(own.colour));
            let thing = Thing::Group(group.document, group.id);
            let lands = self.lands(group);
            let fill = faded(tint, if lands { 44 } else { 16 });
            ui.painter().rect(group.at, ROUND, fill, edge(self.picked.contains(&thing), lands, faded(tint, 110)), StrokeKind::Inside);
            if group.at.width() < LEAST {
                continue;
            }
            let title = Rect::from_min_size(group.at.min, vec2(group.at.width(), TITLE));
            let hit = by_hand::at(ui, title, frame.id.with((group.key(), "title")), Sense::click_and_drag(), &name);
            self.group_title(ui, desk, frame, group, &hit, &name);
            if !self.is_typing(Typed::Group(group.document, group.id)) {
                let left = title.left() + CONTROL + gap::S;
                let words = one_line(ui.painter(), &name, FontId::new(text::BODY, medium()), tint, title.right() - left - gap::S);
                ui.painter().galley(pos2(left, title.center().y - words.size().y * 0.5), words, tint);
            }
            self.triangle(ui, frame, group, pos2(title.left() + gap::S + ICON * 0.5, title.center().y), tint);
        }
    }

    /// What the program shows over the group of a module: that it stopped, or what to do in an empty one.
    pub(super) fn show_modules(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame) {
        for group in frame.laid.groups.iter().filter(|group| !group.is_closed && group.at.intersects(frame.area)) {
            let board = desk.boards.get(&group.document);
            let Some(module) = board.and_then(|board| board.groups.get(&group.id)?.module.clone()) else { continue };
            let at = group.at.with_min_y(group.at.top() + TITLE);
            let mut inside = ui.new_child(UiBuilder::new().max_rect(at).id_salt((group.key(), "module")));
            inside.set_clip_rect(at.intersect(frame.area));
            desk.face.over_module(&mut inside, &module, at);
        }
    }

    /// What the title of a group does, open or closed.
    fn group_title(&mut self, ui: &Ui, desk: &mut Desk, frame: &Frame, group: &LaidGroup, hit: &Response, name: &str) {
        let thing = Thing::Group(group.document, group.id);
        self.use_thing(ui, desk, frame, thing, hit);
        if hit.double_clicked() {
            if group.is_closed {
                self.closed.remove(&group.key());
            } else {
                self.start_typing(Typed::Group(group.document, group.id), name.into());
            }
        }
        self.show_menu(desk, thing, hit);
        let about = if group.is_closed { "Drag to move it. Double-click to open it" } else { "Drag to move it. Double-click to rename it" };
        tip::titled(hit.clone().on_hover_cursor(CursorIcon::Grab), name, about);
    }

    /// The triangle that closes and opens a group.
    fn triangle(&mut self, ui: &Ui, frame: &Frame, group: &LaidGroup, at: Pos2, ink: Color32) {
        let name = if group.is_closed { "Open the group" } else { "Close the group" };
        let place = Rect::from_center_size(at, Vec2::splat(CONTROL));
        let hit = by_hand::at(ui, place, frame.id.with((group.key(), "triangle")), Sense::click(), name);
        let ink = if hit.hovered() { TEXT } else { ink };
        button::fold_icon(!group.is_closed).draw_sized(ui.painter(), at, ink, ICON * 0.75);
        if hit.clicked() && !frame.moves_view && !self.closed.remove(&group.key()) {
            self.closed.insert(group.key());
        }
        tip::titled(hit, name, "");
    }

    /// The closed groups: each a box with small pictures of its canvases, and the settings that it shows.
    pub(super) fn show_boxes(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame) {
        for group in frame.laid.groups.iter().filter(|group| group.is_closed && group.at.intersects(frame.area)) {
            let Some(own) = desk.boards.get(&group.document).and_then(|board| board.groups.get(&group.id)) else { continue };
            let (name, tint) = (own.name.clone(), colour(own.colour));
            let mut layer = self.layer(ui, frame, (group.key(), "box"), group.at.min, group.scale);
            let ui = &mut layer;
            let whole = Rect::from_min_size(Pos2::ZERO, group.at.size() / group.scale);
            let hit = by_hand::at(ui, whole, frame.id.with((group.key(), "title")), Sense::click_and_drag(), &name);
            let is_picked = self.picked.contains(&Thing::Group(group.document, group.id));
            let lands = self.lands(group);
            ui.painter().rect(whole, ROUND, BAR, edge(is_picked, lands, faded(tint, 160)), StrokeKind::Outside);
            if lands {
                ui.painter().rect_filled(whole, ROUND, faded(tint, 60));
            }
            self.group_title(ui, desk, frame, group, &hit, &name);
            let readable = group.scale >= READABLE;
            if readable {
                self.box_contents(ui, desk, frame, group, (&name, tint));
            } else {
                ui.painter().rect_filled(whole.with_max_x(gap::S), ROUND, tint);
                only_name(ui, whole, group.scale, &name);
            }
            self.show_dots(ui, desk, frame, Owner::Box(group.key()), (group.at.min, group.scale));
        }
    }

    fn box_contents(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame, group: &LaidGroup, (name, tint): (&str, Color32)) {
        let head = Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, HEAD));
        ui.painter().rect_filled(head, HEAD_ROUND, faded(tint, 60));
        self.triangle(ui, frame, group, pos2(gap::S + ICON * 0.5, HEAD * 0.5), tint);
        if !self.is_typing(Typed::Group(group.document, group.id)) {
            let left = CONTROL + gap::S;
            let words = one_line(ui.painter(), name, FontId::new(text::BODY, medium()), TEXT, WIDTH - left - gap::L);
            ui.painter().galley(pos2(left, (HEAD - words.size().y) * 0.5), words, TEXT);
        }
        let shows = |node| group.settings.iter().any(|(own, _)| *own == node);
        let lines = frame.laid.dots_of(Owner::Box(group.key())).map(|dot| (dot, (dot.at.y - group.at.top()) / group.scale));
        for (dot, line) in lines.filter(|(dot, line)| *line > HEAD && (dot.out || *line < group.settings_top() || !shows(dot.place))) {
            dot_words(ui, &Called::new(dot.name.as_str()), line, dot.out);
        }
        let canvases: Vec<_> = group.holds.iter().filter(|place| matches!(place.item, Item::Canvas(_))).copied().collect();
        for (n, place) in canvases.iter().take(PICTURES).enumerate() {
            let room = LaidGroup::picture(n, group.picture_top());
            let size = desk.face.size(*place).max(Vec2::splat(1.0));
            let at = Rect::from_center_size(room.center(), size * (room.size() / size).min_elem());
            self.saw(*place);
            draw(ui, desk, *place, (at, at), self.flipped.contains(place), (None, false));
            ui.painter().rect_stroke(at, 0.0, Stroke::new(BORDER, faded(tint, 90)), StrokeKind::Outside);
        }
        for (n, (node, setting)) in group.settings.iter().enumerate() {
            let at = pos2(gap::M, group.settings_top() + n as f32 * SETTING);
            self.show_setting(ui, desk, *node, setting, Rect::from_min_size(at, vec2(WIDTH - 2.0 * gap::M, CONTROL)));
        }
        let of = |is: fn(&Item) -> bool| group.holds.iter().filter(|place| is(&place.item)).count();
        let parts = [
            (canvases.len(), "canvas"),
            (of(|item| matches!(item, Item::Node(_))), "node"),
            (of(|item| matches!(item, Item::Comment(_))), "comment"),
        ];
        let words: Vec<String> = parts.into_iter().filter(|(n, _)| *n > 0).map(|(n, word)| count(n, word)).collect();
        let at = pos2(WIDTH * 0.5, group.words_top() + ROW * 0.5);
        ui.painter().text(at, Align2::CENTER_CENTER, words.join(", "), FontId::proportional(text::SMALL), TEXT_MUTED);
    }
}
