//! Puts two versions of a JSON value together.

use std::collections::{HashMap, HashSet};

use kiln_base::diff;
use semver::Version;
use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::{Map, Value};

use crate::file::Merged;

/// What can tell the items of a list apart: the first of these that every item has, each with another value.
const KEYS: [&str; 6] = ["id", "uid", "guid", "key", "name", "title"];

/// Puts two versions of a JSON file together. None when one is not JSON, or is laid out in a way that would not stay: then it
/// is better merged as text.
pub fn merge_file(base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Option<Merged> {
    let read = |bytes| serde_json::from_slice::<Value>(bytes).ok().filter(|value| value.is_object() || value.is_array());
    let (own, their) = (read(mine)?, read(theirs)?);
    if write_like(mine, &own)? != mine {
        return None;
    }
    let mut merge = Merge::default();
    let mut whole = merge.values(base.and_then(read).as_ref(), &own, &their, "");
    if let Some(version) = larger_version(&own["kiln_version"], &their["kiln_version"]).filter(|_| whole.is_object()) {
        whole["kiln_version"] = version;
        merge.clashes.retain(|place| place != "kiln_version");
    }
    Some(Merged { bytes: write_like(mine, &whole)?, clashes: merge.clashes })
}

/// Writes a value with the indentation and the end of the file it came from.
fn write_like(file: &[u8], value: &Value) -> Option<Vec<u8>> {
    let second = file.split(|byte| *byte == b'\n').nth(1).unwrap_or_default();
    let indent: Vec<_> = second.iter().copied().take_while(|byte| matches!(byte, b' ' | b'\t')).collect();
    let mut text = vec![];
    if indent.is_empty() {
        serde_json::to_writer(&mut text, value).ok()?;
    } else {
        value.serialize(&mut Serializer::with_formatter(&mut text, PrettyFormatter::with_indent(&indent))).ok()?;
    }
    if file.ends_with(b"\n") {
        text.push(b'\n');
    }
    Some(text)
}

/// The newer of two versions of Kiln, when they differ. Nobody chose this value, so nobody can clash over it.
pub(crate) fn larger_version(mine: &Value, theirs: &Value) -> Option<Value> {
    let read = |value: &Value| value.as_str()?.parse::<Version>().ok();
    let theirs_is_newer = mine != theirs && read(theirs)? > read(mine).unwrap_or(Version::new(0, 0, 0));
    (mine != theirs).then(|| if theirs_is_newer { theirs } else { mine }.clone())
}

/// Puts one thing together that both changed: the base, mine, theirs, and where it is.
type Inside<'a> = &'a mut dyn FnMut(&mut Merge, Option<&Value>, &Value, &Value, &str) -> Value;

/// A merge that goes on, and where both changed the same thing so far.
#[derive(Default)]
pub(crate) struct Merge {
    pub clashes: Vec<String>,
    /// See `Values::kept`.
    kept: Vec<String>,
    rules: Option<Rules>,
}

/// How a module wants its values to be merged, where that differs from the usual way.
#[derive(Clone, Copy)]
pub struct Rules {
    /// Whether nobody is asked about what is in this place, such as `nodes/4f0c/at`: when both changed it, mine stays.
    pub is_quiet: fn(&str) -> bool,
    /// Whether a value only makes sense as a whole. When both changed it, it is never mixed.
    pub is_one: fn(&Value) -> bool,
}

/// Two versions of a value in one.
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    pub value: Value,
    /// Where both changed the same thing. It is as in mine.
    pub clashes: Vec<String>,
    /// The items of lists that one removed and the other changed. They stay.
    pub kept: Vec<String>,
}

/// Puts two versions of a value together by these rules. An item that one removed and the other changed stays, and is told
/// apart from what has to be asked about.
pub fn merge_values(base: &Value, mine: &Value, theirs: &Value, rules: Rules) -> Values {
    let mut merge = Merge { rules: Some(rules), ..Merge::default() };
    let value = merge.values(Some(base), mine, theirs, "");
    Values { value, clashes: merge.clashes, kept: merge.kept }
}

impl Merge {
    /// Notes that both changed what is in this place.
    pub fn clash(&mut self, place: &str) {
        self.clashes.push(if place.is_empty() { "The whole file".into() } else { place.into() });
    }

