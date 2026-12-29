//! Puts two versions of a scene or resource together node by node, so that two people can change the same one.
//!
//! Every value that only one of them changed is taken. Where both changed the same value, mine stays and a note says so:
//! the result is always a file that the engine opens. What nobody changed is written exactly as it is in mine.

use std::collections::{HashMap, HashSet};

use kiln_base::text::numbered_name;

use crate::scene::{node_path, parent_of};
use crate::text::{Damage, Section, Text};
use crate::value::Value;

/// Two versions put together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Merged {
    pub text: String,
    /// What could not be taken from theirs, in words.
    pub notes: Vec<String>,
    /// How many nodes theirs added, changed and removed in mine.
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
}

/// Fields that the engine or this merge works out again, so that nobody can clash over them.
const NOT_COMPARED: [&str; 4] = ["load_steps", "uid", "index", "unique_id"];

/// Puts `mine` and `theirs` together. `base` is what both began with.
pub fn merge(base: &str, mine: &str, theirs: &str) -> Result<Merged, Damage> {
    let [mut base, mine_read, mut their] = [Text::read(base)?, Text::read(mine)?, Text::read(theirs)?];
    let same_ids = Ids::of(&mine_read);
    let from_base = same_ids.of_base(&base);
    let from_their = same_ids.of_theirs(&their, &base, &from_base);
    from_base.write(&mut base);
    from_their.write(&mut their);
    let [base, mine_all, their] = [Version::of(base), Version::of(mine_read), Version::of(their)];
    let mut merged = Merged::default();

    let nodes = merge_nodes(&base, &mine_all, &their, &mut merged);
    let places = nodes.iter().map(node_path).collect::<HashSet<_>>();
    // An end that is inside a placed scene is not in this file. Only when it, or what it is in, was here and is gone, the
    // line goes along.
    let was_here = |path: &str| [&base, &mine_all, &their].iter().any(|v| v.nodes.has(path));
    let is_gone = |path: &str| std::iter::once(path).chain(ancestors(path)).any(|at| was_here(at) && !places.contains(at));
    let is_whole = |line: &Section| ["from", "to", "path"].iter().all(|end| !line.field_text(end).is_some_and(|path| is_gone(&path)));
    let mut calls = merge_lines(&base.calls, &mine_all.calls, &their.calls);
    calls.retain(is_whole);
    let mut editable = merge_lines(&base.editable, &mine_all.editable, &their.editable);
    editable.retain(is_whole);
    let mut quiet = vec![];
    let mut rest = merge_all(&base.rest, &mine_all.rest, &their.rest, &mut merged.notes);
    let files = merge_all(&base.files, &mine_all.files, &their.files, &mut quiet);
    let parts = merge_all(&base.parts, &mine_all.parts, &their.parts, &mut merged.notes);

    // Only the files and parts that something uses, and the parts in an order where each comes before what uses it.
    let mut used = Used::default();
    let all_parts = |id: &str| parts.get(id).or_else(|| [&mine_all, &their, &base].into_iter().find_map(|v| v.parts.get(id))).cloned();
    let users = nodes.iter().chain(&calls).chain(rest.sections.iter());
    let wanted: HashSet<String> = users.flat_map(|section| references(section, PART)).collect();
    let in_order = parts.keys.iter().filter(|id| wanted.contains(*id)).chain(wanted.iter().filter(|id| !parts.has(id)));
    in_order.for_each(|id| used.add(id, &all_parts));
    let users = nodes.iter().chain(&calls).chain(rest.sections.iter()).chain(&used.parts);
    let wanted: HashSet<String> = users.flat_map(|section| references(section, FILE)).collect();
    let is_wanted = |file: &&Section| file.field_text("id").is_some_and(|id| wanted.contains(&id));
    let mut kept: Vec<Section> = files.sections.iter().filter(is_wanted).cloned().collect();
    for file in [&mine_all, &their, &base].iter().flat_map(|v| &v.files.sections).filter(is_wanted) {
        if !kept.iter().any(|there| there.field_text("id") == file.field_text("id")) {
            kept.push(file.clone());
        }
    }

    let steps = kept.len() + used.parts.len() + 1;
    if let Some(head) = rest.sections.iter_mut().find(|section| section.field("load_steps").is_some()) {
        head.set_field("load_steps", steps as i64);
    }
    let is_head = |section: &Section| section.name.is_empty() || section.name.starts_with("gd_");
    let (heads, rest): (Vec<_>, Vec<_>) = rest.sections.into_iter().partition(is_head);
    let groups = [spaced(heads), together(kept), spaced(used.parts), spaced(rest), spaced(nodes), together(calls), together(editable)];
    let mut sections: Vec<Section> = groups.into_iter().flatten().collect();
    if let Some(last) = sections.last_mut() {
        last.end_with(0);
    }
    merged.text = Text { sections }.to_string();
    // When nothing came from theirs, not even a space may move.
    if says_the_same(&base, &their) || says_the_same(&Version::of(Text::read(&merged.text)?), &mine_all) {
        merged.text = mine.into();
    }
    Ok(merged)
}

