use serde::Serialize as _;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Write};

const ID_KEYS: [&str; 6] = ["id", "uid", "guid", "key", "name", "title"];
const LINKS: [&str; 8] = ["parent", "children", "members", "target", "targets", "from", "to", "owner"];
const EXTRA_REFS: [(&str, &[&str]); 6] = [
    ("images", &["tex", "img", "image", "picture"]),
    ("textures", &["tex", "texture", "tex_id"]),
    ("materials", &["mat", "material", "materials"]),
    ("meshes", &["mesh"]),
    ("clips", &["clip"]),
    ("nodes", &["next", "goto", "port", "ports"]),
];

#[derive(Default, Debug)]
pub struct Report {
    pub both_changed: Vec<String>,
    pub renumbered: usize,
}

impl Report {
    pub fn summary(&self) -> String {
        let mut s = String::new();
        if self.renumbered > 0 {
            s.push_str(&crate::util::text::pl(format!("{} new item(s) from both of you kept side by side. ", self.renumbered)));
        }
        if !self.both_changed.is_empty() {
            s.push_str(&format!(
                "{} spots were changed by both of you; yours were kept there and theirs is saved in .git/kiln-rescue ({})",
                self.both_changed.len(),
                self.both_changed.iter().take(4).cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        s.trim().to_string()
    }
}

pub fn unzip(bytes: &[u8]) -> anyhow::Result<Vec<(String, Vec<u8>)>> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut out = vec![];
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let mut b = vec![];
        f.read_to_end(&mut b)?;
        out.push((f.name()?.to_string(), b));
    }
    Ok(out)
}

pub fn zip(entries: &[(String, Vec<u8>)]) -> anyhow::Result<Vec<u8>> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (n, b) in entries {
        z.start_file(n, opt)?;
        z.write_all(b)?;
    }
    Ok(z.finish()?.into_inner())
}

fn is_zip(b: &[u8]) -> bool {
    b.starts_with(b"PK\x03\x04") || b.starts_with(b"PK\x05\x06")
}

fn is_png(b: &[u8]) -> bool {
    b.starts_with(b"\x89PNG")
}

