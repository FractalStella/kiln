//! One row for the user's own things in order (task 2.22): Paint's layers, Rig's layers and bones, Model's outliner and
//! collections. The row decides where the eye, fold arrow, picture, name, lock and marks sit and how a chosen row looks;
//! the list draws what is its own into the parts.
use crate::theme::{self, look, size};
use eframe::egui::{self, Align, Color32, Layout, Rect, Sense, UiBuilder, pos2, vec2};

/// One step of nesting.
pub const INDENT: f32 = theme::SPACE_L;
/// The fold arrow's column, a little wider than its icon: under 18 it is hard to click.
const FOLD_W: f32 = size::ICON + 2.0;
/// The width of `theme::lock_toggle`, kept free while the lock is not shown.
const LOCK_W: f32 = 20.0;
const LOCK_H: f32 = 18.0;

/// The side of a row's picture, in a `size::ROW_TALL` row.
pub const PICTURE: f32 = size::ROW_TALL - 2.0 * size::GAP_S;

/// A row's small picture: the texture (its id and size) over a checker, its shape kept. With none the square is left
/// bare, for a kind icon, so the names line up either way.
pub fn picture(ui: &mut egui::Ui, texture: Option<(egui::TextureId, egui::Vec2)>) -> (Rect, egui::Response) {
    picture_on(ui, texture, None)
}

