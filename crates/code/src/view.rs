//! The editor on screen. Only the lines in view are laid out and drawn, so a large file is as quick as a small one.
mod gutter;
mod keys;
mod map;
mod mouse;
mod paint;
mod rows;

use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use egui::{EventFilter, FontId, Galley, Id, Pos2, Rect, Response, Sense, Ui, pos2, text::CCursor, vec2};
use kiln_controls::{by_hand, scroll};
use kiln_look::colours::DOCK;
use kiln_look::see_through;
use kiln_look::sizes::gap;

use crate::bar::Bar;
use crate::colours::{Paints, Theme};
use crate::letters::{Place, edge};
use crate::marks::{Marks, Name, name_over};
use crate::text::Text;
use crate::typing::Habits;
use gutter::GUTTER;
use map::MAP;
use mouse::Holding;
use rows::Rows;

/// How wide a tab is drawn, in letters: egui's own width, which cannot be changed.
pub const TAB: usize = 4;
/// The room between the left edge and the letters.
const PAD: f32 = gap::S;
/// How thick a scroll bar is.
const BAR: f32 = 10.0;

/// How the user wants the editor to look and work: the page "Code" of the settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub size: f32,
    pub theme: Theme,
    pub line_numbers: bool,
    /// Long lines go on in the next row.
    pub wrap: bool,
    /// The small map at the right.
    pub map: bool,
    /// A line for each indent.
    pub guides: bool,
    /// Shows spaces and tabs.
    pub spaces: bool,
    /// Mistakes are also written beside their line, not only in the tooltip.
    pub messages: bool,
    pub habits: Habits,
    /// The seconds without typing that end a step of the undo.
    pub pause: f32,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            size: 13.5,
            theme: Theme::Kiln,
            line_numbers: true,
            wrap: false,
            map: true,
            guides: true,
            spaces: false,
            messages: true,
            habits: Habits::default(),
            pause: 1.0,
        }
    }
}

/// What happened in the editor in this frame.
pub struct Seen {
    /// The text. Its right-click menu goes on this.
    pub response: Response,
    /// The left edge. Its right-click menu goes on this, for [`Seen::edge_line`].
    pub edge: Response,
    /// The line of the left edge that the pointer is on.
    pub edge_line: Option<usize>,
    pub changed: bool,
    /// The letter under the pointer.
    pub hover: Option<Place>,
    /// A name that was clicked with Ctrl.
    pub definition: Option<Place>,
    /// The line whose breakpoint was set or taken away.
    pub breakpoint: Option<usize>,
    /// The main caret on screen, for suggestions.
    pub caret: Rect,
    /// How many matches "Replace all" replaced.
    pub replaced: Option<usize>,
    /// The lines that were laid out.
    pub shown: Range<usize>,
}

/// The brackets at the caret, with the version and the caret they were looked for.
type KnownPair = Option<(u64, Place, Option<(Place, Place)>)>;

/// One editor: where it is scrolled to and what is going on in it. The text is not in it.
#[derive(Default)]
pub struct Editor {
    /// The find bar, while it is open.
    pub find: Option<Bar>,
    /// Nothing can be typed; moving, selecting and copying go on.
    pub read_only: bool,
    rows: Rows,
    /// The line at the top and how much of it is above the edge, so that nothing jumps when lines above change.
    top: (usize, f32),
    left: f32,
    /// The main caret and the version of the last frame: when they change, the view goes there.
    last: Option<(Place, u64)>,
    /// When the caret last did something, for its blinking.
    active: f64,
    holding: Holding,
    /// Letters that an input method is still putting together.
    composing: String,
    wants_focus: bool,
    pair: KnownPair,
    /// The lines that are folded away, with the version and the folds they were made for.
    hidden: Option<(u64, BTreeSet<usize>, Vec<Range<usize>>)>,
    /// Which name goes on at the first line, with the version, that line and the names it was looked for in.
    over: Option<((u64, usize, usize), Option<usize>)>,
}

