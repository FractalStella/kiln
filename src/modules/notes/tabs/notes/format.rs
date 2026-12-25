//! What Notes does to the words of a note: the formats of its buttons, list carrying, search snippets.
use super::{SNIP_BEFORE, SNIP_LEN, TABLE};
use crate::formats::md;
use crate::theme;
use eframe::egui;

/// A note's words without their Markdown marks, on one line.
pub(super) fn plain(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let mut l = line.trim();
        l = l.trim_start_matches(['#', '>']).trim_start();
        l = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")).or_else(|| l.strip_prefix("+ ")).unwrap_or(l);
        l = ["[ ] ", "[x] ", "[X] "].iter().find_map(|m| l.strip_prefix(m)).unwrap_or(l);
        let digits = l.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            l = l[digits..].strip_prefix(". ").unwrap_or(l);
        }
        // `[words](address)` and `![words](picture)` leave their words.
        let mut rest = l.replace("[[", "").replace("]]", "");
        while let Some(mid) = rest.find("](") {
            let Some(open) = rest[..mid].rfind('[') else { break };
            let Some(end) = rest[mid..].find(')') else { break };
            let start = if rest[..open].ends_with('!') { open - 1 } else { open };
            let words = rest[open + 1..mid].to_string();
            rest.replace_range(start..mid + end + 1, &words);
        }
        for (run, _) in md::spans(&rest) {
            out.push_str(&run);
        }
        out.push(' ');
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The words around the first place `needle` (lower case) stands in a note, without marks and cut between words: the
/// line, and the bytes of the match in it.
pub(super) fn snippet(text: &str, needle: &str) -> Option<(String, std::ops::Range<usize>)> {
    let words: Vec<char> = plain(text).chars().collect();
    // One lower-case character for each, so that the places in both lists agree.
    let low = |c: char| c.to_lowercase().next().unwrap_or(c);
    let small: Vec<char> = words.iter().map(|c| low(*c)).collect();
    let find: Vec<char> = needle.chars().map(low).collect();
    if find.is_empty() {
        return None;
    }
    let at = small.windows(find.len()).position(|w| w == find)?;
    let end = at + find.len();
    let mut from = at.saturating_sub(SNIP_BEFORE);
    if from > 0 {
        // On to the next word, or back to the match when it is inside a long one.
        from = (from - 1..at).find(|i| words[*i] == ' ').map_or(at, |i| i + 1);
    }
    let mut to = (from + SNIP_LEN).min(words.len()).max(end);
    if to < words.len() {
        to = (end..=to).rev().find(|i| words[*i] == ' ').unwrap_or(end);
    }
    let text_of = |r: std::ops::Range<usize>| words[r].iter().collect::<String>();
    let lead = if from > 0 { "\u{2026}" } else { "" };
    let tail = if to < words.len() { "\u{2026}" } else { "" };
    let before = format!("{lead}{}", text_of(from..at));
    let hit = text_of(at..end);
    let range = before.len()..before.len() + hit.len();
    Some((format!("{before}{hit}{}{tail}", text_of(end..to)), range))
}

/// The source as the editor shows it: a `[[name]]` link in the link colour, its brackets quieter.
pub(super) fn source_job(text: &str, link: egui::Color32) -> egui::text::LayoutJob {
    let font = egui::FontId::monospace(theme::text::BODY);
    let ink = |color| egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
    let mut job = egui::text::LayoutJob::default();
    let mut from = 0;
    for (at, _) in md::wiki_links(text) {
        job.append(&text[from..at.start], 0.0, ink(theme::TEXT));
        job.append("[[", 0.0, ink(theme::TEXT_MUTED));
        job.append(&text[at.start + 2..at.end - 2], 0.0, ink(link));
        job.append("]]", 0.0, ink(theme::TEXT_MUTED));
        from = at.end;
    }
    job.append(&text[from..], 0.0, ink(theme::TEXT));
    job
}

