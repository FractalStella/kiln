//! The keys, while the editor has the keyboard. Those it has no use for are left for the module.
use egui::output::IMEOutput;
use egui::text::CCursor;
use egui::{Event, IMEPurpose, ImeEvent, Key, Modifiers, vec2};

use super::{Editor, Page, Seen};
use crate::letters::{Place, edge};
use crate::moves::Move;
use crate::text::{Caret, Edit, Text};

impl Editor {
    pub(super) fn keys(&mut self, page: &Page, text: &mut Text, seen: &mut Seen) {
        // Taken out, as laying out a line needs egui too.
        let events = page.ui.input_mut(|i| std::mem::take(&mut i.events));
        let id = seen.response.id;
        let composes = page.ui.memory(|memory| memory.owns_ime_events(id));
        let mut left = vec![];
        for event in events {
            let used = match &event {
                // The keys are for the input method while it puts a letter together.
                Event::Key { .. } | Event::Text(_) if !self.composing.is_empty() => true,
                Event::Key { key, pressed: true, modifiers, .. } => self.key(page, text, seen, *key, *modifiers),
                Event::Text(words) => self.write(text, words),
                Event::Paste(words) if !self.read_only => {
                    text.paste(words);
                    true
                }
                Event::Copy | Event::Cut => {
                    let words = if event == Event::Cut && !self.read_only { text.cut() } else { text.selected() };
                    if !words.is_empty() {
                        page.ui.ctx().copy_text(words);
                    }
                    true
                }
                Event::Ime(ime) if composes && !self.read_only => {
                    self.compose(text, ime);
                    true
                }
                _ => false,
            };
            if !used {
                left.push(event);
            }
        }
        page.ui.input_mut(|i| i.events = left);
        if !self.read_only && composes {
            let cursor_rect = self.on_screen(page, text, text.main().to);
            let ime = IMEOutput { purpose: IMEPurpose::Normal, rect: page.area, cursor_rect, should_interrupt_composition: false };
            page.ui.output_mut(|out| out.ime = Some(ime));
        }
    }

    fn write(&mut self, text: &mut Text, words: &str) -> bool {
        if !self.read_only && !words.is_empty() && words != "\n" && words != "\r" {
            text.type_text(words);
        }
        true
    }

    /// What an input method does, for languages with more letters than keys.
    fn compose(&mut self, text: &mut Text, event: &ImeEvent) {
        match event {
            ImeEvent::Preedit { text: words, .. } => self.composing.clone_from(words),
            ImeEvent::Commit(words) => {
                self.composing.clear();
                self.write(text, words);
            }
            ImeEvent::DeleteSurrounding { before_chars, after_chars } => {
                let around = |c: &Caret| {
                    let from = Place::new(c.first().line, c.first().column.saturating_sub(*before_chars));
                    Edit::new(from, Place::new(c.last().line, c.last().column + after_chars), "")
                };
                let edits = text.carets().iter().map(around).collect();
                text.edit_on("Typing", edits);
            }
            _ => {}
        }
    }

    /// Does what a key says. False when it says nothing here.
    fn key(&mut self, page: &Page, text: &mut Text, seen: &mut Seen, key: Key, held: Modifiers) -> bool {
        let (ctrl, shift, alt) = (held.command, held.shift, held.alt);
        let to = |plain, by_word| if ctrl { by_word } else { plain };
        // Keys that change nothing.
        match key {
            Key::ArrowUp | Key::ArrowDown if ctrl && alt => self.add_caret(page, text, key == Key::ArrowDown),
            Key::ArrowUp | Key::ArrowDown if !ctrl && !alt => self.go_rows(page, text, if key == Key::ArrowUp { -1 } else { 1 }, shift),
            Key::PageUp | Key::PageDown if !ctrl && !alt => {
                let rows = ((page.area.height() / page.row) as isize - 1).max(1);
                self.go_rows(page, text, if key == Key::PageUp { -rows } else { rows }, shift);
            }
            Key::ArrowLeft if !alt => text.go(to(Move::Left, Move::WordLeft), shift),
            Key::ArrowRight if !alt => text.go(to(Move::Right, Move::WordRight), shift),
            Key::Home if !alt => text.go(to(Move::Home, Move::Top), shift),
            Key::End if !alt => text.go(to(Move::End, Move::Bottom), shift),
            Key::A if ctrl && !shift && !alt => text.select_all(),
            Key::Escape if text.carets().len() > 1 => text.set_caret(text.main()),
            Key::Escape if self.find.is_some() => self.find = None,
            Key::F if ctrl && !shift && !alt => self.open_find(text, false),
            Key::H if ctrl && !shift && !alt => self.open_find(text, !self.read_only),
            Key::G if ctrl && !shift && !alt => self.open_line(),
            Key::F9 if held.is_none() => {
                let line = text.main().to.line;
                toggle(&mut text.pins_mut().breakpoints, line);
                seen.breakpoint = Some(line);
            }
            _ => return !self.read_only && change(page, text, key, held),
        }
        true
    }

