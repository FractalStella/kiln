//! How the user arranged a graph beside the places of its nodes: groups, and the bends of the wires.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Nodes in a frame with a name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub name: String,
    pub members: Vec<u32>,
}

/// Saved with the graph.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub groups: Vec<Group>,
    /// By [`Link::key`]: the places a wire goes through.
    pub bends: BTreeMap<String, Vec<[f32; 2]>>,
}

/// A wire from an output to an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub from: u32,
    pub out: usize,
    pub to: u32,
    pub input: usize,
    /// Plugged in but not drawn: the graph shows it itself (a card docked under another).
    pub hidden: bool,
}

impl Link {
    /// Its name in [`Layout::bends`].
    pub fn key(&self) -> String {
        format!("{}.{}>{}.{}", self.from, self.out, self.to, self.input)
    }
}

impl Layout {
    /// Takes a deleted node out of its group, drops a group that is empty then, and the bends of its wires.
    pub fn forget(&mut self, id: u32) {
        self.leave(&BTreeSet::from([id]));
        let id = id.to_string();
        self.bends.retain(|key, _| key.split('>').all(|end| end.split('.').next() != Some(&id)));
    }
    /// Drops the bends of wires that are gone.
    pub fn keep_links(&mut self, links: &[Link]) {
        if !self.bends.is_empty() {
            let live: BTreeSet<String> = links.iter().map(Link::key).collect();
            self.bends.retain(|key, bends| live.contains(key) && !bends.is_empty());
        }
    }
    /// Puts nodes in a new group, out of the ones they were in. Gives its place in the list.
    pub fn group(&mut self, members: &BTreeSet<u32>) -> Option<usize> {
        if members.is_empty() {
            return None;
        }
        self.leave(members);
        self.groups.push(Group { name: self.free_name(), members: members.iter().copied().collect() });
        Some(self.groups.len() - 1)
    }
    fn leave(&mut self, gone: &BTreeSet<u32>) {
        for group in &mut self.groups {
            group.members.retain(|m| !gone.contains(m));
        }
        self.groups.retain(|g| !g.members.is_empty());
    }
    /// "Group 1", or the first number that no group has.
    fn free_name(&self) -> String {
        let names = (1..).map(|n| format!("Group {n}"));
        names.into_iter().find(|name| self.groups.iter().all(|g| g.name != *name)).unwrap_or_default()
    }
}
