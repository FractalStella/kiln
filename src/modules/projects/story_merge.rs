use super::board_merge::{unzip, zip};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const DOC: &str = "dialogue/doc.json";

fn list<'a>(v: &'a Value) -> &'a [Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn merge3(base: &[Value], mine: &[Value], theirs: &[Value], key: &str, both: &dyn Fn(Option<&Value>, &Value, &Value) -> Value) -> Vec<Value> {
    let k = |v: &Value| v[key].as_str().map(str::to_string).unwrap_or_else(|| v[key].to_string());
    let b: HashMap<String, &Value> = base.iter().map(|v| (k(v), v)).collect();
    let t: HashMap<String, &Value> = theirs.iter().map(|v| (k(v), v)).collect();
    let mine_keys: HashSet<String> = mine.iter().map(k).collect();
    let mut out = vec![];
    for m in mine {
        let id = k(m);
        let old = b.get(&id).copied();
        match t.get(&id) {
            Some(th) if *th == m => out.push(m.clone()),
            Some(th) if old == Some(m) => out.push((*th).clone()),
            Some(th) if old == Some(*th) => out.push(m.clone()),
            Some(th) => out.push(both(old, m, th)),
            None if old == Some(m) => {}
            None => out.push(m.clone()),
        }
    }
    for th in theirs {
        let id = k(th);
        if mine_keys.contains(&id) || b.get(&id) == Some(&th) {
            continue;
        }
        out.push(th.clone());
    }
    out
}

fn pick(base: Option<&Value>, mine: &Value, theirs: &Value) -> Value {
    if base == Some(mine) { theirs.clone() } else { mine.clone() }
}

fn merge_graph(base: Option<&Value>, mine: &Value, theirs: &Value) -> Value {
    let mut out = mine.clone();
    let nb = base.map_or(&[][..], |b| list(&b["nodes"]));
    out["nodes"] = Value::from(merge3(nb, list(&mine["nodes"]), list(&theirs["nodes"]), "id", &pick));
    for f in ["groups", "name", "start"] {
        out[f] = pick(base.map(|b| &b[f]), &mine[f], &theirs[f]);
    }
    out
}

fn merge_character(base: Option<&Value>, mine: &Value, theirs: &Value) -> Value {
    let mut out = mine.clone();
    let pb = base.map_or(&[][..], |b| list(&b["portraits"]));
    out["portraits"] = Value::from(merge3(pb, list(&mine["portraits"]), list(&theirs["portraits"]), "name", &pick));
    for f in ["name", "color"] {
        out[f] = pick(base.map(|b| &b[f]), &mine[f], &theirs[f]);
    }
    out
}

pub fn combine_story_json(base: Option<&Value>, mine: &Value, theirs: &Value) -> Value {
    let empty = Value::Null;
    let bd = base.map_or(&empty, |b| &b["dialogue"]);
    let (md, td) = (&mine["dialogue"], &theirs["dialogue"]);
    let mut d = md.clone();
    d["graphs"] = Value::from(merge3(list(&bd["graphs"]), list(&md["graphs"]), list(&td["graphs"]), "id", &merge_graph));
    d["characters"] = Value::from(merge3(list(&bd["characters"]), list(&md["characters"]), list(&td["characters"]), "id", &merge_character));
    for f in ["functions", "variables"] {
        d[f] = Value::from(merge3(list(&bd[f]), list(&md[f]), list(&td[f]), "name", &pick));
    }
    let mut out = mine.clone();
    out["dialogue"] = d;
    out
}

fn renumber_theirs(theirs: &mut Value, theirs_png: &mut Vec<(String, Vec<u8>)>, mine_png: &HashMap<u64, Vec<u8>>, next: &mut u64) {
    let mut moved: HashMap<u64, u64> = HashMap::new();
    for (name, bytes) in theirs_png.iter_mut() {
        let Some(id) = name.strip_prefix("dialogue/img/").and_then(|s| s.strip_suffix(".png")).and_then(|s| s.parse::<u64>().ok()) else {
            continue;
        };
        if mine_png.get(&id).is_some_and(|m| m != bytes) {
            *next += 1;
            moved.insert(id, *next);
            *name = format!("dialogue/img/{next}.png");
        }
    }
    if moved.is_empty() {
        return;
    }
    if let Some(imgs) = theirs["images"].as_array_mut() {
        for i in imgs {
            if let Some(n) = i["id"].as_u64().and_then(|id| moved.get(&id)) {
                i["id"] = Value::from(*n);
            }
        }
    }
    if let Some(chars) = theirs["dialogue"]["characters"].as_array_mut() {
        for c in chars {
            if let Some(ps) = c["portraits"].as_array_mut() {
                for p in ps {
                    if let Some(n) = p["tex"].as_u64().and_then(|id| moved.get(&id)) {
                        p["tex"] = Value::from(*n);
                    }
                }
            }
        }
    }
}

pub fn combine_stories(base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Result<Vec<u8>, String> {
    let a = unzip(mine)?;
    let mut b = unzip(theirs)?;
    let doc = |e: &[(String, Vec<u8>)]| -> Result<Value, String> {
        let raw = e.iter().find(|x| x.0 == DOC).ok_or("Not a Story file")?;
        serde_json::from_slice(&raw.1).map_err(|x| x.to_string())
    };
    let (md, mut td) = (doc(&a)?, doc(&b)?);
    let bd = base.and_then(|x| unzip(x).ok()).and_then(|e| doc(&e).ok());
    let mine_png: HashMap<u64, Vec<u8>> = a
        .iter()
        .filter_map(|(n, x)| Some((n.strip_prefix("dialogue/img/")?.strip_suffix(".png")?.parse().ok()?, x.clone())))
        .collect();
    let mut next = md["next_img"].as_u64().unwrap_or(0).max(td["next_img"].as_u64().unwrap_or(0)).max(mine_png.keys().copied().max().unwrap_or(0));
    renumber_theirs(&mut td, &mut b, &mine_png, &mut next);
    let mut merged = combine_story_json(bd.as_ref(), &md, &td);
    let mut imgs: Vec<Value> = list(&md["images"]).to_vec();
    for i in list(&td["images"]) {
        if !imgs.iter().any(|x| x["id"] == i["id"]) {
            imgs.push(i.clone());
        }
    }
    merged["images"] = Value::from(imgs);
    merged["next_img"] = Value::from(next);
    let mut entries = a.clone();
    for (name, bytes) in &b {
        if !entries.iter().any(|e| &e.0 == name) {
            entries.push((name.clone(), bytes.clone()));
        }
    }
    for e in entries.iter_mut() {
        if e.0 == DOC {
            e.1 = serde_json::to_vec(&merged).map_err(|x| x.to_string())?;
        }
    }
    zip(&entries)
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/projects/story_merge/tests.rs"]
mod tests;
