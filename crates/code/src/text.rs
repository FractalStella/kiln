//! A text that is being edited: its lines, its carets, what is pinned to its lines, and its undo.
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};

use kiln_undo::{Limit, Past, Step, Steps};

use crate::language::Language;
use crate::letters::{Place, byte, edge, end_of, length, part};
use crate::read::{Start, Token, read};

/// A caret and what it has selected: from where the selection began to where the caret stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Caret {
    pub from: Place,
    pub to: Place,
    /// How far right the caret wants to be when it goes up or down past shorter lines.
    pub wish: Option<f32>,
}

impl Caret {
    /// A caret with nothing selected.
    pub fn at(place: Place) -> Self {
        Self::over(place, place)
    }
    pub fn over(from: Place, to: Place) -> Self {
        Caret { from, to, wish: None }
    }
    pub fn first(&self) -> Place {
        self.from.min(self.to)
    }
    pub fn last(&self) -> Place {
        self.from.max(self.to)
    }
    pub fn is_empty(&self) -> bool {
        self.from == self.to
    }
}

/// Words that take the place of what stands from `from` up to `to`.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub from: Place,
    pub to: Place,
    pub new: String,
}

impl Edit {
    pub fn new(from: Place, to: Place, new: impl Into<String>) -> Self {
        Edit { from, to, new: new.into() }
    }
}

/// Lines that something is pinned to. They move with the text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pins {
    /// The first lines of what is folded.
    pub folds: BTreeSet<usize>,
    pub bookmarks: BTreeSet<usize>,
    pub breakpoints: BTreeSet<usize>,
}

impl Pins {
    pub(crate) fn each(&mut self) -> [&mut BTreeSet<usize>; 3] {
        [&mut self.folds, &mut self.bookmarks, &mut self.breakpoints]
    }

    /// Moves the pins along with an edit that ends on line `end` now, and gives those whose line is gone to `lost`.
    /// `stays` says that the line it begins on is still there.
    fn follow(&mut self, from: Place, to: Place, end: usize, stays: bool, lost: &mut Pins) {
        if from.line == to.line && end == to.line {
            return;
        }
        let gone = if stays { from.line + 1..to.line + 1 } else { from.line..to.line };
        for (pins, lost) in self.each().into_iter().zip(lost.each()) {
            *pins = std::mem::take(pins)
                .into_iter()
                .filter_map(|line| {
                    if gone.contains(&line) {
                        lost.insert(line);
                        None
                    } else {
                        Some(if line >= gone.end { line - to.line + end } else { line })
                    }
                })
                .collect();
        }
    }

    fn put_back(&mut self, lost: &Pins) {
        self.folds.extend(&lost.folds);
        self.bookmarks.extend(&lost.bookmarks);
        self.breakpoints.extend(&lost.breakpoints);
    }
}

/// An edit that was made: where it stood before and where it stands after.
#[derive(Debug)]
struct Made {
    from: Place,
    to: Place,
    old: String,
    start: Place,
    end: Place,
    new: String,
    /// The line it begins on is still there afterwards, with what is pinned to it.
    stays: bool,
}

/// Edits made at once, with the carets on both sides of them.
#[derive(Debug)]
struct Change {
    made: Vec<Made>,
    before: Carets,
    after: Carets,
    lost: Pins,
    /// Pins of lines that were moved elsewhere, at their new place.
    gained: Pins,
}

/// One step of the undo: the changes of a while of typing, or a single one.
#[derive(Debug)]
struct Changes(Vec<Change>);

impl Step<Body> for Changes {
    fn undo(&mut self, body: &mut Body) {
        for change in self.0.iter().rev() {
            body.put(change.made.iter().map(|m| (m.start, m.end, m.old.as_str(), (m.from.line, m.to.line), m.stays)), &mut Pins::default());
            body.pins.put_back(&change.lost);
            body.carets = change.before.clone();
        }
    }
    fn redo(&mut self, body: &mut Body) {
        for change in &mut self.0 {
            change.lost = Pins::default();
            body.put(change.made.iter().map(|m| (m.from, m.to, m.new.as_str(), (m.start.line, m.end.line), m.stays)), &mut change.lost);
            body.pins.put_back(&change.gained);
            body.carets = change.after.clone();
        }
    }
    fn bytes(&self) -> usize {
        let of = |change: &Change| {
            let words: usize = change.made.iter().map(|m| size_of::<Made>() + m.old.len() + m.new.len()).sum();
            size_of::<Change>() + words + (change.before.all.len() + change.after.all.len()) * size_of::<Caret>()
        };
        self.0.iter().map(of).sum()
    }
}

