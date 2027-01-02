//! What a node says of a picture: words, how much of it each tone takes, and how near its colours are to those of another one.
use crate::palette_form::share_bar;
use egui::{Align, CursorIcon, Layout, Painter, Rect, Response, RichText, Sense, Stroke, TextureId, Ui, pos2, vec2};
use kiln_controls::by_hand;
use kiln_look::colours::{DOCK, NO_TINT, SELECTED_EDGE as LINE_INK, TEXT, TEXT_SECONDARY};
use kiln_look::sizes::{SELECTED_EDGE, gap, text};
use kiln_nodes::board::{Board, Item, Place};
use kiln_nodes::id::Id;
use kiln_nodes::wires::Took;
use kiln_paint_nodes::told::Matches;
use std::collections::{BTreeMap, BTreeSet};

/// The pixels to an inch of a canvas that does not say it, as on a screen.
pub(crate) const SCREEN: f32 = 72.0;
/// How wide the line between two pictures is for the pointer.
const GRIP: f32 = gap::L;
/// The names of three tones, in the order of their shares.
const TONES: [&str; 3] = ["Dark", "Middle", "Light"];

/// Lines of words, one below the other.
pub(crate) fn lines(ui: &mut Ui, lines: &[String]) {
    for line in lines {
        ui.add(egui::Label::new(RichText::new(line).size(text::SMALL).color(TEXT)).truncate());
    }
}

/// How much of a picture is dark, middle and light, as a bar and in words.
pub(crate) fn tones(ui: &mut Ui, shares: [f32; 3]) {
    let parts = kiln_filters::looks::TONES.into_iter().zip(shares).map(|(tone, share)| ([tone; 3], share));
    share_bar(ui, parts, "How much of the picture is dark, middle and light");
    let words: Vec<String> = TONES.iter().zip(shares).map(|(name, share)| format!("{name} {:.0}%", share * 100.0)).collect();
    lines(ui, &[words.join(", ")]);
}

/// How near the colours of each picture are to those of the first, each with its colours in a bar. `names` are those of the pictures.
pub(crate) fn matches(ui: &mut Ui, matches: &Matches, names: &[String]) {
    for (n, one) in matches.0.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let says = if n == 0 { "Reference".into() } else { format!("{:.0}%", one.close * 100.0) };
                ui.label(RichText::new(says).size(text::SMALL).color(TEXT_SECONDARY));
                let name = names.get(n).map_or("Picture", |name| name);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(name).size(text::SMALL).color(TEXT)).truncate());
                });
            });
        });
        share_bar(ui, one.colours.iter().copied(), "How much of the picture each colour takes");
    }
}

/// Two pictures in one place: the first to the left of a line that the user drags, the second to the right. `part` is where the
/// line is, from 0 to 1.
pub(crate) fn compared(ui: &Ui, id: egui::Id, at: Rect, [before, after]: [TextureId; 2], part: &mut f32) -> Response {
    let line = |part: f32| at.left() + at.width() * part;
    let grip = Rect::from_center_size(pos2(line(*part), at.center().y), vec2(GRIP, at.height())).intersect(at);
    let hit = by_hand::at(ui, grip, id, Sense::drag(), "The line between the two pictures").on_hover_cursor(CursorIcon::ResizeHorizontal);
    if let Some(p) = hit.interact_pointer_pos().filter(|_| hit.dragged()) {
        *part = ((p.x - at.left()) / at.width().max(1.0)).clamp(0.0, 1.0);
    }
    let p: &Painter = ui.painter();
    for (picture, from, to) in [(before, 0.0, *part), (after, *part, 1.0)] {
        let shown = Rect::from_min_max(pos2(line(from), at.top()), pos2(line(to), at.bottom()));
        p.image(picture, shown, Rect::from_min_max(pos2(from, 0.0), pos2(to, 1.0)), NO_TINT);
    }
    let edge = Stroke::new(SELECTED_EDGE, LINE_INK);
    // Dark round light, so that it shows on any picture.
    p.vline(line(*part), at.y_range(), Stroke::new(SELECTED_EDGE * 2.0, DOCK));
    p.vline(line(*part), at.y_range(), edge);
    p.circle(pos2(line(*part), at.center().y), gap::S, DOCK, edge);
    hit.on_hover_text("Drag to show more of one picture")
}

/// How many pixels go to an inch where the picture of a node comes from: as the nearest canvas before it says.
pub(crate) fn inches_of(boards: &BTreeMap<Id, Board>, node: Place) -> f32 {
    let mut seen = BTreeSet::from([node]);
    let mut next = vec![node];
    while !next.is_empty() {
        for place in std::mem::take(&mut next) {
            let Some(board) = boards.get(&place.document) else { continue };
            match place.item {
                Item::Canvas(id) => {
                    return board.canvases.get(&id).and_then(|canvas| canvas.other.get("dpi")?.as_f64()).map_or(SCREEN, |dpi| dpi as f32);
                }
                Item::Node(id) => {
                    let wires = board.nodes.get(&id).into_iter().flat_map(|node| node.takes.values().flat_map(Took::wires));
                    next.extend(wires.map(|(_, from)| from.place).filter(|from| seen.insert(*from)));
                }
                Item::Comment(_) | Item::Document(_) => {}
            }
        }
    }
    SCREEN
}
