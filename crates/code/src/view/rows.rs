//! Which rows of the screen each line takes: none when it is folded away, several when it is too long for the width.
use std::ops::Range;

use crate::letters::length;
use crate::text::Text;

#[derive(Debug, Default)]
pub(super) struct Rows {
    /// What the counts were made for.
    known: Option<(u64, Option<usize>, Vec<Range<usize>>)>,
    counts: Vec<u32>,
    /// The first row of each line, and at the end how many rows there are.
    tops: Vec<u32>,
    /// The most letters on a line, a tab counted as several.
    pub widest: usize,
}

impl Rows {
    /// Counts again when something changed. With `wrap`, a line is guessed to go on after so many letters, until
    /// [`Rows::correct`] knows better: laying all lines out would take too long in a large file.
    pub fn update(&mut self, text: &Text, hidden: Vec<Range<usize>>, wrap: Option<usize>, tab: usize) {
        let known = Some((text.version(), wrap, hidden));
        if self.known == known {
            return;
        }
        let wide = |line: &String| length(line) + line.bytes().take_while(|b| *b == b'\t').count() * (tab - 1);
        self.widest = text.lines().iter().map(wide).max().unwrap_or(0);
        self.counts.clear();
        match wrap {
            Some(columns) => self.counts.extend(text.lines().iter().map(|line| wide(line).div_ceil(columns.max(1)).max(1) as u32)),
            None => self.counts.resize(text.lines().len(), 1),
        }
        for lines in known.iter().flat_map(|(_, _, hidden)| hidden) {
            self.counts[lines.clone()].fill(0);
        }
        self.known = known;
        self.add_up(0);
    }

    fn add_up(&mut self, from: usize) {
        self.tops.resize(self.counts.len() + 1, 0);
        self.tops[0] = 0;
        for line in from..self.counts.len() {
            self.tops[line + 1] = self.tops[line] + self.counts[line];
        }
    }

    /// Says how many rows a line that was laid out really has. True when that is news.
    pub fn correct(&mut self, line: usize, count: usize) -> bool {
        let news = self.counts[line] != count as u32;
        if news {
            self.counts[line] = count as u32;
            self.add_up(line);
        }
        news
    }

    pub fn all(&self) -> usize {
        self.tops.last().copied().unwrap_or(0) as usize
    }
    pub fn top(&self, line: usize) -> usize {
        self.tops[line.min(self.counts.len())] as usize
    }
    pub fn is_hidden(&self, line: usize) -> bool {
        self.counts.get(line) == Some(&0)
    }
    /// The line that a row belongs to; past the end it is the last one in view.
    pub fn line_at(&self, row: usize) -> usize {
        let row = row.min(self.all().saturating_sub(1)) as u32;
        self.tops.partition_point(|top| *top <= row).saturating_sub(1)
    }
    /// The next line in view after this one, or before it.
    pub fn beside(&self, line: usize, down: bool) -> Option<usize> {
        if down {
            (line + 1..self.counts.len()).find(|line| !self.is_hidden(*line))
        } else {
            (0..line).rev().find(|line| !self.is_hidden(*line))
        }
    }
}
