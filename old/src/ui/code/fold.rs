use eframe::egui::text::{LayoutJob, LayoutSection, TextFormat};
use eframe::egui::{Color32, FontId};
use std::collections::BTreeSet;

pub fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

pub fn block_end(lines: &[&str], header: usize) -> Option<usize> {
    let first: &str = lines.get(header)?;
    if first.trim().is_empty() {
        return None;
    }
    let base: usize = indent_of(first);
    let mut last: Option<usize> = None;
    for (at, line) in lines.iter().enumerate().skip(header + 1) {
        if line.trim().is_empty() {
            continue;
        }
        let closes: bool = matches!(line.trim(), "}" | "{");
        if indent_of(line) > base || (closes && indent_of(line) == base && line.trim() == "{" && at == header + 1) {
            last = Some(at);
        } else {
            break;
        }
    }
    last
}

pub fn hidden_lines(text: &str, folds: &BTreeSet<usize>) -> BTreeSet<usize> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: BTreeSet<usize> = BTreeSet::new();
    for header in folds {
        if let Some(end) = block_end(&lines, *header) {
            out.extend(header + 1..=end);
        }
    }
    out
}

pub fn hide_lines(job: &mut LayoutJob, hidden: &BTreeSet<usize>) {
    if hidden.is_empty() {
        return;
    }
    let mut ranges: Vec<(usize, usize)> = vec![];
    let mut start: usize = 0;
    for (line, part) in job.text.split('\n').enumerate() {
        let after: usize = start + part.len() + 1;
        // An empty last line is as tall as the line break before it, so that one stays as it was.
        let last: bool = after == job.text.len() && !part.is_empty();
        let end: usize = if last { after - 1 } else { after.min(job.text.len()) };
        if hidden.contains(&line) && end > start {
            ranges.push((start, end));
        }
        start += part.len() + 1;
    }
    let tiny: TextFormat = TextFormat {
        font_id: FontId::monospace(crate::theme::text::SMALL),
        color: Color32::TRANSPARENT,
        line_height: Some(0.01),
        ..Default::default()
    };
    let mut sections: Vec<LayoutSection> = vec![];
    for section in std::mem::take(&mut job.sections) {
        let (from, to): (usize, usize) = (section.byte_range.start.0, section.byte_range.end.0);
        let mut cuts: Vec<usize> = vec![from, to];
        for (a, b) in &ranges {
            for edge in [*a, *b] {
                if edge > from && edge < to {
                    cuts.push(edge);
                }
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let inside: bool = ranges.iter().any(|(a, b)| pair[0] >= *a && pair[1] <= *b);
            sections.push(LayoutSection {
                leading_space: if pair[0] == from { section.leading_space } else { 0.0 },
                byte_range: pair[0].into()..pair[1].into(),
                format: if inside { tiny.clone() } else { section.format.clone() },
            });
        }
    }
    job.sections = sections;
}

pub fn shift_marks(old: &str, new: &str, marks: &mut BTreeSet<usize>) {
    let (before, after): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), new.split('\n').collect());
    if before.len() == after.len() || marks.is_empty() {
        return;
    }
    let same: usize = before.iter().zip(&after).take_while(|(a, b)| a == b).count();
    let delta: isize = after.len() as isize - before.len() as isize;
    let moved: BTreeSet<usize> = marks
        .iter()
        .filter_map(|line| {
            if *line < same {
                Some(*line)
            } else if delta < 0 && *line < same + (-delta) as usize {
                None
            } else {
                Some((*line as isize + delta).max(0) as usize)
            }
        })
        .collect();
    *marks = moved;
}
