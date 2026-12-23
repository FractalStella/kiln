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
    let core = if q.word { format!(r"\b{core}\b") } else { core };
    regex::RegexBuilder::new(&core).case_insensitive(!q.case).multi_line(true).build().map_err(anyhow::Error::from)
}

fn char_at(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

pub fn find_all(text: &str, q: &Query) -> Vec<(usize, usize)> {
    if q.text.is_empty() {
        return Vec::new();
    }
    let Ok(re) = pattern(q) else { return Vec::new() };
    re.find_iter(text).filter(|m| m.end() > m.start()).map(|m| (char_at(text, m.start()), char_at(text, m.end()))).collect()
}

pub fn replace_all(text: &str, q: &Query) -> (String, usize) {
    if q.text.is_empty() {
        return (text.to_string(), 0);
    }
    let Ok(re) = pattern(q) else { return (text.to_string(), 0) };
    let n = re.find_iter(text).filter(|m| m.end() > m.start()).count();
    let with = if q.regex { q.with.clone() } else { q.with.replace('$', "$$") };
    (re.replace_all(text, with.as_str()).into_owned(), n)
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
        if fb.focus || (!r.has_focus() && !r.lost_focus() && ui.memory(|m| m.focused().is_none())) {
            r.request_focus();
            fb.focus = false;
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
        if ui.input(|i| i.key_pressed(Key::Escape)) || theme::quiet_button(ui, "x", "Esc").clicked() {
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
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F3)) {
        next = Some(false);
    }
    if ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::F3)) {
        next = Some(true);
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
