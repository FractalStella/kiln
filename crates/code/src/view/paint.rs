//! Draws the lines in view and all that lies under, on and beside them.
use egui::text::CCursor;
use egui::text_selection::visuals::paint_text_cursor;
use egui::{Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use kiln_controls::text::one_line;
use kiln_look::colours::{ACCENT, BAR, GROUP_6, INFO, SEPARATOR, TEXT, TEXT_SELECTION, faded};
use kiln_look::sizes::{CONTROL, gap, text::BODY};

use super::gutter::{GUTTER, RUNNING};
use super::mouse::name_at;
use super::{Editor, Line, PAD, Page, Seen, TAB};
use crate::letters::{Place, length};
use crate::marks::{Name, Severity};
use crate::spelling::unknown_words;
use crate::text::Text;
use crate::tips::{Tip, TipKind};

/// How wide a message beside a line gets.
const MESSAGE: f32 = 520.0;

impl Editor {
    pub(super) fn paint(&mut self, page: &Page, text: &Text, lines: &[Line], seen: &mut Seen) {
        let ui = page.ui;
        let p = ui.painter().with_clip_rect(page.area);
        let focused = seen.response.has_focus();
        let main = text.main();
        let pair = if focused && text.language().is_code() { self.pair(text) } else { None };
        let found = self.found(text, lines);
        let over_edge = ui.rect_contains_pointer(page.gutter);
        let mut levels = 0;
        for line in lines {
            let n = line.line;
            let origin = pos2(page.area.left() + PAD - self.left, line.top);
            let height = line.galley.rows.len().max(1) as f32 * page.row;
            let whole = Rect::from_min_size(pos2(page.area.left(), line.top), vec2(page.area.width(), height));
            if n == main.to.line && focused {
                p.rect_filled(whole, 0.0, faded(TEXT, 8));
            }
            if text.pins().breakpoints.contains(&n) {
                let ink = self.stop_colour(page, n);
                p.rect_filled(whole, 0.0, ink.gamma_multiply(0.13));
                p.rect_filled(Rect::from_min_size(whole.min, vec2(2.0, height)), 0.0, ink);
            }
            if page.marks.running == Some(n) {
                p.rect_filled(whole, 0.0, ACCENT.gamma_multiply(RUNNING));
            }
            let first = found.partition_point(|hit| hit.1.line < n);
            for hit in found[first..].iter().take_while(|hit| hit.0.line <= n) {
                boxed(&p, origin, line, columns(text, n, hit.0, hit.1), page.row, 0.30);
            }
            for caret in text.carets().iter().filter(|c| !c.is_empty() && c.first().line <= n && n <= c.last().line) {
                let bands = bands(&line.galley, columns(text, n, caret.first(), caret.last()), page.row);
                // The line break is selected too: a little more than the letters.
                let more = if caret.last().line > n { page.letter / 2.0 } else { 0.0 };
                for (at, mut band) in bands.iter().copied().enumerate() {
                    band.max.x += if at + 1 == bands.len() { more } else { 0.0 };
                    p.rect_filled(band.translate(origin.to_vec2()), 0.0, TEXT_SELECTION);
                }
            }
            for at in pair.iter().flat_map(|(a, b)| [a, b]).filter(|at| at.line == n) {
                boxed(&p, origin, line, at.column..at.column + 1, page.row, 0.28);
            }
            if page.look.guides && text.language().is_code() {
                let tab = page.look.habits.tab.max(1);
                // A tab is one indent, however wide the user wants indents of spaces.
                let step = if text.line(n).starts_with('\t') { TAB } else { tab };
                levels = crate::fold::depth(text.line(n), TAB).map_or(levels, |depth| depth / step);
                for level in 1..levels {
                    let x = origin.x + page.letter * (level * step) as f32;
                    p.line_segment([pos2(x, line.top), pos2(x, line.top + height)], Stroke::new(1.0, faded(TEXT, 14)));
                }
            }
            if page.look.spaces {
                paint_spaces(&p, origin, line);
            }
            p.galley(origin, line.galley.clone(), TEXT);
            self.paint_marks(page, text, &p, origin, line, focused);
            self.paint_gutter(page, text, line, over_edge);
        }
        self.paint_carets(page, text, &p, focused, seen);
        self.paint_drop(page, text);
        self.paint_hover(page, text, &p, seen);
    }

    /// The matches of the find bar that are in view.
    fn found(&mut self, text: &Text, lines: &[Line]) -> Vec<(Place, Place)> {
        let (Some(bar), Some(first), Some(last)) = (&mut self.find, lines.first(), lines.last()) else { return vec![] };
        let hits = bar.finder.hits(text);
        let start = hits.partition_point(|hit| hit.1.line < first.line);
        hits[start..].iter().take_while(|hit| hit.0.line <= last.line).copied().collect()
    }

    /// The bracket at the caret and its other half, looked for again only when something changed.
    fn pair(&mut self, text: &Text) -> Option<(Place, Place)> {
        let (version, at) = (text.version(), text.main().to);
        match self.pair {
            Some((v, a, pair)) if (v, a) == (version, at) => pair,
            _ => {
                let pair = text.pair_at(at);
                self.pair = Some((version, at, pair));
                pair
            }
        }
    }

    /// Mistakes, spelling, messages and notes of a line.
    fn paint_marks(&self, page: &Page, text: &Text, p: &Painter, origin: Pos2, line: &Line, focused: bool) {
        let n = line.line;
        let end = length(text.line(n));
        let marks = page.marks;
        let around = marks.mistakes.iter().filter(|m| m.severity > Severity::Unused);
        for (mistake, columns) in around.filter_map(|m| Some((m, m.columns(n)?))) {
            waves(p, origin, line, columns.start.min(end)..columns.end.min(end), page.row, mistake.colour());
        }
        if let Some(dictionary) = marks.dictionary.filter(|_| text.language().is_code()) {
            for word in unknown_words(text.line(n), &text.tokens(n), text.language(), dictionary) {
                waves(p, origin, line, word, page.row, INFO);
            }
        }
        // Beside the line after its last letter. Not on the line that is being typed: more code can go there.
        let typing = focused && n == text.main().to.line;
        let last = line.galley.pos_from_cursor(CCursor::new(end)).translate(origin.to_vec2());
        let left = last.right() + gap::XXL;
        let room = (page.area.right() - left - gap::M).min(MESSAGE);
        let font = FontId::proportional(BODY);
        let message = marks.on(n).filter(|_| page.look.messages).max_by_key(|mistake| mistake.severity);
        if room < 60.0 {
            return;
        }
        if let Some(mistake) = message {
            if !typing {
                let ink = mistake.colour();
                let words = one_line(p, mistake.message.lines().next().unwrap_or(""), font, ink.gamma_multiply(0.85), room);
                let band = Rect::from_min_size(pos2(left - gap::M, last.top() + 1.0), vec2(words.size().x + gap::M * 2.0, page.row - 2.0));
                p.rect_filled(band, 3.0, ink.gamma_multiply(0.10));
                p.galley(pos2(left, last.center().y - words.size().y / 2.0), words, ink);
            }
        } else if let Some((note, ink)) = marks.notes.and_then(|notes| notes.get(&n)) {
            let words = one_line(p, note, font, *ink, room);
            p.galley(pos2(left, last.center().y - words.size().y / 2.0), words, *ink);
        }
    }

    fn paint_carets(&self, page: &Page, text: &Text, p: &Painter, focused: bool, seen: &mut Seen) {
        let ui = page.ui;
        seen.caret = self.on_screen(page, text, text.main().to);
        if !focused {
            return;
        }
        let since = ui.input(|i| i.time) - self.active;
        for (n, caret) in text.carets().iter().enumerate() {
            if self.rows.is_hidden(caret.to.line) {
                continue;
            }
            let at = if n == text.main_index() { seen.caret } else { self.on_screen(page, text, caret.to) };
            if !page.area.intersects(at) {
                continue;
            }
            if !self.composing.is_empty() {
                let words = p.layout_no_wrap(self.composing.clone(), page.font.clone(), TEXT);
                let ground = Rect::from_min_size(at.min, vec2(words.size().x, page.row));
                p.rect_filled(ground, 0.0, BAR);
                p.hline(ground.x_range(), ground.bottom() - 1.0, Stroke::new(1.0, TEXT));
                p.galley(at.min, words, TEXT);
            } else if n == text.main_index() {
                paint_text_cursor(ui, p, at, since);
            } else {
                p.line_segment([at.left_top(), at.left_bottom()], Stroke::new(1.5, ACCENT));
            }
        }
    }

    /// A name that Ctrl makes a link, and the tooltip.
    fn paint_hover(&self, page: &Page, text: &Text, p: &Painter, seen: &Seen) {
        let Some(at) = seen.hover else { return };
        let ui = page.ui;
        if ui.input(|i| i.modifiers.command)
            && text.language().is_code()
            && let Some((from, to)) = name_at(text, at)
        {
            let (from, to) = (self.on_screen(page, text, Place::new(at.line, from)), self.on_screen(page, text, Place::new(at.line, to)));
            if from.top() == to.top() {
                p.hline(from.left()..=to.left(), from.bottom() - 1.0, Stroke::new(1.3, GROUP_6));
            }
        }
        let mistakes = page.marks.mistakes.iter().filter(|m| m.severity > Severity::Unused && m.covers(at));
        let mut tips: Vec<Tip> = vec![];
        for mistake in mistakes {
            let kind = if mistake.severity == Severity::Error { TipKind::Error } else { TipKind::Warning };
            tips.push(Tip::new(kind, mistake.message.clone()));
        }
        for tip in page.marks.tips {
            if !tips.contains(tip) {
                tips.push(tip.clone());
            }
        }
        if tips.is_empty() || ui.input(|i| i.pointer.any_down()) {
            return;
        }
        let tooltip = egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), seen.response.id.with("tip"), egui::PopupAnchor::Pointer);
        tooltip.show(|ui| {
            ui.set_max_width(420.0);
            for tip in tips.iter().take(6) {
                tip.show(ui);
            }
        });
    }
}

