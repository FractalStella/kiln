//! Undo inside the box.

use super::Pose;

/// The poses that the box had. Each finished change is one step.
#[derive(Clone, Debug)]
pub struct History {
    now: Pose,
    past: Vec<Pose>,
    future: Vec<Pose>,
}

impl History {
    pub fn new(now: Pose) -> History {
        History { now, past: vec![], future: vec![] }
    }

    /// Keeps a pose as a step, when it is another one.
    pub fn note(&mut self, pose: &Pose) {
        if *pose != self.now {
            self.past.push(std::mem::replace(&mut self.now, pose.clone()));
            self.future.clear();
        }
    }

    pub fn back(&mut self) -> Option<Pose> {
        let pose = self.past.pop()?;
        self.future.push(std::mem::replace(&mut self.now, pose.clone()));
        Some(pose)
    }

    pub fn forward(&mut self) -> Option<Pose> {
        let pose = self.future.pop()?;
        self.past.push(std::mem::replace(&mut self.now, pose.clone()));
        Some(pose)
    }
}
