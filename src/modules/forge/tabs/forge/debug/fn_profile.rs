use super::dbg::Var;
use std::collections::HashMap;

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Spent {
    pub calls: u64,
    pub own: f64,
    pub whole: f64,
}

#[derive(Default)]
pub(crate) struct Functions {
    pub on: bool,
    pub asked: bool,
    names: HashMap<i64, String>,
    pub spent: HashMap<i64, Spent>,
    pub frames: u64,
}

fn seconds(v: &Var) -> f64 {
    match v {
        Var::Float(f) => *f,
        other => other.int() as f64,
    }
}

impl Functions {
    pub fn restart(&mut self) {
        let on = self.on;
        *self = Functions { on, ..Default::default() };
    }

    pub fn take_name(&mut self, data: &[Var]) {
        if let [Var::Str(name), id, ..] = data {
            self.names.insert(id.int(), name.clone());
        }
    }

    pub fn take_frame(&mut self, data: &[Var]) -> bool {
        let Some(servers) = data.get(6).map(Var::int) else { return false };
        let mut at = 7usize;
        for _ in 0..servers.max(0) {
            let Some(size) = data.get(at + 1).map(Var::int) else { return false };
            at += 2 + size.max(0) as usize;
        }
        let Some(count) = data.get(at).map(|v| v.int().max(0) as usize) else { return false };
        let Some(rows) = data.get(at + 1..at + 1 + count) else { return false };
        for row in rows.chunks_exact(5) {
            let entry = self.spent.entry(row[0].int()).or_default();
            entry.calls += row[1].int().max(0) as u64;
            entry.own += seconds(&row[2]);
            entry.whole += seconds(&row[3]);
        }
        self.frames += 1;
        true
    }

    pub fn label(&self, id: i64) -> String {
        let raw = self.names.get(&id).cloned().unwrap_or_else(|| format!("function {id}"));
        let parts: Vec<&str> = raw.split("::").collect();
        match parts.as_slice() {
            [file, line, name] => format!("{name}  ({}:{line})", file.rsplit('/').next().unwrap_or(file)),
            _ => raw,
        }
    }

    pub fn rows(&self) -> Vec<(String, Spent)> {
        let mut rows: Vec<(String, Spent)> = self.spent.iter().map(|(id, s)| (self.label(*id), s.clone())).collect();
        rows.sort_by(|a, b| b.1.own.total_cmp(&a.1.own).then_with(|| a.0.cmp(&b.0)));
        rows
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/debug/fn_profile/tests.rs"]
mod tests;
