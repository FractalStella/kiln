use super::highlight::zig;
use super::text::{char_idx, line_col};
use crate::ember::Diag;
use crate::ui::theme;
use eframe::egui::{self, Color32, FontId, Rect, Stroke, pos2, text::CCursor, vec2};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const GUTTER_W: f32 = 60.0;

pub struct Gutter<'a> {
    pub hidden: &'a BTreeSet<usize>,
    pub marks: &'a BTreeSet<usize>,
    pub folds: &'a BTreeSet<usize>,
    pub foldable: bool,
    pub source_lines: &'a [&'a str],
    pub cur_line: usize,
    pub focused: bool,
    pub line_numbers: bool,
    pub exec: Option<u32>,
    pub diags: &'a [Diag],
    pub breakpoint: &'a dyn Fn(u32) -> Option<bool>,
    pub git: &'a BTreeMap<u32, u8>,
}

#[derive(Default)]
pub struct GutterHit {
    pub click: Option<u32>,
    pub fold: Option<u32>,
    pub rclick: Option<u32>,
}

pub fn gutter_rect(gx: f32, edit: Rect) -> Rect {
    Rect::from_min_max(pos2(gx, edit.top()), pos2(gx + GUTTER_W, edit.bottom()))
}

/// The first line of the text that stands below `edge`, for a text whose rows start at `top`. Folded lines do not count.
pub fn first_shown_line(galley: &egui::Galley, top: f32, edge: f32, hidden: &BTreeSet<usize>) -> usize {
    let mut line = 0;
    for row in &galley.rows {
        if top + row.pos.y + row.height() > edge && !hidden.contains(&line) {
            break;
        }
        line += usize::from(row.ends_with_newline);
    }
    line
}

pub fn paint_gutter(ui: &egui::Ui, galley: &Arc<egui::Galley>, top: egui::Pos2, gx: f32, gutter: Rect, g: &Gutter) {
    let painter = ui.painter();
    let mut line = 0u32;
    let mut line_start: bool = true;
    for row in &galley.rows {
        let y = top.y + row.pos.y;
        if g.hidden.contains(&(line as usize)) {
            if row.ends_with_newline {
                line += 1;
                line_start = true;
            }
            continue;
        }
        if line_start {
            let at = line as usize;
            if let Some(kind) = g.git.get(&line) {
                let ink = match *kind {
                    super::git::ADDED => theme::Change::Added.colour(),
                    super::git::CHANGED => theme::Change::Changed.colour(),
                    _ => theme::Change::Removed.colour(),
                };
                if *kind == super::git::REMOVED {
                    painter.add(egui::Shape::convex_polygon(
                        vec![pos2(gx + 3.0, y - 3.0), pos2(gx + 8.0, y), pos2(gx + 3.0, y + 3.0)],
                        ink,
                        Stroke::NONE,
                    ));
                } else {
                    painter.rect_filled(Rect::from_min_size(pos2(gx + 4.0, y + 1.0), vec2(3.0, (row.height() - 2.0).max(2.0))), 0.0, ink);
                }
            }
            if g.marks.contains(&at) {
                painter.rect_filled(Rect::from_min_size(pos2(gx, y + 2.0), vec2(3.0, (row.height() - 4.0).max(2.0))), 1.0, theme::GROUP_6);
            }
            if g.foldable
                && (g.folds.contains(&at) || (ui.rect_contains_pointer(gutter) && super::fold::block_end(g.source_lines, at).is_some()))
            {
                let folded = g.folds.contains(&at);
                theme::fold_mark(
                    painter,
                    pos2(gx + 57.0, y + row.height() * 0.5),
                    !folded,
                    if folded { theme::ACCENT } else { theme::TEXT_MUTED },
                );
            }
        }
        let numbered: bool = line_start && g.line_numbers;
        line_start = row.ends_with_newline;
        if line as usize == g.cur_line && g.focused {
            painter.rect_filled(Rect::from_min_size(pos2(gx + 56.0, y), vec2(2000.0, row.height())), 0.0, theme::a(theme::TEXT, 8));
        }
        if g.exec == Some(line) {
            painter.rect_filled(Rect::from_min_size(pos2(gx, y), vec2(2400.0, row.height())), 0.0, theme::ACCENT.gamma_multiply(0.22));
        }
        let mid = pos2(gx + 9.0, y + row.height() * 0.5);
        let bp: Option<bool> = (g.breakpoint)(line);
        if let Some(conditional) = bp {
            let ink = if conditional { theme::WARNING } else { theme::DANGER };
            painter.rect_filled(Rect::from_min_size(pos2(gx + 56.0, y), vec2(2400.0, row.height())), 0.0, ink.gamma_multiply(0.13));
            painter.rect_filled(Rect::from_min_size(pos2(gx + 56.0, y), vec2(2.0, row.height())), 0.0, ink);
            painter.circle_filled(mid, 5.0, ink);
        }
        if g.exec == Some(line) {
            painter.add(egui::Shape::convex_polygon(
                vec![mid + vec2(-3.0, -4.5), mid + vec2(4.5, 0.0), mid + vec2(-3.0, 4.5)],
                if bp.is_some() { theme::TEXT } else { theme::ACCENT },
                Stroke::NONE,
            ));
        }
        if let Some(d) = g.diags.iter().filter(|d| d.line == line && !d.faded).max_by_key(|d| !d.warn) {
            painter.circle_filled(
                pos2(gx + 22.0, y + row.height() * 0.5),
                3.0,
                if d.warn { crate::theme::WARNING } else { crate::theme::DANGER },
            );
        }
        if numbered {
            painter.text(
                pos2(gx + 50.0, y + row.height() * 0.5),
                egui::Align2::RIGHT_CENTER,
                (line + 1).to_string(),
                FontId::monospace(crate::theme::text::BODY),
                if line as usize == g.cur_line { theme::TEXT } else { theme::TEXT_MUTED },
            );
        }
        if row.ends_with_newline {
            line += 1;
        }
    }
}