/// Whether two versions have the same in them, in the same order.
fn says_the_same(a: &Version, b: &Version) -> bool {
    let all = |v: &Version| [&v.files, &v.parts, &v.nodes, &v.rest].map(|all| lines_of(&all.sections));
    all(a) == all(b) && lines_of(&a.calls) == lines_of(&b.calls) && lines_of(&a.editable) == lines_of(&b.editable)
}

/// Sections with an empty line after each, as the engine writes nodes.
fn spaced(mut sections: Vec<Section>) -> Vec<Section> {
    // What comes before the first section is often nothing at all.
    sections.retain(|section| !section.name.is_empty() || section.settings().next().is_some());
    sections.iter_mut().for_each(|section| section.end_with(1));
    sections
}

/// Sections below each other with one empty line after the last, as the engine writes files and calls.
fn together(mut sections: Vec<Section>) -> Vec<Section> {
    let last = sections.len().saturating_sub(1);
    sections.iter_mut().enumerate().for_each(|(at, section)| section.end_with(usize::from(at == last)));
    sections
}

const FILE: &str = "ExtResource(\"";
const PART: &str = "SubResource(\"";

/// Sections that each have a key: the path of a node, the id of a part.
#[derive(Clone, Debug, Default)]
struct Keyed {
    keys: Vec<String>,
    sections: Vec<Section>,
    places: HashMap<String, usize>,
}

impl Keyed {
    fn push(&mut self, key: String, section: Section) {
        self.places.insert(key.clone(), self.keys.len());
        self.keys.push(key);
        self.sections.push(section);
    }

    fn get(&self, key: &str) -> Option<&Section> {
        self.places.get(key).map(|at| &self.sections[*at])
    }

    fn has(&self, key: &str) -> bool {
        self.places.contains_key(key)
    }
}

/// A version of the file, sorted by what its sections are.
#[derive(Debug, Default)]
struct Version {
    files: Keyed,
    parts: Keyed,
    nodes: Keyed,
    /// Everything there is one of: the first line, and the resource itself in a `.tres`.
    rest: Keyed,
    calls: Vec<Section>,
    editable: Vec<Section>,
}

impl Version {
    fn of(text: Text) -> Version {
        let mut version = Version::default();
        for section in text.sections {
            let id = section.field_text("id").unwrap_or_default();
            match section.name.as_str() {
                "ext_resource" => version.files.push(id, section),
                "sub_resource" => version.parts.push(id, section),
                "node" => version.nodes.push(node_path(&section), section),
                "connection" => version.calls.push(section),
                "editable" => version.editable.push(section),
                name => version.rest.push(name.into(), section),
            }
        }
        version
    }
}

/// What the ids of one version are called in mine. Each time the engine saves, it can give a file another id, and two
/// people can give the same id to different things.
struct Ids {
    files: HashMap<String, String>,
    parts: HashMap<String, String>,
    /// The ids in mine, by path for a file. A part has its class and what is in it.
    my_files: HashMap<String, String>,
    my_parts: Vec<(String, Section)>,
}

impl Ids {
    fn of(mine: &Text) -> Ids {
        let id = |section: &Section| section.field_text("id").unwrap_or_default();
        let files = mine.sections.iter().filter(|s| s.name == "ext_resource");
        let parts = mine.sections.iter().filter(|s| s.name == "sub_resource");
        Ids {
            files: HashMap::new(),
            parts: HashMap::new(),
            my_files: files.map(|file| (file.field_text("path").unwrap_or_default(), id(file))).collect(),
            my_parts: parts.map(|part| (id(part), part.clone())).collect(),
        }
    }

