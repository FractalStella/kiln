//! Words on the board, and the field in which names and comments are typed.
use super::laid::{LaidItem, NAME, TITLE};
use super::view::{BoardView, Frame};
use super::{Desk, Thing};
use egui::{CursorIcon, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use kiln_controls::{Field, by_hand, keyboard, tip};
use kiln_look::colours::{ACCENT, BAR, NOTE, SEPARATOR, TEXT, faded};
use kiln_look::sizes::{BORDER, CONTROL, ROUND, SELECTED_EDGE, gap, text};
use kiln_nodes::board::{Board, Comment, Place};
use kiln_nodes::id::Id;
use std::collections::BTreeMap;

/// The size of a new comment, and the least that one can be made.
const NEW: [u32; 2] = [240, 96];
const LEAST: f32 = 60.0;
/// The room for a name and for a comment while it is typed, on screen.
const NAME_WIDTH: f32 = 180.0;
const FIELD: Vec2 = vec2(240.0, 84.0);
/// The corner by which something is made larger, in the units of its layer.
const CORNER: f32 = 12.0;

/// What is typed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Typed {
    /// The name of a canvas.
    Canvas(Place),
    /// The name of a document with several canvases.
    Document(Id),
    /// The name of a group, by its document and id.
    Group(Id, Id),
    Comment(Place),
    /// One that is put on this board at this place, in this group, once something is typed.
    New(Id, [i32; 2], Option<Id>),
}

pub(super) struct Typing {
    what: Typed,
    words: String,
    /// The field was drawn, so it can lose the keyboard.
    is_shown: bool,
}

impl Typing {
    pub fn is_there(&self, boards: &BTreeMap<Id, Board>) -> bool {
        match self.what {
            Typed::Canvas(place) | Typed::Comment(place) => boards.get(&place.document).is_some_and(|board| board.has(place.item)),
            Typed::Group(document, id) => boards.get(&document).is_some_and(|board| board.groups.contains_key(&id)),
            Typed::Document(document) | Typed::New(document, ..) => boards.contains_key(&document),
        }
    }
}

impl BoardView {
    pub(super) fn is_typing(&self, what: Typed) -> bool {
        self.typing.as_ref().is_some_and(|typing| typing.what == what)
    }
    pub(super) fn start_typing(&mut self, what: Typed, words: String) {
        self.moving = None;
        self.typing = Some(Typing { what, words, is_shown: false });
    }

    pub(super) fn show_comments(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame) {
        for LaidItem { place, at } in &frame.laid.comments {
            let (place, at) = (*place, *at);
            if !at.intersects(frame.area) || self.is_typing(Typed::Comment(place)) {
                continue;
            }
            let Some(comment) = desk.boards.get(&place.document).and_then(|board| board.comments.get(&place.item.id())) else { continue };
            let words = comment.text.clone();
            let zoom = frame.view.zoom;
            let mut layer = self.layer(ui, frame, (place, "comment"), at.min, zoom);
            let own = Rect::from_min_size(Pos2::ZERO, at.size() / zoom);
            let thing = Thing::Item(place);
            let hit =
                by_hand::at(&layer, own, frame.id.with((place, "whole comment")), Sense::click_and_drag(), &format!("Comment: {words}"));
            let is_picked = self.picked.contains(&thing);
            let edge = if is_picked { Stroke::new(SELECTED_EDGE, ACCENT) } else { Stroke::new(BORDER, faded(NOTE, 120)) };
            let p = layer.painter().with_clip_rect(layer.clip_rect().intersect(own.expand(SELECTED_EDGE)));
            p.rect(own, ROUND, BAR, edge, StrokeKind::Inside);
            p.rect_filled(own.with_max_x(gap::S), ROUND, NOTE);
            let inner = own.shrink2(vec2(gap::L, gap::M));
            let laid = p.layout(words.clone(), FontId::proportional(text::BODY), TEXT, inner.width().max(1.0));
            p.galley(inner.min, laid, TEXT);
            self.use_thing(ui, desk, frame, thing, &hit);
            if hit.double_clicked() {
                self.start_typing(Typed::Comment(place), words);
            }
            self.show_menu(desk, thing, &hit);
            tip::titled(hit.on_hover_cursor(CursorIcon::Grab), "Comment", "Drag to move it. Double-click to change it");
            if let Some(by) = self.corner(&mut layer, frame, place, own, is_picked) {
                self.does(desk, "Resize comment", format!("{place:?} size"), |whole| {
                    whole.edit_comment(place, |comment| {
                        comment.size = [0, 1].map(|side| (comment.size[side] as f32 + by[side]).max(LEAST).round() as u32);
                    })
                });
            }
        }
    }

