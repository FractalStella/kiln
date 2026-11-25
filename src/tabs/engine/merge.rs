use super::parts::{parse_tscn, to_text, unquote, Doc, Section};
use std::collections::{BTreeMap, HashMap, HashSet};

// ---------------------------------------------------------------- line merge (scripts and other text)
fn lcs_hunks(a: &[&str], b: &[&str]) -> Option<Vec<(usize, usize, Vec<String>)>> {
    let (n, m) = (a.len(), b.len()); if n.saturating_mul(m) > 6_000_000 { return None; }
    let mut t = vec![0u32; (n + 1) * (m + 1)]; let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() { for j in (0..m).rev() { t[at(i, j)] = if a[i] == b[j] { t[at(i + 1, j + 1)] + 1 } else { t[at(i + 1, j)].max(t[at(i, j + 1)]) }; } }
    let (mut i, mut j) = (0, 0); let mut hunks = vec![]; let mut start: Option<(usize, usize)> = None;
    let close = |start: &mut Option<(usize, usize)>, i: usize, j: usize, hunks: &mut Vec<(usize, usize, Vec<String>)>| { if let Some((si, sj)) = start.take() { hunks.push((si, i, b[sj..j].iter().map(|s| s.to_string()).collect())); } };
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] { close(&mut start, i, j, &mut hunks); i += 1; j += 1; }
        else { if start.is_none() { start = Some((i, j)); } if i < n && (j >= m || t[at(i + 1, j)] >= t[at(i, j + 1)]) { i += 1; } else { j += 1; } }
    }
    close(&mut start, i, j, &mut hunks); Some(hunks)
}

fn overlap(a: &(usize, usize, Vec<String>), b: &(usize, usize, Vec<String>)) -> bool { a.0 == b.0 || (a.0 < b.1 && b.0 < a.1) }

pub(super) fn merge_text(base: &str, local: &str, incoming: &str) -> Option<String> {
    if local == incoming { return Some(local.to_string()); } if local == base { return Some(incoming.to_string()); } if incoming == base { return Some(local.to_string()); }
    let b: Vec<&str> = base.lines().collect(); let l: Vec<&str> = local.lines().collect(); let i: Vec<&str> = incoming.lines().collect();
    let (hl, hi) = (lcs_hunks(&b, &l)?, lcs_hunks(&b, &i)?); let (mut x, mut y, mut pos) = (0, 0, 0); let mut out: Vec<String> = vec![];
    while x < hl.len() || y < hi.len() {
        let take_local; 
        if x < hl.len() && y < hi.len() { if overlap(&hl[x], &hi[y]) { if hl[x] == hi[y] { for s in &b[pos..hl[x].0.max(pos)] { out.push(s.to_string()); } out.extend(hl[x].2.iter().cloned()); pos = hl[x].1; x += 1; y += 1; continue; } return None; } take_local = hl[x].0 < hi[y].0; } else { take_local = x < hl.len(); }
        let h = if take_local { x += 1; &hl[x - 1] } else { y += 1; &hi[y - 1] };
        for s in &b[pos.min(h.0)..h.0] { out.push(s.to_string()); } out.extend(h.2.iter().cloned()); pos = h.1;
    }
    for s in &b[pos.min(b.len())..] { out.push(s.to_string()); }
    let mut text = out.join("\n"); if local.ends_with('\n') || incoming.ends_with('\n') { text.push('\n'); } Some(text)
}

// ---------------------------------------------------------------- scene merge
type Props = Vec<(String, String)>;
#[derive(Clone, Debug, Default)] struct CNode { path: String, attrs: Props, props: Props }
#[derive(Clone, Debug, Default)] struct CSub { ty: String, props: Props }
#[derive(Clone, Debug, Default)]
struct CDoc { header: Props, nodes: Vec<CNode>, conns: Vec<String>, editables: Vec<String>, subs: BTreeMap<String, CSub>, sub_ids: HashMap<String, String>, exts: BTreeMap<String, (String, Props)>, ext_ids: HashMap<String, String> }