/// The carets, from top to bottom. There is always one, and no two touch the same letters.
#[derive(Clone, Debug, PartialEq)]
struct Carets {
    all: Vec<Caret>,
    /// The one that the view follows: the last that was placed.
    main: usize,
}

impl Carets {
    /// Sorts carets and makes one of those that lie over each other.
    fn tidy(all: Vec<Caret>, main: usize) -> Self {
        let mut order: Vec<(Caret, bool)> = all.into_iter().enumerate().map(|(n, caret)| (caret, n == main)).collect();
        order.sort_by_key(|(caret, _)| (caret.first(), caret.last()));
        let mut kept: Vec<(Caret, bool)> = vec![];
        for (caret, is_main) in order {
            match kept.last_mut() {
                Some((above, main))
                    if caret.first() < above.last() || caret.first() == above.last() && (caret.is_empty() || above.is_empty()) =>
                {
                    let (first, last) = (above.first(), above.last().max(caret.last()));
                    let backwards = if is_main { caret.to < caret.from } else { above.to < above.from };
                    let wish = if is_main { caret.wish } else { above.wish };
                    *above = if backwards { Caret { from: last, to: first, wish } } else { Caret { from: first, to: last, wish } };
                    *main |= is_main;
                }
                _ => kept.push((caret, is_main)),
            }
        }
        let main = kept.iter().position(|(_, main)| *main).unwrap_or(0);
        Carets { all: kept.into_iter().map(|(caret, _)| caret).collect(), main }
    }
}

/// What the undo changes.
#[derive(Debug)]
struct Body {
    lines: Vec<String>,
    /// How each line begins for the colours.
    starts: Vec<Start>,
    language: &'static Language,
    carets: Carets,
    pins: Pins,
    version: u64,
}

impl Body {
    /// Puts words in place of others: from, to, the words, and the first and last line they are on once all is done, and
    /// whether the line they begin on is still there. Goes
    /// from the last to the first, so that the places above stay right.
    fn put<'a>(&mut self, edits: impl DoubleEndedIterator<Item = (Place, Place, &'a str, (usize, usize), bool)>, lost: &mut Pins) {
        let mut touched = vec![];
        for (from, to, new, lines, stays) in edits.rev() {
            let last = &self.lines[to.line];
            let tail = last[byte(last, to.column)..].to_owned();
            let mut pieces = new.split('\n');
            let first = &mut self.lines[from.line];
            first.truncate(byte(first, from.column));
            first.push_str(pieces.next().unwrap_or_default());
            if from.line == to.line && !new.contains('\n') {
                first.push_str(&tail);
            } else {
                let mut below: Vec<String> = pieces.map(str::to_owned).collect();
                below.last_mut().unwrap_or(&mut self.lines[from.line]).push_str(&tail);
                self.starts.splice(from.line + 1..=to.line, vec![Start::default(); below.len()]);
                self.lines.splice(from.line + 1..=to.line, below);
            }
            self.pins.follow(from, to, from.line + new.matches('\n').count(), stays, lost);
            touched.push(lines);
        }
        for (first, last) in touched.into_iter().rev() {
            self.read_again(first, last);
        }
        self.version += 1;
    }

    /// Finds how the lines after `first` begin, at least up to the one after `last`, and on until nothing changes.
    fn read_again(&mut self, first: usize, last: usize) {
        let mut tokens = vec![];
        for line in first..self.lines.len().saturating_sub(1) {
            tokens.clear();
            let next = read(&self.lines[line], self.starts[line], self.language, &mut tokens);
            if line >= last && self.starts[line + 1] == next {
                break;
            }
            self.starts[line + 1] = next;
        }
    }
}

/// Where the carets are after edits.
pub(crate) enum After {
    /// They move with the text; a caret in an edit goes to its end.
    Moved,
    /// The same, but each caret stands before the last so many bytes of what it wrote, or so many columns further on.
    Beside(Vec<(usize, usize)>),
    At(Vec<Caret>),
}