pub fn merge_file(name: &str, base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> anyhow::Result<(Vec<u8>, Report)> {
    let mut r = Report::default();
    let out = merge_bytes(name, base, mine, theirs, &mut r)?;
    Ok((out, r))
}

fn merge_bytes(name: &str, base: Option<&[u8]>, mine: &[u8], theirs: &[u8], r: &mut Report) -> anyhow::Result<Vec<u8>> {
    if mine == theirs {
        return Ok(mine.to_vec());
    }
    if base == Some(mine) {
        return Ok(theirs.to_vec());
    }
    if base == Some(theirs) {
        return Ok(mine.to_vec());
    }
    if is_zip(mine) && is_zip(theirs) {
        return merge_zip(base.filter(|b| is_zip(b)), mine, theirs, r);
    }
    if let (Ok(m), Ok(t)) = (serde_json::from_slice::<Value>(mine), serde_json::from_slice::<Value>(theirs))
        && (m.is_object() || m.is_array())
    {
        let b = base.and_then(|b| serde_json::from_slice::<Value>(b).ok());
        let merged = merge_json(b.as_ref(), &m, t, name, r);
        // Kiln's text documents stay canonical, so the next diff shows only real changes.
        if matches!(crate::project::pack::identify(&mine[..mine.len().min(256)]), crate::project::pack::Ident::Text { .. }) {
            return Ok(crate::project::canonical::to_vec(&merged));
        }
        return json_like(mine, &merged);
    }
    if is_png(mine) && is_png(theirs) {
        if let Some((out, clash)) = base.and_then(|b| merge_pixels(b, mine, theirs)) {
            if clash {
                r.both_changed.push(name.to_string());
            }
            return Ok(out);
        }
        r.both_changed.push(name.to_string());
        return Ok(mine.to_vec());
    }
    if let (Ok(m), Ok(t)) = (std::str::from_utf8(mine), std::str::from_utf8(theirs)) {
        let b = base.and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("");
        // Whole text files go through git's own 3-way merge, which has no size limit. git calls edits on neighbouring
        // lines a clash; Kiln's line table then gets a try, as it keeps both when no line was changed two ways (and
        // it is the only merge when git cannot run). It returns None on a real clash, which stays the user's call.
        if let Ok((text, true)) = crate::platform::git::merge_file(b.as_bytes(), mine, theirs, ["yours", "common version", "theirs"]) {
            return Ok(text);
        }
        if let Some(text) = crate::util::textmerge::merge_text(b, m, t) {
            return Ok(text.into_bytes());
        }
        r.both_changed.push(name.to_string());
        return Ok(mine_where_both(b, m, t).unwrap_or_else(|| mine.to_vec()));
    }
    r.both_changed.push(name.to_string());
    Ok(mine.to_vec())
}

/// Two texts that clash, with mine at each clash and everything else from both.
fn mine_where_both(base: &str, mine: &str, theirs: &str) -> Option<Vec<u8>> {
    let dir = tempfile::tempdir().ok()?;
    let paths = ["mine", "base", "theirs"].map(|n| dir.path().join(n));
    for (path, text) in paths.iter().zip([mine, base, theirs]) {
        std::fs::write(path, text).ok()?;
    }
    let done = crate::platform::git::output(crate::platform::git::bare().args(["merge-file", "-p", "--ours"]).args(&paths)).ok()?;
    done.status.success().then_some(done.stdout)
}

/// Writes `merged` with the indentation and the last line break of the file it came from.
fn json_like(old: &[u8], merged: &Value) -> anyhow::Result<Vec<u8>> {
    let second = old.iter().position(|b| *b == b'\n').map_or(&[][..], |at| &old[at + 1..]);
    let indent: Vec<u8> = second.iter().copied().take_while(|b| matches!(b, b' ' | b'\t')).collect();
    let mut out = if indent.is_empty() {
        serde_json::to_vec(merged)?
    } else {
        let mut out = vec![];
        let look = serde_json::ser::PrettyFormatter::with_indent(&indent);
        merged.serialize(&mut serde_json::Serializer::with_formatter(&mut out, look))?;
        out
    };
    if old.ends_with(b"\n") {
        out.push(b'\n');
    }
    Ok(out)
}

/// Whether a PNG has 16 bits for each colour, which the 8-bit merge below would throw away.
fn is_deep(png: &[u8]) -> bool {
    const BIT_DEPTH: usize = 24;
    png.get(BIT_DEPTH) == Some(&16)
}

/// The picture with both people's strokes, mine on top, and whether both painted the same spot differently.
fn merge_pixels(base: &[u8], mine: &[u8], theirs: &[u8]) -> Option<(Vec<u8>, bool)> {
    if [base, mine, theirs].into_iter().any(is_deep) {
        return None;
    }
    let (bw, bh, b) = crate::imgfmt::decode_rgba(base)?;
    let (mw, mh, m) = crate::imgfmt::decode_rgba(mine)?;
    let (tw, th, t) = crate::imgfmt::decode_rgba(theirs)?;
    if (bw, bh) != (mw, mh) || (mw, mh) != (tw, th) {
        return None;
    }
    let mut out = m.clone();
    let mut clash = false;
    for i in (0..out.len()).step_by(4) {
        let at = i..i + 4;
        if m[at.clone()] == b[at.clone()] {
            out[at.clone()].copy_from_slice(&t[at]);
        } else {
            clash |= t[at.clone()] != b[at.clone()] && t[at.clone()] != m[at];
        }
    }
    crate::imgfmt::png(mw, mh, &out, image::ExtendedColorType::Rgba8).ok().map(|png| (png, clash))
}

fn merge_zip(base: Option<&[u8]>, mine: &[u8], theirs: &[u8], r: &mut Report) -> anyhow::Result<Vec<u8>> {
    let m = unzip(mine)?;
    let mut t = unzip(theirs)?;
    let b: Vec<(String, Vec<u8>)> = base.and_then(|b| unzip(b).ok()).unwrap_or_default();
    let has_base = base.is_some();
    let bmap: HashMap<&str, &Vec<u8>> = b.iter().map(|(n, x)| (n.as_str(), x)).collect();
    let mmap: HashMap<String, Vec<u8>> = m.iter().cloned().collect();
    let mut tdocs: HashMap<String, Value> = HashMap::new();
    let mut remap: Vec<Remap> = vec![];
    for (name, bytes) in &t {
        let (Some(mb), Ok(tv)) = (mmap.get(name), serde_json::from_slice::<Value>(bytes)) else { continue };
        let Ok(mv) = serde_json::from_slice::<Value>(mb) else { continue };
        let bv = bmap.get(name.as_str()).and_then(|x| serde_json::from_slice::<Value>(x).ok());
        if has_base {
            find_clashes(bv.as_ref(), &mv, &tv, "", &mut remap);
        }
        tdocs.insert(name.clone(), tv);
    }
    if !remap.is_empty() {
        r.renumbered += remap.len();
        for (name, tv) in tdocs.iter_mut() {
            apply_remap(tv, "", &remap);
            if let Some(e) = t.iter_mut().find(|e| &e.0 == name) {
                e.1 = serde_json::to_vec(tv)?;
            }
        }
        rename_entries(&mut t, &bmap, &remap);
    }
    let tmap: HashMap<String, Vec<u8>> = t.iter().cloned().collect();
    let mut out: Vec<(String, Vec<u8>)> = vec![];
    for (name, mb) in &m {
        let old = bmap.get(name.as_str()).map(|x| x.as_slice());
        match tmap.get(name) {
            Some(tb) => out.push((name.clone(), merge_bytes(name, old, mb, tb, r)?)),
            None if old == Some(mb.as_slice()) => {}
            None => {
                if old.is_some() {
                    r.both_changed.push(format!("{name} (they removed it, you changed it)"));
                }
                out.push((name.clone(), mb.clone()));
            }
        }
    }
    for (name, tb) in &t {
        if mmap.contains_key(name) {
            continue;
        }
        let old = bmap.get(name.as_str()).map(|x| x.as_slice());
        if old == Some(tb.as_slice()) {
            continue;
        }
        if old.is_some() {
            r.both_changed.push(format!("{name} (you removed it, they changed it)"));
        }
        out.push((name.clone(), tb.clone()));
    }
    out.retain(|e| e.0 != "manifest.json");
    if let Some(mf) = mmap.get("manifest.json") {
        out.push(("manifest.json".into(), mf.clone()));
    }
    zip(&out)
}

#[derive(Debug, Clone)]
struct Remap {
    array: String,
    old: Value,
    new: Value,
}

fn id_key(lists: &[&[&Value]]) -> Option<&'static str> {
    if lists.iter().all(|l| l.is_empty()) || !lists.iter().all(|l| l.iter().all(|v| v.is_object())) {
        return None;
    }
    ID_KEYS.into_iter().find(|k| {
        lists.iter().all(|l| {
            let mut seen = HashSet::new();
            l.iter().all(|v| v.get(*k).is_some_and(|x| x.is_string() || x.is_u64() || x.is_i64()) && seen.insert(key_of(v, k)))
        })
    })
}