/// The columns of line `n` between two places.
fn columns(text: &Text, n: usize, from: Place, to: Place) -> std::ops::Range<usize> {
    let first = if from.line < n { 0 } else { from.column };
    first..if to.line > n { length(text.line(n)) } else { to.column }
}

/// Where these columns are: a piece for each row they are on.
fn bands(galley: &Galley, columns: std::ops::Range<usize>, height: f32) -> Vec<Rect> {
    let (from, to) = (galley.pos_from_cursor(CCursor::new(columns.start)), galley.pos_from_cursor(CCursor::new(columns.end)));
    let row = |at: Rect| (at.center().y / height) as usize;
    let (first, last) = (row(from), row(to));
    let band = |n: usize| {
        let whole = galley.rows.get(n).map_or(Rect::ZERO, |row| row.rect());
        let left = if n == first { from.left() } else { whole.left() };
        let right = if n == last { to.left() } else { whole.right() };
        Rect::from_min_max(pos2(left, n as f32 * height), pos2(right, (n + 1) as f32 * height))
    };
    (first..=last).map(band).collect()
}

/// A box around some letters: a match, a bracket.
fn boxed(p: &Painter, origin: Pos2, line: &Line, columns: std::ops::Range<usize>, height: f32, fill: f32) {
    for band in bands(&line.galley, columns, height) {
        let band = band.translate(origin.to_vec2());
        let band = band.with_max_x(band.right().max(band.left() + 2.0));
        p.rect(band, 2.0, ACCENT.gamma_multiply(fill), Stroke::new(1.0, ACCENT.gamma_multiply(0.7)), StrokeKind::Inside);
    }
}