    /// Moves the carets up or down by rows. They keep how far right they want to be.
    fn go_rows(&mut self, page: &Page, text: &mut Text, rows: isize, extend: bool) {
        let step = |caret: &Caret| {
            let (to, wish) = self.beside(page, text, caret.to, caret.wish, rows);
            Caret { from: if extend { caret.from } else { to }, to, wish: Some(wish) }
        };
        let all = text.carets().iter().map(step).collect();
        text.set_carets(all, text.main_index());
    }

    /// One more caret above the first one, or below the last.
    fn add_caret(&mut self, page: &Page, text: &mut Text, down: bool) {
        let mut all = text.carets().to_vec();
        let Some(edge) = (if down { all.last() } else { all.first() }).copied() else { return };
        // The next line, also when this one goes on for several rows.
        let Some(line) = self.rows.beside(edge.to.line, down) else { return };
        let x = |at: Place| page.lay_out(text, at.line).pos_from_cursor(CCursor::new(at.column)).left();
        let wish = text.main().wish.or(edge.wish).unwrap_or_else(|| x(edge.to));
        let column = page.lay_out(text, line).cursor_from_pos(vec2(wish, page.row / 2.0)).index.0;
        all.push(Caret { wish: Some(wish), ..Caret::at(Place::new(line, column)) });
        let main = all.len() - 1;
        text.set_carets(all, main);
    }

    /// The place some rows above or below, and how far right it wanted to be.
    fn beside(&self, page: &Page, text: &Text, at: Place, wish: Option<f32>, rows: isize) -> (Place, f32) {
        let mut line = at.line;
        let mut galley = page.lay_out(text, line);
        let now = galley.pos_from_cursor(CCursor::new(at.column));
        let wish = wish.unwrap_or(now.left());
        let mut row = (now.center().y / page.row) as usize;
        for _ in 0..rows.unsigned_abs() {
            if rows > 0 && row + 1 < galley.rows.len() {
                row += 1;
            } else if rows < 0 && row > 0 {
                row -= 1;
            } else if let Some(next) = self.rows.beside(line, rows > 0) {
                line = next;
                galley = page.lay_out(text, line);
                row = if rows > 0 { 0 } else { galley.rows.len().saturating_sub(1) };
            } else {
                // Past the last row is its end, and before the first its start.
                return (if rows > 0 { text.target(Place::new(line, 0), Move::End) } else { Place::new(line, 0) }, wish);
            }
        }
        let column = galley.cursor_from_pos(vec2(wish, (row as f32 + 0.5) * page.row)).index.0;
        (Place::new(line, edge(text.line(line), column)), wish)
    }
}

/// Sets something on a line, or takes it away.
pub(super) fn toggle(lines: &mut std::collections::BTreeSet<usize>, line: usize) {
    if !lines.remove(&line) {
        lines.insert(line);
    }
}

/// The keys that change the text.
fn change(page: &Page, text: &mut Text, key: Key, held: Modifiers) -> bool {
    let habits = &page.look.habits;
    let (ctrl, shift, alt) = (held.command, held.shift, held.alt);
    match key {
        Key::Enter if !ctrl && !alt => text.enter(habits),
        Key::Tab if !ctrl && !alt && shift => text.untab(habits),
        Key::Tab if !ctrl && !alt => text.tab(habits),
        Key::Backspace if !alt => text.delete(if ctrl { Move::WordLeft } else { Move::Left }),
        Key::K if held.ctrl && !alt && !shift => text.delete(Move::End),
        Key::U if held.ctrl && !alt && !shift => text.delete(Move::Start),
        Key::W if held.ctrl && !alt && !shift => text.delete(Move::WordLeft),
        Key::Delete if !alt => text.delete(if ctrl { Move::WordRight } else { Move::Right }),
        Key::Z if ctrl && !alt && !shift => _ = text.undo(),
        Key::Z if ctrl && !alt => _ = text.redo(),
        Key::Y if ctrl && !alt && !shift => _ = text.redo(),
        Key::Slash if ctrl && !alt => text.toggle_comment(),
        Key::D if ctrl && !alt && !shift => text.duplicate_lines(),
        Key::K if ctrl && !alt && shift => text.delete_lines(),
        Key::ArrowUp | Key::ArrowDown if alt && !ctrl && !shift => text.move_lines(key == Key::ArrowUp),
        _ => return false,
    }
    true
}
