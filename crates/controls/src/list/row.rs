//! One row for the user's own things in order: layers, bones, an outliner, collections. The row decides where the eye, fold
//! arrow, picture, name, lock and marks sit and how a chosen row looks; the list draws what is its own into the parts.
use crate::colour::checker;
use crate::{Field, button, by_hand, keyboard, menu, text as words};
use egui::{Align, Color32, FontId, Id, Layout, Rect, Response, Sense, Stroke, StrokeKind, TextureId, Ui, UiBuilder, Vec2, pos2, vec2};
use kiln_look::colours::*;
use kiln_look::sizes::{BORDER, CONTROL as HIGH, ICON, ROW_TALL, gap, text};
use kiln_look::{State, states};

/// One step of nesting.
pub const INDENT: f32 = gap::L;
/// The fold arrow's column, a little wider than its icon: under 18 it is hard to click.
const FOLD_W: f32 = ICON + 2.0;
/// The room of a lock, kept while the lock is not shown.
const LOCK: Vec2 = vec2(20.0, 18.0);

/// The side of a row's picture, in a `ROW_TALL` row.
pub const PICTURE: f32 = ROW_TALL - 2.0 * gap::S;

/// A row's small picture: the picture (its id and size) over a checker, its shape kept. With none the square is left
/// bare, for a kind icon, so the names line up either way.
pub fn picture(ui: &mut Ui, texture: Option<(TextureId, Vec2)>) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(PICTURE, PICTURE), Sense::hover());
    if let Some((id, size)) = texture {
        checker(ui.painter(), rect, PICTURE / 6.0, CONTROL, DOCK);
        let at = Rect::from_center_size(rect.center(), size * (PICTURE / size.max_elem().max(1.0)));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(id, at, uv, NO_TINT);
        ui.painter().rect_stroke(rect, 2.0, Stroke::new(BORDER, SEPARATOR), StrokeKind::Inside);
    }
    resp
}

/// What the list draws itself, asked for in this order.
pub enum Part {
    /// The eye: at the left end, or at the right one with `eye_right`.
    Eye,
    /// The picture or kind icon before the name, and any switch that stands with it.
    Picture,
    /// The name's place, only while `renaming`: a text field.
    Name,
    /// Marks before the lock and the right eye, laid out from the right end.
    Marks,
}

/// A row of such a list.
#[must_use = "call `show`"]
pub struct Row<'a> {
    id: Id,
    name: &'a str,
    said: Option<&'a str>,
    above: Option<(&'a str, Color32)>,
    depth: usize,
    height: f32,
    state: State,
    ink: Color32,
    eye_right: bool,
    fold: Option<Option<bool>>,
    lock: Option<bool>,
    column: Option<(&'a str, f32, &'a str)>,
    renaming: bool,
}

/// What was done to a [`Row`].
pub struct Shown {
    /// The whole row: click to choose, drag to move, right-click for its menu. Its buttons keep their own clicks.
    pub row: Response,
    pub fold_clicked: bool,
    pub lock_clicked: bool,
}

