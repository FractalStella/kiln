// What goes on the wall and where: pure functions, tested in tests/unit/app/home/wall.rs.
use super::*;

pub const PIN_MAX: usize = 6;
pub(super) const PIN_START: [&str; PIN_MAX] = ["engine", "paint", "board", "model", "level", "rig"];
pub(super) const SHELVES: &[&[&str]] = &[&["art"], &["planning"], &["3d", "levels"], &["game", "sound"], &["writing", "kiln"]];
pub(super) fn shown_pins(saved: Option<&[String]>, on_wall: &[&str]) -> Vec<String> {
    let ids: Vec<&str> = match saved {
        Some(v) => v.iter().map(String::as_str).collect(),
        None => PIN_START.to_vec(),
    };
    ids.into_iter().filter(|id| on_wall.contains(id)).take(PIN_MAX).map(String::from).collect()
}
pub(super) fn place_pin(pins: &[String], id: &str, at: usize) -> Vec<String> {
    let mut v = pins.to_vec();
    if let Some(from) = v.iter().position(|x| x == id) {
        v.remove(from);
    } else if v.len() >= PIN_MAX {
        v[at.min(PIN_MAX - 1)] = id.to_string();
        return v;
    }
    v.insert(at.min(v.len()), id.to_string());
    v
}
pub fn ordered_groups(saved: &[String]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = saved.iter().filter_map(|g| suite::group(g).map(|x| x.id)).collect();
    for g in SHELVES.iter().flat_map(|c| c.iter().copied()) {
        if !out.contains(&g) {
            out.push(g);
        }
    }
    out
}
pub(super) fn columns(count: impl Fn(&str) -> usize, ncols: usize, order: &[String]) -> Vec<Vec<&'static str>> {
    let shelves: Vec<Vec<&'static str>> = if order.is_empty() {
        SHELVES.iter().map(|c| c.to_vec()).collect()
    } else {
        ordered_groups(order).into_iter().map(|g| vec![g]).collect()
    };
    let stacks: Vec<Vec<&'static str>> =
        shelves.into_iter().map(|c| c.into_iter().filter(|g| count(g) > 0).collect::<Vec<_>>()).filter(|c| !c.is_empty()).collect();
    if stacks.len() <= ncols {
        return stacks;
    }
    let mut out: Vec<(usize, Vec<&'static str>)> = vec![(0, vec![]); ncols.max(1)];
    for stack in stacks {
        if let Some(col) = out.iter_mut().min_by_key(|c| c.0) {
            col.0 += stack.iter().map(|g| count(g) + 1).sum::<usize>();
            col.1.extend(stack);
        }
    }
    out.into_iter().map(|c| c.1).collect()
}
pub(super) fn rank(m: &suite::Module, f: &str) -> Option<u8> {
    let title = m.title.to_lowercase();
    if title.starts_with(f) {
        Some(0)
    } else if title.contains(f) {
        Some(1)
    } else if m.tagline.to_lowercase().contains(f) {
        Some(2)
    } else if m.blurb.to_lowercase().contains(f) {
        Some(3)
    } else {
        None
    }
}
pub(super) fn in_this_project(
    wall: &[&'static suite::Module],
    used: &std::collections::BTreeMap<&'static str, usize>,
    last: &std::collections::BTreeMap<&'static str, SystemTime>,
) -> Vec<(&'static suite::Module, usize)> {
    let mut row: Vec<(&'static suite::Module, usize)> =
        wall.iter().copied().filter_map(|m| used.get(suite::base_id(m.id)).map(|n| (m, *n))).collect();
    // Most recently used first; the sort is stable, so ties keep the wall's order.
    row.sort_by_key(|(m, _)| std::cmp::Reverse(last.get(suite::base_id(m.id)).copied()));
    row
}
pub(super) fn file_count(n: usize) -> String {
    if n == 1 { "1 file".into() } else { crate::util::text::pl(format!("{n} file(s)")) }
}

// The first file whose name contains the search text (lower case): what Enter opens when no module matches.
// Inside a project `files` holds all the project's Kiln files, otherwise the recent ones.
pub(super) fn first_file<'a>(
    files: &'a [(SystemTime, PathBuf, &'static suite::Module)],
    f: &str,
) -> Option<&'a (SystemTime, PathBuf, &'static suite::Module)> {
    files.iter().find(|x| file_name(&x.1).to_lowercase().contains(f))
}

// What a wall change can touch: the snapshot that Ctrl+Z on Home puts back.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct WallState {
    pub wall: Vec<String>,
    pub off_wall: Vec<String>,
    pub pins: Option<Vec<String>>,
    pub group_order: Vec<String>,
}

// Undo and redo for Home's wall: one step per change the user saw.
pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self { undo: vec![], redo: vec![] }
    }
}

impl<T: PartialEq> History<T> {
    const MAX: usize = 100;
    // Record a change from `before` to `after`; nothing happens when they are the same.
    pub fn changed(&mut self, before: T, after: &T) {
        if before == *after {
            return;
        }
        self.undo.push(before);
        if self.undo.len() > Self::MAX {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    // The state to go back to, given the state now.
    pub fn undo(&mut self, now: T) -> Option<T> {
        let back = self.undo.pop()?;
        self.redo.push(now);
        Some(back)
    }
    pub fn redo(&mut self, now: T) -> Option<T> {
        let next = self.redo.pop()?;
        self.undo.push(now);
        Some(next)
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/home/wall.rs"]
mod tests;
