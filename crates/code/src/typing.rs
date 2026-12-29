//! What the typing keys do, the same for one caret, several carets and a selection.
use std::ops::RangeInclusive;

use crate::letters::{Place, end_of, indent, length, part};
use crate::moves::Move;
use crate::text::{After, Caret, Edit, Pins, Text};

/// How the user wants the keys to behave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Habits {
    /// How many spaces an indent is. A tab is always drawn as wide as four letters.
    pub tab: usize,
    /// Enter indents the new line.
    pub indents: bool,
}

impl Default for Habits {
    fn default() -> Self {
        Habits { tab: 4, indents: true }
    }
}

const TYPING: &str = "Typing";
const DELETE: &str = "Delete";
const PAIRS: [(char, char); 5] = [('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\'')];

impl Text {
    /// Writes at every caret, in place of what is selected. One letter may close its bracket, or step over one.
    pub fn type_text(&mut self, words: &str) {
        let mut letters = words.chars();
        let one = letters.next().filter(|_| letters.next().is_none() && self.language().is_code());
        let (mut edits, mut beside) = (vec![], vec![]);
        for caret in self.carets() {
            match one.map_or(Pair::None, |c| self.pair(caret, c)) {
                Pair::Over => beside.push((0, 1)),
                Pair::Close(close) => {
                    edits.push(Edit::new(caret.to, caret.to, format!("{words}{close}")));
                    beside.push((close.len_utf8(), 0));
                }
                Pair::None => {
                    edits.push(Edit::new(caret.first(), caret.last(), words));
                    beside.push((0, 0));
                }
            }
        }
        self.change(TYPING, edits, true, After::Beside(beside), Pins::default());
    }

    /// What typing a letter does to the brackets and quotes at a caret.
    fn pair(&self, caret: &Caret, typed: char) -> Pair {
        if !caret.is_empty() {
            return Pair::None;
        }
        let mut around = self.line(caret.to.line).chars().skip(caret.to.column.saturating_sub(1));
        let before = if caret.to.column > 0 { around.next() } else { None };
        let next = around.next();
        if next == Some(typed) && PAIRS.iter().any(|(_, close)| *close == typed) {
            return Pair::Over;
        }
        let Some((open, close)) = PAIRS.into_iter().find(|(open, _)| *open == typed) else { return Pair::None };
        let has_room = next.is_none_or(|c| c.is_whitespace() || ")]},:;".contains(c));
        let after_word = open == close && before.is_some_and(|c| c.is_alphanumeric() || c == '\\');
        if has_room && !after_word { Pair::Close(close) } else { Pair::None }
    }

    /// A new line at every caret, indented as the one above and further after what opens a block.
    pub fn enter(&mut self, habits: &Habits) {
        let (mut edits, mut beside) = (vec![], vec![]);
        for caret in self.carets() {
            let (first, last) = (caret.first(), caret.last());
            let line = self.line(first.line);
            let mut words = String::from("\n");
            let mut tail = 0;
            if habits.indents {
                let before = part(line, 0, first.column);
                let own = indent(before);
                let opens = self.language().is_code() && before.trim_end().ends_with(if self.language().indented { ':' } else { '{' });
                words.push_str(own);
                if opens {
                    words.push_str(&self.unit(habits));
                }
                let rest = part(self.line(last.line), last.column, usize::MAX);
                if opens && rest.trim_start().starts_with('}') {
                    words.push('\n');
                    words.push_str(own);
                    tail = 1 + own.len();
                }
            }
            edits.push(Edit::new(first, last, words));
            beside.push((tail, 0));
        }
        self.finish();
        self.change(TYPING, edits, true, After::Beside(beside), Pins::default());
    }

    /// What one indent is in this language.
    fn unit(&self, habits: &Habits) -> String {
        if self.language().tabs { "\t".into() } else { " ".repeat(habits.tab.max(1)) }
    }