    /// The names in mine for the ids in the common version. A part that kept its id and class is the same part.
    fn of_base(&self, base: &Text) -> Ids {
        let mut ids =
            Ids { files: HashMap::new(), parts: HashMap::new(), my_files: self.my_files.clone(), my_parts: self.my_parts.clone() };
        ids.name_files(base, &[]);
        for part in base.sections.iter().filter(|s| s.name == "sub_resource") {
            let id = part.field_text("id").unwrap_or_default();
            let other = self.my_parts.iter().any(|(mine, there)| *mine == id && there.field("type") != part.field("type"));
            let name = if other { ids.free_part(&id) } else { id.clone() };
            ids.parts.insert(id, name);
        }
        ids
    }

    /// The names in mine for the ids in theirs. A part that is new in both is the same one when all in it is the same.
    fn of_theirs(&self, their: &Text, base: &Text, from_base: &Ids) -> Ids {
        let taken: Vec<String> = from_base.files.values().cloned().collect();
        let mut ids =
            Ids { files: HashMap::new(), parts: HashMap::new(), my_files: self.my_files.clone(), my_parts: self.my_parts.clone() };
        // A file that only the common version still knows keeps the name it got there.
        for file in base.sections.iter().filter(|s| s.name == "ext_resource") {
            let old = file.field_text("id").unwrap_or_default();
            ids.my_files.entry(file.field_text("path").unwrap_or_default()).or_insert_with(|| from_base.files[&old].clone());
        }
        ids.name_files(their, &taken);
        let in_base = |id: &str| base.sections.iter().find(|s| s.name == "sub_resource" && s.field_text("id").as_deref() == Some(id));
        let mut free: Vec<&(String, Section)> = self.my_parts.iter().filter(|(id, _)| !from_base.parts.values().any(|n| n == id)).collect();
        for part in their.sections.iter().filter(|s| s.name == "sub_resource") {
            let id = part.field_text("id").unwrap_or_default();
            let name = if let Some(old) = in_base(&id).filter(|old| old.field("type") == part.field("type")) {
                from_base.parts[&old.field_text("id").unwrap_or_default()].clone()
            } else {
                let mut named = part.clone();
                ids.write_section(&mut named);
                match free.iter().position(|(_, mine)| is_same_part(mine, &named)) {
                    Some(at) => free.remove(at).0.clone(),
                    None => {
                        let used: HashSet<&String> = from_base.parts.values().chain(ids.parts.values()).collect();
                        numbered_name(&id, "_", |id| used.iter().any(|n| *n == id) || self.my_parts.iter().any(|(mine, _)| mine == id))
                    }
                }
            };
            ids.parts.insert(id, name);
        }
        ids
    }

    /// Names the files of a version: by their path as in mine, or else with a free id.
    fn name_files(&mut self, text: &Text, taken: &[String]) {
        for file in text.sections.iter().filter(|s| s.name == "ext_resource") {
            let (id, path) = (file.field_text("id").unwrap_or_default(), file.field_text("path").unwrap_or_default());
            let is_taken = |id: &str| self.my_files.values().chain(self.files.values()).chain(taken).any(|there| there == id);
            let name = self.my_files.get(&path).cloned().unwrap_or_else(|| numbered_name(&id, "_", is_taken));
            self.files.insert(id, name);
        }
    }

    fn free_part(&self, id: &str) -> String {
        numbered_name(id, "_", |id| self.my_parts.iter().any(|(mine, _)| mine == id) || self.parts.values().any(|there| there == id))
    }

    /// Writes the names of mine in a version, wherever it uses an id.
    fn write(&self, text: &mut Text) {
        for section in &mut text.sections {
            self.write_section(section);
            let ids = match section.name.as_str() {
                "ext_resource" => &self.files,
                "sub_resource" => &self.parts,
                _ => continue,
            };
            if let Some(name) = section.field_text("id").and_then(|id| ids.get(&id)) {
                section.set_field("id", name.as_str());
            }
        }
    }

    fn write_section(&self, section: &mut Section) {
        section.change_values(|value| rename(&rename(value, FILE, &self.files), PART, &self.parts));
    }
}

