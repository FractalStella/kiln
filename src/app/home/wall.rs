// What goes on the wall and where: pure functions, tested in tests/unit/app/home/wall.rs.
use super::*;

pub const PIN_MAX: usize = 6;
pub(super) const PIN_START: [&str; PIN_MAX] = ["engine", "pixel", "board", "model", "paint", "audio"];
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
pub fn shelf_for(m: &suite::Module, moved: &std::collections::BTreeMap<String, String>) -> &'static str {
    moved.get(m.id).and_then(|g| suite::GROUPS.iter().find(|x| x.0 == g)).map_or(m.group, |x| x.0)
}
pub fn ordered_groups(saved: &[String]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = saved.iter().filter_map(|g| suite::GROUPS.iter().find(|x| x.0 == g).map(|x| x.0)).collect();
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
) -> Vec<(&'static suite::Module, usize)> {
    wall.iter().copied().filter_map(|m| used.get(suite::base_id(m.id)).map(|n| (m, *n))).collect()
}
pub(super) fn file_count(n: usize) -> String {
    if n == 1 { "1 file".into() } else { format!("{n} files") }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/home/wall.rs"]
mod tests;