pub fn gutter_hit(
    ui: &egui::Ui,
    id: egui::Id,
    galley: &Arc<egui::Galley>,
    top: egui::Pos2,
    gx: f32,
    gutter: Rect,
    hidden: &BTreeSet<usize>,
    source_lines: &[&str],
) -> GutterHit {
    let mut hit = GutterHit::default();
    let gr = crate::theme::kit::name(ui, ui.interact(gutter, id, egui::Sense::click()), "Line gutter");
    if gr.secondary_clicked() {
        if let Some(p) = gr.interact_pointer_pos() {
            let mut l = 0u32;
            for row in &galley.rows {
                let y = top.y + row.pos.y;
                if p.y >= y && p.y < y + row.height() {
                    hit.rclick = Some(l);
                    break;
                }
                if row.ends_with_newline {
                    l += 1;
                }
            }
        }
    }
    if gr.clicked() {
        if let Some(p) = gr.interact_pointer_pos() {
            let mut l = 0u32;
            for row in &galley.rows {
                let y = top.y + row.pos.y;
                if p.y >= y && p.y < y + row.height() && !hidden.contains(&(l as usize)) {
                    if p.x > gx + 52.0 && super::fold::block_end(source_lines, l as usize).is_some() {
                        hit.fold = Some(l);
                    } else {
                        hit.click = Some(l);
                    }
                    break;
                }
                if row.ends_with_newline {
                    l += 1;
                }
            }
        }
    }
    hit
}

pub fn paint_carets(painter: &egui::Painter, galley: &Arc<egui::Galley>, top: egui::Pos2, carets: &[usize]) {
    for caret in carets {
        let rc = galley.pos_from_cursor(CCursor::new(*caret));
        painter.line_segment([top + rc.left_top().to_vec2(), top + rc.left_bottom().to_vec2()], Stroke::new(1.5, theme::ACCENT));
    }
}

