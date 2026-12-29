//! Things that a module numbers in its documents, such as the cards of a board. When two people add one at the same time, both
//! get the same number. A module says here what it numbers and what points at it, so that nothing has to be guessed.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::{Map, Value};

use crate::json::name;

/// One kind of thing that a module numbers. The number is under the key `id`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Items {
    /// The key of the lists that hold them, such as `cards`.
    pub list: &'static str,
    /// The keys under which other data names one of them, or a list of them.
    pub links: &'static [&'static str],
    /// The key of the list whose items each count for themselves, such as `boards`. None when the whole document counts once.
    pub within: Option<&'static str>,
    /// The key that says which number comes next, or was the last.
    pub counter: Option<&'static str>,
    /// The start of the names of entries that end with a number, such as `images/`. Only where the whole document counts once.
    pub entries: Option<&'static str>,
}

/// Gives new numbers to the things in `theirs` that have the same one as something else that is new in `mine`, and changes
/// everything that points at them. Both get the same counter, which nobody can clash over then.
pub(crate) fn keep_apart(base: &Value, mine: &mut Value, theirs: &mut Value, items: &[Items]) {
    for kind in items {
        let mut counters = HashMap::new();
        let own: HashMap<_, _> = parts(mine, kind.within).into_iter().collect();
        let old: HashMap<_, _> = parts(base, kind.within).into_iter().collect();
        for_each_part(theirs, kind.within, &mut |part, their| {
            let Some(own) = own.get(part) else { return };
            let next = new_numbers(old.get(part).copied(), own, their, kind);
            if let Some(counter) = kind.counter
                && let Some(count) = find(own, counter).max(find(their, counter))
            {
                raise(their, counter, count + next.len() as u64);
                counters.insert(part.to_string(), count + next.len() as u64);
            }
            renumber(their, "", kind, &next);
            if kind.within.is_none() {
                rename(their, old.get(part).copied(), kind, &next);
            }
        });
        for_each_part(mine, kind.within, &mut |part, own| {
            if let (Some(counter), Some(count)) = (kind.counter, counters.get(part)) {
                raise(own, counter, *count);
            }
        });
    }
}

/// The numbers in `theirs` that something else has in `mine`, both new, each with a free one.
fn new_numbers(base: Option<&Value>, mine: &Value, theirs: &Value, kind: &Items) -> HashMap<u64, u64> {
    let known: HashSet<u64> = base.into_iter().flat_map(|base| numbers(base, kind.list)).collect();
    let own: HashMap<_, _> = things(mine, kind.list).into_iter().filter_map(|thing| Some((thing["id"].as_u64()?, thing))).collect();
    let is_taken = |thing: &Value| {
        let id = thing["id"].as_u64().filter(|id| !known.contains(id))?;
        // Two new layers can look the same in the list, and have other pictures.
        own.get(&id).is_some_and(|other| *other != thing || files(mine, kind, id) != files(theirs, kind, id)).then_some(id)
    };
    let taken: BTreeSet<_> = things(theirs, kind.list).into_iter().filter_map(is_taken).collect();
    let last = known.iter().copied().chain(numbers(mine, kind.list)).chain(numbers(theirs, kind.list)).max().unwrap_or(0);
    taken.into_iter().zip(last + 1..).collect()
}

/// The entries that are named after a number, with their names.
fn files<'a>(entries: &'a Value, kind: &Items, id: u64) -> HashMap<&'a String, &'a Value> {
    entries.as_object().into_iter().flatten().filter(|(entry, _)| number_of(entry, kind) == Some(id)).collect()
}

/// The number that an entry is named after, such as 2 for `images/2.png`.
fn number_of(entry: &str, kind: &Items) -> Option<u64> {
    let rest = entry.strip_prefix(kind.entries?)?;
    rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())].parse().ok()
}

/// The parts of a document that count for themselves, with their names.
fn parts<'a>(whole: &'a Value, within: Option<&str>) -> Vec<(String, &'a Value)> {
    match within {
        Some(list) => things(whole, list).into_iter().map(|part| (part_name(part), part)).collect(),
        None => vec![(String::new(), whole)],
    }
}

/// Does something with each of these parts.
fn for_each_part(whole: &mut Value, within: Option<&str>, job: &mut dyn FnMut(&str, &mut Value)) {
    let Some(list) = within else { return job("", whole) };
    match whole {
        Value::Object(map) => {
            for (key, value) in map {
                match value {
                    Value::Array(parts) if key == list => parts.iter_mut().for_each(|part| job(&part_name(part), part)),
                    other => for_each_part(other, within, job),
                }
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|value| for_each_part(value, within, job)),
        _ => {}
    }
}

/// What tells a part apart from the others.
fn part_name(part: &Value) -> String {
    name(part, if part["id"].is_null() { "name" } else { "id" })
}

/// Everything in the lists with this key, at any depth.
fn things<'a>(whole: &'a Value, list: &str) -> Vec<&'a Value> {
    match whole {
        Value::Object(map) => {
            let own = map.get(list).and_then(Value::as_array).into_iter().flatten().filter(|thing| thing.is_object());
            own.chain(map.values().flat_map(|value| things(value, list))).collect()
        }
        Value::Array(values) => values.iter().flat_map(|value| things(value, list)).collect(),
        _ => vec![],
    }
}