fn group_body(body: &[String]) -> Props {
    let mut out: Props = vec![]; let mut cur: Option<(String, String, i32, bool)> = None;
    let scan = |s: &str, depth: &mut i32, inq: &mut bool| { let mut esc = false; for c in s.chars() { if *inq { if esc { esc = false; } else if c == '\\' { esc = true; } else if c == '"' { *inq = false; } continue; } match c { '"' => *inq = true, '(' | '[' | '{' => *depth += 1, ')' | ']' | '}' => *depth -= 1, _ => {} } } };
    for line in body {
        if let Some((k, d, q)) = cur.as_mut().map(|c| (&mut c.1, &mut c.2, &mut c.3)) { if *d > 0 || *q { k.push('\n'); k.push_str(line); scan(line, d, q); if *d <= 0 && !*q { let c = cur.take().unwrap(); out.push((c.0, c.1)); } continue; } }
        if line.trim().is_empty() { continue; }
        if let Some((k, v)) = line.split_once(" = ") { let (mut d, mut q) = (0, false); scan(v, &mut d, &mut q); if d > 0 || q { cur = Some((k.trim().to_string(), v.to_string(), d, q)); } else { out.push((k.trim().to_string(), v.to_string())); } } else { out.push((line.trim().to_string(), String::new())); }
    }
    if let Some(c) = cur { out.push((c.0, c.1)); } out
}

fn canon_value(v: &str, ext_by_id: &HashMap<String, String>, sub_by_id: &HashMap<String, String>) -> String {
    let mut out = String::new(); let mut rest = v;
    loop {
        let e = rest.find("ExtResource(\""); let s = rest.find("SubResource(\""); let (idx, is_ext) = match (e, s) { (Some(a), Some(b)) => if a < b { (a, true) } else { (b, false) }, (Some(a), None) => (a, true), (None, Some(b)) => (b, false), (None, None) => break };
        let key = if is_ext { "ExtResource(\"" } else { "SubResource(\"" }; out.push_str(&rest[..idx]); let after = &rest[idx + key.len()..]; let Some(q) = after.find("\")") else { out.push_str(&rest[idx..]); return out; };
        let id = &after[..q]; if is_ext { out.push_str(&format!("ExtResource(@P:{}@)", ext_by_id.get(id).cloned().unwrap_or_else(|| format!("?{id}")))); } else { out.push_str(&format!("SubResource(@S:{}@)", sub_by_id.get(id).cloned().unwrap_or_else(|| format!("?{id}")))); }
        rest = &after[q + 2..];
    }
    out.push_str(rest); out
}

fn node_path(parent: Option<&str>, name: &str) -> String { match parent { None => ".".into(), Some(".") => name.to_string(), Some(p) => format!("{p}/{name}") } }

