use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct EventHistory {
    file: Option<PathBuf>,
    past: Vec<Value>,
    next: Vec<Value>,
    last: Option<Instant>,
}

impl EventHistory {
    pub fn follow(&mut self, file: Option<&Path>) {
        if self.file.as_deref() != file {
            *self = EventHistory { file: file.map(Path::to_path_buf), ..Default::default() };
        }
    }

    pub fn note(&mut self, before: &Value, after: &Value, now: Instant) {
        if before == after {
            return;
        }
        let same_burst = same_shape(before, after) && self.last.is_some_and(|t| now.duration_since(t) < Duration::from_millis(900));
        if !same_burst || self.past.is_empty() {
            self.past.push(before.clone());
            if self.past.len() > 100 {
                self.past.remove(0);
            }
        }
        self.last = Some(now);
        self.next.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.next.is_empty()
    }

    pub fn undo(&mut self, value: &mut Value) -> bool {
        let Some(old) = self.past.pop() else { return false };
        self.next.push(std::mem::replace(value, old));
        self.last = None;
        true
    }

    pub fn redo(&mut self, value: &mut Value) -> bool {
        let Some(new) = self.next.pop() else { return false };
        self.past.push(std::mem::replace(value, new));
        self.last = None;
        true
    }
}

fn same_shape(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(l, r)| same_shape(l, r)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same_shape(v, w) && (k != "c" || v == w)))
        }
        (Value::String(_), Value::String(_)) | (Value::Number(_), Value::Number(_)) => true,
        _ => a == b,
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/hub_history/tests.rs"]
mod tests;