/// A wavy line under some letters.
fn waves(p: &Painter, origin: Pos2, line: &Line, columns: std::ops::Range<usize>, height: f32, ink: Color32) {
    for band in bands(&line.galley, columns, height) {
        let band = band.translate(origin.to_vec2());
        // Wide enough to be seen, also where nothing stands.
        let (left, right) = (band.left(), band.right().max(band.left() + 6.0));
        let count = ((right - left) / 2.0).ceil() as usize;
        let point = |n: usize| pos2((left + n as f32 * 2.0).min(right), band.bottom() - if n.is_multiple_of(2) { 1.0 } else { 3.0 });
        p.add(Shape::line((0..=count).map(point).collect(), Stroke::new(1.0, ink)));
    }
}

/// Dots for spaces and lines for tabs.
fn paint_spaces(p: &Painter, origin: Pos2, line: &Line) {
    let ink = faded(TEXT, 40);
    for row in &line.galley.rows {
        let middle = origin.y + row.rect().center().y;
        for glyph in &row.glyphs {
            let left = origin.x + row.pos.x + glyph.pos.x;
            match glyph.chr {
                ' ' => _ = p.circle_filled(pos2(left + glyph.advance_width / 2.0, middle), 1.0, ink),
                '\t' => _ = p.hline(left + 2.0..=left + glyph.advance_width - 2.0, middle, Stroke::new(1.0, ink)),
                _ => {}
            }
        }
    }
}

/// How high that band is.
pub(super) fn band_height(row: f32) -> f32 {
    row.max(CONTROL)
}

/// The function or class that the first line is in, on top of the text while its body scrolls past.
pub(super) fn name_band(page: &Page, name: &Name) {
    let whole = page.gutter.union(page.area);
    let band = Rect::from_min_size(whole.min, vec2(whole.width(), band_height(page.row)));
    let p = page.ui.painter().with_clip_rect(band);
    p.rect_filled(band, 0.0, BAR);
    p.rect_filled(Rect::from_min_size(band.min, vec2(3.0, band.height())), 0.0, name.colour);
    p.text(band.left_center() + vec2(GUTTER + PAD, 0.0), Align2::LEFT_CENTER, &name.name, page.font.clone(), name.colour);
    p.hline(band.x_range(), band.bottom() - 0.5, Stroke::new(1.0, SEPARATOR));
}