/// Typing that is not a step of the undo yet.
#[derive(Debug)]
struct Open {
    name: String,
    changes: Vec<Change>,
    /// The version and the time when [`Text::rest`] last saw it grow.
    seen: Option<(u64, f64)>,
}

/// Where the versions of the next text begin: no two texts have one in common, so what is kept for a version is never
/// used for another text.
static NEXT: AtomicU64 = AtomicU64::new(1);
/// How many versions a text has before it would reach those of the next.
const VERSIONS: u64 = 1 << 32;

/// A text with its carets and its undo.
pub struct Text {
    body: Body,
    steps: Steps<Changes>,
    open: Option<Open>,
    /// Every line of the file ended with a carriage return, which is put back when it is saved.
    returns: bool,
}

impl Text {
    pub fn new(words: &str, language: &'static Language, limit: Limit) -> Self {
        let breaks = words.matches('\n').count();
        let returns = breaks > 0 && words.matches("\r\n").count() == breaks;
        let lines = split(words, returns);
        let starts = vec![Start::default(); lines.len()];
        let carets = Carets { all: vec![Caret::default()], main: 0 };
        let mut body =
            Body { lines, starts, language, carets, pins: Pins::default(), version: NEXT.fetch_add(1, Ordering::Relaxed) * VERSIONS };
        body.read_again(0, usize::MAX);
        Text { body, steps: Steps::new(limit), open: None, returns }
    }