pub fn paint_diags(
    painter: &egui::Painter,
    galley: &Arc<egui::Galley>,
    top: egui::Pos2,
    text: &str,
    diags: &[Diag],
    hidden: &BTreeSet<usize>,
) {
    for d in diags.iter().filter(|d| !d.faded && !hidden.contains(&(d.line as usize))) {
        let a = char_idx(text, d.line as usize, d.col as usize);
        let b = char_idx(text, d.line as usize, d.end.max(d.col + 1) as usize);
        let (ra, rb) = (galley.pos_from_cursor(CCursor::new(a)), galley.pos_from_cursor(CCursor::new(b)));
        if (ra.min.y - rb.min.y).abs() < 1.0 {
            zig(
                painter,
                top + vec2(ra.min.x, ra.max.y - 1.0),
                top + vec2(rb.min.x.max(ra.min.x + 6.0), ra.max.y - 1.0),
                if d.warn { crate::theme::WARNING } else { crate::theme::DANGER },
            );
        }
    }
}

/// Code that does nothing, as pieces for `highlight::recolor`.
pub fn faded_spans(text: &str, diags: &[Diag]) -> Vec<(usize, usize, Color32)> {
    let faded = diags.iter().filter(|d| d.faded);
    let place = |d: &Diag, col: u32| char_idx(text, d.line as usize, col as usize);
    let mut spans: Vec<_> = faded.map(|d| (place(d, d.col), place(d, d.end), crate::theme::TEXT_MUTED)).collect();
    spans.sort_by_key(|(from, ..)| *from);
    spans
}

/// The message of each mistake beside its line.
pub fn paint_messages(
    painter: &egui::Painter,
    galley: &Arc<egui::Galley>,
    top: egui::Pos2,
    text: &str,
    diags: &[Diag],
    hidden: &BTreeSet<usize>,
    caret_line: Option<usize>,
) {
    let mut lens: BTreeMap<u32, &Diag> = BTreeMap::new();
    // The message after the line is hidden on the line you are typing on, so a comment or more code can go there; the squiggle and the gutter dot stay.
    for d in diags.iter().filter(|d| !hidden.contains(&(d.line as usize)) && Some(d.line as usize) != caret_line) {
        let keep = lens.get(&d.line).is_none_or(|old| old.warn && !d.warn);
        if keep {
            lens.insert(d.line, d);
        }
    }
    let lens_font = egui::FontId::proportional(crate::theme::text::BODY);
    for (line, d) in lens {
        let end = char_idx(text, line as usize, usize::MAX);
        let at = galley.pos_from_cursor(CCursor::new(end));
        // Start after the real right edge of the text on that row, whatever the cursor maths says, so the message can never sit on code.
        let row_right = galley
            .rows
            .iter()
            .filter(|row| (row.pos.y - at.min.y).abs() < 1.0)
            .map(|row| row.pos.x + row.row.glyphs.last().map_or(0.0, |g| g.pos.x + g.advance_width))
            .fold(at.max.x, f32::max);
        let x = top.x + row_right + 24.0;
        let room = (painter.clip_rect().right() - x - 8.0).min(520.0);
        if room < 60.0 {
            continue;
        }
        let ink = if d.warn { crate::theme::WARNING } else { crate::theme::DANGER };
        let first: String = d.msg.lines().next().unwrap_or("").to_string();
        let shown = crate::theme::elide(painter, &first, &lens_font, room, false);
        let y = top.y + (at.min.y + at.max.y) * 0.5;
        let band = Rect::from_min_max(
            pos2(x - 8.0, top.y + at.min.y + 1.0),
            pos2(x + room.min(painter.layout_no_wrap(shown.clone(), lens_font.clone(), ink).size().x + 8.0), top.y + at.max.y - 1.0),
        );
        painter.rect_filled(band, 3.0, ink.gamma_multiply(0.10));
        painter.text(pos2(x, y), egui::Align2::LEFT_CENTER, shown, lens_font.clone(), ink.gamma_multiply(0.85));
    }
}

pub fn paint_found(
    painter: &egui::Painter,
    galley: &Arc<egui::Galley>,
    top: egui::Pos2,
    text: &str,
    spans: &[(usize, usize)],
    hidden: &BTreeSet<usize>,
) {
    for &(a, b) in spans.iter().take(2000) {
        let (ra, rb) = (galley.pos_from_cursor(CCursor::new(a)), galley.pos_from_cursor(CCursor::new(b)));
        let (la, _) = line_col(text, a);
        if (ra.min.y - rb.min.y).abs() < 1.0 && !hidden.contains(&la) {
            let r = egui::Rect::from_min_max(top + vec2(ra.min.x, ra.min.y), top + vec2(rb.min.x.max(ra.min.x + 2.0), ra.max.y));
            painter.rect_filled(r, 2.0, theme::ACCENT.gamma_multiply(0.30));
            painter.rect_stroke(r, 2.0, egui::Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.7)), egui::StrokeKind::Inside);
        }
    }
}