    /// The Tab key: an indent at the caret, or before each line when a selection goes over several.
    pub fn tab(&mut self, habits: &Habits) {
        let unit = self.unit(habits);
        if self.carets().iter().all(|c| c.first().line == c.last().line) {
            let edits = self.carets().iter().map(|c| Edit::new(c.first(), c.last(), &*unit)).collect();
            return self.edit_on(TYPING, edits);
        }
        let lines = self.selected_lines().into_iter().flatten().filter(|line| !self.line(*line).is_empty());
        let edits = lines.map(|line| Edit::new(Place::new(line, 0), Place::new(line, 0), &*unit)).collect();
        self.edit_lines("Indent", edits);
    }

    /// Shift+Tab: takes one indent away from each line.
    pub fn untab(&mut self, habits: &Habits) {
        let cut = |line: usize| {
            let words = self.line(line);
            let spaces = words.chars().take(habits.tab.max(1)).take_while(|c| *c == ' ').count();
            let count = if words.starts_with('\t') { 1 } else { spaces };
            (count > 0).then(|| Edit::new(Place::new(line, 0), Place::new(line, count), ""))
        };
        let edits = self.selected_lines().into_iter().flatten().filter_map(cut).collect();
        self.edit("Unindent", edits);
    }

    /// Edits at the start of lines. What is selected from the start of a line stays selected from there.
    fn edit_lines(&mut self, name: &str, edits: Vec<Edit>) {
        let grown = |place: Place, stays: bool| {
            let added = edits.iter().find(|e| e.from.line == place.line && !(stays && place.column <= e.from.column));
            Place::new(place.line, place.column + added.map_or(0, |e| length(&e.new)))
        };
        let along = |c: &Caret| Caret::over(grown(c.from, !c.is_empty()), grown(c.to, !c.is_empty()));
        let carets = self.carets().iter().map(along).collect();
        self.edit_to(name, edits, carets);
    }

    /// Deletes what is selected; a caret without a selection deletes up to where `to` leads.
    pub fn delete(&mut self, to: Move) {
        let cut = |c: &Caret| {
            if !c.is_empty() {
                return Edit::new(c.first(), c.last(), "");
            }
            if to == Move::Left && self.in_empty_pair(c.to) {
                return Edit::new(Place::new(c.to.line, c.to.column - 1), Place::new(c.to.line, c.to.column + 1), "");
            }
            Edit::new(c.to, self.target(c.to, to), "")
        };
        let edits = self.carets().iter().map(cut).collect();
        self.edit_on(DELETE, edits);
    }

    fn in_empty_pair(&self, at: Place) -> bool {
        let Some(before) = at.column.checked_sub(1).filter(|_| self.language().is_code()) else { return false };
        let mut around = self.line(at.line).chars().skip(before);
        matches!((around.next(), around.next()), (Some(open), Some(close)) if PAIRS.contains(&(open, close)))
    }

    /// What is selected, one piece under the other. Empty when nothing is.
    pub fn selected(&self) -> String {
        let pieces = self.carets().iter().filter(|c| !c.is_empty()).map(|c| self.between(c.first(), c.last()));
        pieces.collect::<Vec<_>>().join("\n")
    }
    /// Takes what is selected out, for the clipboard.
    pub fn cut(&mut self) -> String {
        let words = self.selected();
        let edits = self.carets().iter().map(|c| Edit::new(c.first(), c.last(), "")).collect();
        self.edit("Cut", edits);
        words
    }
    /// Puts words at every caret. As many lines as there are carets are shared out, one for each.
    pub fn paste(&mut self, words: &str) {
        let words = words.replace("\r\n", "\n");
        let pieces: Vec<&str> = words.split('\n').collect();
        let shared = pieces.len() > 1 && pieces.len() == self.carets().len();
        let piece = |n: usize| if shared { pieces[n] } else { &words };
        let edits = self.carets().iter().enumerate().map(|(n, c)| Edit::new(c.first(), c.last(), piece(n))).collect();
        self.edit("Paste", edits);
    }