    /// Puts two versions of a value together.
    pub fn values(&mut self, base: Option<&Value>, mine: &Value, theirs: &Value, place: &str) -> Value {
        if mine == theirs || base == Some(theirs) {
            return mine.clone();
        }
        if base == Some(mine) {
            return theirs.clone();
        }
        if self.rules.is_some_and(|rules| (rules.is_one)(mine) || (rules.is_one)(theirs)) {
            self.clash(place);
            return mine.clone();
        }
        match (mine, theirs) {
            (Value::Object(mine), Value::Object(theirs)) => {
                let base = base.and_then(Value::as_object);
                Value::Object(self.objects(base, mine, theirs, place, &mut |merge, b, m, t, place| merge.values(b, m, t, place)))
            }
            (Value::Array(mine), Value::Array(theirs)) => Value::Array(self.lists(base.and_then(Value::as_array), mine, theirs, place)),
            // A text of several lines is merged line by line.
            (Value::String(own), Value::String(their)) if own.contains('\n') || their.contains('\n') => {
                match base.and_then(Value::as_str).and_then(|base| diff::merge(base, own, their)) {
                    Some(text) => text.into(),
                    None => {
                        self.clash(place);
                        mine.clone()
                    }
                }
            }
            _ => {
                self.clash(place);
                mine.clone()
            }
        }
    }

    /// Puts two objects together, key by key. `inside` is for a key that both changed.
    pub fn objects(
        &mut self,
        base: Option<&Map<String, Value>>,
        mine: &Map<String, Value>,
        theirs: &Map<String, Value>,
        place: &str,
        inside: Inside,
    ) -> Map<String, Value> {
        let was = |key: &String| base.and_then(|base| base.get(key));
        let mut whole = Map::new();
        // What both changed of this is as in mine, also when that is nothing.
        let is_mine = |key: &String| {
            let is_quiet = self.rules.is_some_and(|rules| (rules.is_quiet)(&under(place, key)));
            is_quiet && was(key) != mine.get(key) && was(key) != theirs.get(key)
        };
        let quiet: Vec<&String> = mine.keys().chain(theirs.keys()).filter(|key| is_mine(key)).collect();
        for (key, own) in mine {
            if quiet.contains(&key) {
                whole.insert(key.clone(), own.clone());
            } else if let Some(value) = self.one(was(key), Some(own), theirs.get(key), &under(place, key), inside) {
                whole.insert(key.clone(), value);
            }
        }
        for (key, their) in theirs.iter().filter(|(key, _)| !mine.contains_key(*key) && !quiet.contains(key)) {
            if let Some(value) = self.one(was(key), None, Some(their), &under(place, key), inside) {
                whole.insert(key.clone(), value);
            }
        }
        whole
    }

    /// Puts together something that can be missing in each version. What one removed and the other changed stays, and clashes.
    fn one(&mut self, base: Option<&Value>, mine: Option<&Value>, theirs: Option<&Value>, place: &str, inside: Inside) -> Option<Value> {
        if mine == theirs || base == theirs {
            return mine.cloned();
        }
        if base == mine {
            return theirs.cloned();
        }
        let (Some(own), Some(their)) = (mine, theirs) else {
            let who = if mine.is_none() { "you removed it, they changed it" } else { "they removed it, you changed it" };
            self.clash(&format!("{place} ({who})"));
            return mine.or(theirs).cloned();
        };
        Some(inside(self, base, own, their, place))
    }

    /// Puts two lists together.
    fn lists(&mut self, base: Option<&Vec<Value>>, mine: &[Value], theirs: &[Value], place: &str) -> Vec<Value> {
        let old = base.map(Vec::as_slice).unwrap_or_default();
        if let Some(key) = key_of_all([old, mine, theirs]) {
            return self.keyed(old, mine, theirs, key, place);
        }
        // Links to other things each stay there once. Two changes that each keep to that can break it together.
        let is_twice = |merged: &[Value]| is_set(mine) && is_set(theirs) && !is_set(merged) && merged.iter().all(|item| !item.is_f64());
        // A position or a colour: the place of each number says what it is.
        let is_row = |list: &[Value]| list.len() == mine.len() && list.iter().all(is_number);
        if base.is_some() && [old, mine, theirs].into_iter().all(is_row) {
            let mut inside = Merge { rules: self.rules, ..Merge::default() };
            let numbers = old.iter().zip(mine.iter().zip(theirs));
            let merged: Vec<_> = numbers.map(|(old, (mine, theirs))| inside.values(Some(old), mine, theirs, place)).collect();
            if !inside.clashes.is_empty() || is_twice(&merged) {
                self.clash(place);
                return if is_twice(&merged) { mine.into() } else { merged };
            }
            return merged;
        }
        // As a text with an item on each line.
        let text = |list: &[Value]| list.iter().map(|item| format!("{item}\n")).collect::<String>();
        let merged = diff::merge(&text(old), &text(mine), &text(theirs));
        if let Some(merged) = merged.and_then(|text| text.lines().map(|line| serde_json::from_str(line).ok()).collect::<Option<Vec<_>>>()) {
            if is_twice(&merged) {
                self.clash(place);
                return mine.into();
            }
            return merged;
        }
        // Names or numbers that both added at the same end. Something that both replaced is not an addition.
        let both_removed = old.iter().any(|item| !mine.contains(item) && !theirs.contains(item));
        if base.is_none() || both_removed || !is_set(mine) || !is_set(theirs) {
            self.clash(place);
            return mine.into();
        }
        let kept = mine.iter().filter(|item| !old.contains(item) || theirs.contains(item));
        kept.chain(theirs.iter().filter(|item| !old.contains(item) && !mine.contains(item))).cloned().collect()
    }