    /// The whole text as it goes into the file.
    pub fn whole(&self) -> String {
        self.body.lines.join(if self.returns { "\r\n" } else { "\n" })
    }
    pub fn lines(&self) -> &[String] {
        &self.body.lines
    }
    /// One line; past the end it is empty.
    pub fn line(&self, line: usize) -> &str {
        self.body.lines.get(line).map_or("", String::as_str)
    }
    pub fn language(&self) -> &'static Language {
        self.body.language
    }
    /// Goes up with every change, undo included. Two texts never have the same one.
    pub fn version(&self) -> u64 {
        self.body.version
    }
    /// How a line begins: how many brackets are open there.
    pub fn start(&self, line: usize) -> Start {
        self.body.starts.get(line).copied().unwrap_or_default()
    }
    /// The parts of a line and what each is.
    pub fn tokens(&self, line: usize) -> Vec<Token> {
        let mut tokens = vec![];
        read(self.line(line), self.start(line), self.body.language, &mut tokens);
        tokens
    }
    pub fn pins(&self) -> &Pins {
        &self.body.pins
    }
    /// To pin something. It is no step of the undo.
    pub fn pins_mut(&mut self) -> &mut Pins {
        &mut self.body.pins
    }

    /// The end of the last line.
    pub fn end(&self) -> Place {
        let last = self.body.lines.len() - 1;
        Place::new(last, length(&self.body.lines[last]))
    }
    /// The nearest place that is in the text.
    pub fn inside(&self, place: Place) -> Place {
        if place.line >= self.body.lines.len() {
            self.end()
        } else {
            Place::new(place.line, place.column.min(length(self.line(place.line))))
        }
    }
    /// The words between two places.
    pub fn between(&self, from: Place, to: Place) -> String {
        if from.line == to.line {
            return part(self.line(from.line), from.column, to.column).to_owned();
        }
        let first = self.line(from.line);
        let mut words = first[byte(first, from.column)..].to_owned();
        for line in from.line + 1..to.line {
            words.push('\n');
            words.push_str(self.line(line));
        }
        words.push('\n');
        words.push_str(part(self.line(to.line), 0, to.column));
        words
    }

    /// All carets, from top to bottom.
    pub fn carets(&self) -> &[Caret] {
        &self.body.carets.all
    }
    /// The one that the view follows.
    pub fn main(&self) -> Caret {
        self.body.carets.all[self.body.carets.main]
    }
    pub fn main_index(&self) -> usize {
        self.body.carets.main
    }
    /// Places the carets, `main` being the one to follow. None stands inside a letter. Typing after it is a step of its own.
    pub fn set_carets(&mut self, all: Vec<Caret>, main: usize) {
        if all.is_empty() {
            return;
        }
        let whole = |at: Place| {
            let at = self.inside(at);
            Place::new(at.line, edge(self.line(at.line), at.column))
        };
        let all = all.into_iter().map(|c| Caret { from: whole(c.from), to: whole(c.to), wish: c.wish }).collect();
        let carets = Carets::tidy(all, main);
        if carets != self.body.carets {
            self.finish();
            self.body.carets = carets;
        }
    }
    pub fn set_caret(&mut self, caret: Caret) {
        self.set_carets(vec![caret], 0);
    }

    /// Makes edits as one step of the undo. Their places are those of the text as it is now. The carets move with the
    /// text. Of edits that lie over each other, the later one only changes the rest.
    pub fn edit(&mut self, name: &str, edits: Vec<Edit>) {
        self.change(name, edits, false, After::Moved, Pins::default());
    }
    /// The same, and `carets` says where the carets are afterwards.
    pub fn edit_to(&mut self, name: &str, edits: Vec<Edit>, carets: Vec<Caret>) {
        self.change(name, edits, false, After::At(carets), Pins::default());
    }
    /// The same as [`Text::edit`], but edits with the same name become one step until a pause.
    pub fn edit_on(&mut self, name: &str, edits: Vec<Edit>) {
        self.change(name, edits, true, After::Moved, Pins::default());
    }

    pub(crate) fn change(&mut self, name: &str, mut edits: Vec<Edit>, goes_on: bool, carets: After, gained: Pins) {
        if !goes_on || self.open.as_ref().is_some_and(|open| open.name != name) {
            self.finish();
        }
        for edit in &mut edits {
            let (from, to) = (self.inside(edit.from), self.inside(edit.to));
            (edit.from, edit.to) = (from.min(to), from.max(to));
        }
        edits.sort_by_key(|edit| (edit.from, edit.to));
        let mut made: Vec<Made> = vec![];
        for mut edit in edits {
            if let Some(above) = made.last().filter(|above| edit.from < above.to) {
                if edit.to <= above.to {
                    continue;
                }
                edit.from = above.to;
            }
            let old = self.between(edit.from, edit.to);
            let start = moved(&made, edit.from);
            // An edit from the start of a line takes that line away, or pushes it down, unless it is an empty line that
            // something is written after or taken away below.
            let below = if edit.from == edit.to { edit.new.starts_with('\n') } else { edit.to.column > 0 };
            let stays = edit.from.column > 0 || (self.line(edit.from.line).is_empty() && below);
            made.push(Made { from: edit.from, to: edit.to, old, start, end: end_of(start, &edit.new), new: edit.new, stays });
        }
        let before = self.body.carets.clone();
        let is_same = made.iter().all(|m| m.old == m.new);
        let along = |c: &Caret| Caret::over(moved(&made, c.from), moved(&made, c.to));
        let after = match carets {
            After::At(all) if !all.is_empty() => Carets::tidy(all, before.main),
            After::Beside(beside) => {
                let place = |(caret, (tail, over)): (&Caret, (usize, usize))| {
                    let own = made.iter().find(|m| tail > 0 && m.from == caret.first() && m.to == caret.last());
                    let mut to = own.map_or_else(|| moved(&made, caret.to), |m| end_of(m.start, &m.new[..m.new.len() - tail]));
                    to.column += over;
                    Caret::at(to)
                };
                Carets::tidy(before.all.iter().zip(beside).map(place).collect(), before.main)
            }
            _ => Carets::tidy(before.all.iter().map(along).collect(), before.main),
        };
        if is_same {
            self.body.carets = after;
            return;
        }
        let mut lost = Pins::default();
        self.body.put(made.iter().map(|m| (m.from, m.to, m.new.as_str(), (m.start.line, m.end.line), m.stays)), &mut lost);
        self.body.pins.put_back(&gained);
        self.body.carets.main = after.main;
        self.body.carets.all = after.all.iter().map(|c| Caret { from: self.inside(c.from), to: self.inside(c.to), wish: c.wish }).collect();
        let change = Change { made, before, after: self.body.carets.clone(), lost, gained };
        if goes_on {
            self.open.get_or_insert_with(|| Open { name: name.to_owned(), changes: vec![], seen: None }).changes.push(change);
        } else {
            self.steps.add(name, Changes(vec![change]));
        }
    }

    /// Makes the text what `words` says, as one step: only what differs is changed, so carets and pins stay.
    pub fn become_text(&mut self, words: &str, name: &str) {
        let new = split(words, self.returns);
        let old = &self.body.lines;
        let above = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        if above == old.len() && above == new.len() {
            return;
        }
        let most = old.len().min(new.len()) - above;
        let below = old.iter().rev().zip(new.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
        let (old, new) = (&old[above..old.len() - below], &new[above..new.len() - below]);
        let edit = if old.is_empty() || new.is_empty() {
            // Whole lines come or go, with the line break before or after them.
            let mut words = new.join("\n");
            if below > 0 {
                if !new.is_empty() {
                    words.push('\n');
                }
                Edit::new(Place::new(above, 0), Place::new(above + old.len(), 0), words)
            } else {
                if !new.is_empty() {
                    words.insert(0, '\n');
                }
                let end = Place::new(above - 1, length(self.line(above - 1)));
                Edit::new(end, self.end(), words)
            }
        } else {
            let (first, last) = (Place::new(above, 0), above + old.len() - 1);
            Edit::new(first, Place::new(last, length(self.line(last))), new.join("\n"))
        };
        let edits = trimmed(&self.between(edit.from, edit.to), edit);
        self.edit(name, vec![edits]);
    }

    /// Ends the typing that is going on: what comes next is another step of the undo.
    pub fn finish(&mut self) {
        if let Some(open) = self.open.take() {
            self.steps.add(&open.name, Changes(open.changes));
        }
    }
    /// Ends the typing after a pause of so many seconds. To be called at every picture.
    pub fn rest(&mut self, now: f64, pause: f64) {
        let version = self.body.version;
        let Some(open) = &mut self.open else { return };
        match open.seen {
            Some((seen, at)) if seen == version => {
                if now - at >= pause {
                    self.finish();
                }
            }
            _ => open.seen = Some((version, now)),
        }
    }
    /// The name of the typing that is no step yet.
    pub fn unkept(&self) -> Option<&str> {
        self.open.as_ref().map(|open| open.name.as_str())
    }
    /// The steps, for the undo buttons and the history.
    pub fn past(&self) -> &Past<impl Sized + use<>> {
        self.steps.past()
    }
    pub fn undo(&mut self) -> bool {
        self.finish();
        self.steps.back(&mut self.body)
    }
    pub fn redo(&mut self) -> bool {
        self.finish();
        self.steps.forward(&mut self.body)
    }
    /// Goes to where so many steps are done, counted as [`Text::past`] does now.
    pub fn go_to(&mut self, done: usize) -> bool {
        let expected = self.steps.past().done() + usize::from(self.open.is_some());
        self.finish();
        // Keeping the typing may have pushed the oldest steps out.
        let gone = expected - self.steps.past().done();
        self.steps.go_to(&mut self.body, done.saturating_sub(gone))
    }
}

/// Where a place is after edits. A place inside one goes to its end.
fn moved(made: &[Made], place: Place) -> Place {
    let above = made.partition_point(|m| m.from <= place);
    let Some(m) = above.checked_sub(1).map(|n| &made[n]) else { return place };
    if place <= m.to {
        m.end
    } else if place.line == m.to.line {
        Place::new(m.end.line, m.end.column + place.column - m.to.column)
    } else {
        Place::new(place.line + m.end.line - m.to.line, place.column)
    }
}

/// The edit without what is the same at its begin and its end.
fn trimmed(old: &str, edit: Edit) -> Edit {
    let same: usize = old.chars().zip(edit.new.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    let (left, new) = (&old[same..], &edit.new[same..]);
    let end: usize = left.chars().rev().zip(new.chars().rev()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    let from = end_of(edit.from, &old[..same]);
    Edit::new(from, end_of(from, &left[..left.len() - end]), &new[..new.len() - end])
}

/// The lines of a text, without the carriage returns when all lines have one.
fn split(words: &str, returns: bool) -> Vec<String> {
    let cut = |line: &str| if returns { line.strip_suffix('\r').unwrap_or(line).to_owned() } else { line.to_owned() };
    words.split('\n').map(cut).collect()
}
