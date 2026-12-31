//! Templates of the board: a group of nodes with their settings and the wires between them, put down again anywhere. The
//! ready-made ones are in templates/ready.rs. The person's own are one JSON file each in the data folder, for every
//! project, as brushes are; nodes, wires and groups stand in it as a saved board has them (`Links`).
use super::dots::{Carries, Dot};
use super::links::{Arrow, CANVAS, End, Links};
use super::nodes::{Kind, Node, Set};
use crate::ui::nodekit::{NodeGroup, SLOT, Shown};
use crate::util::text;
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod ready;
pub use ready::{Ready, ready};

/// What `Template::version` says. A file with a higher one is of a newer Kiln and is left alone.
const VERSION: u32 = 1;
/// How many widths of a node are kept free under the lowest one: how high it is depends on its picture.
const LOWEST: f32 = 1.5;

/// A dot of one of a template's nodes.
type At = (u32, Dot);

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Template {
    version: u32,
    pub name: String,
    /// Numbered as they were on their board; the upper left corner of them all is at 0, 0.
    nodes: Vec<Node>,
    arrows: Vec<Arrow>,
    groups: Vec<NodeGroup>,
    /// The dots that had a wire from outside, those of one picture together: one wire feeds them all again.
    feeds: Vec<Vec<At>>,
    /// The dot that gave what went on outside.
    #[serde(skip_serializing_if = "Option::is_none")]
    out: Option<At>,
}

impl Template {
    /// What is in the group `g`, by its name; None without a node in it. Its canvases stay behind: a wire from one is a
    /// wire from outside.
    pub fn of(links: &Links, g: &NodeGroup) -> Option<Template> {
        let mut nodes: Vec<Node> = links.nodes.iter().filter(|n| g.members.contains(&n.id)).cloned().collect();
        let left = nodes.iter().map(|n| n.at[0]).min()?;
        let top = nodes.iter().map(|n| n.at[1]).min()?;
        for n in &mut nodes {
            n.at = [n.at[0].saturating_sub(left), n.at[1].saturating_sub(top)];
            // The folders of a canvas that is not there.
            n.open.clear();
        }
        let inside = |end: End| matches!(end, End::Node(id) if nodes.iter().any(|n| n.id == id));
        // The dots of layers are of one canvas, and mean nothing anywhere else.
        let kept = |a: &&Arrow| inside(a.from) && inside(a.to) && a.out.layer().is_none();
        let arrows = links.arrows.iter().filter(kept).copied().collect();
        let mut fed: Vec<((End, Dot), Vec<At>)> = vec![];
        let mut out = None;
        for a in &links.arrows {
            match (a.from, a.to) {
                (from, End::Node(to)) if !inside(from) && inside(a.to) => match fed.iter_mut().find(|f| f.0 == (from, a.out)) {
                    Some((_, dots)) => dots.push((to, a.into)),
                    None => fed.push(((from, a.out), vec![(to, a.into)])),
                },
                (End::Node(from), to) if inside(a.from) && !inside(to) && a.out.layer().is_none() => out = out.or(Some((from, a.out))),
                _ => {}
            }
        }
        let groups = links.groups.iter().filter(|x| x.members.iter().all(|m| g.members.contains(m)));
        let groups = groups.filter_map(|x| {
            let members: Vec<u32> = x.members.iter().copied().filter(|m| inside(End::Node(*m))).collect();
            (!members.is_empty()).then(|| {
                let shown = x.shown.iter().filter(|s| members.contains(&s.node)).cloned().collect();
                NodeGroup { members, home: None, shown, ..x.clone() }
            })
        });
        let groups = groups.collect();
        let feeds = fed.into_iter().map(|f| f.1).collect();
        Some(Template { version: VERSION, name: g.name.clone(), nodes, arrows, groups, feeds, out })
    }

    fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// The width its places are measured by: that of its first node that is not a note.
    fn unit(&self) -> f32 {
        self.nodes.iter().find(|n| n.kind != Kind::Note).or(self.nodes.first()).map_or(1.0, |n| n.width.max(1) as f32)
    }

    /// How wide and about how high it is, in widths of a node.
    pub fn shape(&self) -> [f32; 2] {
        let most = |of: &dyn Fn(&Node) -> f32| self.nodes.iter().map(of).fold(0.0, f32::max) / self.unit();
        [most(&|n| n.at[0] as f32 + n.width as f32), most(&|n| n.at[1] as f32) + LOWEST]
    }

    /// The dots a wire that `passes` this goes to: those one wire from outside fed, else the first that is free. None
    /// when it takes no such thing.
    pub fn takes(&self, passes: &[Carries]) -> Vec<At> {
        let fits = |(id, dot): &At| {
            let takes = self.node(*id).and_then(|n| n.kind.takes().get(dot.place()?));
            takes.is_some_and(|t| t.what.iter().any(|w| passes.contains(w)))
        };
        let fed =
            |at: &At| self.feeds.iter().flatten().any(|f| f == at) || self.arrows.iter().any(|a| (a.to, a.into) == (End::Node(at.0), at.1));
        let free = self.nodes.iter().flat_map(|n| n.kind.takes().iter().enumerate().map(|(k, t)| (n.id, t.dot(k)))).filter(|at| !fed(at));
        let one_each = free.map(|at| vec![at]);
        let sources = self.feeds.iter().cloned().chain(one_each);
        sources.map(|dots| dots.into_iter().filter(&fits).collect::<Vec<_>>()).find(|dots| !dots.is_empty()).unwrap_or_default()
    }