/// The numbers of these things.
fn numbers(whole: &Value, list: &str) -> Vec<u64> {
    things(whole, list).into_iter().filter_map(|thing| thing["id"].as_u64()).collect()
}

/// The number under a key, at any depth.
fn find(whole: &Value, key: &str) -> Option<u64> {
    match whole {
        Value::Object(map) => map.get(key).and_then(Value::as_u64).or_else(|| map.values().find_map(|value| find(value, key))),
        Value::Array(values) => values.iter().find_map(|value| find(value, key)),
        _ => None,
    }
}

/// Writes a number under a key, wherever it is.
fn raise(whole: &mut Value, key: &str, number: u64) {
    match whole {
        Value::Object(map) => {
            for (own, value) in map {
                if own == key && value.is_u64() { *value = number.into() } else { raise(value, key, number) }
            }
        }
        Value::Array(values) => values.iter_mut().for_each(|value| raise(value, key, number)),
        _ => {}
    }
}

/// Gives the things their new numbers, and changes the links to them. `key` is what `value` is under.
fn renumber(value: &mut Value, key: &str, kind: &Items, next: &HashMap<u64, u64>) {
    if kind.links.contains(&key)
        && let Some(new) = value.as_u64().and_then(|old| next.get(&old))
    {
        *value = (*new).into();
        return;
    }
    match value {
        Value::Object(map) => map.iter_mut().for_each(|(key, value)| renumber(value, key, kind, next)),
        Value::Array(values) => {
            for value in values {
                if key == kind.list
                    && let Some(new) = value["id"].as_u64().and_then(|old| next.get(&old))
                {
                    value["id"] = (*new).into();
                }
                renumber(value, key, kind, next);
            }
        }
        _ => {}
    }
}

/// Renames the new entries that are named after a number, such as `images/2.png`.
fn rename(entries: &mut Value, base: Option<&Value>, kind: &Items, next: &HashMap<u64, u64>) {
    let (Some(start), Some(map)) = (kind.entries, entries.as_object_mut()) else { return };
    let new_name = |entry: &String| {
        let new = next.get(&number_of(entry, kind).filter(|_| base.is_none_or(|base| base.get(entry).is_none()))?)?;
        Some(format!("{start}{new}{}", entry[start.len()..].trim_start_matches(|c: char| c.is_ascii_digit())))
    };
    let renamed = std::mem::take(map).into_iter().map(|(entry, value)| (new_name(&entry).unwrap_or(entry), value));
    *map = renamed.collect::<Map<_, _>>();
}

/// Removes the second copy of each thing that both moved, or that one moved and the other changed: it stays where it is in
/// `mine`, and clashes.
pub(crate) fn only_once(whole: &mut Value, mine: &Value, items: &[Items], clashes: &mut Vec<String>) {
    for kind in items {
        let own: HashMap<_, _> = parts(mine, kind.within).into_iter().collect();
        for_each_part(whole, kind.within, &mut |part, whole| {
            let mut count = HashMap::new();
            things(whole, kind.list).into_iter().for_each(|thing| *count.entry(name(thing, "id")).or_insert(0) += 1);
            let Some(own) = own.get(part) else { return };
            let own = places(own, kind.list, "");
            // Something that is twice in mine is so on purpose.
            count.retain(|id, count| *count > own.iter().filter(|(own, _)| own == id).count().max(1));
            if !count.is_empty() {
                keep_places(whole, kind.list, "", &|id, place| !count.contains_key(id) || own.contains(&(id.into(), place.into())));
                let mut names: Vec<_> = count.keys().map(|id| format!("{}/{id} (you both moved or changed it)", kind.list)).collect();
                names.sort();
                clashes.extend(names);
            }
        });
    }
}

/// Where each of these things is: its number, and the way to its list.
fn places(value: &Value, list: &str, place: &str) -> HashSet<(String, String)> {
    let mut found = HashSet::new();
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                let inside = format!("{place}/{key}");
                if key == list {
                    let things = value.as_array().into_iter().flatten();
                    found.extend(things.map(|thing| (name(thing, "id"), inside.clone())));
                }
                found.extend(places(value, list, &inside));
            }
        }
        Value::Array(values) => values.iter().for_each(|value| found.extend(places(value, list, &format!("{place}/{}", step(value))))),
        _ => {}
    }
    found
}

/// Removes the things for which `keep` says no.
fn keep_places(value: &mut Value, list: &str, place: &str, keep: &dyn Fn(&str, &str) -> bool) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                let inside = format!("{place}/{key}");
                if let Some(things) = value.as_array_mut().filter(|_| key == list) {
                    things.retain(|thing| keep(&name(thing, "id"), &inside));
                }
                keep_places(value, list, &inside, keep);
            }
        }
        Value::Array(values) => {
            values.iter_mut().for_each(|value| {
                let inside = format!("{place}/{}", step(value));
                keep_places(value, list, &inside, keep);
            });
        }
        _ => {}
    }
}

/// What tells an item of a list apart in the way to something.
fn step(value: &Value) -> String {
    ["id", "uid", "name", "title"].iter().find(|key| !value[**key].is_null()).map_or_else(String::new, |key| name(value, key))
}
