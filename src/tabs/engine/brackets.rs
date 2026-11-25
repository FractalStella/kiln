use crate::ember::Style;

fn code_mask(chars: &[char], style: Style) -> Vec<bool> {
    let count: usize = chars.len();
    let mut mask: Vec<bool> = vec![true; count];
    let mut i: usize = 0;
    while i < count {
        let c: char = chars[i];
        let line_comment: bool = (style == Style::Gd && c == '#') || (style == Style::Cs && c == '/' && i + 1 < count && chars[i + 1] == '/');
        if line_comment {
            while i < count && chars[i] != '\n' {
                mask[i] = false;
                i += 1;
            }
        } else if style == Style::Cs && c == '/' && i + 1 < count && chars[i + 1] == '*' {
            let start: usize = i;
            i += 2;
            while i + 1 < count && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(count);
            for slot in &mut mask[start..i] {
                *slot = false;
            }
        } else if c == '"' || c == '\'' {
            let start: usize = i;
            i += 1;
            while i < count && chars[i] != c && chars[i] != '\n' {
                if chars[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(count);
            for slot in &mut mask[start..i] {
                *slot = false;
            }
        } else {
            i += 1;
        }
    }
    mask
}

fn partner(c: char) -> Option<(char, bool)> {
    match c {
        '(' => Some((')', true)),
        '[' => Some((']', true)),
        '{' => Some(('}', true)),
        ')' => Some(('(', false)),
        ']' => Some(('[', false)),
        '}' => Some(('{', false)),
        _ => None,
    }
}

fn find_partner(chars: &[char], mask: &[bool], at: usize) -> Option<usize> {
    let (target, forward): (char, bool) = partner(chars[at])?;
    let own: char = chars[at];
    let mut depth: i32 = 0;
    let mut i: isize = at as isize;
    let step: isize = if forward { 1 } else { -1 };
    while i >= 0 && (i as usize) < chars.len() {
        let index: usize = i as usize;
        if mask[index] {
            if chars[index] == own {
                depth += 1;
            } else if chars[index] == target {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
        }
        i += step;
    }
    None
}

pub(super) fn matching(text: &str, style: Style, cursor: usize) -> Option<(usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let mask: Vec<bool> = code_mask(&chars, style);
    let candidates: [Option<usize>; 2] = [if cursor < chars.len() { Some(cursor) } else { None }, cursor.checked_sub(1)];
    for index in candidates.into_iter().flatten() {
        if index < chars.len() && mask[index] && partner(chars[index]).is_some() {
            if let Some(other) = find_partner(&chars, &mask, index) {
                return Some((index, other));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_across_lines_and_nesting() {
        let text: &str = "f(a, [1, 2],\n  g(b))\n";
        assert_eq!(matching(text, Style::Gd, 1), Some((1, 19)));
        assert_eq!(matching(text, Style::Gd, 19), Some((19, 1)));
        assert_eq!(matching(text, Style::Gd, 4), None);
    }

    #[test]
    fn caret_after_a_closer_matches_it() {
        assert_eq!(matching("(x)", Style::Gd, 3), Some((2, 0)));
    }

    #[test]
    fn strings_and_comments_do_not_count() {
        assert_eq!(matching("f(\")\")", Style::Gd, 1), Some((1, 5)));
        assert_eq!(matching("f( # )\n)", Style::Gd, 1), Some((1, 7)));
        assert_eq!(matching("f( // )\n)", Style::Cs, 1), Some((1, 8)));
        assert_eq!(matching("f( /* ) */ )", Style::Cs, 1), Some((1, 11)));
        assert_eq!(matching("f( # )\n)", Style::Cs, 1), Some((1, 5)));
    }

    #[test]
    fn unbalanced_has_no_partner() {
        assert_eq!(matching("f(a", Style::Gd, 1), None);
        assert_eq!(matching("a)", Style::Gd, 2), None);
    }

    #[test]
    fn mixed_kinds_do_not_pair_with_each_other() {
        assert_eq!(matching("([)]", Style::Gd, 0), Some((0, 2)));
        assert_eq!(matching("{ [ } ]", Style::Gd, 2), Some((2, 6)));
    }
}
