//! Typing on the canvas. A text field too small to see takes the keys, the clipboard and the input methods; the words are
//! drawn by their layer, and the caret and the marked letters by `canvas`.
use super::*;
use crate::gfx::lettering::layout::Laid;
use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{Event, Key};

const FIELD: &str = "paint_text_box";

fn chars(words: &str, byte: usize) -> usize {
    words.char_indices().take_while(|(i, _)| *i < byte).count()
}

fn byte(words: &str, chars: usize) -> usize {
    words.char_indices().nth(chars).map_or(words.len(), |(i, _)| i)
}

/// Where an arrow, Home or End takes the caret, for the keys the field cannot answer as it does not know the lines.
fn step(l: &Laid, words: &str, caret: usize, goal: &mut Option<f32>, key: Key) -> Option<usize> {
    let mut over = |by: isize| {
        let along = *goal.get_or_insert_with(|| l.along(caret));
        // Past the first or last line it goes to the very start or end.
        Some(l.beside(caret, by, along).unwrap_or(if by < 0 { 0 } else { words.len() }))
    };
    let (up, down, back, on) = if l.column {
        (Key::ArrowRight, Key::ArrowLeft, Key::ArrowUp, Key::ArrowDown)
    } else {
        (Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight)
    };
    match key {
        k if k == up => over(-1),
        k if k == down => over(1),
        Key::Home => Some(l.line_ends(caret).0),
        Key::End => Some(l.line_ends(caret).1),
        // Along a row the field knows the way, whole words and all.
        k if k == back && l.column => Some(words[..caret].char_indices().next_back().map_or(0, |(i, _)| i)),
        k if k == on && l.column => Some(words[caret..].chars().next().map_or(words.len(), |c| caret + c.len_utf8())),
        _ => None,
    }
}

/// The word round byte `at`, or the space between two.
fn word(words: &str, at: usize) -> std::ops::Range<usize> {
    let kind = |c: char| {
        if c.is_alphanumeric() {
            0
        } else if c.is_whitespace() {
            1
        } else {
            2
        }
    };
    let Some(own) = words[at..].chars().next().or(words[..at].chars().next_back()).map(kind) else { return at..at };
    let on: usize = words[at..].chars().take_while(|c| kind(*c) == own).map(char::len_utf8).sum();
    let back: usize = words[..at].chars().rev().take_while(|c| kind(*c) == own).map(char::len_utf8).sum();
    at - back..at + on
}

