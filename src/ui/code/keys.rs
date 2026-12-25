use super::text::{empty_pair, line_col, line_range, splice};
use super::widget::Style;
use eframe::egui::{
    self, Key, Modifiers,
    text::{CCursor, CCursorRange},
};

pub struct LineKeys {
    pub style: Style,
    pub code: bool,
    pub tab_size: u8,
    pub auto_indent: bool,
}

pub fn line_keys(ctx: &egui::Context, id: egui::Id, text: &mut String, cursor: &mut usize, opts: &LineKeys) {
    let (style, code, tab_size, auto_indent) = (opts.style, opts.code, opts.tab_size, opts.auto_indent);
    let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let (a, b) = st
        .cursor
        .char_range()
        .map(|r| {
            let (x, y) = (r.primary.index.0, r.secondary.index.0);
            (x.min(y), x.max(y))
        })
        .unwrap_or((*cursor, *cursor));
    let set_cursor = |ctx: &egui::Context, st: &mut egui::text_edit::TextEditState, a: usize, b: usize| {
        st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
        st.clone().store(ctx, id);
    };
    let kc = |ctx: &egui::Context, m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
    let cmd = Modifiers::COMMAND;
    let comment = if style == Style::Indented { "# " } else { "// " };
    let (la, _) = line_col(text, a);
    let (lb, _) = line_col(text, b);
    let lb = if b > a && line_col(text, b).1 == 0 && lb > la { lb - 1 } else { lb };
    if kc(ctx, cmd, Key::Slash) {
        let lines: Vec<String> = text.split('\n').map(String::from).collect();
        let all = (la..=lb).all(|l| lines.get(l).is_some_and(|x| x.trim().is_empty() || x.trim_start().starts_with(comment.trim())));
        let mut out = lines.clone();
        for l in la..=lb {
            if let Some(x) = out.get_mut(l) {
                if x.trim().is_empty() {
                    continue;
                }
                let ind = x.len() - x.trim_start().len();
                if all {
                    let rest = x[ind..].trim_start_matches(comment.trim()).trim_start_matches(' ').to_string();
                    *x = format!("{}{}", &x[..ind], rest);
                } else {
                    *x = format!("{}{}{}", &x[..ind], comment, &x[ind..]);
                }
            }
        }
        *text = out.join("\n");
        return;
    }
    if kc(ctx, cmd, Key::D) {
        let (s0, e0) = line_range(text, lb);
        let first = line_range(text, la).0;
        let block: String = text.chars().skip(first).take(e0 - first).collect();
        splice(text, e0, e0, &format!("\n{block}"));
        let shift = e0 - first + 1;
        set_cursor(ctx, &mut st, a + shift, b + shift);
        let _ = s0;
        return;
    }
    if kc(ctx, Modifiers::COMMAND | Modifiers::SHIFT, Key::K) {
        let first = line_range(text, la).0;
        let (_, e0) = line_range(text, lb);
        let end = (e0 + 1).min(text.chars().count());
        let start = if end == text.chars().count() && first > 0 { first - 1 } else { first };
        splice(text, start, end, "");
        set_cursor(ctx, &mut st, start, start);
        return;
    }
    // Told apart by the press: which key is down says nothing once the user chose others (`ui::key_list`).
    let up = kc(ctx, Modifiers::ALT, Key::ArrowUp);
    if up || kc(ctx, Modifiers::ALT, Key::ArrowDown) {
        let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
        if up && la > 0 {
            let l = lines.remove(la - 1);
            lines.insert(lb, l);
            let sh = lines[lb].chars().count() + 1;
            *text = lines.join("\n");
            set_cursor(ctx, &mut st, a.saturating_sub(sh), b.saturating_sub(sh));
        } else if !up && lb + 1 < lines.len() {
            let l = lines.remove(lb + 1);
            lines.insert(la, l);
            let sh = lines[la].chars().count() + 1;
            *text = lines.join("\n");
            set_cursor(ctx, &mut st, a + sh, b + sh);
        }
        return;
    }
    let spaces: String = " ".repeat(tab_size.max(1) as usize);
    let unit: &str = if style == Style::Indented { "\t" } else { &spaces };
    if kc(ctx, Modifiers::SHIFT, Key::Tab) {
        let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
        for l in la..=lb {
            if let Some(x) = lines.get_mut(l) {
                if x.starts_with('\t') {
                    x.remove(0);
                } else {
                    let n = x.chars().take(4).take_while(|c| *c == ' ').count();
                    x.drain(..n);
                }
            }
        }
        *text = lines.join("\n");
        return;
    }
    if kc(ctx, Modifiers::NONE, Key::Tab) {
        if la != lb {
            let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
            for l in la..=lb {
                if let Some(x) = lines.get_mut(l) {
                    if !x.is_empty() {
                        x.insert_str(0, unit);
                    }
                }
            }
            *text = lines.join("\n");
        } else {
            splice(text, a, b, unit);
            let n = a + unit.chars().count();
            set_cursor(ctx, &mut st, n, n);
        }
        return;
    }
    if auto_indent && kc(ctx, Modifiers::NONE, Key::Enter) {
        let (l, c) = line_col(text, a);
        let line = text.split('\n').nth(l).unwrap_or("").to_string();
        let before: String = line.chars().take(c).collect();
        let indent: String = line.chars().take_while(|ch| *ch == ' ' || *ch == '\t').collect();
        let trimmed = before.trim_end();
        let opens = if style == Style::Indented { trimmed.ends_with(':') } else { trimmed.ends_with('{') };
        let after: String = line.chars().skip(c).collect();
        let mut ins = format!("\n{indent}{}", if opens { unit } else { "" });
        let n_cursor = ins.chars().count();
        if style == Style::Braces && opens && after.trim_start().starts_with('}') {
            ins.push_str(&format!("\n{indent}"));
        }
        splice(text, a, b, &ins);
        let pos = a + n_cursor;
        set_cursor(ctx, &mut st, pos, pos);
    }
    if code
        && a == b
        && empty_pair(text, a)
        && ctx.input(|i| i.key_pressed(Key::Backspace) && i.modifiers.is_none())
        && kc(ctx, Modifiers::NONE, Key::Backspace)
    {
        splice(text, a - 1, a + 1, "");
        set_cursor(ctx, &mut st, a - 1, a - 1);
        *cursor = a - 1;
        return;
    }
    if ctx.input(|i| i.modifiers.is_none() && (i.key_pressed(Key::Backspace) || i.key_pressed(Key::Delete))) {
        let len = text.chars().count();
        let back = kc(ctx, Modifiers::NONE, Key::Backspace);
        let fwd = !back && kc(ctx, Modifiers::NONE, Key::Delete);
        let (from, to) = if a != b {
            (a, b)
        } else if back && a > 0 {
            (a - 1, a)
        } else if fwd && a < len {
            (a, a + 1)
        } else {
            (a, a)
        };
        if from != to {
            splice(text, from, to, "");
        }
        set_cursor(ctx, &mut st, from, from);
        *cursor = from;
        return;
    }
    if code && a == b {
        let typed: Option<String> =
            ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None }));
        if let Some(t) = typed.filter(|t| t.chars().count() == 1) {
            let ch: char = t.chars().next().unwrap_or(' ');
            let next: Option<char> = text.chars().nth(b);
            let prev: Option<char> = if a > 0 { text.chars().nth(a - 1) } else { None };
            let closer: bool = matches!(ch, ')' | ']' | '}' | '"' | '\'');
            let close: Option<char> = match ch {
                '(' => Some(')'),
                '[' => Some(']'),
                '{' => Some('}'),
                '"' => Some('"'),
                '\'' => Some('\''),
                _ => None,
            };
            let quote: bool = ch == '"' || ch == '\'';
            let swallow = |ctx: &egui::Context| ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(x) if *x == t)));
            if closer && next == Some(ch) {
                swallow(ctx);
                set_cursor(ctx, &mut st, a + 1, a + 1);
                *cursor = a + 1;
            } else if let Some(close) = close {
                let room: bool = next.map_or(true, |n| n.is_whitespace() || matches!(n, ')' | ']' | '}' | ',' | ':' | ';'));
                let word_before: bool = quote && prev.is_some_and(|p| p.is_alphanumeric() || p == '\\');
                if room && !word_before {
                    swallow(ctx);
                    splice(text, a, a, &format!("{ch}{close}"));
                    set_cursor(ctx, &mut st, a + 1, a + 1);
                    *cursor = a + 1;
                }
            }
        }
    }
}
