use eframe::egui::{self};

pub fn undo_steps(ctx: &egui::Context, id: egui::Id, pause: f32) {
    let applied = id.with("undo_pause");
    if ctx.data(|d| d.get_temp::<f32>(applied)) == Some(pause) {
        return;
    }
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let settings = egui::util::undoer::Settings { stable_time: pause.clamp(0.2, 5.0), ..Default::default() };
    state.set_undoer(egui::util::undoer::Undoer::with_settings(settings));
    state.store(ctx, id);
    ctx.data_mut(|d| d.insert_temp(applied, pause));
}

pub fn moved_text(text: &str, from: usize, to: usize, drop: usize) -> Option<(String, usize, usize)> {
    if to <= from || (drop >= from && drop <= to) {
        return None;
    }
    let chars: Vec<char> = text.chars().collect();
    if to > chars.len() || drop > chars.len() {
        return None;
    }
    let piece: Vec<char> = chars[from..to].to_vec();
    let mut rest: Vec<char> = chars[..from].to_vec();
    rest.extend_from_slice(&chars[to..]);
    let at = if drop > to { drop - piece.len() } else { drop };
    let mut out: Vec<char> = rest[..at].to_vec();
    out.extend_from_slice(&piece);
    out.extend_from_slice(&rest[at..]);
    Some((out.into_iter().collect(), at, at + piece.len()))
}

pub fn drag_text(
    ctx: &egui::Context,
    id: egui::Id,
    response: &egui::Response,
    galley: &std::sync::Arc<egui::Galley>,
    top: egui::Pos2,
    text: &mut String,
    now: Option<egui::text::CCursorRange>,
) -> Option<usize> {
    use egui::text::{CCursor, CCursorRange};
    let before_key = id.with("selection_before");
    let drag_key = id.with("moving_text");
    let before: Option<(usize, usize)> = ctx.data(|d| d.get_temp(before_key));
    let moving: Option<(usize, usize)> = ctx.data(|d| d.get_temp(drag_key));
    let pointer = ctx.input(|i| i.pointer.latest_pos());
    let index_at = |p: egui::Pos2| galley.cursor_from_pos(p - top).index.0;
    let keep = |range: (usize, usize)| {
        let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(range.0), CCursor::new(range.1))));
        state.store(ctx, id);
    };
    let mut result = None;
    let pressed = ctx.input(|i| i.pointer.primary_pressed());
    if moving.is_none() && pressed {
        if let (Some((a, b)), Some(p)) = (before.filter(|(a, b)| b > a), ctx.input(|i| i.pointer.press_origin())) {
            let at = index_at(p);
            if response.rect.contains(p) && at > a && at < b {
                ctx.data_mut(|d| d.insert_temp(drag_key, (a, b)));
                ctx.data_mut(|d| d.insert_temp(id.with("moving_from"), p));
                keep((a, b));
            }
        }
    } else if let Some((a, b)) = moving {
        if ctx.input(|i| i.pointer.primary_down()) {
            keep((a, b));
            if let Some(p) = pointer {
                let at = galley.pos_from_cursor(CCursor::new(index_at(p)));
                response.ctx.layer_painter(response.layer_id).line_segment(
                    [top + at.min.to_vec2(), top + egui::vec2(at.min.x, at.max.y)],
                    egui::Stroke::new(2.0, crate::theme::EMBER_HI),
                );
            }
        } else {
            ctx.data_mut(|d| d.remove::<(usize, usize)>(drag_key));
            let drop = pointer.map(index_at).unwrap_or(a);
            let start: Option<egui::Pos2> = ctx.data(|d| d.get_temp(id.with("moving_from")));
            let travelled = start.zip(pointer).map_or(0.0, |(x, y)| x.distance(y));
            if travelled < 4.0 {
                keep((drop, drop));
                result = Some(drop);
            } else if let Some((next, x, y)) = moved_text(text, a, b, drop) {
                *text = next;
                keep((x, y));
                result = Some(y);
            } else {
                keep((a, b));
            }
        }
    }
    let selected = ctx
        .data(|d| d.get_temp::<(usize, usize)>(drag_key))
        .or_else(|| now.map(|r| (r.primary.index.0.min(r.secondary.index.0), r.primary.index.0.max(r.secondary.index.0))));
    if let Some(range) = selected {
        ctx.data_mut(|d| d.insert_temp(before_key, range));
    }
    result
}
