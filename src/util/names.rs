//! Names of which no two are the same.
use std::collections::{HashMap, HashSet};

/// The names in use, for giving many things a free one: it does not start to count at 2 for each of them.
#[derive(Default)]
pub struct Names {
    taken: HashSet<String>,
    /// From where to look for the next free number behind a name.
    next: HashMap<String, usize>,
}
impl Names {
    pub fn new<'a>(taken: impl IntoIterator<Item = &'a str>) -> Names {
        Names { taken: taken.into_iter().map(String::from).collect(), next: HashMap::new() }
    }
    /// `name`, or with the first free number behind it. It is taken from then on. "Cone 2" goes on as "Cone 3", not as
    /// "Cone 2 2".
    pub fn free(&mut self, name: &str) -> String {
        let mut free = name.to_owned();
        if self.taken.contains(name) {
            let base = name.rsplit_once(' ').filter(|(_, n)| n.parse::<u32>().is_ok()).map_or(name, |(base, _)| base);
            let next = self.next.entry(base.to_owned()).or_insert(2);
            free = format!("{base} {next}");
            while self.taken.contains(&free) {
                *next += 1;
                free = format!("{base} {next}");
            }
        }
        self.taken.insert(free.clone());
        free
    }
}

#[cfg(test)]
#[path = "../../tests/unit/util/names/tests.rs"]
mod tests;
