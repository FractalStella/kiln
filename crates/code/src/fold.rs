//! Folding: a line hides the block below it, which is what stands further in.
use std::ops::Range;

use crate::text::Text;

/// How far in a line stands, with tabs that are `tab` wide. None for an empty line.
pub(crate) fn depth(line: &str, tab: usize) -> Option<usize> {
    let mut width = 0;
    for c in line.chars() {
        match c {
            ' ' => width += 1,
            '\t' => width = (width / tab + 1) * tab,
            _ => return Some(width),
        }
    }
    None
}

impl Text {
    /// The next line with something on it.
    fn next_filled(&self, line: usize, tab: usize) -> Option<(usize, usize)> {
        (line + 1..self.lines().len()).find_map(|next| Some((next, depth(self.line(next), tab)?)))
    }

    /// Whether a line has a block below it.
    pub fn can_fold(&self, line: usize, tab: usize) -> bool {
        let Some(own) = depth(self.line(line), tab) else { return false };
        self.next_filled(line, tab).is_some_and(|(next, below)| below > own || self.opens_below(next, own, below, tab))
    }
    /// Whether the brace of the block stands alone on the line below its head.
    fn opens_below(&self, next: usize, own: usize, below: usize, tab: usize) -> bool {
        below == own && self.line(next).trim() == "{" && self.next_filled(next, tab).is_some_and(|(_, inner)| inner > own)
    }

    /// The last line of the block below a line. The closing brace stays in view.
    pub fn block_end(&self, line: usize, tab: usize) -> Option<usize> {
        if !self.can_fold(line, tab) {
            return None;
        }
        let own = depth(self.line(line), tab)?;
        let mut last = line;
        while let Some((next, below)) = self.next_filled(last, tab) {
            if below <= own && !(last == line && self.line(next).trim() == "{") {
                break;
            }
            last = next;
        }
        Some(last)
    }

    /// The lines that the folds hide, from top to bottom and without a line twice.
    pub fn hidden(&self, tab: usize) -> Vec<Range<usize>> {
        let mut hidden: Vec<Range<usize>> = vec![];
        for head in &self.pins().folds {
            if hidden.last().is_some_and(|above| above.contains(head)) {
                continue;
            }
            hidden.extend(self.block_end(*head, tab).map(|end| *head + 1..end + 1));
        }
        hidden
    }

    /// Opens the folds that hide a line, as when the caret goes there.
    pub fn unfold(&mut self, line: usize, tab: usize) {
        while let Some(head) = self.hidden(tab).into_iter().find(|lines| lines.contains(&line)).map(|lines| lines.start - 1) {
            self.pins_mut().folds.remove(&head);
        }
    }
}
