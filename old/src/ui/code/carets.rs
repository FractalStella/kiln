#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Insert(String),
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
}

pub fn apply_carets(text: &mut String, carets: &mut Vec<usize>, op: &Op) {
    let mut chars: Vec<char> = text.chars().collect();
    carets.sort_unstable();
    carets.dedup();
    let mut shift: isize = 0;
    for index in 0..carets.len() {
        let mut at: usize = (carets[index] as isize + shift).clamp(0, chars.len() as isize) as usize;
        match op {
            Op::Insert(added) => {
                let new: Vec<char> = added.chars().collect();
                let count: usize = new.len();
                chars.splice(at..at, new);
                at += count;
                shift += count as isize;
            }
            Op::Backspace => {
                if at > 0 {
                    chars.remove(at - 1);
                    at -= 1;
                    shift -= 1;
                }
            }
            Op::Delete => {
                if at < chars.len() {
                    chars.remove(at);
                    shift -= 1;
                }
            }
            Op::Left => at = at.saturating_sub(1),
            Op::Right => at = (at + 1).min(chars.len()),
            Op::Home => {
                while at > 0 && chars[at - 1] != '\n' {
                    at -= 1;
                }
            }
            Op::End => {
                while at < chars.len() && chars[at] != '\n' {
                    at += 1;
                }
            }
            Op::Up | Op::Down => {
                let now: String = chars.iter().collect();
                let (line, column): (usize, usize) = super::text::line_col(&now, at);
                let target: usize = if *op == Op::Up { line.saturating_sub(1) } else { line + 1 };
                at = super::text::char_idx(&now, target, column);
            }
        }
        carets[index] = at;
    }
    carets.dedup();
    *text = chars.into_iter().collect();
}

use eframe::egui;

pub fn caret_keys(ctx: &egui::Context, id: egui::Id, text: &mut String, cursor: &mut usize, carets: &mut Vec<usize>) {
    use egui::{Event, Key, Modifiers};
    for (key, step) in [(Key::ArrowUp, -1isize), (Key::ArrowDown, 1)] {
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND | Modifiers::ALT, key)) {
            let mut all: Vec<usize> = carets.clone();
            all.push(*cursor);
            let edge: usize =
                if step < 0 { all.iter().copied().min().unwrap_or(*cursor) } else { all.iter().copied().max().unwrap_or(*cursor) };
            let (line, _) = super::text::line_col(text, edge);
            let (_, column) = super::text::line_col(text, *cursor);
            let target: isize = line as isize + step;
            if target >= 0 && (target as usize) < text.split('\n').count() {
                carets.push(super::text::char_idx(text, target as usize, column));
            }
            return;
        }
    }
    if carets.is_empty() {
        return;
    }
    if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
        carets.clear();
        return;
    }
    let mut operations: Vec<Op> = vec![];
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            let operation: Option<Op> = match event {
                Event::Text(added) | Event::Paste(added) => Some(Op::Insert(added.clone())),
                Event::Key { key, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.alt => match key {
                    Key::Backspace => Some(Op::Backspace),
                    Key::Delete => Some(Op::Delete),
                    Key::ArrowLeft => Some(Op::Left),
                    Key::ArrowRight => Some(Op::Right),
                    Key::ArrowUp => Some(Op::Up),
                    Key::ArrowDown => Some(Op::Down),
                    Key::Home => Some(Op::Home),
                    Key::End => Some(Op::End),
                    Key::Enter => Some(Op::Insert("\n".into())),
                    Key::Tab => Some(Op::Insert("\t".into())),
                    _ => None,
                },
                _ => None,
            };
            match operation {
                Some(found) => {
                    operations.push(found);
                    false
                }
                None => true,
            }
        });
    });
    for operation in operations {
        let mut all: Vec<usize> = carets.clone();
        all.push(*cursor);
        all.sort_unstable();
        all.dedup();
        let main: usize = all.iter().position(|at| *at == *cursor).unwrap_or(0);
        let before: usize = all.len();
        apply_carets(text, &mut all, &operation);
        let index: usize = if all.len() == before { main } else { main.min(all.len().saturating_sub(1)) };
        *cursor = all.get(index).copied().unwrap_or(0);
        *carets = all.into_iter().filter(|at| *at != *cursor).collect();
        let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(*cursor))));
        state.store(ctx, id);
    }
}
