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
