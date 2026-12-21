use std::collections::{BTreeSet, HashMap};

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Seen {
    pub stamp: u64,
    pub names: Vec<String>,
}

pub(crate) struct Script<'a> {
    pub res: String,
    pub stamp: u64,
    pub text: &'a str,
}

pub(crate) fn names_of(res: &str, text: &str) -> Vec<String> {
    let mut names = vec![res.to_string()];
    for line in text.lines() {
        if let Some(rest) = line.trim_start().strip_prefix("class_name ") {
            let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if !name.is_empty() {
                names.push(name);
            }
        }
    }
    names
}

fn mentions(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(name).any(|(at, _)| {
        name.starts_with("res://")
            || (!text[..at].chars().next_back().is_some_and(word) && !text[at + name.len()..].chars().next().is_some_and(word))
    })
}

pub(crate) fn to_check(scripts: &[Script<'_>], before: &HashMap<String, Seen>) -> (Vec<usize>, HashMap<String, Seen>) {
    let now: HashMap<String, Seen> =
        scripts.iter().map(|s| (s.res.clone(), Seen { stamp: s.stamp, names: names_of(&s.res, s.text) })).collect();
    let mut wanted: BTreeSet<usize> =
        (0..scripts.len()).filter(|i| before.get(&scripts[*i].res).is_none_or(|b| b.stamp != scripts[*i].stamp)).collect();
    let mut moved: Vec<String> = vec![];
    for &i in &wanted {
        let res = &scripts[i].res;
        moved.extend(now[res].names.iter().cloned());
        if let Some(old) = before.get(res) {
            moved.extend(old.names.iter().cloned());
        }
    }
    for (res, old) in before {
        if !now.contains_key(res) {
            moved.extend(old.names.iter().cloned());
        }
    }
    while let Some(name) = moved.pop() {
        for (i, script) in scripts.iter().enumerate() {
            if !wanted.contains(&i) && mentions(script.text, &name) {
                wanted.insert(i);
                moved.extend(now[&script.res].names.iter().cloned());
            }
        }
    }
    (wanted.into_iter().collect(), now)
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/lint_scope/tests.rs"]
mod tests;