/// Changes the ids that a value uses, for one kind of id.
fn rename(value: &str, kind: &str, names: &HashMap<String, String>) -> String {
    let mut parts = value.split(kind);
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let (id, rest) = part.split_once('"').unwrap_or((part, ""));
        out += kind;
        out += names.get(id).map_or(id, String::as_str);
        if part.len() > id.len() {
            out += "\"";
        }
        out += rest;
    }
    out
}

/// The ids of one kind that a section uses.
fn references(section: &Section, kind: &str) -> Vec<String> {
    let values = section.fields().chain(section.settings()).map(|(_, value)| value.0);
    values.flat_map(|v| v.split(kind).skip(1).filter_map(|r| r.split_once('"').map(|(id, _)| id.into())).collect::<Vec<_>>()).collect()
}

/// The parts that are used, each after the ones it uses itself.
#[derive(Default)]
struct Used {
    seen: HashSet<String>,
    parts: Vec<Section>,
}

impl Used {
    fn add(&mut self, id: &str, find: &dyn Fn(&str) -> Option<Section>) {
        if !self.seen.insert(id.into()) {
            return;
        }
        if let Some(part) = find(id) {
            references(&part, PART).iter().for_each(|id| self.add(id, find));
            self.parts.push(part);
        }
    }
}

/// What a section says, without what nobody can clash over. Only fields of the engine are left out: a script can have a
/// variable with the same name.
fn said(section: &Section) -> [Vec<(String, String)>; 2] {
    let fields = section.fields().filter(|(name, _)| !NOT_COMPARED.contains(name));
    let mut said = [fields.map(owned).collect::<Vec<_>>(), section.settings().map(owned).collect()];
    said.iter_mut().for_each(|all| all.sort());
    said
}

fn owned((name, value): (&str, Value)) -> (String, String) {
    (name.into(), value.0)
}

fn is_same(a: &Section, b: &Section) -> bool {
    said(a) == said(b)
}

fn is_same_part(a: &Section, b: &Section) -> bool {
    let [a, b] = [a, b].map(|part| {
        let mut part = part.clone();
        part.remove_field("id");
        part
    });
    is_same(&a, &b)
}

/// Merges sections that both can have changed. Those that theirs added come at the end.
fn merge_all(base: &Keyed, mine: &Keyed, their: &Keyed, notes: &mut Vec<String>) -> Keyed {
    let mut all = Keyed::default();
    for (key, section) in mine.keys.iter().zip(&mine.sections) {
        match (base.get(key), their.get(key)) {
            (old, Some(new)) => all.push(key.clone(), merge_section(old, section, new, key, notes)),
            (Some(old), None) if is_same(old, section) => {}
            _ => all.push(key.clone(), section.clone()),
        }
    }
    for (key, section) in their.keys.iter().zip(&their.sections) {
        if !mine.has(key) && !base.has(key) {
            all.push(key.clone(), section.clone());
        }
    }
    all
}

/// Takes into mine what theirs changed in a section.
fn merge_section(base: Option<&Section>, mine: &Section, their: &Section, what: &str, notes: &mut Vec<String>) -> Section {
    let mut out = mine.clone();
    let mut names: Vec<String> = their.fields().map(|(name, _)| name.into()).collect();
    names.extend(base.iter().flat_map(|base| base.fields()).map(|(name, _)| name.to_string()).filter(|name| their.field(name).is_none()));
    for name in names.iter().filter(|name| !NOT_COMPARED.contains(&name.as_str())) {
        let old = base.and_then(|base| base.field(name));
        match (mine.field(name), their.field(name)) {
            (mine, new) if new == old || new == mine => {}
            (mine, Some(new)) if mine == old => out.set_field(name, new),
            (mine, None) if mine == old => out.remove_field(name),
            _ => notes.push(format!("{what}: kept your {name}")),
        }
    }
    let mut names: Vec<String> = their.settings().map(|(name, _)| name.into()).collect();
    names.extend(base.iter().flat_map(|base| base.settings()).map(|(name, _)| name.to_string()).filter(|name| their.get(name).is_none()));
    for name in &names {
        let old = base.and_then(|base| base.get(name));
        match (mine.get(name), their.get(name)) {
            (mine, new) if new == old || new == mine => {}
            (mine, Some(new)) if mine == old => out.set(name, new),
            (mine, None) if mine == old => out.remove(name),
            _ => notes.push(format!("{what}: kept your {name}")),
        }
    }
    out
}