    /// Moves what the main caret has selected to another place, and keeps it selected. False when that place is inside it.
    pub fn move_selected(&mut self, drop: Place) -> bool {
        let (first, last) = (self.main().first(), self.main().last());
        let drop = self.inside(drop);
        if first == last || (drop >= first && drop <= last) {
            return false;
        }
        let words = self.between(first, last);
        let start = match drop {
            _ if drop < first => drop,
            _ if drop.line == last.line => Place::new(first.line, first.column + drop.column - last.column),
            _ => Place::new(drop.line - (last.line - first.line), drop.column),
        };
        let caret = Caret::over(start, end_of(start, &words));
        self.edit_to("Move text", vec![Edit::new(first, last, ""), Edit::new(drop, drop, words)], vec![caret]);
        true
    }

    /// The lines that the carets are on, as blocks from top to bottom. A selection that ends at the start of a line
    /// leaves that line out.
    pub fn selected_lines(&self) -> Vec<RangeInclusive<usize>> {
        let mut blocks: Vec<RangeInclusive<usize>> = vec![];
        for caret in self.carets() {
            let (first, last) = (caret.first(), caret.last());
            let end = if last.column == 0 && last.line > first.line { last.line - 1 } else { last.line };
            match blocks.last_mut() {
                Some(above) if first.line <= above.end() + 1 => *above = *above.start()..=end.max(*above.end()),
                _ => blocks.push(first.line..=end),
            }
        }
        blocks
    }

    /// Makes the lines comments, or takes the marks away when all of them are.
    pub fn toggle_comment(&mut self) {
        let (open, close) = match (self.language().line.first(), self.language().block) {
            (Some(line), _) => (*line, ""),
            (None, Some(block)) => block,
            (None, None) => return,
        };
        let has_words = |line: &usize| !self.line(*line).trim().is_empty();
        let lines: Vec<usize> = self.selected_lines().into_iter().flatten().filter(has_words).collect();
        let is_comment = |line: &usize| self.line(*line).trim().starts_with(open) && self.line(*line).trim().ends_with(close);
        let take_away = lines.iter().all(is_comment);
        let mut edits = vec![];
        for line in lines {
            let words = self.line(line);
            let (from, end) = (length(indent(words)), length(words.trim_end()));
            if !take_away {
                edits.push(Edit::new(Place::new(line, from), Place::new(line, from), format!("{open} ")));
                if !close.is_empty() {
                    edits.push(Edit::new(Place::new(line, end), Place::new(line, end), format!(" {close}")));
                }
                continue;
            }
            let inner = &words.trim()[open.len()..];
            let spaces = usize::from(inner.starts_with(' '));
            edits.push(Edit::new(Place::new(line, from), Place::new(line, from + length(open) + spaces), ""));
            if !close.is_empty() {
                let spaces = usize::from(inner[..inner.len().saturating_sub(close.len())].ends_with(' '));
                edits.push(Edit::new(Place::new(line, end - length(close) - spaces), Place::new(line, end), ""));
            }
        }
        self.edit(if take_away { "Uncomment" } else { "Comment" }, edits);
    }

    /// Copies the lines below themselves; the carets go to the copy.
    pub fn duplicate_lines(&mut self) {
        let blocks = self.selected_lines();
        let copy = |block: &RangeInclusive<usize>| {
            let end = Place::new(*block.end(), length(self.line(*block.end())));
            Edit::new(end, end, format!("\n{}", self.between(Place::new(*block.start(), 0), end)))
        };
        let edits = blocks.iter().map(copy).collect();
        let down = |at: Place| {
            let added = blocks.iter().filter(|b| *b.start() <= at.line).map(|b| b.end() - b.start() + 1).sum::<usize>();
            Place::new(at.line + added, at.column)
        };
        let carets = self.carets().iter().map(|c| {
            let rows = down(c.first()).line - c.first().line;
            Caret::over(Place::new(c.from.line + rows, c.from.column), Place::new(c.to.line + rows, c.to.column))
        });
        let carets = carets.collect();
        self.edit_to("Duplicate lines", edits, carets);
    }

