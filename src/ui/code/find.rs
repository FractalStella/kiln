//! The find and replace bar of the one code editor: Code and Forge both use it (patterns, whole word, case, line jump with ":12").
use crate::ui::theme;
use eframe::egui::{self, Key, Modifiers, RichText};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub text: String,
    pub with: String,
    pub regex: bool,
    pub case: bool,
    pub word: bool,
}

#[derive(Clone, Debug, Default)]
pub struct FindBar {
    pub q: Query,
    pub replacing: bool,
    pub line_mode: bool,
    pub focus: bool,
}

impl FindBar {
    pub fn opened(replacing: bool) -> FindBar {
        FindBar { replacing, focus: true, ..Default::default() }
    }
}

pub fn pattern(q: &Query) -> anyhow::Result<regex::Regex> {
    let core = if q.regex { q.text.clone() } else { regex::escape(&q.text) };
    let core = if q.word { format!(r"\b(?:{core})\b") } else { core };
    regex::RegexBuilder::new(&core).case_insensitive(!q.case).multi_line(true).build().map_err(anyhow::Error::from)
}

/// The last search of this thread: the text's hash, what was searched and the matches. The bar and the page ask for the
/// same matches in every frame.
type Last = (u64, Query, Vec<(usize, usize)>);
thread_local! {
    static LAST: std::cell::RefCell<Option<Last>> = const { std::cell::RefCell::new(None) };
}

/// The matches as places counted in letters. A match of nothing (`x*`) is left out.
pub fn find_all(text: &str, q: &Query) -> Vec<(usize, usize)> {
    if q.text.is_empty() {
        return Vec::new();
    }
    let hash = super::text::hash_of(text);
    if let Some(known) = LAST.with_borrow(|l| l.as_ref().filter(|l| l.0 == hash && l.1 == *q).map(|l| l.2.clone())) {
        return known;
    }
    let Ok(re) = pattern(q) else { return Vec::new() };
    // Counted along from match to match: from the start each time takes minutes in a big file.
    let (mut byte, mut letter) = (0, 0);
    let mut letters_to = |to: usize| {
        letter += text[byte..to].chars().count();
        byte = to;
        letter
    };
    let found: Vec<(usize, usize)> =
        re.find_iter(text).filter(|m| !m.is_empty()).map(|m| (letters_to(m.start()), letters_to(m.end()))).collect();
    LAST.set(Some((hash, q.clone(), found.clone())));
    found
}

pub fn replace_all(text: &str, q: &Query) -> (String, usize) {
    if q.text.is_empty() {
        return (text.to_string(), 0);
    }
    let Ok(re) = pattern(q) else { return (text.to_string(), 0) };
    let mut n = 0;
    let new = re.replace_all(text, |found: &regex::Captures| {
        let mut with = String::new();
        if !found[0].is_empty() {
            n += 1;
            if q.regex {
                found.expand(&q.with, &mut with);
            } else {
                with.push_str(&q.with);
            }
        }
        with
    });
    (new.into_owned(), n)
}

/// What the bar edits: the text, the caret, and where to scroll and what to select next.
pub struct Target<'a> {
    pub text: &'a mut String,
    pub cursor: &'a mut usize,
    pub goto: &'a mut Option<(usize, usize)>,
    pub select: &'a mut Option<(usize, usize)>,
}

/// Selects the next (or previous) match after the caret.
pub fn step(t: &mut Target, q: &Query, back: bool) {
    let hits = find_all(t.text, q);
    if hits.is_empty() {
        return;
    }
    let at = *t.cursor;
    let pick = if back {
        hits.iter().rev().find(|h| h.0 < at.saturating_sub(1)).or(hits.last())
    } else {
        hits.iter().find(|h| h.0 > at).or(hits.first())
    };
    if let Some(&(a, b)) = pick {
        *t.cursor = a;
        *t.goto = Some(super::text::line_col(t.text, a));
        *t.select = Some((a, b));
    }
}