/// Merges the nodes, and counts what theirs did to them.
fn merge_nodes(base: &Version, mine: &Version, their: &Version, merged: &mut Merged) -> Vec<Section> {
    let [base, mine, their] = [&base.nodes, &mine.nodes, &their.nodes];
    let mut kept: HashMap<&str, Section> = HashMap::new();
    for (path, node) in mine.keys.iter().zip(&mine.sections) {
        let node = match (base.get(path), their.get(path)) {
            (Some(old), None) if is_same(old, node) => {
                merged.removed += 1;
                continue;
            }
            (Some(_), None) => {
                merged.notes.push(format!("{path}: they removed it but you changed it, so it stays"));
                node.clone()
            }
            (old, Some(new)) => {
                let taken = merge_section(old, node, new, path, &mut merged.notes);
                merged.updated += usize::from(old.is_some() && !is_same(&taken, node));
                taken
            }
            (None, None) => node.clone(),
        };
        kept.insert(path, node);
    }
    for (path, node) in their.keys.iter().zip(&their.sections).filter(|(path, _)| !mine.has(path)) {
        match base.get(path) {
            Some(old) if is_same(old, node) => {}
            Some(_) => merged.notes.push(format!("{path}: you removed it but they changed it, so it stays removed")),
            None if ancestors(path).any(|over| base.has(over) && !mine.has(over)) => {
                merged.notes.push(format!("{path}: they added it to something you removed, so it is left out"));
            }
            None => {
                merged.added += 1;
                kept.insert(path, node.clone());
            }
        }
    }
    // A node that stays keeps what it is in, also when they removed that.
    let staying: Vec<&str> = kept.keys().copied().collect();
    for over in staying.into_iter().flat_map(ancestors) {
        if !kept.contains_key(over)
            && let Some((path, node)) = mine.places.get_key_value(over).map(|(path, at)| (path, &mine.sections[*at]))
        {
            merged.removed -= 1;
            kept.insert(path, node.clone());
        }
    }
    // Mine gives the order, unless only they changed it: it decides what is drawn over what.
    let common = |v: &Keyed| -> Vec<String> { v.keys.iter().filter(|p| [base, mine, their].iter().all(|v| v.has(p))).cloned().collect() };
    let old = common(base);
    let [lead, other] = if common(mine) == old && common(their) != old { [their, mine] } else { [mine, their] };
    let mut order: Vec<&str> = lead.keys.iter().map(String::as_str).filter(|path| kept.contains_key(path)).collect();
    for path in other.keys.iter().map(String::as_str).filter(|path| kept.contains_key(path)) {
        if !lead.has(path) {
            // Below everything that is in the same node already.
            let is_near = |there: &&str| parent_of(path).is_some_and(|over| *there == over || over == "." || is_in(there, over));
            let at = order.iter().rposition(is_near).map_or(order.len(), |at| at + 1);
            order.insert(at, path);
        }
    }
    order.into_iter().filter_map(|path| kept.remove(path)).collect()
}

/// The paths of all the nodes that a node is in, the root last.
fn ancestors(path: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(parent_of(path), |path| parent_of(path))
}

/// Whether a node is somewhere in another one.
fn is_in(path: &str, over: &str) -> bool {
    path.strip_prefix(over).is_some_and(|rest| rest.starts_with('/'))
}

/// What each section says, for finding the same one in another version.
fn lines_of(sections: &[Section]) -> Vec<[Vec<(String, String)>; 2]> {
    sections.iter().map(said).collect()
}

/// Merges sections that are either there or not, such as what a signal calls.
fn merge_lines(base: &[Section], mine: &[Section], their: &[Section]) -> Vec<Section> {
    let [in_base, in_mine, in_their] = [base, mine, their].map(lines_of);
    let kept = mine.iter().zip(&in_mine).filter(|(_, line)| in_their.contains(line) || !in_base.contains(line));
    let new = their.iter().zip(&in_their).filter(|(_, line)| !in_base.contains(line) && !in_mine.contains(line));
    kept.chain(new).map(|(section, _)| section.clone()).collect()
}
