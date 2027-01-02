//! Nodes: a card with a title, the names of its dots, its picture and its settings. A reroute is only a ring.
use super::frames::{HEAD_ROUND, READABLE, dot_words, edge, only_name};
use super::laid::{HEAD, LaidNode, Owner, SETTING};
use super::view::{BoardView, Frame};
use super::{Desk, Thing, WIDTH, colour};
use egui::{CursorIcon, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use kiln_controls::text::one_line;
use kiln_controls::{by_hand, tip};
use kiln_look::Icon;
use kiln_look::colours::{ACCENT, BACKGROUND, BAR, SEPARATOR, TEXT, TEXT_MUTED, faded};
use kiln_look::fonts::medium;
use kiln_look::sizes::{CONTROL, ICON, ROUND, ROW, SELECTED_EDGE, gap, text};
use kiln_nodes::follow::State;

/// How narrow and how wide a node can be made.
const WIDTHS: [f32; 2] = [60.0, 20_000.0];

impl BoardView {
    pub(super) fn show_cards(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame) {
        for node in frame.laid.nodes.iter().filter(|node| node.at.intersects(frame.area)) {
            self.saw(node.place);
            let mut layer = self.layer(ui, frame, (node.place, "node"), node.at.min, node.scale);
            self.show_card(&mut layer, desk, frame, node);
            self.show_dots(&layer, desk, frame, Owner::Item(node.place), (node.at.min, node.scale));
        }
    }

    fn show_card(&mut self, ui: &mut Ui, desk: &mut Desk, frame: &Frame, node: &LaidNode) {
        let (place, card, thing) = (node.place, &node.card, Thing::Item(node.place));
        let name = desk.whole().name(place);
        let own = Rect::from_min_size(Pos2::ZERO, node.at.size() / node.scale);
        let hit = by_hand::at(ui, own, frame.id.with((place, "card")), Sense::click_and_drag(), &name);
        let is_picked = self.picked.contains(&thing);
        self.use_thing(ui, desk, frame, thing, &hit);
        self.show_menu(desk, thing, &hit);
        let on_head = frame.pointer.is_some_and(|p| node.is_reroute() || p.y < node.at.top() + HEAD * node.scale);
        let hit = hit.on_hover_cursor(CursorIcon::Grab);
        if on_head {
            tip::titled(hit, &name, card.kind.map_or("This Kiln does not know it. It is kept as it is", |kind| kind.tip));
        }
        if node.is_reroute() {
            let ink = if is_picked { ACCENT } else { TEXT_MUTED };
            ui.painter().circle(own.center(), own.width() * 0.5, BAR, Stroke::new(SELECTED_EDGE, ink));
            ui.painter().circle_filled(own.center(), gap::S, BACKGROUND);
            return;
        }
        let board = &desk.boards[&place.document];
        let tint = card.kind.and_then(|kind| board.kinds.colour(kind.key)).map_or(TEXT_MUTED, colour);
        ui.painter().rect(own, ROUND, BAR, edge(is_picked, false, SEPARATOR), StrokeKind::Outside);
        if node.scale < READABLE {
            ui.painter().rect_filled(own.with_max_x(gap::S), ROUND, tint);
            only_name(ui, own, node.scale, &name);
            return;
        }
        let head = Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, HEAD));
        ui.painter().rect_filled(head, HEAD_ROUND, faded(tint, 60));
        let mut left = gap::M;
        if let Some(icon) = card.kind.and_then(|kind| Icon::named(kind.icon)) {
            icon.draw(ui.painter(), pos2(left + ICON * 0.5, HEAD * 0.5), tint);
            left += ICON + gap::S;
        }
        let words = one_line(ui.painter(), &name, FontId::new(text::BODY, medium()), TEXT, WIDTH - left - gap::M);
        ui.painter().galley(pos2(left, (HEAD - words.size().y) * 0.5), words, TEXT);
        if frame.states.get(&place) == Some(&State::Working) {
            ui.painter().rect_filled(head.with_min_y(HEAD - SELECTED_EDGE), 0.0, ACCENT);
        }

        for (n, row) in card.rows.iter().enumerate() {
            let line = HEAD + gap::S + (n as f32 + 0.5) * ROW;
            for (called, right) in [(&row.left, false), (&row.right, true)] {
                if let Some(called) = called {
                    dot_words(ui, called, line, right);
                }
            }
        }
        let wide = WIDTH - 2.0 * gap::M;
        if card.picture > 0.0 {
            let at = Rect::from_min_size(pos2(gap::M, card.picture_top()), vec2(wide, card.picture));
            let mut inside = ui.new_child(UiBuilder::new().max_rect(at).id_salt((place, "picture")));
            inside.set_clip_rect(at.intersect(ui.clip_rect()));
            if let Some(node) = desk.boards[&place.document].nodes.get(&place.item.id()) {
                desk.face.show(&mut inside, place, node, desk.boards, at);
            }
        }
        if let Some((words, ink)) = &card.says {
            let words = one_line(ui.painter(), words, FontId::proportional(text::SMALL), *ink, wide);
            let at = pos2(gap::M, card.says_top() + (ROW - words.size().y) * 0.5);
            ui.painter().galley(at, words, *ink);
        }
        if !card.family.is_empty() {
            let at = Rect::from_min_size(pos2(gap::M, card.family_top()), vec2(wide, CONTROL));
            self.show_family(ui, desk, place, card, at);
        }
        if card.form > 0.0 {
            self.show_form(ui, desk, place, Rect::from_min_size(pos2(gap::M, card.form_top()), vec2(wide, card.form)));
        }
        for (n, setting) in card.settings.iter().enumerate() {
            let at = pos2(gap::M, card.settings_top() + n as f32 * SETTING);
            self.show_setting(ui, desk, place, setting, Rect::from_min_size(at, vec2(wide, CONTROL)));
        }
        if let Some(by) = self.corner(ui, frame, place, own, is_picked) {
            // Larger as a whole, so that what is in it stays as it is laid out.
            self.does(desk, "Resize node", format!("{place:?} width"), |whole| {
                whole.edit_node(place, |node| {
                    let was = node.width.map_or(WIDTH, |width| width as f32);
                    node.width = Some((was + by.x).clamp(WIDTHS[0], WIDTHS[1]).round() as u32);
                })
            });
        }
    }
}