/// What the parts of the editor need in one frame.
struct Page<'a> {
    ui: &'a Ui,
    look: &'a Look,
    marks: &'a Marks<'a>,
    /// Where the text is drawn.
    area: Rect,
    gutter: Rect,
    font: FontId,
    /// The height of a row, and the width of a letter.
    row: f32,
    letter: f32,
    wrap: f32,
}

/// A line that is on screen.
struct Line {
    line: usize,
    top: f32,
    galley: Arc<Galley>,
}

impl Page<'_> {
    fn lay_out(&self, text: &Text, line: usize) -> Arc<Galley> {
        let (tokens, unused) = (text.tokens(line), self.marks.unused(line));
        let paints = Paints {
            words: text.line(line),
            tokens: &tokens,
            depth: text.start(line).depth,
            theme: self.look.theme,
            exact: self.marks.exact(text, line),
            unused: &unused,
            pairs: text.language().is_code(),
        };
        paints.lay_out(self.ui, &self.font, self.row, self.wrap)
    }
}

impl Editor {
    /// Gives it the keyboard in the next frame.
    pub fn focus(&mut self) {
        self.wants_focus = true;
    }
    /// Opens the find bar, with what is selected in it.
    pub fn open_find(&mut self, text: &Text, replacing: bool) {
        let words = Some(text.selected()).filter(|words| !words.is_empty() && !words.contains('\n'));
        let bar = self.find.get_or_insert_with(Bar::default);
        if let Some(words) = words {
            bar.finder.query.text = words;
        }
        bar.replacing = replacing;
        bar.ask();
    }
    /// Opens the find bar to ask for a line.
    pub fn open_line(&mut self) {
        let bar = self.find.get_or_insert_with(Bar::default);
        bar.finder.query.text = ":".into();
        bar.focus = true;
    }

    /// Draws the editor in all the room there is. `id` is the text's own, so that two tabs do not share a keyboard.
    pub fn show(&mut self, ui: &mut Ui, id: Id, text: &mut Text, look: &Look, marks: &Marks) -> Seen {
        let version = text.version();
        let mut replaced = None;
        if let Some(bar) = &mut self.find {
            let done = bar.show(ui, id.with("find"), text, self.read_only);
            replaced = done.replaced;
            if done.close {
                self.find = None;
                self.focus();
            }
        }
        let all = ui.available_rect_before_wrap();
        ui.allocate_rect(all, Sense::hover());
        ui.painter().rect_filled(all, 0.0, see_through::fill(ui.ctx(), DOCK));

        let is_code = text.language().is_code();
        let font = FontId::monospace(look.size);
        let (row, letter) = ui.fonts_mut(|fonts| (fonts.row_height(&font).ceil(), fonts.glyph_width(&font, '0')));
        let has_map = look.map && is_code && all.width() > GUTTER + MAP * 3.0;
        let mut area = all;
        area.min.x += GUTTER;
        area.max.x = (area.max.x - BAR - if has_map { MAP } else { 0.0 }).max(area.min.x + 1.0);
        let width = (area.width() - PAD * 2.0).max(letter);
        let wrap = if look.wrap { width } else { f32::INFINITY };
        let hidden = self.hidden(text);
        self.rows.update(text, hidden, look.wrap.then(|| (width / letter) as usize), TAB);
        let is_wide = !look.wrap && self.rows.widest as f32 * letter > width;
        if is_wide {
            area.max.y = (area.max.y - BAR).max(area.min.y + 1.0);
        }
        let gutter = Rect::from_min_max(all.min, pos2(area.min.x, area.max.y));

        let response = by_hand::text_at(ui, area, id, "Code", !self.read_only, text.line(text.main().to.line));
        let page = Page { ui: &*ui, look, marks, area, gutter, font, row, letter, wrap };
        if std::mem::take(&mut self.wants_focus) {
            response.request_focus();
        }
        let mut seen = self.gutter(&page, text, id, response);
        self.mouse(&page, text, &mut seen);
        if seen.response.has_focus() {
            // Where nothing can be typed, Tab goes on to the next control and Esc leaves.
            let (tab, escape) = (!self.read_only, !self.read_only || text.carets().len() > 1 || self.find.is_some());
            let filter = EventFilter { tab, horizontal_arrows: true, vertical_arrows: true, escape };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
            self.keys(&page, text, &mut seen);
        }
        if seen.response.has_focus() || self.last.is_some_and(|(at, _)| at != text.main().to) {
            let line = text.main().to.line;
            if self.hidden(text).iter().any(|lines| lines.contains(&line)) {
                text.unfold(line, TAB);
            }
        }
        // What was typed or folded in this frame shows in this frame.
        let hidden = self.hidden(text);
        self.rows.update(text, hidden, look.wrap.then(|| (width / letter) as usize), TAB);
        self.follow_caret(&page, text);
        self.scroll(&page, id, all, is_wide);
        let lines = self.lines(&page, text);
        seen.shown = lines.first().map_or(0, |line| line.line)..lines.last().map_or(0, |line| line.line + 1);
        self.paint(&page, text, &lines, &mut seen);
        if self.y(row) > row {
            let first = lines.first().map_or(0, |line| line.line);
            if let Some(name) = self.name_over(text, marks.names, first) {
                paint::name_band(&page, name);
            }
        }
        if has_map {
            let rect = Rect::from_min_max(pos2(all.max.x - MAP, all.min.y), all.max);
            if let Some(line) = map::show(&page, text, rect, id, &seen.shown) {
                self.show_line(&page, line);
                ui.ctx().request_repaint();
            }
        }
        self.typed_so_far(&page, text, &seen);

        seen.changed = text.version() != version;
        seen.replaced = replaced;
        if seen.changed {
            seen.response.mark_changed();
        }
        seen
    }