    /// The dot it gives what `passes` from: the one that went on outside, else one of a node at the end of its wires.
    pub fn gives(&self, passes: &[Carries]) -> Option<At> {
        let gives =
            |id: u32, dot: Dot| self.node(id).and_then(|n| n.kind.gives().get(dot.place()?)).is_some_and(|g| passes.contains(&g.what));
        self.out.filter(|(id, dot)| gives(*id, *dot)).or_else(|| {
            let ends = self.nodes.iter().rev().filter(|n| !self.arrows.iter().any(|a| a.from == End::Node(n.id)));
            ends.flat_map(|n| (0..n.kind.gives().len()).map(|k| (n.id, Dot::nth(k)))).find(|(id, dot)| gives(*id, *dot))
        })
    }

    /// Makes the pictures it draws by itself as large as the one they go with.
    fn sized(&mut self, [w, h]: [u32; 2]) {
        for n in self.nodes.iter_mut().filter(|n| n.kind.takes().is_empty()) {
            for (name, side) in [("Width", w), ("Height", h)] {
                if let Some(k) = n.kind.spec().sets.iter().position(|s| matches!(s, Set::Amount { name: n, .. } if *n == name)) {
                    n.set(k, side as f32);
                }
            }
        }
    }
}

impl Links {
    /// Puts `t` on the board with its upper left corner at `at` and its nodes `width` wide. The number each of its nodes
    /// has here, by the one it has in the template.
    pub fn put_template(&mut self, t: &Template, at: [i32; 2], width: i32) -> BTreeMap<u32, u32> {
        let scale = width.max(1) as f32 / t.unit();
        let scaled = |v: i32| (v as f32 * scale).round() as i32;
        let mut new = BTreeMap::new();
        for n in &t.nodes {
            let place = [at[0].saturating_add(scaled(n.at[0])), at[1].saturating_add(scaled(n.at[1]))];
            let id = self.add_node(n.kind, place, scaled(n.width).max(1));
            if let Some(made) = self.node_mut(id) {
                *made = Node { id, at: made.at, width: made.width, ..n.clone() };
            }
            new.insert(n.id, id);
        }
        let here = |end: End| if let End::Node(id) = end { new.get(&id).map(|n| End::Node(*n)) } else { None };
        for a in &t.arrows {
            if let (Some(from), Some(to)) = (here(a.from), here(a.to)) {
                // A file may say anything: what breaks the rules is left out.
                let _ = self.join(Arrow { from, to, ..*a });
            }
        }
        for g in &t.groups {
            let members: Vec<u32> = g.members.iter().filter(|m| *m & (CANVAS | SLOT) == 0).filter_map(|m| new.get(m).copied()).collect();
            if members.is_empty() {
                continue;
            }
            // An undo step tells groups apart by name and colour.
            let name = text::numbered_name(&g.name, " ", |n| self.groups.iter().any(|x| x.name == n));
            let shown = g.shown.iter().filter_map(|s| Some(Shown { node: *new.get(&s.node)?, set: s.set.clone() })).collect();
            self.groups.push(NodeGroup { name, members, home: None, shown, ..g.clone() });
        }
        new
    }
}

/// The folder of the person's own. Test runs have none, so they never touch it.
fn dir() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("node_templates"))
}

/// The person's own templates, by name.
pub fn list() -> Vec<(PathBuf, Template)> {
    dir().map(|d| list_in(&d)).unwrap_or_default()
}

fn list_in(dir: &Path) -> Vec<(PathBuf, Template)> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
    let read = |p: PathBuf| {
        let t: Template = serde_json::from_slice(&std::fs::read(&p).ok()?).ok()?;
        (t.version <= VERSION && !t.nodes.is_empty()).then_some((p, t))
    };
    let mut all: Vec<_> = files.filter(|p| crate::util::files::has_ext(p, &["json"])).filter_map(read).collect();
    all.sort_by_key(|(_, t)| t.name.to_lowercase());
    all
}

/// Keeps `t`, in place of the one with its name.
pub fn save(t: &Template) -> anyhow::Result<()> {
    save_in(&dir().context("no folder for node templates")?, t)
}

fn save_in(dir: &Path, t: &Template) -> anyhow::Result<()> {
    let old = list_in(dir).into_iter().find(|(_, o)| same_name(&o.name, &t.name)).map(|(p, _)| p);
    let path = old.unwrap_or_else(|| {
        let name = text::numbered_name(&text::file_name(&t.name, "Template"), " ", |n| dir.join(format!("{n}.json")).exists());
        dir.join(format!("{name}.json"))
    });
    crate::util::files::save_json(&path, t).with_context(|| format!("saving {}", path.display()))
}

pub fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

pub fn remove(path: &Path) -> anyhow::Result<()> {
    std::fs::remove_file(path).with_context(|| format!("removing {}", path.display()))
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/templates/tests.rs"]
mod tests;