    pub fn delete_lines(&mut self) {
        let cut = |block: RangeInclusive<usize>| {
            let (first, last) = block.into_inner();
            if last + 1 < self.lines().len() {
                Edit::new(Place::new(first, 0), Place::new(last + 1, 0), "")
            } else if first > 0 {
                Edit::new(Place::new(first - 1, length(self.line(first - 1))), self.end(), "")
            } else {
                Edit::new(Place::default(), self.end(), "")
            }
        };
        let edits = self.selected_lines().into_iter().map(cut).collect();
        self.edit("Delete lines", edits);
    }

    /// Moves the lines past the one above or below. Nothing moves when a block is at the edge of the text.
    pub fn move_lines(&mut self, up: bool) {
        let blocks = self.selected_lines();
        let at_edge = |b: &RangeInclusive<usize>| if up { *b.start() == 0 } else { b.end() + 1 >= self.lines().len() };
        if blocks.iter().any(at_edge) {
            return;
        }
        let line_end = |line: usize| Place::new(line, length(self.line(line)));
        let (mut edits, mut gained) = (vec![], Pins::default());
        for block in &blocks {
            let (first, last) = (*block.start(), *block.end());
            let (passed, lands) = if up { (first - 1, last) } else { (last + 1, first) };
            if up {
                edits.push(Edit::new(Place::new(passed, 0), Place::new(first, 0), ""));
                edits.push(Edit::new(line_end(last), line_end(last), format!("\n{}", self.line(passed))));
            } else {
                edits.push(Edit::new(Place::new(first, 0), Place::new(first, 0), format!("{}\n", self.line(passed))));
                edits.push(Edit::new(line_end(last), line_end(passed), ""));
            }
            for (pins, gained) in self.pins().clone().each().into_iter().zip(gained.each()) {
                if pins.contains(&passed) {
                    gained.insert(lands);
                }
            }
        }
        let moved = |at: Place| Place::new(if up { at.line.saturating_sub(1) } else { at.line + 1 }, at.column);
        let carets = self.carets().iter().map(|c| Caret { from: moved(c.from), to: moved(c.to), wish: c.wish }).collect();
        self.change("Move lines", edits, false, After::At(carets), gained);
    }

    /// Writes every indent with tabs, or with spaces.
    pub fn convert_indent(&mut self, to_tabs: bool, tab: usize) {
        let tab = tab.max(1);
        let convert = |(line, words): (usize, &String)| {
            let old = indent(words);
            let width = old.chars().fold(0, |at, c| if c == '\t' { (at / tab + 1) * tab } else { at + 1 });
            let new = if to_tabs { "\t".repeat(width / tab) + &" ".repeat(width % tab) } else { " ".repeat(width) };
            (new != old).then(|| Edit::new(Place::new(line, 0), Place::new(line, old.len()), new))
        };
        let edits = self.lines().iter().enumerate().filter_map(convert).collect();
        self.edit(if to_tabs { "Indent with tabs" } else { "Indent with spaces" }, edits);
    }

    /// Takes the spaces at the end of every line away, but not from a line that a caret stands on.
    pub fn trim_lines(&mut self) {
        let has_caret = |line: usize| self.carets().iter().any(|c| c.to.line == line);
        let cut = |(line, words): (usize, &String)| {
            let end = length(words.trim_end());
            (end < length(words) && !has_caret(line)).then(|| Edit::new(Place::new(line, end), Place::new(line, length(words)), ""))
        };
        let edits = self.lines().iter().enumerate().filter_map(cut).collect();
        self.edit("Remove spaces at line ends", edits);
    }
}

/// What a typed bracket or quote does.
enum Pair {
    None,
    /// The same one stands there already: the caret goes past it.
    Over,
    /// Its other half is written behind the caret.
    Close(char),
}
