//! A board as a table of text: read from a spreadsheet, and written for one.
use super::*;
use crate::formats::csv::{parse_csv, write_csv};

/// The words of a table file: UTF-8, UTF-16 with its mark, or else the one letter for each byte of older spreadsheets.
pub(super) fn text_of(bytes: &[u8]) -> String {
    let wide = |pair: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| pair([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => {
            let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
            std::str::from_utf8(text).map_or_else(|_| text.iter().map(|b| char::from(*b)).collect(), str::to_string)
        }
    }
}

/// What stands between the cells, by the headings: spreadsheets write ; where a comma is part of a number.
pub(super) fn separator(text: &str) -> char {
    let head = head_letters(text);
    [';', '\t', ','].into_iter().max_by_key(|sep| head.iter().filter(|c| *c == sep).count()).unwrap_or(',')
}

/// The first line without what is in quotes.
fn head_letters(text: &str) -> Vec<char> {
    let mut quoted = false;
    let line = text.lines().next().unwrap_or_default().chars();
    line.filter(|c| {
        quoted ^= *c == '"';
        !quoted
    })
    .collect()
}

fn date_parts(date: &str) -> Option<[&str; 3]> {
    let parts: Vec<&str> = date.trim().split(['/', '.', '-']).collect();
    parts.try_into().ok()
}

/// Whether 3/4/2026 is a day in April, when a date of the column shows it.
fn day_first<'a>(dates: impl Iterator<Item = &'a String>) -> Option<bool> {
    let mut parts = dates.filter_map(|d| date_parts(d));
    parts.find_map(|[a, b, _]| match (a.parse::<u32>().ok()?, b.parse::<u32>().ok()?) {
        (13..=31, _) => Some(true),
        (_, 13..=31) => Some(false),
        _ => None,
    })
}

/// A date in any of the usual ways as YYYY-MM-DD. None for one that can be read in two ways.
fn read_date(date: &str, day_first: Option<bool>) -> Option<String> {
    let date = date.split(['T', ' ']).next().unwrap_or_default();
    let [a, b, c] = date_parts(date)?;
    let (y, m, d) = if a.len() == 4 {
        (a, b, c)
    } else if c.len() != 4 {
        return None;
    } else if date.contains('.') || day_first? {
        (c, b, a)
    } else {
        (c, a, b)
    };
    let date = format!("{y}-{m:0>2}-{d:0>2}");
    days(&date).map(|_| date)
}

impl Board {
    /// A table of tasks becomes a board: the status column makes the columns, the task column makes the cards, every other column goes into the card text.
    pub(super) fn import_csv(&mut self, text: &str, sep: char, name: &str) -> bool {
        let rows = parse_csv(text, sep);
        let Some(head) = rows.first() else { return false };
        let find = |keys: &[&str]| head.iter().position(|h| keys.iter().any(|k| h.trim().eq_ignore_ascii_case(k)));
        let Some(title_col) = find(&["task", "title", "name", "card", "item", "summary"]).or(Some(0)) else { return false };
        let status_col = find(&["status", "state", "column", "stage", "list"]);
        let who_col = find(&["who", "owner", "assignee", "assigned"]);
        let due_col = find(&["due", "date", "deadline"]);
        if rows.len() < 2 {
            return false;
        }
        let mut bd = Bd { name: name.to_string(), columns: vec![], ..Bd::default() };
        self.dress(&mut bd);
        let day_first = day_first(rows[1..].iter().filter_map(|r| r.get(due_col?)));
        let mut unread = 0;
        for r in &rows[1..] {
            let title = r.get(title_col).map(|t| t.trim().to_string()).unwrap_or_default();
            if title.is_empty() {
                continue;
            }
            let status =
                status_col.and_then(|c| r.get(c)).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| "To do".into());
            let ci = match bd.columns.iter().position(|c| c.name.eq_ignore_ascii_case(&status)) {
                Some(i) => i,
                None => {
                    let state = state_for(&status);
                    bd.columns.push(Column { name: status, state, color: state_colour(state), ..Column::default() });
                    bd.columns.len() - 1
                }
            };
            bd.next_id += 1;
            let t = today_s();
            let mut extra: Vec<String> = head
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != title_col && Some(*i) != status_col && Some(*i) != who_col && Some(*i) != due_col)
                .filter_map(|(i, h)| r.get(i).filter(|v| !v.trim().is_empty()).map(|v| format!("{}: {}", h.trim(), v.trim())))
                .collect();
            let raw = due_col.and_then(|c| r.get(c)).map_or("", |d| d.trim());
            let due = read_date(raw, day_first);
            if due.is_none() && !raw.is_empty() {
                unread += 1;
                extra.push(format!("Due: {raw}"));
            }
            bd.columns[ci].cards.push(Card {
                id: bd.next_id,
                title,
                text: extra.join("\n"),
                who: who_col.and_then(|c| r.get(c)).map(|w| w.trim().to_string()).unwrap_or_default(),
                due: due.unwrap_or_default(),
                created: t.clone(),
                log: vec![(t, "Imported".into())],
                ..Card::default()
            });
        }
        if bd.columns.is_empty() {
            return false;
        }
        self.add_board(bd);
        if unread > 0 {
            let what = crate::util::text::pl(format!("{unread} due date(s) could not be read"));
            notify(Level::Warn, format!("{what}. They stand in the text of their cards"));
        }
        true
    }
    pub(super) fn csv(&self, b: usize) -> String {
        let bd = &self.doc.boards[b];
        let mut rows = vec![
            [
                "Key",
                "Type",
                "Title",
                "Status",
                "Priority",
                "Estimate",
                "Labels",
                "Owner",
                "Start",
                "Due",
                "Checklist",
                "Parent",
                "Archived",
                "Notes",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>(),
        ];
        for col in &bd.columns {
            for c in &col.cards {
                rows.push(vec![
                    key(bd, c.id),
                    bd.kind_name(c.kind),
                    c.title.clone(),
                    col.name.clone(),
                    bd.prio_name(c.priority),
                    if c.points > 0 { c.points.to_string() } else { String::new() },
                    label_text(bd, c),
                    c.who.clone(),
                    c.start.clone(),
                    c.due.clone(),
                    if c.checks.is_empty() {
                        String::new()
                    } else {
                        format!("{}/{}", c.checks.iter().filter(|k| k.0).count(), c.checks.len())
                    },
                    if c.parent > 0 { key(bd, c.parent) } else { String::new() },
                    if c.archived { "yes".into() } else { String::new() },
                    c.text.clone(),
                ]);
            }
        }
        write_csv(&rows)
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/table/tests.rs"]
mod tests;