fn replace_one(t: &mut Target, q: &Query) {
    let hits = find_all(t.text, q);
    if let Some(&(a, b)) = hits.iter().find(|h| h.0 >= *t.cursor).or(hits.first()) {
        let piece: String = t.text.chars().skip(a).take(b - a).collect();
        let with = if q.regex {
            pattern(q).map(|re| re.replace(&piece, q.with.as_str()).into_owned()).unwrap_or_default()
        } else {
            q.with.clone()
        };
        super::text::splice(t.text, a, b, &with);
        *t.cursor = a + with.chars().count();
    }
    step(t, q, false);
}

/// Draws the bar and applies what was pressed. Returns a short message when something was replaced.
pub fn bar_ui(ui: &mut egui::Ui, bar: &mut Option<FindBar>, t: &mut Target, id: egui::Id) -> Option<String> {
    let mut fb = bar.clone()?;
    let (mut close, mut next, mut one, mut every) = (false, None::<bool>, false, false);
    let count = find_all(t.text, &fb.q).len();
    ui.horizontal(|ui| {
        let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut fb.q.text).desired_width(240.0).id(id).hint_text(if fb.line_mode {
            ":line"
        } else {
            "Find"
        }));
        if std::mem::take(&mut fb.focus) {
            // The colon of "go to line" stays, the old text goes when something is typed.
            crate::theme::kit::focus_from(ui.ctx(), r.id, usize::from(fb.line_mode));
        } else if !r.has_focus() && !r.lost_focus() && ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            next = Some(ui.input(|i| i.modifiers.shift));
            r.request_focus();
        }
        crate::theme::kit::toggle_value(ui, &mut fb.q.case, "Aa").on_hover_text("Match case");
        crate::theme::kit::toggle_value(ui, &mut fb.q.word, "W").on_hover_text("Whole word");
        crate::theme::kit::toggle_value(ui, &mut fb.q.regex, ".*").on_hover_text("Regular expression");
        if fb.q.regex && pattern(&fb.q).is_err() && !fb.q.text.is_empty() {
            ui.label(RichText::new("bad pattern").color(theme::DANGER));
        } else if !fb.q.text.is_empty() && !fb.line_mode {
            ui.label(RichText::new(format!("{count} found")).color(theme::TEXT_MUTED));
        }
        if crate::theme::icon_btn(ui, "up", "Previous match  Shift+Enter or Shift+F3").clicked() {
            next = Some(true);
        }
        if crate::theme::icon_btn(ui, "down", "Next match  Enter or F3").clicked() {
            next = Some(false);
        }
        if theme::quiet_button(ui, "Replace", "Ctrl+H").clicked() {
            fb.replacing = !fb.replacing;
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) || theme::icon_btn(ui, "close", "Close (Esc)").clicked() {
            close = true;
        }
    });
    if fb.replacing {
        ui.horizontal(|ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut fb.q.with).desired_width(240.0).hint_text("Replace with"));
            if crate::theme::btn(ui, "Replace").clicked() {
                one = true;
            }
            if crate::theme::btn(ui, "Replace all").clicked() {
                every = true;
            }
        });
    }
    // Shift first: a key without modifiers is also found while Shift is down.
    if ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::F3)) {
        next = Some(true);
    }
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F3)) {
        next = Some(false);
    }
    fb.line_mode = fb.q.text.starts_with(':');
    let mut message = None;
    if let Some(back) = next {
        if let Some(line) = fb.q.text.strip_prefix(':').and_then(|n| n.trim().parse::<usize>().ok()) {
            *t.goto = Some((line.saturating_sub(1), 0));
            close = true;
        } else {
            step(t, &fb.q, back);
        }
    }
    if one {
        replace_one(t, &fb.q);
    }
    if every {
        let (text, n) = replace_all(t.text, &fb.q);
        *t.text = text;
        message = Some(format!("Replaced {n}"));
    }
    *bar = if close { None } else { Some(fb) };
    message
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/find/tests.rs"]
mod tests;