impl<'a> Row<'a> {
    pub fn new(id: Id, name: &'a str) -> Row<'a> {
        Row {
            id,
            name,
            said: None,
            above: None,
            depth: 0,
            height: HIGH,
            state: State::Rest,
            ink: TEXT,
            eye_right: false,
            fold: None,
            lock: None,
            column: None,
            renaming: false,
        }
    }

    pub fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// What a screen reader says for the row, when the drawn name alone is not enough.
    pub fn said(mut self, said: &'a str) -> Self {
        self.said = Some(said);
        self
    }

    /// A line of small print over the name, such as how a layer is mixed. The row has to be high enough for two lines.
    pub fn above(mut self, text: &'a str, ink: Color32) -> Self {
        self.above = Some((text, ink));
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        if on {
            self.state = State::Selected;
        }
        self
    }

    /// One of several picked rows that is not the one being worked on: the chosen fill without the edge.
    pub fn marked(mut self, on: bool) -> Self {
        if on && self.state != State::Selected {
            self.state = State::Pressed;
        }
        self
    }

    /// The name's colour: muted for something hidden or locked.
    pub fn ink(mut self, ink: Color32) -> Self {
        self.ink = ink;
        self
    }

    pub fn eye_right(mut self) -> Self {
        self.eye_right = true;
        self
    }

    /// A tree row that folds: `Some(open)` draws the arrow, `None` keeps its column so names line up.
    pub fn fold(mut self, open: Option<bool>) -> Self {
        self.fold = Some(open);
        self
    }

    /// A lock at the right end, shown while locked or under the pointer.
    pub fn lock(mut self, locked: bool) -> Self {
        self.lock = Some(locked);
        self
    }

    /// A quiet word in a column of `width` before the right eye, like the kind of a thing. `tip` says it in full.
    pub fn column(mut self, text: &'a str, width: f32, tip: &'a str) -> Self {
        self.column = Some((text, width, tip));
        self
    }

    pub fn renaming(mut self, on: bool) -> Self {
        self.renaming = on;
        self
    }

    pub fn show(self, ui: &mut Ui, mut part: impl FnMut(&mut Ui, Part)) -> Shown {
        let slot = states::row_slot(ui);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), self.height), Sense::hover());
        // Registered before the row's own widgets, so buttons keep their clicks (QA-0137).
        let row = ui.interact(rect, self.id, Sense::click_and_drag());
        by_hand::say_chosen(ui, &row, self.said.unwrap_or(self.name), self.state == State::Selected);
        let hovered = ui.rect_contains_pointer(rect);
        let state = if self.state == State::Rest { State::row(false, hovered) } else { self.state };
        states::row_in_slot(ui, slot, rect, state);

        let mut shown = Shown { row, fold_clicked: false, lock_clicked: false };
        let inner = UiBuilder::new().id_salt(self.id).max_rect(rect).layout(Layout::left_to_right(Align::Center));
        let ui = &mut ui.new_child(inner);
        ui.spacing_mut().item_spacing.x = gap::S;
        ui.add_space(gap::S + self.depth as f32 * INDENT);
        if !self.eye_right {
            part(ui, Part::Eye);
        }
        if let Some(open) = self.fold {
            match open {
                Some(open) => {
                    let resp = by_hand::area(ui, vec2(FOLD_W, self.height), Sense::click(), if open { "Fold" } else { "Unfold" });
                    let ink = if resp.hovered() { TEXT } else { TEXT_MUTED };
                    button::fold_icon(open).draw(ui.painter(), resp.rect.center(), ink);
                    states::focus_ring(ui, &resp);
                    shown.fold_clicked = resp.clicked();
                }
                None => ui.add_space(FOLD_W + gap::S),
            }
        }
        part(ui, Part::Picture);
        // The right end is placed first, so the name gets all the rest.
        let left = ui.cursor().min.x;
        let rest = Rect::from_min_max(pos2(left, rect.top()), rect.max);
        let tail = &mut ui.new_child(UiBuilder::new().id_salt("tail").max_rect(rest).layout(Layout::right_to_left(Align::Center)));
        tail.spacing_mut().item_spacing.x = gap::S;
        tail.add_space(gap::S);
        if self.eye_right {
            part(tail, Part::Eye);
        }
        if let Some((text, width, tip)) = self.column {
            let (r, resp) = tail.allocate_exact_size(vec2(width, self.height), Sense::hover());
            let font = FontId::proportional(text::BODY);
            let word = words::one_line(tail.painter(), text, font, TEXT_MUTED, width);
            tail.painter().galley(pos2(r.left(), r.center().y - word.size().y / 2.0), word, TEXT_MUTED);
            if !tip.is_empty() {
                resp.on_hover_text(tip);
            }
        }
        if let Some(mut locked) = self.lock {
            if locked || hovered {
                shown.lock_clicked = button::lock(tail, &mut locked).clicked();
            } else {
                // Kept with an allocation like the toggle's: the marks do not move under the pointer, and their ids stay
                // the same, so an open menu or a drag among them survives the pointer leaving the row.
                tail.allocate_exact_size(LOCK, Sense::hover());
            }
        }
        part(tail, Part::Marks);
        let name_w = (tail.available_width() - gap::S).max(0.0);
        let name = Rect::from_min_size(pos2(left, rect.top()), vec2(name_w, rect.height()));
        if self.renaming {
            let field = &mut ui.new_child(UiBuilder::new().id_salt("name").max_rect(name).layout(Layout::left_to_right(Align::Center)));
            part(field, Part::Name);
        } else {
            let font = FontId::proportional(text::BODY);
            let shown_name = words::one_line(ui.painter(), self.name, font, self.ink, name_w);
            let small = self.above.map(|(above, ink)| {
                let font = FontId::proportional(text::SMALL);
                (words::one_line(ui.painter(), above, font, ink, name_w), ink)
            });
            let high = shown_name.size().y + small.as_ref().map_or(0.0, |(small, _)| small.size().y);
            let mut at = pos2(name.left(), name.center().y - high / 2.0);
            if let Some((small, ink)) = small {
                let under = small.size().y;
                ui.painter().galley(at, small, ink);
                at.y += under;
            }
            ui.painter().galley(at, shown_name, self.ink);
        }
        shown
    }
}

/// The field that takes the place of a name while it is changed ([`Part::Name`]). It has the keyboard at once. Gives the
/// name when the typing ends: Enter and a click elsewhere keep it, Esc gives back `before`.
pub fn rename(ui: &mut Ui, id: Id, words: &mut String, before: &str) -> Option<String> {
    let ((), fresh) = menu::kept(ui, id, || ());
    let resp = Field::line(words, "Name").id(id.with("field")).width(f32::INFINITY).show(ui);
    menu::keep(ui, id, ());
    if fresh {
        keyboard::select_from(ui.ctx(), resp.id, 0);
    }
    if fresh || !resp.lost_focus() {
        return None;
    }
    let kept = !ui.input(|i| i.key_pressed(egui::Key::Escape)) && !words.trim().is_empty();
    Some(if kept { words.trim().to_owned() } else { before.to_owned() })
}

/// What a click with Shift chooses in a list: the things from `from` to `to`, both kept. Only `to` when one of them is
/// not listed.
pub fn range_between<T: PartialEq + Copy>(order: &[T], from: T, to: T) -> Vec<T> {
    let at = |thing: T| order.iter().position(|x| *x == thing);
    let (Some(a), Some(b)) = (at(from), at(to)) else { return vec![to] };
    order[a.min(b)..=a.max(b)].to_vec()
}
