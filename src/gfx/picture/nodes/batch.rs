//! Works a part of the board out from its canvases, all in one go on a worker: what a File node saves, once for each
//! variation of the Variations node before it, or for each picture of a Switch.
use super::super::dots::Dot;
use super::{Job, Kind, Node, Passed, Value, new_version};

/// Where a step gets a value: it is there, or a step before it (by its place) gives it by one of its dots.
#[derive(Clone)]
pub enum Source {
    Ready(Passed),
    Step(usize, Dot),
    /// Its wire is there and nothing comes.
    Missing,
}

pub struct Step {
    pub node: Node,
    pub inputs: Vec<(Dot, Source)>,
}

pub struct Batch {
    /// Each after those it takes from.
    pub steps: Vec<Step>,
    pub last: Source,
    /// The step to go through, a Variations node or a Switch, and how many variations or pictures it has.
    pub switch: Option<(usize, usize)>,
}

impl Batch {
    /// Gives `each` what comes out, for every variation or just once. What the variations do not change is
    /// worked out once.
    pub fn run(&self, mut each: impl FnMut(usize, Option<&Value>) -> anyhow::Result<()>) -> anyhow::Result<()> {
        let mut changes = vec![false; self.steps.len()];
        for (n, step) in self.steps.iter().enumerate() {
            let before = step.inputs.iter().any(|(_, from)| matches!(from, Source::Step(s, _) if changes[*s]));
            changes[n] = before || self.switch.is_some_and(|(s, _)| s == n);
        }
        let mut outs: Vec<Vec<Option<Passed>>> = vec![vec![]; self.steps.len()];
        let get = |outs: &[Vec<Option<Passed>>], from: &Source| match from {
            Source::Missing => None,
            Source::Ready(v) => Some(v.clone()),
            Source::Step(s, dot) => outs[*s].get(dot.place()?)?.clone(),
        };
        for version in 0..self.switch.map_or(1, |(_, count)| count) {
            for (n, step) in self.steps.iter().enumerate().filter(|(n, _)| version == 0 || changes[*n]) {
                let mut node = step.node.clone();
                let mut from: Vec<&(Dot, Source)> = step.inputs.iter().collect();
                if self.switch.is_some_and(|(s, _)| s == n) {
                    // What it is set to is for this to say, not for a wire.
                    from.retain(|(dot, _)| *dot != Dot::Set(0));
                    if node.kind == Kind::Switch {
                        // Only the one it stands for, so none takes the place of one that is missing.
                        from = from.get(version..=version).unwrap_or_default().to_vec();
                        node.set(0, 0.0);
                    } else {
                        node.set(0, version as f32);
                    }
                }
                let inputs = from.into_iter().filter_map(|(dot, from)| Some((*dot, get(&outs, from)?))).collect();
                // The dots later steps take from: Flat colours makes a picture only for those.
                let from_here = self.steps.iter().flat_map(|s| s.inputs.iter().map(|i| &i.1)).chain([&self.last]);
                let taken = |from: &Source| if let Source::Step(s, dot) = from { (*s == n).then(|| dot.place()).flatten() } else { None };
                let wired = from_here.filter_map(taken).collect();
                let worked = Job { node, inputs, taken: true, read: None, wired, had: vec![], marks: Default::default() }.run();
                outs[n] = worked.outs.into_iter().map(|v| v.map(|value| Passed { rev: new_version(), value })).collect();
            }
            each(version, get(&outs, &self.last).as_ref().map(|p| &p.value))?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/nodes/batch/tests.rs"]
mod tests;
