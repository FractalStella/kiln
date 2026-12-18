//! The tool column's order (card 226): tools in groups, which the user rearranges by dragging. A drag moves one tool
//! (into any group, before or after another tool); Shift+drag moves its whole group. The order is kept app-wide in
//! its own file by action id, so it survives renames of the enum and new tools find their place.
use super::tools::{SPECS, Tool};

/// The column: groups of tools, top first.
pub type Column = Vec<Vec<Tool>>;

/// The column as Kiln lays it out: `SPECS` order, a group per `ToolGroup` run.
pub fn default_column() -> Column {
    let mut out: Column = Vec::new();
    let mut last = None;
    for s in SPECS.iter().filter(|s| s.tool.shown()) {
        if last != Some(s.group) {
            out.push(Vec::new());
            last = Some(s.group);
        }
        if let Some(g) = out.last_mut() {
            g.push(s.tool);
        }
    }
    out
}

/// The column from saved action ids: unknown and hidden tools drop out, each shown tool appears once, and a tool the
/// saved order lacks (new in Kiln, or shown again) goes to the end of the first group holding a tool of its kind
/// (`ToolGroup`), else into a new group at the end. Empty groups go.
pub fn from_ids(saved: &[Vec<String>]) -> Column {
    if saved.is_empty() {
        return default_column();
    }
    let tool = |id: &str| SPECS.iter().find(|s| s.action.id == id && s.tool.shown()).map(|s| s.tool);
    let mut out: Column = Vec::new();
    let mut seen = Vec::new();
    for g in saved {
        let group: Vec<Tool> = g.iter().filter_map(|id| tool(id)).filter(|t| !seen.contains(t)).collect();
        seen.extend(&group);
        if !group.is_empty() {
            out.push(group);
        }
    }
    for t in default_column().into_iter().flatten().filter(|t| !seen.contains(t)) {
        // Beside a tool of its own group when one is placed, else in a new group at the end.
        let mate = out.iter().position(|g| g.iter().any(|o| o.spec().group == t.spec().group));
        match mate {
            Some(k) => out[k].push(t),
            None => out.push(vec![t]),
        }
    }
    out
}

/// The column as saved action ids; empty when it is the default, so a later default reaches the user.
pub fn to_ids(col: &Column) -> Vec<Vec<String>> {
    if *col == default_column() {
        return Vec::new();
    }
    col.iter().map(|g| g.iter().map(|t| t.spec().action.id.to_string()).collect()).collect()
}

/// Where tool `t` sits: its group and its place in it.
pub fn place(col: &Column, t: Tool) -> Option<(usize, usize)> {
    col.iter().enumerate().find_map(|(g, ts)| ts.iter().position(|o| *o == t).map(|i| (g, i)))
}

/// Moves tool `t` next to `target` (after it when `after`), into the target's group.
pub fn move_tool(col: &mut Column, t: Tool, target: Tool, after: bool) {
    if t == target {
        return;
    }
    let Some((g, i)) = place(col, t) else { return };
    col[g].remove(i);
    if let Some((tg, ti)) = place(col, target) {
        col[tg].insert(if after { ti + 1 } else { ti }, t);
    } else {
        col[g].insert(i, t);
    }
    col.retain(|g| !g.is_empty());
}

/// Moves the group holding `t` next to the group holding `target` (after it when `after`).
pub fn move_group(col: &mut Column, t: Tool, target: Tool, after: bool) {
    let (Some((g, _)), Some((tg, _))) = (place(col, t), place(col, target)) else { return };
    if g == tg {
        return;
    }
    let group = col.remove(g);
    let tg = if g < tg { tg - 1 } else { tg };
    col.insert(if after { tg + 1 } else { tg }, group);
}

// Test runs get no data folder, so they never read or change the user's saved order.
fn order_file() -> Option<std::path::PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("paint_tool_order.json"))
}

/// The saved column, or Kiln's own when none is saved or the file cannot be read.
pub fn load() -> Column {
    let saved: Vec<Vec<String>> =
        order_file().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    from_ids(&saved)
}

/// Keeps the column app-wide.
pub fn save(col: &Column) -> anyhow::Result<()> {
    use anyhow::Context;
    let Some(path) = order_file() else { return Ok(()) };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(&to_ids(col)).context("writing the tool order as JSON")?;
    crate::util::files::save_file(&path, bytes).with_context(|| format!("saving {}", path.display()))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/tool_column/tests.rs"]
mod tests;
