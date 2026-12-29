//! The tabs of the open modules: which stands where, and which are in a group. Without a screen.
use serde::{Deserialize, Serialize};

/// A name of a group is cut after this many letters.
const NAME_MAX: usize = 24;
/// How many colours a group can have.
pub const COLOURS: u8 = 8;

/// Tabs that stand side by side and can be folded away together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub name: String,
    /// Its place in `kiln_look::colours::GROUPS`.
    pub colour: u8,
    pub folded: bool,
    /// The ids of its modules. Never empty. One that is closed stays in it, and is back in its group when it opens.
    pub members: Vec<String>,
}

/// The order of the tabs, and their groups.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Order {
    /// The ids of the open modules.
    pub open: Vec<String>,
    pub groups: Vec<Group>,
}

impl Order {
    /// Adds a module that was opened: beside its group, or at the end.
    pub fn add(&mut self, id: &str) {
        if !self.open.iter().any(|other| other == id) {
            self.open.push(id.into());
            self.gather();
        }
    }
    /// Takes away a module that was closed.
    pub fn remove(&mut self, id: &str) {
        self.open.retain(|other| other != id);
    }

    /// The place of the group that a module is in.
    pub fn group_of(&self, id: &str) -> Option<usize> {
        self.groups.iter().position(|group| group.members.iter().any(|member| member == id))
    }

    /// A new group with only this module, in a colour that no other has while there is one.
    pub fn new_group(&mut self, id: &str) {
        self.take_out(id);
        let colour = (0..COLOURS).find(|colour| self.groups.iter().all(|group| group.colour != *colour)).unwrap_or(0);
        self.groups.push(Group { colour, members: vec![id.into()], ..Group::default() });
        self.gather();
    }
    /// Puts a module in a group, and unfolds that.
    pub fn join(&mut self, id: &str, group: usize) {
        if self.group_of(id) == Some(group) || group >= self.groups.len() {
            return;
        }
        // Another group goes when this was its last member, so the places change: it is added first.
        self.groups[group].folded = false;
        self.groups[group].members.push(id.into());
        self.leave_others(id, group);
        self.gather();
    }
    /// Takes a module out of its group and puts it right after that.
    pub fn leave(&mut self, id: &str) {
        let Some(group) = self.group_of(id) else { return };
        let last = self.open.iter().rposition(|other| self.group_of(other) == Some(group));
        if let (Some(from), Some(last)) = (self.open.iter().position(|other| other == id), last) {
            let moved = self.open.remove(from);
            self.open.insert(last, moved);
        }
        self.take_out(id);
    }
    /// Gives a group another name.
    pub fn rename(&mut self, group: usize, name: &str) {
        if let Some(group) = self.groups.get_mut(group) {
            group.name = name.trim().chars().take(NAME_MAX).collect();
        }
    }

    /// Moves a module in front of another one, or to the end. Between two of one group it joins that; anywhere else it
    /// leaves its own, except when that is only itself.
    pub fn move_before(&mut self, id: &str, before: Option<&str>) {
        if before == Some(id) || !self.open.iter().any(|other| other == id) {
            return;
        }
        self.open.retain(|other| other != id);
        let at = before.and_then(|before| self.open.iter().position(|other| other == before)).unwrap_or(self.open.len());
        let left = at.checked_sub(1).and_then(|left| self.group_of(&self.open[left]));
        let inside = left.filter(|group| before.and_then(|before| self.group_of(before)) == Some(*group));
        self.open.insert(at, id.into());
        match inside {
            Some(group) => self.join(id, group),
            None if self.group_of(id).is_some_and(|own| self.is_open_with_others(id, own)) => self.take_out(id),
            None => {}
        }
        self.gather();
    }

    /// Whether another member of the group is open.
    fn is_open_with_others(&self, id: &str, group: usize) -> bool {
        self.groups[group].members.iter().any(|member| member != id && self.open.contains(member))
    }
    /// Takes a module out of its group, wherever its tab is.
    fn take_out(&mut self, id: &str) {
        self.leave_others(id, usize::MAX);
    }
    /// Takes a module out of every group but this one. A group that has nobody left goes.
    fn leave_others(&mut self, id: &str, keep: usize) {
        for (i, group) in self.groups.iter_mut().enumerate() {
            if i != keep {
                group.members.retain(|member| member != id);
            }
        }
        self.groups.retain(|group| !group.members.is_empty());
    }
    /// Puts the members of each group side by side, where the first of them is.
    fn gather(&mut self) {
        let mut sorted: Vec<String> = Vec::with_capacity(self.open.len());
        for id in &self.open {
            match self.group_of(id) {
                _ if sorted.contains(id) => {}
                Some(group) => sorted.extend(self.open.iter().filter(|other| self.group_of(other) == Some(group)).cloned()),
                None => sorted.push(id.clone()),
            }
        }
        self.open = sorted;
    }
}

/// Which of the tabs with these widths fit in `room`: from the left, and always the current one. When some do not,
/// `more` is kept free for the button that lists them.
pub fn that_fit(widths: &[f32], current: Option<usize>, room: f32, more: f32) -> Vec<usize> {
    if widths.iter().sum::<f32>() <= room {
        return (0..widths.len()).collect();
    }
    let mut left = room - more - current.map_or(0.0, |current| widths[current]);
    let mut shown: Vec<usize> = current.into_iter().collect();
    for (i, width) in widths.iter().enumerate().filter(|(i, _)| Some(*i) != current) {
        left -= width;
        if left < 0.0 {
            break;
        }
        shown.push(i);
    }
    shown.sort_unstable();
    shown
}