fn canonical(doc: &Doc) -> CDoc {
    let mut c = CDoc::default(); let mut ext_by_id: HashMap<String, String> = HashMap::new(); let mut sub_by_id: HashMap<String, String> = HashMap::new();
    for s in &doc.sections {
        match s.tag.as_str() {
            "gd_scene" | "gd_resource" => { c.header = s.attrs.iter().filter(|a| a.0 != "load_steps" && a.0 != "uid").cloned().collect(); }
            "ext_resource" => { let id = s.unquoted("id").unwrap_or_default(); let path = s.unquoted("path").unwrap_or_default(); ext_by_id.insert(id.clone(), path.clone()); c.ext_ids.insert(path.clone(), id); c.exts.insert(path, (s.attr("type").unwrap_or("\"Resource\"").to_string(), s.attrs.iter().filter(|a| !["id", "path", "uid", "type"].contains(&a.0.as_str())).cloned().collect())); }
            "sub_resource" => { let id = s.unquoted("id").unwrap_or_default(); let ty = s.attr("type").unwrap_or("\"Resource\"").to_string(); let props: Props = group_body(&s.body).into_iter().map(|(k, v)| (k, canon_value(&v, &ext_by_id, &sub_by_id))).collect(); let hash = format!("{:x}", md5::compute(format!("{ty}\n{}", props.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n")))); sub_by_id.insert(id.clone(), hash.clone()); c.sub_ids.insert(hash.clone(), id); c.subs.insert(hash, CSub { ty, props }); }
            "node" => { let name = s.unquoted("name").unwrap_or_default(); let parent = s.unquoted("parent"); let path = node_path(parent.as_deref(), &name);
                let mut attrs: Props = s.attrs.iter().filter(|a| !["name", "parent", "index"].contains(&a.0.as_str())).map(|(k, v)| (k.clone(), canon_value(v, &ext_by_id, &sub_by_id))).collect(); if parent.is_none() { attrs.push(("__name".into(), name.clone())); } let props: Props = group_body(&s.body).into_iter().map(|(k, v)| (k, canon_value(&v, &ext_by_id, &sub_by_id))).collect(); c.nodes.push(CNode { path, attrs, props }); }
            "connection" => c.conns.push(s.attrs.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ")),
            "editable" => c.editables.push(s.attrs.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ")),
            _ => {}
        }
    }
    c
}

fn pick(b: Option<&str>, l: Option<&str>, i: Option<&str>, conflict: &mut bool) -> Option<String> {
    if l == i { return l.map(String::from); } if l == b { return i.map(String::from); } if i == b { return l.map(String::from); } *conflict = true; l.map(String::from)
}

fn merge_props(base: Option<&Props>, local: Option<&Props>, incoming: Option<&Props>, what: &str, notes: &mut Vec<String>) -> Props {
    let get = |p: Option<&Props>, k: &str| p.and_then(|p| p.iter().find(|x| x.0 == k)).map(|x| x.1.clone());
    let mut keys: Vec<String> = vec![]; for p in [local, incoming, base].into_iter().flatten() { for (k, _) in p { if !keys.contains(k) { keys.push(k.clone()); } } }
    let mut out = vec![]; for k in keys { let (b, l, i) = (get(base, &k), get(local, &k), get(incoming, &k)); let mut conflict = false; let v = pick(b.as_deref(), l.as_deref(), i.as_deref(), &mut conflict); if conflict { notes.push(format!("{what}: kept your {k}")); } if let Some(v) = v { out.push((k, v)); } }
    out
}

fn set_merge(b: &[String], l: &[String], i: &[String]) -> Vec<String> {
    let bs: HashSet<&String> = b.iter().collect(); let ls: HashSet<&String> = l.iter().collect(); let is: HashSet<&String> = i.iter().collect(); let mut out: Vec<String> = vec![];
    for x in l { if (is.contains(x) || !bs.contains(x)) && !out.contains(x) { out.push(x.clone()); } } for x in i { if !bs.contains(x) && !ls.contains(x) && !out.contains(x) { out.push(x.clone()); } } out
}

#[derive(Debug)]
pub(super) struct Merged { pub text: String, pub notes: Vec<String>, pub added: usize, pub updated: usize, pub removed: usize }

fn find_markers<'a>(text: &'a str, open: &str) -> Vec<&'a str> { let mut out = vec![]; let mut rest = text; while let Some(a) = rest.find(open) { let after = &rest[a + open.len()..]; let Some(e) = after.find("@)") else { break }; out.push(&after[..e]); rest = &after[e + 2..]; } out }

pub(super) fn merge_scene(base: &str, local: &str, incoming: &str) -> Result<Merged, String> {
    let (b, l, i) = (canonical(&parse_tscn(base)), canonical(&parse_tscn(local)), canonical(&parse_tscn(incoming)));
    if l.nodes.is_empty() && i.nodes.is_empty() { return Err("not a scene".into()); }
    let idx = |d: &CDoc| -> HashMap<String, usize> { d.nodes.iter().enumerate().map(|(n, x)| (x.path.clone(), n)).collect() }; let (bi, li, ii) = (idx(&b), idx(&l), idx(&i));
    let mut notes: Vec<String> = vec![]; let (mut added, mut updated, mut removed) = (0, 0, 0); let mut out: Vec<CNode> = vec![];
    let mut all: Vec<String> = vec![]; for d in [&l, &i, &b] { for n in &d.nodes { if !all.contains(&n.path) { all.push(n.path.clone()); } } }
    let mut keep: HashMap<String, CNode> = HashMap::new();
    for path in &all {
        let (bn, ln, inn) = (bi.get(path).map(|k| &b.nodes[*k]), li.get(path).map(|k| &l.nodes[*k]), ii.get(path).map(|k| &i.nodes[*k]));
        let same = |a: Option<&CNode>, c: Option<&CNode>| match (a, c) { (Some(x), Some(y)) => x.attrs == y.attrs && x.props == y.props, (None, None) => true, _ => false };
        match (bn, ln, inn) {
            (_, Some(ln), Some(inn)) => { let attrs = merge_props(bn.map(|n| &n.attrs), Some(&ln.attrs), Some(&inn.attrs), path, &mut notes); let props = merge_props(bn.map(|n| &n.props), Some(&ln.props), Some(&inn.props), path, &mut notes); let m = CNode { path: path.clone(), attrs, props }; if bn.is_some() && (m.attrs != ln.attrs || m.props != ln.props) { updated += 1; } keep.insert(path.clone(), m); }
            (None, Some(ln), None) => { keep.insert(path.clone(), ln.clone()); }
            (None, None, Some(inn)) => { keep.insert(path.clone(), inn.clone()); added += 1; }
            (Some(_), Some(ln), None) => { if same(bn, Some(ln)) { removed += 1; } else { keep.insert(path.clone(), ln.clone()); notes.push(format!("{path}: removed in the library but you changed it, so it stays")); } }
            (Some(_), None, Some(inn)) => { if !same(bn, Some(inn)) { notes.push(format!("{path}: you removed it here, so it stays removed")); } }
            (Some(_), None, None) | (None, None, None) => {}
        }
    }
    let present: HashSet<String> = keep.keys().cloned().collect(); let parent_of = |p: &str| -> Option<String> { if p == "." { None } else { Some(match p.rsplit_once('/') { Some((a, _)) => a.to_string(), None => ".".into() }) } };
    for n in &l.nodes { if let Some(m) = keep.get(&n.path) { if parent_of(&n.path).is_none_or(|p| present.contains(&p)) { out.push(m.clone()); } } }
    for n in &i.nodes { if li.contains_key(&n.path) { continue; } let Some(m) = keep.get(&n.path) else { continue }; if parent_of(&n.path).is_some_and(|p| !present.contains(&p)) { continue; }
        let parent = parent_of(&n.path); let at = match &parent { Some(p) => out.iter().rposition(|x| x.path == *p || x.path.starts_with(&format!("{p}/"))).map(|k| k + 1).unwrap_or(out.len()), None => out.len() }; out.insert(at, m.clone()); }
    let alive: HashSet<String> = out.iter().map(|n| n.path.clone()).collect();
    let conns: Vec<String> = set_merge(&b.conns, &l.conns, &i.conns).into_iter().filter(|c| { let f = c.split_whitespace().find_map(|t| t.strip_prefix("from=")).map(unquote).unwrap_or_default(); let t = c.split_whitespace().find_map(|t| t.strip_prefix("to=")).map(unquote).unwrap_or_default(); alive.contains(&f) && alive.contains(&t) }).collect();
    let editables = set_merge(&b.editables, &l.editables, &i.editables);
    let header = if l.header.is_empty() { i.header.clone() } else { l.header.clone() };

    let mut used_text: Vec<String> = vec![]; for n in &out { for (_, v) in n.attrs.iter().chain(n.props.iter()) { used_text.push(v.clone()); } }
    let sub_src = |h: &str| l.subs.get(h).or_else(|| i.subs.get(h)).or_else(|| b.subs.get(h)).cloned();
    let mut sub_order: Vec<String> = vec![]; let mut stack: Vec<String> = used_text.iter().flat_map(|t| find_markers(t, "SubResource(@S:").into_iter().map(String::from)).collect(); stack.reverse();
    fn visit(h: &str, sub_src: &dyn Fn(&str) -> Option<CSub>, order: &mut Vec<String>, seen: &mut HashSet<String>) { if !seen.insert(h.to_string()) { return; } if let Some(s) = sub_src(h) { for (_, v) in &s.props { for dep in find_markers(v, "SubResource(@S:") { visit(dep, sub_src, order, seen); } } } order.push(h.to_string()); }
    let mut seen = HashSet::new(); while let Some(h) = stack.pop() { visit(&h, &sub_src, &mut sub_order, &mut seen); }
    let mut ext_used: Vec<String> = vec![]; for t in used_text.iter().chain(sub_order.iter().filter_map(|h| sub_src(h)).flat_map(|s| s.props.into_iter().map(|p| p.1)).collect::<Vec<_>>().iter()) { for p in find_markers(t, "ExtResource(@P:") { if !ext_used.contains(&p.to_string()) { ext_used.push(p.to_string()); } } }
    let mut taken: HashSet<String> = HashSet::new(); let mut ext_id: HashMap<String, String> = HashMap::new();
    for p in &ext_used { let want = l.ext_ids.get(p).or_else(|| i.ext_ids.get(p)).or_else(|| b.ext_ids.get(p)).cloned().unwrap_or_default(); let mut id = if want.is_empty() { format!("{}_{}", ext_id.len() + 1, &format!("{:x}", md5::compute(p))[..5]) } else { want }; let base_id = id.clone(); let mut n = 2; while taken.contains(&id) { id = format!("{base_id}{n}"); n += 1; } taken.insert(id.clone()); ext_id.insert(p.clone(), id); }
    let mut sub_id: HashMap<String, String> = HashMap::new(); let mut taken_sub: HashSet<String> = HashSet::new();
    for h in &sub_order { let ty = sub_src(h).map(|s| unquote(&s.ty)).unwrap_or_else(|| "Resource".into()); let want = l.sub_ids.get(h).or_else(|| i.sub_ids.get(h)).or_else(|| b.sub_ids.get(h)).cloned().unwrap_or_default(); let mut id = if want.is_empty() { format!("{ty}_{}", &h[..5]) } else { want }; let base_id = id.clone(); let mut n = 2; while taken_sub.contains(&id) { id = format!("{base_id}{n}"); n += 1; } taken_sub.insert(id.clone()); sub_id.insert(h.clone(), id); }
    let decanon = |v: &str| -> String { let mut out = String::new(); let mut rest = v; loop { let e = rest.find("ExtResource(@P:"); let s = rest.find("SubResource(@S:"); let (idx, is_ext) = match (e, s) { (Some(a), Some(b)) => if a < b { (a, true) } else { (b, false) }, (Some(a), None) => (a, true), (None, Some(b)) => (b, false), (None, None) => break }; let key = if is_ext { "ExtResource(@P:" } else { "SubResource(@S:" }; out.push_str(&rest[..idx]); let after = &rest[idx + key.len()..]; let Some(end) = after.find("@)") else { out.push_str(&rest[idx..]); return out; }; let name = &after[..end]; let id = if is_ext { ext_id.get(name).cloned().unwrap_or_default() } else { sub_id.get(name).cloned().unwrap_or_default() }; out.push_str(&format!("{}(\"{}\")", if is_ext { "ExtResource" } else { "SubResource" }, id)); rest = &after[end + 2..]; } out.push_str(rest); out };

    let mut sections: Vec<Section> = vec![]; let steps = ext_used.len() + sub_order.len() + 1;
    let mut head = Section { tag: "gd_scene".into(), attrs: vec![("load_steps".into(), steps.to_string())], body: vec![] }; for (k, v) in &header { head.attrs.push((k.clone(), v.clone())); } if !head.attrs.iter().any(|a| a.0 == "format") { head.attrs.push(("format".into(), "3".into())); } sections.push(head);
    for p in &ext_used { let (ty, other) = l.exts.get(p).or_else(|| i.exts.get(p)).or_else(|| b.exts.get(p)).cloned().unwrap_or(("\"Resource\"".into(), vec![])); let mut attrs = vec![("type".to_string(), ty), ("path".to_string(), format!("\"{p}\"")), ("id".to_string(), format!("\"{}\"", ext_id[p]))]; attrs.extend(other); sections.push(Section { tag: "ext_resource".into(), attrs, body: vec![] }); }
    for h in &sub_order { let Some(s) = sub_src(h) else { continue }; sections.push(Section { tag: "sub_resource".into(), attrs: vec![("type".into(), s.ty.clone()), ("id".into(), format!("\"{}\"", sub_id[h]))], body: s.props.iter().map(|(k, v)| format!("{k} = {}", decanon(v))).collect() }); }
    for n in &out {
        let name = if n.path == "." { n.attrs.iter().find(|a| a.0 == "__name").map(|a| a.1.clone()).unwrap_or_default() } else { n.path.rsplit('/').next().unwrap_or("").to_string() };
        let name = if name.is_empty() { "Root".to_string() } else { name }; let mut attrs: Props = vec![("name".into(), format!("\"{name}\""))];
        if let Some(t) = n.attrs.iter().find(|a| a.0 == "type") { attrs.push(("type".into(), t.1.clone())); } if n.path != "." { attrs.push(("parent".into(), format!("\"{}\"", parent_of(&n.path).unwrap_or_else(|| ".".into())))); }
        for (k, v) in &n.attrs { if k != "type" && k != "__name" { attrs.push((k.clone(), decanon(v))); } }
        sections.push(Section { tag: "node".into(), attrs, body: n.props.iter().map(|(k, v)| format!("{k} = {}", decanon(v))).collect() });
    }
    for c in &conns { let doc = parse_tscn(&format!("[connection {c}]\n")); if let Some(s) = doc.sections.into_iter().next() { sections.push(s); } }
    for c in &editables { let doc = parse_tscn(&format!("[editable {c}]\n")); if let Some(s) = doc.sections.into_iter().next() { sections.push(s); } }
    Ok(Merged { text: to_text(&Doc { sections, preamble: vec![] }), notes, added, updated, removed })
}


#[cfg(test)]
mod tests {
    use super::*;
    fn nodes_of(t: &str) -> Vec<String> { super::super::parts::nodes(&parse_tscn(t)).into_iter().map(|n| n.path).collect() }
    const BASE: &str = "[gd_scene load_steps=3 format=3]\n\n[ext_resource type=\"Script\" path=\"res://p/ctl.gd\" id=\"1_a\"]\n\n[sub_resource type=\"CapsuleShape3D\" id=\"Cap_1\"]\nradius = 0.4\n\n[node name=\"Player\" type=\"CharacterBody3D\"]\nscript = ExtResource(\"1_a\")\n\n[node name=\"Collision\" type=\"CollisionShape3D\" parent=\".\"]\nshape = SubResource(\"Cap_1\")\n\n[node name=\"Model\" type=\"Node3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0.5, 0)\n\n[node name=\"Camera\" type=\"Camera3D\" parent=\".\"]\nfov = 70.0\n\n[connection signal=\"ready\" from=\".\" to=\"Camera\" method=\"_x\"]\n";
    fn local() -> String { BASE.to_string() + "\n[node name=\"Mesh\" type=\"MeshInstance3D\" parent=\"Model\"]\nvisible = true\n" }
    fn incoming() -> String { BASE.replace("fov = 70.0", "fov = 80.0").replace("[connection signal=\"ready\"", "[node name=\"Crouch\" type=\"Node\" parent=\".\"]\nspeed = 2.0\n\n[connection signal=\"ready\"") + "[connection signal=\"tree_exited\" from=\"Crouch\" to=\".\" method=\"_y\"]\n" }
    #[test] fn changes_on_both_sides_merge_node_by_node() {
        let m = merge_scene(BASE, &local(), &incoming()).unwrap(); let n = nodes_of(&m.text);
        for need in [".", "Collision", "Model", "Camera", "Model/Mesh", "Crouch"] { assert!(n.contains(&need.to_string()), "{need} {n:?}\n{}", m.text); }
        assert!(m.text.contains("fov = 80.0") && m.text.contains("speed = 2.0") && m.text.contains("visible = true"), "{}", m.text); assert!(m.text.contains("tree_exited") && m.text.contains("signal=\"ready\""), "{}", m.text);
        assert!(m.text.contains("[sub_resource type=\"CapsuleShape3D\" id=\"Cap_1\"]") && m.text.contains("ExtResource(\"1_a\")") && m.text.contains("load_steps=3") , "{}", m.text); assert_eq!(m.added, 1); assert!(m.notes.is_empty(), "{:?}", m.notes);
        assert!(n.iter().position(|p| p == "Model").unwrap() < n.iter().position(|p| p == "Model/Mesh").unwrap());
        let again = parse_tscn(&m.text); assert_eq!(again.sections.iter().filter(|s| s.tag == "node").count(), 6);
    }
    #[test] fn the_root_name_survives() { let m = merge_scene(BASE, &local(), &incoming()).unwrap(); assert!(m.text.contains("[node name=\"Player\" type=\"CharacterBody3D\"]"), "{}", m.text); }
    #[test] fn the_same_setting_changed_on_both_sides_keeps_yours_and_says_so() {
        let l = BASE.replace("fov = 70.0", "fov = 90.0"); let i = BASE.replace("fov = 70.0", "fov = 60.0"); let m = merge_scene(BASE, &l, &i).unwrap();
        assert!(m.text.contains("fov = 90.0") && !m.text.contains("fov = 60.0")); assert_eq!(m.notes, vec!["Camera: kept your fov".to_string()]);
        let same = merge_scene(BASE, &l, &l).unwrap(); assert!(same.notes.is_empty());
    }
    #[test] fn a_new_shape_in_the_library_comes_along_with_its_resource() {
        let i = BASE.replace("radius = 0.4", "radius = 0.9"); let m = merge_scene(BASE, &local(), &i).unwrap(); assert!(m.text.contains("radius = 0.9") && !m.text.contains("radius = 0.4"), "{}", m.text);
        let l2 = BASE.replace("radius = 0.4", "radius = 0.1"); let m2 = merge_scene(BASE, &l2, BASE).unwrap(); assert!(m2.text.contains("radius = 0.1"));
    }
    #[test] fn removals_follow_whoever_did_not_edit() {
        let i = BASE.replace("[node name=\"Camera\" type=\"Camera3D\" parent=\".\"]\nfov = 70.0\n\n[connection signal=\"ready\" from=\".\" to=\"Camera\" method=\"_x\"]\n", "");
        let m = merge_scene(BASE, &local(), &i).unwrap(); assert!(!nodes_of(&m.text).contains(&"Camera".to_string()) && !m.text.contains("[connection") && m.removed == 1, "{}", m.text);
        let edited = local().replace("fov = 70.0", "fov = 75.0"); let m2 = merge_scene(BASE, &edited, &i).unwrap(); assert!(nodes_of(&m2.text).contains(&"Camera".to_string()) && m2.notes.iter().any(|n| n.contains("stays")), "{:?}", m2.notes);
        let gone_here = BASE.replace("[node name=\"Model\" type=\"Node3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0.5, 0)\n\n", ""); let m3 = merge_scene(BASE, &gone_here, &incoming()).unwrap(); assert!(!nodes_of(&m3.text).contains(&"Model".to_string()));
    }
    #[test] fn a_filled_placeholder_keeps_its_children_when_the_library_changes_the_placeholder_position() {
        let i = BASE.replace("0, 0.5, 0)", "0, 1.5, 0)"); let m = merge_scene(BASE, &local(), &i).unwrap(); assert!(m.text.contains("0, 1.5, 0)") && nodes_of(&m.text).contains(&"Model/Mesh".to_string()));
    }
    #[test] fn scripts_merge_by_line_unless_the_same_lines_changed() {
        let base = "a\nb\nc\nd\ne\n"; assert_eq!(merge_text(base, "a\nB\nc\nd\ne\n", "a\nb\nc\nd\nE\n").unwrap(), "a\nB\nc\nd\nE\n");
        assert_eq!(merge_text(base, "x\na\nb\nc\nd\ne\n", "a\nb\nc\nd\ne\nz\n").unwrap(), "x\na\nb\nc\nd\ne\nz\n");
        assert!(merge_text(base, "a\nL\nc\nd\ne\n", "a\nR\nc\nd\ne\n").is_none()); assert_eq!(merge_text(base, "a\nS\nc\nd\ne\n", "a\nS\nc\nd\nE\n").unwrap(), "a\nS\nc\nd\nE\n");
        assert_eq!(merge_text(base, base, "q\n").unwrap(), "q\n"); assert_eq!(merge_text(base, "w\n", base).unwrap(), "w\n"); assert_eq!(merge_text(base, "a\nb\nd\ne\n", "a\nb\nc\nd\nE\n").unwrap(), "a\nb\nd\nE\n");
    }
}