fn key_of(v: &Value, k: &str) -> String {
    v[k].as_str().map(str::to_string).unwrap_or_else(|| v[k].to_string())
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn find_clashes(b: Option<&Value>, m: &Value, t: &Value, path: &str, out: &mut Vec<Remap>) {
    match (m, t) {
        (Value::Object(mo), Value::Object(to)) => {
            for (k, tv) in to {
                if let Some(mv) = mo.get(k) {
                    find_clashes(b.and_then(|b| b.get(k)), mv, tv, &format!("{path}/{k}"), out);
                }
            }
        }
        (Value::Array(ma), Value::Array(ta)) => {
            let ba: Vec<&Value> = b.and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default();
            let (mr, tr): (Vec<&Value>, Vec<&Value>) = (ma.iter().collect(), ta.iter().collect());
            let Some(k) = id_key(&[&ba, &mr, &tr]) else { return };
            let all: Vec<&Value> = mr.iter().chain(tr.iter()).chain(ba.iter()).copied().collect();
            let bk: HashMap<String, &Value> = ba.iter().map(|v| (key_of(v, k), *v)).collect();
            let mk: HashMap<String, &Value> = ma.iter().map(|v| (key_of(v, k), v)).collect();
            let mut top = all.iter().filter_map(|v| v[k].as_u64()).max().unwrap_or(0);
            let mut used: HashSet<String> = all.iter().map(|v| key_of(v, k)).collect();
            for tv in ta {
                let id = key_of(tv, k);
                match (mk.get(&id), bk.get(&id)) {
                    (Some(mv), None) if *mv != tv && !["name", "title"].contains(&k) => {
                        let new = if tv[k].is_u64() || tv[k].is_i64() {
                            top += 1;
                            Value::from(top)
                        } else {
                            let mut n = 2;
                            while used.contains(&format!("{id}-{n}")) {
                                n += 1;
                            }
                            Value::from(format!("{id}-{n}"))
                        };
                        used.insert(key_of(&serde_json::json!({ "x": new.clone() }), "x"));
                        out.push(Remap { array: last(path).to_string(), old: tv[k].clone(), new });
                    }
                    (Some(mv), Some(bv)) => find_clashes(Some(bv), mv, tv, &format!("{path}/{id}"), out),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn ref_keys(array: &str) -> Vec<String> {
    let one = array
        .strip_suffix("ies")
        .map(|s| format!("{s}y"))
        .or_else(|| array.strip_suffix('s').map(str::to_string))
        .unwrap_or(array.to_string());
    let mut keys =
        vec![one.clone(), format!("{one}_id"), format!("{one}Id"), format!("{one}_ids"), format!("{one}s"), format!("{one}_ref")];
    keys.extend(LINKS.iter().map(|s| s.to_string()));
    for (a, extra) in EXTRA_REFS {
        if a == array {
            keys.extend(extra.iter().map(|s| s.to_string()));
        }
    }
    keys
}

fn apply_remap(v: &mut Value, parent_key: &str, remap: &[Remap]) {
    match v {
        Value::Object(o) => {
            for (k, x) in o.iter_mut() {
                apply_remap(x, k, remap);
            }
            for r in remap {
                for id in ID_KEYS {
                    if o.get(id) == Some(&r.old) && parent_key == r.array && o.get("__kiln_new").is_none() {
                        o.insert(id.to_string(), r.new.clone());
                        o.insert("__kiln_new".into(), Value::Bool(true));
                    }
                }
            }
        }
        Value::Array(a) => {
            for x in a.iter_mut() {
                apply_remap(x, parent_key, remap);
            }
        }
        _ => {
            if parent_key.starts_with("next")
                && let Some(n) = v.as_u64()
                && let Some(top) = remap.iter().filter_map(|r| r.new.as_u64()).max()
                && n <= top
            {
                *v = Value::from(top + 1);
                return;
            }
            for r in remap {
                if *v != r.old {
                    continue;
                }
                let strings = r.old.is_string() && r.old.as_str().is_some_and(|s| s.len() >= 6);
                if strings || ref_keys(&r.array).iter().any(|k| k == parent_key) {
                    *v = r.new.clone();
                    break;
                }
            }
        }
    }
}

fn strip_marks(v: &mut Value) {
    match v {
        Value::Object(o) => {
            o.remove("__kiln_new");
            for x in o.values_mut() {
                strip_marks(x);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(strip_marks),
        _ => {}
    }
}

fn rename_entries(t: &mut [(String, Vec<u8>)], base: &HashMap<&str, &Vec<u8>>, remap: &[Remap]) {
    for e in t.iter_mut() {
        if base.contains_key(e.0.as_str()) {
            continue;
        }
        let (dir, file) = e.0.rsplit_once('/').map_or(("", e.0.as_str()), |(d, f)| (d, f));
        let (stem, ext) = file.rsplit_once('.').unwrap_or((file, ""));
        let (head, tail) = stem.split_once('_').map_or((stem, ""), |(h, t)| (h, t));
        for r in remap {
            let old = r.old.as_str().map(str::to_string).unwrap_or_else(|| r.old.to_string());
            if head != old {
                continue;
            }
            let new = r.new.as_str().map(str::to_string).unwrap_or_else(|| r.new.to_string());
            let stem = if tail.is_empty() { new } else { format!("{new}_{tail}") };
            let file = if ext.is_empty() { stem } else { format!("{stem}.{ext}") };
            e.0 = if dir.is_empty() { file } else { format!("{dir}/{file}") };
            break;
        }
    }
}

pub fn merge_json(base: Option<&Value>, mine: &Value, mut theirs: Value, name: &str, r: &mut Report) -> Value {
    strip_marks(&mut theirs);
    merge_val(base, mine, &theirs, name, "", r)
}

fn counter(key: &str) -> bool {
    key.starts_with("next") || key.ends_with("_next") || key == "rev" || key.ends_with("_rev") || key == "version" || key == "seq"
}

fn merge_val(b: Option<&Value>, m: &Value, t: &Value, path: &str, key: &str, r: &mut Report) -> Value {
    if m == t {
        return m.clone();
    }
    if b == Some(m) {
        return t.clone();
    }
    if b == Some(t) {
        return m.clone();
    }
    match (m, t) {
        (Value::Object(mo), Value::Object(to)) => Value::Object(merge_obj(b.and_then(Value::as_object), mo, to, path, r)),
        (Value::Array(ma), Value::Array(ta)) => Value::Array(merge_arr(b.and_then(Value::as_array), ma, ta, path, key, r)),
        (Value::Number(a), Value::Number(c)) if counter(key) => {
            if a.as_f64().unwrap_or(0.0) >= c.as_f64().unwrap_or(0.0) {
                m.clone()
            } else {
                t.clone()
            }
        }
        (Value::String(a), Value::String(c)) if b.and_then(Value::as_str).is_some() && (a.contains('\n') || c.contains('\n')) => {
            let b = b.and_then(Value::as_str).unwrap_or("");
            match crate::util::textmerge::merge_text(b, a, c) {
                Some(s) => Value::String(s),
                None => {
                    r.both_changed.push(path.to_string());
                    mine_where_both(b, a, c).and_then(|s| String::from_utf8(s).ok()).map_or_else(|| m.clone(), Value::String)
                }
            }
        }
        _ => {
            r.both_changed.push(path.to_string());
            m.clone()
        }
    }
}

fn merge_obj(
    b: Option<&Map<String, Value>>,
    m: &Map<String, Value>,
    t: &Map<String, Value>,
    path: &str,
    r: &mut Report,
) -> Map<String, Value> {
    let mut out = Map::new();
    for (k, mv) in m {
        let bv = b.and_then(|b| b.get(k));
        match t.get(k) {
            Some(tv) => {
                out.insert(k.clone(), merge_val(bv, mv, tv, &format!("{path}/{k}"), k, r));
            }
            None if bv == Some(mv) => {}
            None => {
                if bv.is_some() {
                    r.both_changed.push(format!("{path}/{k} (they removed it, you changed it)"));
                }
                out.insert(k.clone(), mv.clone());
            }
        }
    }
    for (k, tv) in t {
        if m.contains_key(k) {
            continue;
        }
        let bv = b.and_then(|b| b.get(k));
        if bv != Some(tv) {
            if bv.is_some() {
                r.both_changed.push(format!("{path}/{k} (you removed it, they changed it)"));
            }
            out.insert(k.clone(), tv.clone());
        }
    }
    out
}

/// A value whose place in its list says what it is: a number of a position or colour, or a row of them.
fn placed(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.iter().all(placed),
        other => other.is_number() || other.is_boolean() || other.is_null(),
    }
}

/// Whether a list is a set of names or numbers, where the additions of both people can stand side by side.
fn set_like(list: &[Value]) -> bool {
    let mut seen = HashSet::new();
    list.iter().all(|v| !v.is_f64() && !v.is_array() && seen.insert(v.to_string()))
}

fn merge_arr(b: Option<&Vec<Value>>, m: &[Value], t: &[Value], path: &str, key: &str, r: &mut Report) -> Vec<Value> {
    let ba: Vec<&Value> = b.map(|a| a.iter().collect()).unwrap_or_default();
    let (mr, tr): (Vec<&Value>, Vec<&Value>) = (m.iter().collect(), t.iter().collect());
    if let Some(k) = id_key(&[&ba, &mr, &tr]) {
        return merge_keyed(&ba, m, t, k, path, r);
    }
    if let Some(b) = b.filter(|b| b.len() == m.len() && m.len() == t.len() && [b.as_slice(), m, t].iter().all(|l| l.iter().all(placed))) {
        let mut inside = Report::default();
        let merged = b.iter().zip(m.iter().zip(t)).map(|(b, (m, t))| merge_val(Some(b), m, t, path, "", &mut inside)).collect();
        if !inside.both_changed.is_empty() {
            r.both_changed.push(path.to_string());
        }
        return merged;
    }
    let line = |v: &Value| serde_json::to_string(v).unwrap_or_default();
    let join = |a: &[&Value]| a.iter().map(|v| line(v)).collect::<Vec<_>>().join("\n");
    if let Some(text) = crate::util::textmerge::merge_text(&join(&ba), &join(&mr), &join(&tr))
        && let Some(parsed) =
            text.lines().filter(|l| !l.is_empty()).map(|l| serde_json::from_str::<Value>(l).ok()).collect::<Option<Vec<_>>>()
    {
        return parsed;
    }
    // Something both of them replaced is not an addition either.
    let replaced = ba.iter().any(|v| !m.contains(v) && !t.contains(v));
    if b.is_none() || replaced || !set_like(m) || !set_like(t) {
        r.both_changed.push(format!("{path} ({key})"));
        return m.to_vec();
    }
    let mut out: Vec<Value> = m.iter().filter(|v| !ba.contains(v) || t.contains(v)).cloned().collect();
    for v in t {
        if !ba.contains(&v) && !out.contains(v) {
            out.push(v.clone());
        }
    }
    out
}

fn merge_keyed(ba: &[&Value], m: &[Value], t: &[Value], k: &str, path: &str, r: &mut Report) -> Vec<Value> {
    let bk: BTreeMap<String, &Value> = ba.iter().map(|v| (key_of(v, k), *v)).collect();
    let tk: HashMap<String, &Value> = t.iter().map(|v| (key_of(v, k), v)).collect();
    let mk: HashSet<String> = m.iter().map(|v| key_of(v, k)).collect();
    let mut out = vec![];
    for mv in m {
        let id = key_of(mv, k);
        let old = bk.get(&id).copied();
        match tk.get(&id) {
            Some(tv) => out.push(merge_val(old, mv, tv, &format!("{path}/{id}"), k, r)),
            None if old == Some(mv) => {}
            None => {
                if old.is_some() {
                    r.both_changed.push(format!("{path}/{id} (they removed it, you changed it)"));
                }
                out.push(mv.clone());
            }
        }
    }
    let mut after: Option<String> = None;
    let mut inserts: Vec<(Option<String>, Value)> = vec![];
    for tv in t {
        let id = key_of(tv, k);
        if mk.contains(&id) {
            after = Some(id);
            continue;
        }
        let old = bk.get(&id).copied();
        if old == Some(tv) {
            continue;
        }
        if old.is_some() {
            r.both_changed.push(format!("{path}/{id} (you removed it, they changed it)"));
        }
        inserts.push((after.clone(), tv.clone()));
        after = Some(id);
    }
    for (anchor, v) in inserts {
        let mut at = match &anchor {
            Some(a) => out.iter().position(|x| key_of(x, k) == *a).map_or(out.len(), |i| i + 1),
            None => 0,
        };
        while at < out.len() && {
            let id = key_of(&out[at], k);
            !bk.contains_key(&id) && !tk.contains_key(&id)
        } {
            at += 1;
        }
        out.insert(at, v);
    }
    out
}

/// The flag git's merge driver calls Kiln with: `kiln --git-merge-driver %O %A %B %P`.
pub const DRIVER_FLAG: &str = "--git-merge-driver";

/// Points git's `kiln` merge driver at this program, once per run and repository, so any git merge (Kiln's or the command
/// line's) merges Kiln documents like Kiln. The driver setting stays local; which files use it is the committed .gitattributes.
pub fn install_driver_once(dir: &std::path::Path) {
    use crate::platform::git;
    static DONE: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());
    // Tests run as a test binary, which cannot act as the driver.
    if cfg!(test) {
        return;
    }
    let Ok(mut done) = DONE.lock() else { return };
    if done.iter().any(|d| d == dir) {
        return;
    }
    done.push(dir.to_path_buf());
    drop(done);
    let (Some(exe), Ok(git_dir)) = (crate::update::own_exe(), git::git_dir(dir)) else { return };
    let exe = exe.to_string_lossy().replace('\\', "/");
    let _ = git::run(dir, &["config", "merge.kiln.name", "Kiln merge"]);
    let _ = git::run(dir, &["config", "merge.kiln.driver", &format!("\"{exe}\" {DRIVER_FLAG} %O %A %B %P")]);
    // Which files use the driver is now the project's committed .gitattributes
    // (project::store::ensure_attributes); the old catch-all line sent every file here.
    let attributes = git_dir.join("info").join("attributes");
    let old = std::fs::read_to_string(&attributes).unwrap_or_default();
    if old.lines().any(|l| l.trim() == "* merge=kiln") {
        let kept: String = old.lines().filter(|l| l.trim() != "* merge=kiln").map(|l| format!("{l}\n")).collect();
        let _ = crate::util::files::save_file(&attributes, kept);
    }
    for root in crate::project::store::roots_in(dir) {
        crate::project::store::ensure_attributes(&root);
    }
}

/// Runs as git's merge driver: merges the base (%O), mine (%A) and theirs (%B) of the file named %P into %A.
/// Returns the exit code: 0 when merged, 1 to leave the conflict to the person.
pub fn run_driver(args: &[String]) -> i32 {
    let [base, mine, theirs, name] = args else { return 2 };
    let (Ok(m), Ok(t)) = (std::fs::read(mine), std::fs::read(theirs)) else { return 1 };
    // git passes an empty file when there is no common version.
    let b = std::fs::read(base).ok().filter(|b| !b.is_empty());
    match super::vcs::merge_one(name, b.as_deref(), &m, &t) {
        Ok(merged) if !merged.clash => {
            if !merged.note.is_empty() {
                eprintln!("Kiln merged {name}: {}", merged.note);
            }
            if std::fs::write(mine, merged.bytes).is_err() {
                return 1;
            }
            0
        }
        // A real clash is left to the user, as git does: conflict markers in text files, yours in other files.
        result => {
            // git starts the driver in the top folder of the project.
            for (label, bytes) in [("mine", &m), ("theirs", &t)] {
                let _ = super::vcs::keep_copy(std::path::Path::new("."), "merged", name, label, bytes);
            }
            if let Some(marked) = super::vcs::with_markers(b.as_deref(), &m, &t) {
                let _ = std::fs::write(mine, marked);
            }
            match result {
                Ok(_) => eprintln!(
                    "Kiln could not merge {name}: you both changed the same spot. Pick a version in Git Tracker, or fix it by hand."
                ),
                Err(e) => eprintln!("Kiln could not merge {name}: {e:#}"),
            }
            1
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/kiln_merge/tests.rs"]
mod tests;
