//! The order of the tools in the column, which the user changes by dragging them. It is kept by the ids of their actions.
use crate::kit::Tool;

/// The groups of the column, from the top, with a gap between them.
pub(crate) type Order = Vec<Vec<Tool>>;

/// As Kiln has it: what belongs together is in one group.
const USUAL: [&[Tool]; 4] = [
    &[Tool::Brush, Tool::Eraser, Tool::Pencil],
    &[Tool::Line, Tool::Shape, Tool::Fill, Tool::Gradient, Tool::Flats],
    &[Tool::Select, Tool::Lasso, Tool::Wand, Tool::ColourRange],
    &[Tool::Move, Tool::Crop, Tool::Picker],
];

pub(crate) fn usual() -> Order {
    USUAL.iter().map(|group| group.to_vec()).collect()
}

/// What is saved of it: nothing when it is the usual one, so that a later Kiln can change that.
pub(crate) fn ids(order: &Order) -> Vec<Vec<String>> {
    if *order == usual() {
        return vec![];
    }
    order.iter().map(|group| group.iter().map(|tool| tool.action().id.into()).collect()).collect()
}

/// The order that was saved. A tool that is not in it, as a newer Kiln has more, comes last in the first group with one that it
/// belongs to.
pub(crate) fn from_ids(saved: &[Vec<String>]) -> Order {
    if saved.is_empty() {
        return usual();
    }
    let mut all: Order = vec![];
    for group in saved {
        let mut tools = vec![];
        for tool in group.iter().filter_map(|id| Tool::ALL.into_iter().find(|tool| tool.action().id == id)) {
            if !tools.contains(&tool) && !all.iter().flatten().any(|other| *other == tool) {
                tools.push(tool);
            }
        }
        if !tools.is_empty() {
            all.push(tools);
        }
    }
    for group in USUAL {
        for tool in group {
            if all.iter().flatten().any(|other| other == tool) {
                continue;
            }
            match all.iter_mut().find(|own| own.iter().any(|other| group.contains(other))) {
                Some(own) => own.push(*tool),
                None => all.push(vec![*tool]),
            }
        }
    }
    all
}

fn place(order: &Order, tool: Tool) -> Option<(usize, usize)> {
    order.iter().enumerate().find_map(|(group, tools)| tools.iter().position(|other| *other == tool).map(|n| (group, n)))
}

/// Puts a tool before or after another one, into its group.
pub(crate) fn move_tool(order: &mut Order, tool: Tool, beside: Tool, after: bool) {
    let Some((group, n)) = place(order, tool).filter(|_| tool != beside) else { return };
    order[group].remove(n);
    if let Some((group, n)) = place(order, beside) {
        order[group].insert(n + usize::from(after), tool);
    }
    order.retain(|group| !group.is_empty());
}

/// Puts the whole group of a tool before or after that of another one.
pub(crate) fn move_group(order: &mut Order, tool: Tool, beside: Tool, after: bool) {
    let (Some((from, _)), Some((to, _))) = (place(order, tool), place(order, beside)) else { return };
    if from != to {
        let group = order.remove(from);
        order.insert(to - usize::from(from < to) + usize::from(after), group);
    }
}

/// Gives a tool a group of its own, after the one that it was in.
pub(crate) fn split(order: &mut Order, tool: Tool) {
    if let Some((group, n)) = place(order, tool).filter(|(group, _)| order[*group].len() > 1) {
        order[group].remove(n);
        order.insert(group + 1, vec![tool]);
    }
}

/// Puts a tool one place up or down, into the next group at the end of its own. None when it is at the end of the column.
pub(crate) fn step(order: &Order, tool: Tool, down: bool) -> Option<Order> {
    let all: Vec<Tool> = order.iter().flatten().copied().collect();
    let at = all.iter().position(|other| *other == tool)?;
    let beside = *all.get(if down { at + 1 } else { at.checked_sub(1)? })?;
    let mut new = order.clone();
    // At the edge of its group it changes to the next one, and not past the tool there.
    let is_near = place(order, tool)?.0 == place(order, beside)?.0;
    move_tool(&mut new, tool, beside, down == is_near);
    Some(new)
}