    /// The lines that are folded away, worked out again only when the text or the folds changed.
    fn hidden(&mut self, text: &Text) -> Vec<Range<usize>> {
        let folds = &text.pins().folds;
        match &self.hidden {
            Some((version, known, hidden)) if *version == text.version() && known == folds => hidden.clone(),
            _ => {
                let hidden = text.hidden(TAB);
                self.hidden = Some((text.version(), folds.clone(), hidden.clone()));
                hidden
            }
        }
    }

    /// The function or class around the first line, looked for again only after a change or when the view moved.
    fn name_over<'a>(&mut self, text: &Text, names: &'a [Name], first: usize) -> Option<&'a Name> {
        let known = (text.version(), first, names.iter().map(|name| name.line + 1).sum());
        if self.over.is_none_or(|(was, _)| was != known) {
            let name = name_over(names, text, first, TAB);
            self.over = Some((known, name.and_then(|name| names.iter().position(|one| std::ptr::eq(one, name)))));
        }
        names.get(self.over?.1?)
    }

    /// Ends a step of the undo after a pause.
    fn typed_so_far(&self, page: &Page, text: &mut Text, seen: &Seen) {
        let pause = f64::from(page.look.pause.clamp(0.2, 5.0));
        text.rest(page.ui.input(|i| i.time), pause);
        if text.unkept().is_some() {
            if !seen.response.has_focus() {
                text.finish();
            }
            page.ui.ctx().request_repaint_after(Duration::from_secs_f64(pause));
        }
    }

    /// How far the text is scrolled down.
    fn y(&self, row: f32) -> f32 {
        self.rows.top(self.top.0) as f32 * row + self.top.1
    }
    fn set_y(&mut self, page: &Page, y: f32) {
        let most = (self.rows.all() as f32 * page.row - page.area.height()).max(0.0);
        let y = y.clamp(0.0, most);
        let line = self.rows.line_at((y / page.row) as usize);
        self.top = (line, y - self.rows.top(line) as f32 * page.row);
    }
    /// Puts a line in the middle.
    fn show_line(&mut self, page: &Page, line: usize) {
        self.set_y(page, self.rows.top(line) as f32 * page.row - (page.area.height() - page.row) / 2.0);
    }

    /// A place on the screen, as high as a row and without width.
    fn on_screen(&self, page: &Page, text: &Text, at: Place) -> Rect {
        let top = self.rows.top(at.line) as f32 * page.row - self.y(page.row);
        let letter = page.lay_out(text, at.line).pos_from_cursor(CCursor::new(at.column));
        letter.translate(vec2(page.area.min.x + PAD - self.left, page.area.min.y + top))
    }

    /// The place nearest to a point of the screen.
    fn place_at(&self, page: &Page, text: &Text, point: Pos2) -> Place {
        let y = (point.y - page.area.min.y + self.y(page.row)).max(0.0);
        let line = self.rows.line_at((y / page.row) as usize);
        let inside = y - self.rows.top(line) as f32 * page.row;
        let galley = page.lay_out(text, line);
        let point = vec2(point.x - page.area.min.x - PAD + self.left, inside.min(galley.size().y - 1.0));
        Place::new(line, edge(text.line(line), galley.cursor_from_pos(point).index.0))
    }

    /// Scrolls to the main caret when it went somewhere: a little when it is near, and to the middle when it is far.
    fn follow_caret(&mut self, page: &Page, text: &Text) {
        let now = (text.main().to, text.version());
        let before = self.last.replace(now);
        if before == Some(now) || (before.is_none() && now.0 == Place::default()) {
            return;
        }
        self.active = page.ui.input(|i| i.time);
        if matches!(self.holding, Holding::Selecting) {
            return; // The mouse has its own way to scroll.
        }
        let caret = self.on_screen(page, text, now.0);
        let (above, below) = (page.area.top() - caret.top(), caret.bottom() - page.area.bottom());
        let (far, band) = (page.area.height() / 2.0, paint::band_height(page.row));
        if above > far || below > far {
            self.show_line(page, now.0.line);
        } else if above > -band && self.y(page.row) > 0.0 {
            // The band with the name of the function covers the top.
            self.set_y(page, self.y(page.row) - above - band);
        } else if below > 0.0 {
            self.set_y(page, self.y(page.row) + below);
        }
        if !page.look.wrap {
            let margin = page.letter * 4.0;
            let right = caret.left() + margin - page.area.right();
            let left = page.area.left() + margin - caret.left();
            self.left = (self.left + right.max(0.0) - left.max(0.0)).max(0.0);
        }
    }

    /// The wheel and the two bars.
    fn scroll(&mut self, page: &Page, id: Id, all: Rect, is_wide: bool) {
        let ui = page.ui;
        let over = page.area.union(page.gutter);
        let mut y = self.y(page.row);
        if ui.rect_contains_pointer(over) {
            let turned = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta));
            y -= turned.y;
            self.left -= turned.x;
        }
        let height = self.rows.all() as f32 * page.row;
        let bar = Rect::from_min_max(pos2(page.area.max.x, all.min.y), pos2(page.area.max.x + BAR, page.area.max.y));
        if height > page.area.height() {
            scroll::bar(ui, id.with("down"), bar, "Scroll down the code", &mut y, page.area.height(), height);
        }
        self.set_y(page, y);
        if is_wide {
            // Room after the longest line for the caret and what is typed there.
            let wide = self.rows.widest as f32 * page.letter + PAD * 2.0 + page.letter * 4.0;
            let bar = Rect::from_min_max(pos2(page.area.min.x, page.area.max.y), pos2(page.area.max.x, page.area.max.y + BAR));
            let most = (wide - page.area.width()).max(self.left.min(wide));
            self.left = self.left.clamp(0.0, most);
            scroll::bar(ui, id.with("right"), bar, "Scroll the code sideways", &mut self.left, page.area.width(), wide);
        } else {
            self.left = 0.0;
        }
    }

    /// Lays out the lines in view.
    fn lines(&mut self, page: &Page, text: &Text) -> Vec<Line> {
        let mut lines = vec![];
        let mut line = self.top.0;
        let mut top = page.area.min.y - self.top.1;
        while top < page.area.max.y {
            let galley = page.lay_out(text, line);
            if self.rows.correct(line, galley.rows.len().max(1)) {
                page.ui.ctx().request_repaint();
            }
            let height = galley.rows.len().max(1) as f32 * page.row;
            if top + height > page.area.min.y {
                lines.push(Line { line, top, galley });
            }
            top += height;
            match self.rows.beside(line, true) {
                Some(next) => line = next,
                None => break,
            }
        }
        lines
    }
}
