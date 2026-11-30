use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)] #[serde(default)]
pub struct TabGroup { pub name: String, pub colour: u8, pub collapsed: bool, pub members: Vec<String> }

#[derive(Clone, Debug, PartialEq)]
pub enum TabOp { NewGroup(String), JoinGroup(String, usize), Leave(String), Toggle(usize), Rename(usize, String), Colour(usize, u8), Ungroup(usize), CloseGroup(usize), CloseOthers(String), CloseRight(String), Drop { tab: String, before: Option<String>, onto_group: Option<usize> } }

pub fn group_of(groups: &[TabGroup], id: &str) -> Option<usize> { groups.iter().position(|g| g.members.iter().any(|m| m == id)) }

fn leave(groups: &mut Vec<TabGroup>, id: &str) { for g in groups.iter_mut() { g.members.retain(|m| m != id); } groups.retain(|g| !g.members.is_empty()); }

pub fn gather(order: &mut Vec<String>, groups: &[TabGroup]) {
    let mut out: Vec<String> = Vec::with_capacity(order.len());
    for id in order.iter() {
        if out.contains(id) { continue; }
        match group_of(groups, id) { Some(k) => out.extend(order.iter().filter(|o| group_of(groups, o) == Some(k)).cloned()), None => out.push(id.clone()) }
    }
    *order = out;
}

pub fn apply(order: &mut Vec<String>, groups: &mut Vec<TabGroup>, op: &TabOp) -> Vec<String> {
    let mut close = vec![];
    match op {
        TabOp::NewGroup(id) => { leave(groups, id); let colour = (0..8u8).find(|c| !groups.iter().any(|g| g.colour == *c)).unwrap_or(0); groups.push(TabGroup { name: String::new(), colour, collapsed: false, members: vec![id.clone()] }); }
        TabOp::JoinGroup(id, k) => { let Some(first) = groups.get(*k).and_then(|g| g.members.iter().find(|m| *m != id).cloned()) else { return close }; leave(groups, id); if let Some(k) = group_of(groups, &first) { groups[k].members.push(id.clone()); groups[k].collapsed = false; } }
        TabOp::Leave(id) => { if let Some(k) = group_of(groups, id) { let last = order.iter().rposition(|o| group_of(groups, o) == Some(k)); if let (Some(from), Some(end)) = (order.iter().position(|o| o == id), last) { let moved = order.remove(from); order.insert(end.min(order.len()), moved); } leave(groups, id); } }
        TabOp::Toggle(k) => if let Some(g) = groups.get_mut(*k) { g.collapsed = !g.collapsed; },
        TabOp::Rename(k, name) => if let Some(g) = groups.get_mut(*k) { g.name = name.chars().take(24).collect(); },
        TabOp::Colour(k, c) => if let Some(g) = groups.get_mut(*k) { g.colour = *c; },
        TabOp::Ungroup(k) => if *k < groups.len() { groups.remove(*k); },
        TabOp::CloseGroup(k) => if let Some(g) = groups.get(*k) { close = g.members.clone(); },
        TabOp::CloseOthers(id) => close = order.iter().filter(|o| *o != id).cloned().collect(),
        TabOp::CloseRight(id) => if let Some(at) = order.iter().position(|o| o == id) { close = order[at + 1..].to_vec(); },
        TabOp::Drop { tab, before, onto_group } => {
            if before.as_deref() == Some(tab.as_str()) { return close; }
            let target = onto_group.and_then(|k| groups.get(k)).and_then(|g| g.members.iter().find(|m| *m != tab).cloned());
            let after_drop = before.as_ref().and_then(|b| order.iter().position(|o| o == b)).unwrap_or(order.len());
            let left = order[..after_drop].iter().rev().find(|o| *o != tab).cloned();
            let inside = match (&left, before) { (Some(l), Some(b)) => group_of(groups, l).filter(|k| group_of(groups, b) == Some(*k)), _ => None };
            let join = target.clone().or_else(|| inside.and_then(|k| groups[k].members.iter().find(|m| *m != tab).cloned()));
            let own_only = group_of(groups, tab).is_some_and(|k| groups[k].members.len() == 1) && join.is_none();
            if !own_only { leave(groups, tab); if let Some(k) = join.and_then(|j| group_of(groups, &j)) { groups[k].members.push(tab.clone()); } }
            if let Some(from) = order.iter().position(|o| o == tab) {
                let moved = order.remove(from);
                let at = match &target { Some(t) => order.iter().position(|o| o == t).unwrap_or(order.len()), None => before.as_ref().and_then(|b| order.iter().position(|o| o == b)).unwrap_or(order.len()) };
                order.insert(at, moved);
            }
        }
    }
    gather(order, groups);
    close
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> { v.iter().map(|x| x.to_string()).collect() }
    #[test] fn tabs_are_dragged_grouped_and_stay_together() {
        let mut order = s(&["a", "b", "c", "d"]); let mut g = vec![];
        apply(&mut order, &mut g, &TabOp::Drop { tab: "d".into(), before: Some("a".into()), onto_group: None }); assert_eq!(order, s(&["d", "a", "b", "c"]));
        apply(&mut order, &mut g, &TabOp::NewGroup("a".into())); apply(&mut order, &mut g, &TabOp::JoinGroup("c".into(), 0)); assert_eq!(order, s(&["d", "a", "c", "b"]));
        apply(&mut order, &mut g, &TabOp::Drop { tab: "b".into(), before: Some("c".into()), onto_group: None }); assert_eq!((order.clone(), g[0].members.len()), (s(&["d", "a", "b", "c"]), 3), "dropped between two members, it joins");
        apply(&mut order, &mut g, &TabOp::Drop { tab: "b".into(), before: None, onto_group: None }); assert_eq!((order.clone(), g[0].members.clone()), (s(&["d", "a", "c", "b"]), s(&["a", "c"])));
        apply(&mut order, &mut g, &TabOp::Leave("a".into())); assert_eq!(order, s(&["d", "c", "a", "b"]));
        assert_eq!(apply(&mut order, &mut g, &TabOp::CloseRight("c".into())), s(&["a", "b"])); assert_eq!(apply(&mut order, &mut g, &TabOp::CloseGroup(0)), s(&["c"]));
        apply(&mut order, &mut g, &TabOp::Leave("c".into())); assert!(g.is_empty());
    }
}