impl Paint {
    pub(super) fn letter_typing(&mut self, ctx: &egui::Context, d: &mut Doc) {
        let id = egui::Id::unique(FIELD);
        if crate::theme::esc_pressed(ctx) {
            self.text.typing = false;
            ctx.memory_mut(|m| m.surrender_focus(id));
            if self.text.block.blank() && self.text.block.bubble.is_none() {
                self.letter_leave(d);
            }
            return;
        }
        let (double, triple, at) = ctx.input(|i| {
            let p = &i.pointer;
            (p.button_double_clicked(egui::PointerButton::Primary), p.button_triple_clicked(egui::PointerButton::Primary), p.latest_pos())
        });
        if (double || triple) && at.is_some_and(|p| self.view.canvas_rect.contains(p)) {
            let t = &mut self.text;
            let r = if triple { 0..t.block.words.len() } else { word(&t.block.words, t.marked().end) };
            (t.anchor, t.caret) = (r.start, r.end);
        }
        let l = laid(&self.text.block);
        if ctx.memory(|m| m.has_focus(id)) {
            let mut keys = vec![];
            let column = l.column;
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    let Event::Key { key, pressed: true, modifiers, .. } = e else { return true };
                    let sideways = matches!(key, Key::ArrowLeft | Key::ArrowRight);
                    let ours = matches!(key, Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End) || column && sideways;
                    let take = ours && !modifiers.command && !modifiers.alt;
                    if take {
                        keys.push((*key, modifiers.shift));
                    }
                    !take
                })
            });
            let t = &mut self.text;
            for (key, shift) in keys {
                if let Some(to) = step(&l, &t.block.words, t.caret.min(t.block.words.len()), &mut t.goal, key) {
                    t.caret = to;
                    if !shift {
                        t.anchor = to;
                    }
                }
                if matches!(key, Key::Home | Key::End) {
                    t.goal = None;
                }
            }
        }
        self.letter_field(ctx, id, &l);
    }

    /// The field itself, at the caret, so that an input method's window opens there.
    fn letter_field(&mut self, ctx: &egui::Context, id: egui::Id, l: &Laid) {
        /// The size of its letters, which nobody sees.
        const TINY: f32 = 1.0;
        let t = &self.text;
        let place = crate::gfx::lettering::layout::Place::of(&t.block, l);
        let foot = self.letter_screen(place.out(l.caret(t.caret)[1]));
        let mut words = self.text.block.words.clone();
        let range = [self.text.caret, self.text.anchor].map(|b| CCursor::new(chars(&words, b)));
        let mut state = TextEditState::load(ctx, id).unwrap_or_default();
        let focus = std::mem::take(&mut self.text.focus);
        if focus {
            state.clear_undoer();
        }
        let same = |r: CCursorRange| [r.primary.index, r.secondary.index] == range.map(|c| c.index);
        if focus || !state.cursor.char_range().is_some_and(same) {
            state.cursor.set_char_range(Some(CCursorRange::two(range[1], range[0])));
        }
        state.store(ctx, id);
        // A click on a setting takes the keys away; they come back as soon as nothing else is typed in.
        let idle = !ctx.text_edit_focused() && !egui::Popup::is_any_open(ctx) && !ctx.input(|i| i.pointer.any_down());
        let out = egui::Area::new(egui::Id::unique("paint_text_edit"))
            .order(egui::Order::Middle)
            .interactable(false)
            .constrain(false)
            .fixed_pos(foot)
            .show(ctx, |ui| {
                ui.set_opacity(0.0);
                let font = egui::FontId::proportional(TINY);
                let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
                    let job = egui::text::LayoutJob::simple(text.as_str().into(), font.clone(), crate::theme::TEXT, f32::INFINITY);
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                let out = crate::theme::kit::TextEdit::multiline(&mut words)
                    .id(id)
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .desired_width(TINY)
                    .desired_rows(1)
                    .lock_focus(true)
                    .layouter(&mut layouter)
                    .show(ui);
                if focus || idle {
                    out.response.request_focus();
                }
                out
            })
            .inner;
        let t = &mut self.text;
        if words != t.block.words {
            t.block.rewrite(&words);
            t.goal = None;
        }
        if let Some(r) = out.cursor_range {
            let at = [r.primary, r.secondary].map(|c| byte(&t.block.words, c.index.into()));
            if at != [t.caret, t.anchor] {
                (t.caret, t.anchor, t.goal) = (at[0], at[1], None);
            }
        }
    }

    /// The Text tool's part of Paint's fixed keys, for a picked block that is not being typed in. True when used.
    pub(super) fn letter_key(&mut self, d: &mut Doc, key: Key, shift: bool) -> bool {
        if self.text.at.is_none() || self.text.typing {
            return false;
        }
        /// How far an arrow moves the block, without Shift and with it.
        const STEPS: [f32; 2] = [1.0, 10.0];
        let by = STEPS[usize::from(shift)];
        let mut nudge = |x: f32, y: f32| {
            let at = &mut self.text.block.at;
            *at = [at[0] + x * by, at[1] + y * by];
        };
        match key {
            // With a selection the key erases inside it.
            Key::Backspace if self.pick.sel.is_some() => return false,
            Key::ArrowLeft => nudge(-1.0, 0.0),
            Key::ArrowRight => nudge(1.0, 0.0),
            Key::ArrowUp => nudge(0.0, -1.0),
            Key::ArrowDown => nudge(0.0, 1.0),
            Key::Escape => self.letter_leave(d),
            Key::Backspace => self.letter_delete(d),
            Key::Enter => {
                let end = self.text.block.words.len();
                self.text.type_at(end);
                self.text.anchor = 0;
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/letters/typing/tests.rs"]
mod tests;