/// `picture` over a flat `ground` in place of the checker.
pub fn picture_on(ui: &mut egui::Ui, texture: Option<(egui::TextureId, egui::Vec2)>, ground: Option<Color32>) -> (Rect, egui::Response) {
    let (rect, resp) = ui.allocate_exact_size(vec2(PICTURE, PICTURE), Sense::hover());
    if let Some((id, size)) = texture {
        crate::app::wallpaper::solid(ui, rect, crate::app::wallpaper::Solid::Thumbnail);
        match ground {
            Some(ground) => {
                ui.painter().rect_filled(rect, 2.0, ground);
            }
            None => crate::ui::canvas2d::checker_with(ui.painter(), rect, PICTURE / 6.0, theme::CONTROL, theme::DOCK),
        }
        let at = Rect::from_center_size(rect.center(), size * (PICTURE / size.max_elem().max(1.0)));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(id, at, uv, theme::NO_TINT);
        ui.painter().rect_stroke(rect, 2.0, egui::Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Inside);
    }
    (rect, resp)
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

pub struct Row<'a> {
    id: egui::Id,
    name: &'a str,
    said: Option<&'a str>,
    depth: usize,
    inset: f32,
    above: Option<(&'a str, Color32)>,
    height: f32,
    state: look::State,
    ink: Color32,
    eye_right: bool,
    fold: Option<(Option<bool>, &'a str)>,
    lock: Option<bool>,
    column: Option<(&'a str, f32, &'a str)>,
    renaming: bool,
}

pub struct Shown {
    /// The whole row: click to choose, drag to move, right-click for its menu. Its buttons keep their own clicks.
    pub row: egui::Response,
    pub fold_clicked: bool,
    pub lock_clicked: bool,
}

impl<'a> Row<'a> {
    pub fn new(id: egui::Id, name: &'a str) -> Row<'a> {
        Row {
            id,
            name,
            said: None,
            depth: 0,
            inset: 0.0,
            above: None,
            height: size::CONTROL,
            state: look::State::Rest,
            ink: theme::TEXT,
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

    /// Moves the row's parts `inset` further in than its nesting does.
    pub fn inset(mut self, inset: f32) -> Self {
        self.inset = inset;
        self
    }

    /// A small second line over the name, in a `size::ROW_TALL` row; "" for none.
    pub fn above(mut self, text: &'a str, ink: Color32) -> Self {
        self.above = (!text.is_empty()).then_some((text, ink));
        self
    }

    /// What a screen reader says for the row, when the drawn name alone is not enough.
    pub fn said(mut self, said: &'a str) -> Self {
        self.said = Some(said);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        if on {
            self.state = look::State::Selected;
        }
        self
    }

    /// One of several picked rows that is not the one being worked on: the chosen fill without the edge.
    pub fn marked(mut self, on: bool) -> Self {
        if on && self.state != look::State::Selected {
            self.state = look::State::Pressed;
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
    pub fn fold(mut self, open: Option<bool>, tip: &'a str) -> Self {
        self.fold = Some((open, tip));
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

    pub fn show(self, ui: &mut egui::Ui, mut part: impl FnMut(&mut egui::Ui, Part)) -> Shown {
        let slot = look::row_slot(ui);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), self.height), Sense::hover());
        // Registered before the row's own widgets, so buttons keep their clicks (QA-0137).
        let row = ui.interact(rect, self.id, Sense::click_and_drag());
        let row = theme::kit::name_selected(ui, row, self.said.unwrap_or(self.name), self.state == look::State::Selected);
        let hovered = ui.rect_contains_pointer(rect);
        let state = if self.state == look::State::Rest { look::State::row(false, hovered) } else { self.state };
        look::row_in_slot(ui, slot, rect, state);

        let mut shown = Shown { row, fold_clicked: false, lock_clicked: false };
        let inner = UiBuilder::new().id_salt(self.id).max_rect(rect).layout(Layout::left_to_right(Align::Center));
        let ui = &mut ui.new_child(inner);
        ui.spacing_mut().item_spacing.x = size::GAP_S;
        ui.add_space(size::GAP_S + self.depth as f32 * INDENT + self.inset);
        if !self.eye_right {
            part(ui, Part::Eye);
        }
        if let Some((open, tip)) = self.fold {
            match open {
                Some(open) => {
                    let (r, resp) = theme::kit::hand_drawn(ui, vec2(FOLD_W, self.height), Sense::click(), tip);
                    let ink = if resp.hovered() { theme::TEXT } else { theme::TEXT_MUTED };
                    theme::glyph(ui.painter(), if open { "down" } else { "right" }, r.center(), ink);
                    shown.fold_clicked = resp.on_hover_text(tip).clicked();
                }
                None => ui.add_space(FOLD_W + size::GAP_S),
            }
        }
        part(ui, Part::Picture);
        // The right end is placed first, so the name gets all the rest.
        let left = ui.cursor().min.x;
        let rest = Rect::from_min_max(pos2(left, rect.top()), rect.max);
        let tail = &mut ui.new_child(UiBuilder::new().id_salt("tail").max_rect(rest).layout(Layout::right_to_left(Align::Center)));
        tail.spacing_mut().item_spacing.x = size::GAP_S;
        tail.add_space(size::GAP_S);
        if self.eye_right {
            part(tail, Part::Eye);
        }
        if let Some((text, width, tip)) = self.column {
            let (r, resp) = tail.allocate_exact_size(vec2(width, self.height), Sense::hover());
            let font = egui::FontId::proportional(theme::text::BODY);
            theme::text_fit(tail.painter(), r.left_center(), egui::Align2::LEFT_CENTER, text, font, theme::TEXT_MUTED, width, false);
            if !tip.is_empty() {
                resp.on_hover_text(tip);
            }
        }
        if let Some(locked) = self.lock {
            if locked || hovered {
                shown.lock_clicked = theme::lock_toggle(tail, locked).clicked();
            } else {
                // Kept with an allocation like the toggle's: the marks do not move under the pointer, and their ids stay
                // the same, so an open menu or a drag among them survives the pointer leaving the row.
                tail.allocate_exact_size(vec2(LOCK_W, LOCK_H), Sense::hover());
            }
        }
        part(tail, Part::Marks);
        let name_w = (tail.available_width() - size::GAP_S).max(0.0);
        let name = Rect::from_min_size(pos2(left, rect.top()), vec2(name_w, rect.height()));
        if self.renaming {
            let field = &mut ui.new_child(UiBuilder::new().id_salt("name").max_rect(name).layout(Layout::left_to_right(Align::Center)));
            part(field, Part::Name);
        } else {
            let p = ui.painter();
            let line = |text: &str, size: f32, ink: Color32| {
                let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), egui::FontId::proportional(size), ink);
                job.wrap = egui::text::TextWrapping::truncate_at_width(name_w);
                p.layout_job(job)
            };
            let text = line(self.name, theme::text::BODY, self.ink);
            let above = self.above.map(|(above, ink)| (line(above, theme::text::SMALL, ink), ink));
            let tall = text.size().y + above.as_ref().map_or(0.0, |(u, _)| u.size().y);
            let at = pos2(name.left(), name.center().y - tall / 2.0);
            let up = above.as_ref().map_or(0.0, |(u, _)| u.size().y);
            if let Some((above, ink)) = above {
                p.galley(at, above, ink);
            }
            p.galley(at + vec2(0.0, up), text, self.ink);
        }
        shown
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/tree_list/tests.rs"]
mod tests;