    /// The corner that makes a picked thing larger. Gives how far it is dragged since it was pressed, on the board: single steps
    /// would be lost where things have whole sizes.
    pub(super) fn corner(&self, layer: &mut Ui, frame: &Frame, place: Place, own: Rect, is_picked: bool) -> Option<Vec2> {
        if !is_picked || frame.moves_view {
            return None;
        }
        let at = Rect::from_min_max(own.max - Vec2::splat(CORNER), own.max);
        let hit = by_hand::at(layer, at, frame.id.with((place, "corner")), Sense::drag(), "Drag to change the size");
        let ink = if hit.hovered() || hit.dragged() { ACCENT } else { SEPARATOR };
        for step in [0.3, 0.7] {
            let way = CORNER * step;
            layer.painter().line_segment([own.max - vec2(way, gap::XS), own.max - vec2(gap::XS, way)], Stroke::new(BORDER, ink));
        }
        let hit = hit.on_hover_cursor(CursorIcon::ResizeNwSe);
        let (from, to) = layer.input(|i| (i.pointer.press_origin(), i.pointer.latest_pos()));
        hit.dragged().then(|| Some((to? - from?) / frame.view.zoom)).flatten()
    }

    /// The field for what is typed now. It takes what was typed when it is left, and Esc drops it.
    pub(super) fn type_name(&mut self, above: &mut Ui, desk: &mut Desk, frame: &Frame) {
        let Some(Typing { what, mut words, is_shown }) = self.typing.take() else { return };
        let laid = &frame.laid;
        let place = match what {
            Typed::Canvas(place) => {
                laid.shown.get(&place).map(|at| Rect::from_min_size(pos2(at.left(), at.top() - NAME), vec2(NAME_WIDTH, CONTROL)))
            }
            Typed::Group(document, id) => laid.groups.iter().find(|group| group.key() == (document, id)).map(|group| {
                Rect::from_min_size(group.at.min + vec2(CONTROL + gap::S, (TITLE - CONTROL) * 0.5), vec2(NAME_WIDTH, CONTROL))
            }),
            Typed::Document(id) => {
                let item = laid.documents.iter().find(|item| item.place.item.id() == id);
                item.map(|item| Rect::from_min_size(item.at.min, vec2(NAME_WIDTH, CONTROL)))
            }
            Typed::Comment(place) => laid.shown.get(&place).map(|at| Rect::from_min_size(at.min, at.size().max(FIELD))),
            Typed::New(document, [x, y], _) => {
                let at = pos2(x as f32, y as f32) + laid.stands.corner(document);
                Some(Rect::from_min_size(frame.view.to_screen(at), FIELD))
            }
        };
        let Some(place) = place else { return };
        // Asked before the field is drawn: Esc also takes the keyboard from it.
        let is_dropped = above.input(|i| i.key_pressed(Key::Escape));
        let id = frame.id.with("typed");
        let is_name = matches!(what, Typed::Canvas(_) | Typed::Document(_) | Typed::Group(..));
        let hit = above.place(place, |ui: &mut Ui| {
            if is_name {
                return Field::line(&mut words, "Name").id(id).width(place.width()).show(ui);
            }
            let line = ui.text_style_height(&egui::TextStyle::Body).max(1.0);
            let rows = ((place.height() - gap::M) / line).floor().max(1.0) as usize;
            Field::lines(&mut words, rows, "Comment").id(id).width(place.width()).show(ui)
        });
        if !is_shown {
            // Selected, so that typing replaces a name. Words are typed on.
            keyboard::select_from(above.ctx(), id, if is_name { 0 } else { words.chars().count() });
        } else if is_dropped {
            return;
        } else if hit.lost_focus() || !hit.has_focus() {
            return self.typed(desk, what, words.trim());
        }
        self.typing = Some(Typing { what, words, is_shown: true });
    }

    /// Keeps what was typed. A name that is left empty stays as it was, and a comment without words goes.
    fn typed(&mut self, desk: &mut Desk, what: Typed, words: &str) {
        let mut whole = desk.whole();
        let (name, change) = match what {
            Typed::Canvas(_) | Typed::Document(_) | Typed::Group(..) if words.is_empty() => return,
            Typed::Canvas(place) => ("Rename canvas", whole.rename_canvas(place, words)),
            Typed::Document(id) => ("Rename", whole.rename_document(id, words)),
            Typed::Group(document, id) => ("Rename group", whole.edit_group(document, id, |group| group.name = words.into())),
            Typed::Comment(place) if words.is_empty() => ("Delete comment", whole.remove(&[place]).unwrap_or_default()),
            Typed::Comment(place) => ("Change comment", whole.edit_comment(place, |comment| comment.text = words.into())),
            Typed::New(..) if words.is_empty() => return,
            Typed::New(document, at, group) => {
                let comment = Comment { text: words.into(), at, size: NEW, group, ..Comment::default() };
                let (place, change) = whole.add_comment(document, comment);
                self.picked = [Thing::Item(place)].into();
                ("Add comment", change)
            }
        };
        self.did(name, change);
    }
}