/// What the H, B, I and URL buttons do to `text` with the characters `sel` selected (a caret when both ends are
/// equal): the new text and what to select in it.
pub(super) fn format_at(text: &str, sel: (usize, usize), what: &str) -> (String, (usize, usize)) {
    let mut chars: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(chars.len()), sel.1.min(chars.len()));
    if what == "bold" || what == "italic" {
        // Around the selected words; with none, around a sample that is left selected.
        let mark = if what == "bold" { "**" } else { "*" };
        let words: String = if a == b { what.into() } else { chars[a..b].iter().collect() };
        let at = a + mark.len();
        let to = at + words.chars().count();
        chars.splice(a..b, format!("{mark}{words}{mark}").chars());
        return (chars.into_iter().collect(), (at, to));
    }
    if what == "link" {
        // Wraps the selected words and leaves the address selected, ready to be typed over.
        let label: String = if a == b { "text".into() } else { chars[a..b].iter().collect() };
        let at = a + label.chars().count() + 3;
        chars.splice(a..b, format!("[{label}](https://)").chars());
        return (chars.into_iter().collect(), (at, at + "https://".len()));
    }
    // Heading: the caret's line goes none, #, ##, ###, none, and never gets a second marker.
    let mut start = chars[..a].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
    start += chars[start..].iter().take_while(|c| **c == ' ' || **c == '\t').count();
    let hashes = chars[start..].iter().take_while(|c| **c == '#').count();
    let (level, old) = if (1..=6).contains(&hashes) && chars.get(start + hashes) == Some(&' ') { (hashes, hashes + 1) } else { (0, 0) };
    let next = match level {
        0..=2 => level + 1,
        _ => 0,
    };
    let marker = if next == 0 { String::new() } else { format!("{} ", "#".repeat(next)) };
    let new = marker.len();
    chars.splice(start..start + old, marker.chars());
    let moved = |p: usize| if p < start { p } else { p.saturating_sub(start + old) + start + new };
    (chars.into_iter().collect(), (moved(a), moved(b)))
}
/// What the list, checkbox, quote, code, table and note link buttons do to `text` with the characters `sel` selected. They work on whole lines,
/// those the selection touches: the new text and what to select in it.
pub(super) fn block_at(text: &str, sel: (usize, usize), what: &str) -> (String, (usize, usize)) {
    let chars: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(chars.len()), sel.1.min(chars.len()));
    let start = chars[..a].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
    // A selection that ends with a line break does not take the next line.
    let last = if b > a && chars[b - 1] == '\n' { b - 1 } else { b };
    let end = chars[last..].iter().position(|c| *c == '\n').map_or(chars.len(), |i| last + i);
    let lines: String = chars[start..end].iter().collect();
    let long = |s: &str| s.chars().count();
    if what == "wiki" {
        // The selected words become the link; with none, a sample that is left selected.
        let words: String = if a == b { "Note name".into() } else { chars[a..b].iter().collect() };
        let head: String = chars[..a].iter().collect();
        let tail: String = chars[b..].iter().collect();
        let from = a + 2;
        return (format!("{head}[[{words}]]{tail}"), (from, from + long(&words)));
    }
    let (new, to) = match what {
        "list" | "task" => {
            let mark = if what == "list" { "- " } else { "- [ ] " };
            let ticked = |l: &str| ["- [ ] ", "- [x] ", "- [X] "].iter().find_map(|m| l.strip_prefix(m)).map(str::to_string);
            let has = |l: &str| if what == "list" { l.starts_with("- ") && ticked(l).is_none() } else { ticked(l).is_some() };
            // All marked already: the marks come off.
            let off = lines.split('\n').all(|l| has(l.trim_start()));
            let marked = |line: &str| {
                // The mark goes after the indent, which is what nests the item.
                let l = line.trim_start();
                let indent = &line[..line.len() - l.len()];
                let bare = ticked(l).unwrap_or_else(|| l.strip_prefix("- ").unwrap_or(l).to_string());
                let item = if off {
                    bare
                } else if has(l) {
                    l.to_string()
                } else {
                    format!("{mark}{bare}")
                };
                format!("{indent}{item}")
            };
            let new = lines.split('\n').map(marked).collect::<Vec<_>>().join("\n");
            let to = if a == b {
                let at = (a + long(&new)).saturating_sub(long(&lines)).max(start);
                (at, at)
            } else {
                (start, start + long(&new))
            };
            (new, to)
        }
        "quote" => {
            // All quoted already: the marks come off.
            let off = lines.split('\n').all(|l| l.starts_with('>'));
            let marked = |l: &str| match l.strip_prefix('>') {
                Some(rest) if off => rest.strip_prefix(' ').unwrap_or(rest).to_string(),
                Some(_) => l.to_string(),
                None => format!("> {l}"),
            };
            let new = lines.split('\n').map(marked).collect::<Vec<_>>().join("\n");
            let to = if a == b {
                let at = (a + long(&new)).saturating_sub(long(&lines)).max(start);
                (at, at)
            } else {
                (start, start + long(&new))
            };
            (new, to)
        }
        "code" => {
            let body = if lines.trim().is_empty() { "code" } else { lines.as_str() };
            let from = start + "```\n".len();
            (format!("```\n{body}\n```"), (from, from + long(body)))
        }
        _ => {
            // Under the line, with a gap, so that the table does not join its words.
            let before = if lines.trim().is_empty() { String::new() } else { format!("{lines}\n\n") };
            let from = start + long(&before) + "| ".len();
            (format!("{before}{TABLE}"), (from, from + "Column".len()))
        }
    };
    let head: String = chars[..start].iter().collect();
    let tail: String = chars[end..].iter().collect();
    (format!("{head}{new}{tail}"), to)
}
pub(super) fn continue_list(text: &str, at: usize) -> Option<(String, usize)> {
    let chars: Vec<char> = text.chars().collect();
    if at == 0 || at > chars.len() || chars[at - 1] != '\n' {
        return None;
    }
    let start = chars[..at - 1].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
    let line: String = chars[start..at - 1].iter().collect();
    let body = line.trim_start();
    let indent = &line[..line.len() - body.len()];
    let digits = body.bytes().take_while(u8::is_ascii_digit).count();
    let (used, next) = if let Some(m) =
        ["- [ ] ", "- [x] ", "- [X] ", "* [ ] ", "[ ] ", "[x] "].iter().find(|m| body.starts_with(**m) || body == m.trim_end())
    {
        (m.trim_end().len(), m.replace(['x', 'X'], " "))
    } else if let Some(m) = ["- ", "* ", "+ ", "> "].iter().find(|m| body.starts_with(**m) || body == m.trim_end()) {
        (1, m.to_string())
    } else if (1..9).contains(&digits) && body[digits..].starts_with('.') && body[digits + 1..].chars().next().is_none_or(|c| c == ' ') {
        (digits + 1, format!("{}. ", body[..digits].parse::<u32>().ok()? + 1))
    } else {
        return None;
    };
    let mut out: Vec<char> = chars.clone();
    if body.get(used..).is_none_or(|r| r.trim().is_empty()) {
        out.drain(start..at);
        return Some((out.into_iter().collect(), start));
    }
    let add: Vec<char> = format!("{indent}{next}").chars().collect();
    let n = add.len();
    out.splice(at..at, add);
    Some((out.into_iter().collect(), at + n))
}