    /// Puts two lists together whose items are known by `key`. The order is that of the one who changed it, and new items of
    /// the other go after the one that they follow there.
    fn keyed(&mut self, base: &[Value], mine: &[Value], theirs: &[Value], key: &str, place: &str) -> Vec<Value> {
        let by_key = |list: &'_ [Value]| -> HashMap<String, Value> { list.iter().map(|item| (name(item, key), item.clone())).collect() };
        let [old, own, their] = [base, mine, theirs].map(by_key);
        let order = |list: &[Value]| -> Vec<String> {
            let ids = list.iter().map(|item| name(item, key));
            ids.filter(|id| [&old, &own, &their].iter().all(|side| side.contains_key(id))).collect()
        };
        let [was, ours, others] = [base, mine, theirs].map(order);
        if ours != was && others != was && ours != others {
            self.clash(&format!("{place} (the order)"));
        }
        let (first, second) = if ours == was && others != was { (theirs, mine) } else { (mine, theirs) };
        let one = |merge: &mut Merge, item: &Value| {
            let id = name(item, key);
            if merge.rules.is_some() && own.contains_key(&id) != their.contains_key(&id) {
                let (was, now) = (old.get(&id), own.get(&id).or(their.get(&id)));
                if was.is_some() && was != now {
                    merge.kept.push(under(place, &id));
                    return now.cloned();
                }
            }
            let inside: Inside = &mut |merge, b, m, t, place| merge.values(b, m, t, place);
            merge.one(old.get(&id), own.get(&id), their.get(&id), &under(place, &id), inside)
        };
        let mut whole: Vec<_> = first.iter().filter_map(|item| Some((name(item, key), one(self, item)?))).collect();
        let ids = |list: &[Value]| -> HashSet<String> { list.iter().map(|item| name(item, key)).collect() };
        let (in_first, in_second) = (ids(first), ids(second));
        let mut before: Option<String> = None;
        for item in second {
            let id = name(item, key);
            if !in_first.contains(&id)
                && let Some(new) = one(self, item)
            {
                let after = before.as_ref().and_then(|before| whole.iter().rposition(|(id, _)| id == before));
                let mut at = match before {
                    Some(_) => after.map_or(whole.len(), |at| at + 1),
                    None => 0,
                };
                // What the first one added in the same place comes first.
                while whole.get(at).is_some_and(|(id, _)| !old.contains_key(id) && !in_second.contains(id)) {
                    at += 1;
                }
                whole.insert(at, (id.clone(), new));
            }
            before = Some(id);
        }
        whole.into_iter().map(|(_, item)| item).collect()
    }
}

/// The place of something inside another one.
fn under(place: &str, key: &str) -> String {
    if place.is_empty() { key.into() } else { format!("{place}/{key}") }
}

/// The key that tells the items apart in all these lists. None when they are not objects, or nothing does.
fn key_of_all(lists: [&[Value]; 3]) -> Option<&'static str> {
    let tells_apart = |list: &[Value], key: &str| {
        let mut seen = HashSet::new();
        list.iter().all(|item| (item[key].is_string() || item[key].is_i64() || item[key].is_u64()) && seen.insert(name(item, key)))
    };
    let is_any = lists.iter().any(|list| !list.is_empty()) && lists.iter().all(|list| list.iter().all(Value::is_object));
    KEYS.into_iter().find(|key| is_any && lists.iter().all(|list| tells_apart(list, key)))
}

/// What an item is known by, as text.
pub(crate) fn name(item: &Value, key: &str) -> String {
    item[key].as_str().map_or_else(|| item[key].to_string(), String::from)
}

/// Whether a value is a number, or a row of them.
fn is_number(value: &Value) -> bool {
    match value {
        Value::Array(list) => list.iter().all(is_number),
        other => other.is_number() || other.is_boolean() || other.is_null(),
    }
}

/// Whether a list has names or whole numbers, each once, so that what both added can stand side by side.
fn is_set(list: &[Value]) -> bool {
    let mut seen = HashSet::new();
    list.iter().all(|item| (item.is_string() || item.is_i64() || item.is_u64()) && seen.insert(item.to_string()))
}