pub fn paint_spelling(
    painter: &egui::Painter,
    galley: &Arc<egui::Galley>,
    top: egui::Pos2,
    text: &str,
    spans: &[(usize, usize)],
    hidden: &BTreeSet<usize>,
) {
    for &(a, b) in spans {
        let (ra, rb) = (galley.pos_from_cursor(CCursor::new(a)), galley.pos_from_cursor(CCursor::new(b)));
        let (la, _) = line_col(text, a);
        if (ra.min.y - rb.min.y).abs() < 1.0 && !hidden.contains(&la) {
            zig(painter, top + vec2(ra.min.x, ra.max.y - 1.0), top + vec2(rb.min.x, ra.max.y - 1.0), theme::INFO);
        }
    }
}

/// Double-click selects exactly the word under the pointer (egui's own rule also takes the blank after it and sometimes stops half way). Shared by Code and Forge.
pub fn select_word_on_double_click(
    ctx: &egui::Context,
    id: egui::Id,
    response: &egui::Response,
    galley: &std::sync::Arc<egui::Galley>,
    top: egui::Pos2,
    text: &str,
) {
    if !response.double_clicked() {
        return;
    }
    let Some(p) = response.interact_pointer_pos() else { return };
    let idx = galley.cursor_from_pos(p - top).index.0;
    let chars: Vec<char> = text.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut a = idx.min(chars.len());
    if a < chars.len() && !is_word(chars[a]) && a > 0 && is_word(chars[a - 1]) {
        a -= 1;
    }
    let mut b = a;
    while a > 0 && is_word(chars[a - 1]) {
        a -= 1;
    }
    while b < chars.len() && is_word(chars[b]) {
        b += 1;
    }
    if a == b {
        return;
    }
    let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b))));
    st.store(ctx, id);
}

/// With Ctrl held over a name, underline it and show the hand: it is a link to its definition. Shared by Code and Forge.
pub fn paint_ctrl_link(ctx: &egui::Context, painter: &egui::Painter, galley: &Arc<egui::Galley>, top: egui::Pos2, text: &str, idx: usize) {
    if !ctx.input(|i| i.modifiers.command) {
        return;
    }
    let chars: Vec<char> = text.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut a = idx.min(chars.len());
    if a < chars.len() && !is_word(chars[a]) {
        return;
    }
    let mut b = a;
    while a > 0 && is_word(chars[a - 1]) {
        a -= 1;
    }
    while b < chars.len() && is_word(chars[b]) {
        b += 1;
    }
    if a == b || chars[a].is_ascii_digit() {
        return;
    }
    let (ra, rb) = (galley.pos_from_cursor(egui::text::CCursor::new(a)), galley.pos_from_cursor(egui::text::CCursor::new(b)));
    if (ra.min.y - rb.min.y).abs() > 1.0 {
        return;
    }
    let y = top.y + ra.max.y - 1.0;
    painter.line_segment([egui::pos2(top.x + ra.min.x, y), egui::pos2(top.x + rb.min.x, y)], egui::Stroke::new(1.3, theme::GROUP_6));
    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
}

pub fn paint_brackets(painter: &egui::Painter, galley: &Arc<egui::Galley>, top: egui::Pos2, pair: (usize, usize)) {
    for at in [pair.0, pair.1] {
        let (start, end) = (galley.pos_from_cursor(CCursor::new(at)), galley.pos_from_cursor(CCursor::new(at + 1)));
        let cell = Rect::from_min_max(top + start.min.to_vec2(), pos2(top.x + end.min.x.max(start.min.x + 6.0), top.y + start.max.y));
        painter.rect_filled(cell, 2.0, theme::ACCENT.gamma_multiply(0.28));
        painter.rect_stroke(cell, 2.0, Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.7)), egui::StrokeKind::Inside);
    }
}
