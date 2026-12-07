use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/kiln.svg");
    println!("cargo:rerun-if-changed=assets/github_client_id.txt");
    println!("cargo:rerun-if-env-changed=KILN_GITHUB_CLIENT_ID");
    if std::env::var("KILN_GITHUB_CLIENT_ID").is_err()
        && let Ok(id) = std::fs::read_to_string("assets/github_client_id.txt")
        && !id.trim().is_empty()
    {
        println!("cargo:rustc-env=KILN_GITHUB_CLIENT_ID={}", id.trim());
    }
    engine_patches_id();
    let icon = app_icons();
    module_pictures();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon(icon.to_str().unwrap());
        if let Err(e) = r.compile() {
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
    godot_api();
}

fn app_icons() -> PathBuf {
    use resvg::{tiny_skia, usvg};
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("icons");
    std::fs::create_dir_all(&out).unwrap();
    let data = std::fs::read("assets/icons/kiln.svg").expect("assets/icons/kiln.svg");
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).expect("kiln.svg does not parse");
    let size = tree.size();
    let mut pngs: Vec<(u32, Vec<u8>)> = vec![];
    for n in [16u32, 24, 32, 48, 64, 128, 256] {
        let mut px = tiny_skia::Pixmap::new(n, n).unwrap();
        resvg::render(&tree, tiny_skia::Transform::from_scale(n as f32 / size.width(), n as f32 / size.height()), &mut px.as_mut());
        pngs.push((n, px.encode_png().unwrap()));
    }
    std::fs::write(out.join("kiln-256.png"), &pngs.last().unwrap().1).unwrap();
    let mut ico: Vec<u8> = vec![0, 0, 1, 0];
    ico.extend((pngs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pngs.len() as u32;
    for (n, png) in &pngs {
        let side = if *n >= 256 { 0 } else { *n as u8 };
        ico.extend([side, side, 0, 0]);
        ico.extend(1u16.to_le_bytes());
        ico.extend(32u16.to_le_bytes());
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in &pngs {
        ico.extend(png);
    }
    let path = out.join("kiln.ico");
    std::fs::write(&path, ico).unwrap();
    path
}

fn module_pictures() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/modules");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    files.sort();
    let mut arms = String::new();
    for f in files {
        let ext = f.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        if !["png", "jpg", "jpeg", "webp"].contains(&ext.as_str()) {
            continue;
        }
        let id = f.file_stem().unwrap().to_string_lossy();
        arms += &format!("        {id:?} => Some(include_bytes!({:?})),\n", f.display().to_string());
    }
    let code = format!("fn picture_of(id: &str) -> Option<&'static [u8]> {{\n    match id {{\n{arms}        _ => None,\n    }}\n}}\n");
    std::fs::write(PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("module_pictures.rs"), code).unwrap();
}

const GODOT_VERSION: (&str, &str) = ("4", "7");

// Godot's doc XML (API lists, class reference, settings table) and editor icons come from KILN_GODOT_SRC, else
// ../godot-src, else target/godot-docs (filled by tools/fetch_godot_docs.sh). It warns if the docs are not 4.7.
fn godot_source() -> PathBuf {
    println!("cargo:rerun-if-env-changed=KILN_GODOT_SRC");
    let candidates: Vec<PathBuf> = match std::env::var("KILN_GODOT_SRC") {
        Ok(p) => vec![PathBuf::from(p)],
        Err(_) => vec![PathBuf::from("../godot-src"), PathBuf::from("target/godot-docs")],
    };
    for c in &candidates {
        if c.join("doc/classes/Object.xml").is_file() {
            return c.clone();
        }
    }
    panic!(
        "Godot 4.7 doc XML not found (looked in {}). Run tools/fetch_godot_docs.sh, or set KILN_GODOT_SRC to a Godot 4.7 checkout.",
        candidates.iter().map(|c| c.display().to_string()).collect::<Vec<_>>().join(", ")
    );
}

fn check_version(src: &Path) {
    let text = std::fs::read_to_string(src.join("version.py")).unwrap_or_default();
    let field = |key: &str| {
        text.lines()
            .find_map(|l| {
                l.strip_prefix(key).and_then(|r| r.trim_start().strip_prefix('=')).map(|v| v.trim().trim_matches('"').to_string())
            })
            .unwrap_or_default()
    };
    let (major, minor) = (field("major"), field("minor"));
    if (major.as_str(), minor.as_str()) != GODOT_VERSION {
        println!(
            "cargo:warning=Godot docs in {} are version {major}.{minor}, Kiln expects {}.{}",
            src.display(),
            GODOT_VERSION.0,
            GODOT_VERSION.1
        );
    }
}

fn xml_files(src: &Path, pattern_dirs: &[&str]) -> Vec<PathBuf> {
    let mut out = vec![];
    for dirs in pattern_dirs {
        let mut found = vec![];
        let (parent, child) = match dirs.split_once("/*/") {
            Some((p, c)) => (p, Some(c)),
            None => (*dirs, None),
        };
        let mut folders = vec![];
        match child {
            None => folders.push(src.join(parent)),
            Some(c) => {
                if let Ok(rd) = std::fs::read_dir(src.join(parent)) {
                    for e in rd.flatten() {
                        folders.push(e.path().join(c));
                    }
                }
            }
        }
        for f in folders {
            if f.is_dir() {
                println!("cargo:rerun-if-changed={}", f.display());
            }
            if let Ok(rd) = std::fs::read_dir(&f) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.extension().is_some_and(|x| x == "xml") {
                        found.push(p);
                    }
                }
            }
        }
        found.sort();
        out.extend(found);
    }
    out
}

struct Class {
    name: String,
    text: String,
}

fn load(files: &[PathBuf]) -> Vec<Class> {
    files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .filter_map(|text| {
            let name = roxmltree::Document::parse(&text).ok()?.root_element().attribute("name")?.to_string();
            Some(Class { name, text })
        })
        .collect()
}

fn kids<'a, 'b>(n: roxmltree::Node<'a, 'b>, group: &str, item: &str) -> Vec<roxmltree::Node<'a, 'b>> {
    n.children().filter(|c| c.has_tag_name(group)).flat_map(|g| g.children().filter(|c| c.has_tag_name(item)).collect::<Vec<_>>()).collect()
}

fn child<'a, 'b>(n: roxmltree::Node<'a, 'b>, tag: &str) -> Option<roxmltree::Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name(tag))
}

fn last(e: &str) -> String {
    e.rsplit('.').next().unwrap_or(e).to_string()
}

fn doc_text(n: Option<roxmltree::Node>) -> String {
    let Some(n) = n else { return String::new() };
    let Some(t) = n.text() else { return String::new() };
    let mut out: Vec<&str> = vec![];
    let mut blank = false;
    for l in t.trim_matches('\n').split('\n') {
        let l = l.trim();
        if l.is_empty() {
            if !out.is_empty() && !blank {
                out.push("");
            }
            blank = true;
        } else {
            out.push(l);
            blank = false;
        }
    }
    out.join("\n").trim().to_string()
}

fn lists(main: &[Class], plat: &[Class], out: &Path) {
    let all = || main.iter().chain(plat.iter());
    let mut classes = BTreeSet::new();
    let mut constants_global = String::new();
    let mut constants = vec![];
    let mut enums = BTreeSet::new();
    for c in all() {
        let doc = roxmltree::Document::parse(&c.text).unwrap();
        let r = doc.root_element();
        let parent = r.attribute("inherits").unwrap_or("");
        if !parent.is_empty() || c.name == "Object" {
            classes.insert(format!("{}:{}", c.name, parent));
        }
        let consts = kids(r, "constants", "constant");
        for k in &consts {
            if let Some(e) = k.attribute("enum") {
                enums.insert(last(e));
            }
        }
        if !consts.is_empty() {
            let names: Vec<&str> = consts.iter().filter_map(|k| k.attribute("name")).collect();
            if c.name == "@GlobalScope" {
                constants_global = format!("@Global:{}", names.join(" "));
            } else {
                constants.push(format!("{}:{}", c.name, names.join(" ")));
            }
        }
    }
    let mut members = BTreeMap::new();
    let mut readonly = BTreeSet::new();
    let mut packed = BTreeSet::new();
    let mut functions = BTreeSet::new();
    for c in main {
        let doc = roxmltree::Document::parse(&c.text).unwrap();
        let r = doc.root_element();
        let mut names = BTreeSet::new();
        for (g, i) in [("methods", "method"), ("members", "member"), ("constants", "constant"), ("signals", "signal")] {
            for n in kids(r, g, i) {
                if let Some(v) = n.attribute("name") {
                    names.insert(v.to_string());
                }
            }
        }
        for (g, i) in [("constants", "constant"), ("members", "member")] {
            for n in kids(r, g, i) {
                if let Some(e) = n.attribute("enum") {
                    names.insert(last(e));
                }
            }
        }
        members.insert(c.name.clone(), names.into_iter().collect::<Vec<_>>().join(" "));
        for m in kids(r, "members", "member") {
            let name = m.attribute("name").unwrap_or("");
            if m.attribute("setter").unwrap_or("").is_empty() {
                readonly.insert(format!("{} {name}", c.name));
            }
            if m.attribute("type").unwrap_or("").starts_with("Packed") {
                packed.insert(format!("{} {name}", c.name));
            }
        }
        if c.name == "@GlobalScope" || c.name == "@GDScript" {
            for m in kids(r, "methods", "method") {
                if let Some(v) = m.attribute("name") {
                    functions.insert(v.to_string());
                }
            }
        }
    }
    let mut enums: Vec<String> = enums.into_iter().collect();
    enums.sort_by_key(|e| e.to_lowercase());
    let mut constants_all = vec![constants_global];
    constants_all.extend(constants);
    let write = |name: &str, lines: Vec<String>| {
        let mut text = lines.join("\n");
        text.push('\n');
        std::fs::write(out.join(name), text).unwrap();
    };
    write("classes.txt", classes.into_iter().collect());
    write("members.txt", members.into_iter().map(|(k, v)| format!("{k}:{v}")).collect());
    write("constants.txt", constants_all);
    write("enums.txt", enums);
    write("functions.txt", functions.into_iter().collect());
    write("readonly_props.txt", readonly.into_iter().collect());
    write("packed_props.txt", packed.into_iter().collect());
}

fn docs_json(files: &[Class], out: &Path) {
    use serde_json::{Map, Value, json};
    let args = |n: roxmltree::Node, defaults: bool| -> Value {
        Value::Array(
            n.children()
                .filter(|p| p.has_tag_name("param"))
                .map(|p| {
                    let d = if defaults { p.attribute("default").unwrap_or("") } else { "" };
                    json!([p.attribute("name").unwrap_or(""), p.attribute("type").unwrap_or(""), d])
                })
                .collect(),
        )
    };
    let mut classes = Map::new();
    for c in files {
        let doc = roxmltree::Document::parse(&c.text).unwrap();
        let r = doc.root_element();
        let mut o = Map::new();
        o.insert("i".into(), json!(r.attribute("inherits").unwrap_or("")));
        o.insert("b".into(), json!(doc_text(child(r, "brief_description"))));
        o.insert("d".into(), json!(doc_text(child(r, "description"))));
        let mut methods = vec![];
        for m in kids(r, "methods", "method") {
            let mut e = Map::new();
            e.insert("n".into(), json!(m.attribute("name").unwrap_or("")));
            e.insert("r".into(), json!(child(m, "return").and_then(|x| x.attribute("type")).unwrap_or("")));
            e.insert("a".into(), args(m, true));
            e.insert("q".into(), json!(m.attribute("qualifiers").unwrap_or("")));
            e.insert("d".into(), json!(doc_text(child(m, "description"))));
            if let Some(x) = m.attribute("deprecated") {
                e.insert("x".into(), json!(if x.is_empty() { "Deprecated." } else { x }));
            }
            methods.push(Value::Object(e));
        }
        let mut props = vec![];
        for p in kids(r, "members", "member") {
            let mut e = Map::new();
            e.insert("n".into(), json!(p.attribute("name").unwrap_or("")));
            e.insert("t".into(), json!(p.attribute("type").unwrap_or("")));
            e.insert("v".into(), json!(p.attribute("default").unwrap_or("")));
            e.insert("e".into(), json!(p.attribute("enum").unwrap_or("")));
            e.insert("d".into(), json!(doc_text(Some(p))));
            if let Some(x) = p.attribute("deprecated") {
                e.insert("x".into(), json!(if x.is_empty() { "Deprecated." } else { x }));
            }
            props.push(Value::Object(e));
        }
        let signals: Vec<Value> = kids(r, "signals", "signal")
            .into_iter()
            .map(|s| json!({"n": s.attribute("name").unwrap_or(""), "a": args(s, false), "d": doc_text(child(s, "description"))}))
            .collect();
        let consts: Vec<Value> = kids(r, "constants", "constant")
            .into_iter()
            .map(|k| json!({"n": k.attribute("name").unwrap_or(""), "v": k.attribute("value").unwrap_or(""), "e": k.attribute("enum").unwrap_or(""), "d": doc_text(Some(k))}))
            .collect();
        let ctors: Vec<Value> = kids(r, "constructors", "constructor")
            .into_iter()
            .map(|m| json!({"n": m.attribute("name").unwrap_or(""), "r": c.name, "a": args(m, true), "q": "", "d": doc_text(child(m, "description"))}))
            .collect();
        let ops: Vec<Value> = kids(r, "operators", "operator")
            .into_iter()
            .map(|m| json!({"n": m.attribute("name").unwrap_or(""), "r": child(m, "return").and_then(|x| x.attribute("type")).unwrap_or(""), "a": args(m, false), "q": "", "d": doc_text(child(m, "description"))}))
            .collect();
        for (k, v) in [("m", methods), ("p", props), ("s", signals), ("k", consts), ("c", ctors), ("o", ops)] {
            o.insert(k.into(), Value::Array(v));
        }
        let tutorials: Vec<Value> = kids(r, "tutorials", "link")
            .into_iter()
            .map(|l| json!([l.attribute("title").unwrap_or(""), l.text().unwrap_or("").trim()]))
            .collect();
        if !tutorials.is_empty() {
            o.insert("t".into(), Value::Array(tutorials));
        }
        o.retain(|_, v| !(v.as_str() == Some("") || v.as_array().is_some_and(|a| a.is_empty())));
        classes.insert(c.name.clone(), Value::Object(o));
    }
    let bytes = serde_json::to_vec(&Value::Object(classes)).unwrap();
    let file = std::fs::File::create(out.join("godot_docs.json.gz")).unwrap();
    let mut gz = flate2::write::GzEncoder::new(file, flate2::Compression::best());
    gz.write_all(&bytes).unwrap();
    gz.finish().unwrap();
}

fn godot_icons(src: &Path, out: &Path) {
    use resvg::{tiny_skia, usvg};
    let mut dirs = vec![src.join("editor/icons")];
    let mut modules: Vec<PathBuf> =
        std::fs::read_dir(src.join("modules")).map(|rd| rd.flatten().map(|e| e.path().join("icons")).collect()).unwrap_or_default();
    modules.sort();
    dirs.extend(modules.into_iter().filter(|d| d.is_dir()));
    let mut paths: BTreeMap<String, PathBuf> = BTreeMap::new();
    for d in &dirs {
        println!("cargo:rerun-if-changed={}", d.display());
        let mut files: Vec<PathBuf> = std::fs::read_dir(d).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        files.sort();
        for f in files {
            if let Some(stem) = f.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".svg")) {
                paths.entry(stem.to_string()).or_insert(f);
            }
        }
    }
    assert!(!paths.is_empty(), "no Godot editor icons in {} (run tools/fetch_godot_docs.sh again)", src.display());
    let (cell, cols) = (32u32, 32u32);
    let rows = (paths.len() as u32).div_ceil(cols);
    let mut atlas = tiny_skia::Pixmap::new(cols * cell, rows * cell).unwrap();
    let opts = usvg::Options::default();
    for (i, file) in paths.values().enumerate() {
        let Ok(data) = std::fs::read(file) else { continue };
        let Ok(tree) = usvg::Tree::from_data(&data, &opts) else { continue };
        let size = tree.size();
        let (x, y) = ((i as u32 % cols) * cell, (i as u32 / cols) * cell);
        let t = tiny_skia::Transform::from_row(cell as f32 / size.width(), 0.0, 0.0, cell as f32 / size.height(), x as f32, y as f32);
        resvg::render(&tree, t, &mut atlas.as_mut());
    }
    std::fs::write(out.join("atlas.png"), atlas.encode_png().unwrap()).unwrap();
    let mut names = paths.keys().cloned().collect::<Vec<_>>().join("\n");
    names.push('\n');
    std::fs::write(out.join("names.txt"), names).unwrap();
}

// Builds the third-party notices shown in About from assets/licenses/ and the crate list, so nothing needs
// running by hand after a dependency changes.
fn third_party(src: &Path, out: &Path) {
    use serde_json::Value;
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-changed=assets/licenses");
    let target = std::env::var("TARGET").unwrap();
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("Cargo.toml");
    let meta = std::process::Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--offline", "--filter-platform", &target, "--manifest-path"])
        .arg(&manifest)
        .output()
        .expect("cargo metadata");
    assert!(meta.status.success(), "cargo metadata failed: {}", String::from_utf8_lossy(&meta.stderr));
    let d: Value = serde_json::from_slice(&meta.stdout).unwrap();
    let nodes: BTreeMap<&str, &Value> = d["resolve"]["nodes"].as_array().unwrap().iter().map(|n| (n["id"].as_str().unwrap(), n)).collect();
    let mut seen = BTreeSet::new();
    let mut todo = vec![d["resolve"]["root"].as_str().unwrap()];
    while let Some(i) = todo.pop() {
        if !seen.insert(i) {
            continue;
        }
        for dep in nodes[i]["deps"].as_array().unwrap() {
            if dep["dep_kinds"].as_array().unwrap().iter().any(|k| k["kind"].is_null() || k["kind"] == "build") {
                todo.push(dep["pkg"].as_str().unwrap());
            }
        }
    }
    let mut pk: BTreeMap<(String, String), &Value> = BTreeMap::new();
    for p in d["packages"].as_array().unwrap() {
        if seen.contains(p["id"].as_str().unwrap()) && !p["source"].is_null() {
            pk.insert((p["name"].as_str().unwrap().to_string(), p["version"].as_str().unwrap().to_string()), p);
        }
    }
    let read = |p: &Path| String::from_utf8_lossy(&std::fs::read(p).unwrap_or_else(|_| panic!("missing {}", p.display()))).into_owned();
    let lic = Path::new("assets/licenses");
    let mut o: Vec<String> = vec![read(&lic.join("credits.txt"))];
    let authors = src.join("AUTHORS.md");
    assert!(authors.is_file(), "Godot's AUTHORS.md is needed for the credits (run tools/fetch_godot_docs.sh again)");
    o.push(format!("GAME ENGINE AUTHORS\n===================\n{}\n", read(&authors).trim()));
    for f in ["Inter-LICENSE.txt", "OFL.txt", "KilnIcons-OFL.txt"] {
        o.push(read(&lic.join(f)));
    }
    o.push(read(&lic.join("c_libraries.txt")));
    let dir_of = |p: &Value| PathBuf::from(p["manifest_path"].as_str().unwrap()).parent().unwrap().to_path_buf();
    for (krate, files) in
        [("libgit2-sys", ["libgit2/COPYING"]), ("libssh2-sys", ["libssh2/COPYING"]), ("openssl-src", ["openssl/LICENSE.txt"])]
    {
        for ((n, v), p) in &pk {
            if n != krate {
                continue;
            }
            for f in files {
                o.push(format!("\n--- {f} ({n} {v}) ---\n{}", read(&dir_of(p).join(f)).trim()));
            }
        }
    }
    o.push("\nCRATES\n======".into());
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for ((n, v), p) in &pk {
        let license = p["license"].as_str().unwrap_or("see files");
        let mut head = format!("\n{n} {v}\n  License: {license}");
        if let Some(r) = p["repository"].as_str() {
            head += &format!("\n  Source: {r}");
        }
        o.push(head);
        let authors: Vec<&str> = p["authors"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        if !authors.is_empty() {
            o.push(format!("  Authors: {}", authors.join(", ")));
        }
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir_of(p)).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        files.sort();
        for f in files {
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            let up = name.to_uppercase();
            if f.is_file() && ["LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT"].iter().any(|k| up.starts_with(k)) {
                let t = read(&f).trim().to_string();
                match texts.get(&t) {
                    Some(k) => o.push(format!("  {name}: same text as {k}")),
                    None => {
                        texts.insert(t.clone(), format!("{n} {v}"));
                        o.push(format!("  --- {name} ---\n{t}\n  ---"));
                    }
                }
            }
        }
    }
    let file = std::fs::File::create(out.join("third_party.txt.gz")).unwrap();
    let mut gz = flate2::write::GzEncoder::new(file, flate2::Compression::best());
    gz.write_all(o.join("\n").as_bytes()).unwrap();
    gz.finish().unwrap();
}

fn godot_api() {
    let src = godot_source();
    check_version(&src);
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("godot_api");
    std::fs::create_dir_all(&out).unwrap();
    let main = load(&xml_files(&src, &["doc/classes", "modules/*/doc_classes"]));
    let plat = load(&xml_files(&src, &["platform/*/doc_classes"]));
    lists(&main, &plat, &out);
    let mut every: Vec<Class> = main;
    every.extend(plat);
    docs_json(&every, &out);
    let icons = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("godot_icons");
    std::fs::create_dir_all(&icons).unwrap();
    godot_icons(&src, &icons);
    third_party(&src, &PathBuf::from(std::env::var("OUT_DIR").unwrap()));
    godot_props(&src, &PathBuf::from(std::env::var("OUT_DIR").unwrap()));
}

// The Godot settings Model and World show in their "All Godot settings" panels (src/formats/godot_props): every
// plain setting (number, on/off, choice, colour, 3D vector) of these classes, read from Godot's doc XML.
// Each entry: the class shown, then the parents whose settings it also gets. A parent setting takes the class's own
// default when the class overrides it (omni and spot lights have other defaults than directional ones).
const GODOT_PROPS_CLASSES: &[(&str, &[&str])] = &[
    ("Environment", &[]),
    ("ProceduralSkyMaterial", &[]),
    ("PhysicalSkyMaterial", &[]),
    ("PanoramaSkyMaterial", &[]),
    ("CameraAttributesPractical", &["CameraAttributes"]),
    ("DirectionalLight3D", &["Light3D"]),
    ("OmniLight3D", &["Light3D"]),
    ("SpotLight3D", &["Light3D"]),
    ("Camera3D", &[]),
    ("BaseMaterial3D", &[]),
    ("GeometryInstance3D", &["VisualInstance3D"]),
];
// Left out: Kiln writes these itself from its own controls (glb.rs), so showing them again would make two ways to
// set the same thing.
const GODOT_PROPS_SKIP: &[&str] = &[
    "BaseMaterial3D.albedo_color",
    "BaseMaterial3D.alpha_scissor_threshold",
    "BaseMaterial3D.emission",
    "BaseMaterial3D.emission_enabled",
    "BaseMaterial3D.emission_energy_multiplier",
    "BaseMaterial3D.metallic",
    "BaseMaterial3D.roughness",
    "Camera3D.far",
    "Camera3D.fov",
    "Camera3D.near",
    "Environment.ambient_light_color",
    "Environment.ambient_light_energy",
    "Environment.fog_*",
    "Light3D.light_color",
    "Light3D.light_energy",
    "Environment.glow_enabled",
    "Environment.glow_intensity",
    "Environment.tonemap_mode",
    "Environment.volumetric_fog_*",
    "ProceduralSkyMaterial.ground_bottom_color",
    "ProceduralSkyMaterial.ground_horizon_color",
    "ProceduralSkyMaterial.sky_horizon_color",
    "ProceduralSkyMaterial.sky_top_color",
];
// Godot's docs give no default for these (it differs between subclasses); the values are Godot 4.7's.
const GODOT_PROPS_DEFAULTS: &[(&str, &str)] = &[
    ("BaseMaterial3D.alpha_antialiasing_edge", "0.3"),
    ("BaseMaterial3D.alpha_hash_scale", "1.0"),
    ("BaseMaterial3D.emission_intensity", "1000.0"),
    ("BaseMaterial3D.heightmap_max_layers", "32"),
    ("BaseMaterial3D.heightmap_min_layers", "8"),
    ("BaseMaterial3D.particles_anim_h_frames", "1"),
    ("BaseMaterial3D.particles_anim_v_frames", "1"),
    ("GeometryInstance3D.sorting_use_aabb_center", "true"),
    ("Light3D.light_intensity_lumens", "1000.0"),
    ("Light3D.light_intensity_lux", "1000.0"),
    ("Light3D.light_temperature", "6500.0"),
];

fn godot_props(src: &Path, out: &Path) {
    let skipped = |key: &str| {
        GODOT_PROPS_SKIP.iter().any(|s| match s.strip_suffix('*') {
            Some(prefix) => key.starts_with(prefix),
            None => key == *s,
        })
    };
    let mut rs = String::from("use super::{P, T};\npub const GODOT: &[P] = &[\n");
    for (class, parents) in GODOT_PROPS_CLASSES {
        let own_path = src.join("doc/classes").join(format!("{class}.xml"));
        let own_text = std::fs::read_to_string(&own_path).unwrap_or_else(|_| panic!("missing {}", own_path.display()));
        let own_doc = roxmltree::Document::parse(&own_text).unwrap();
        let overrides: std::collections::HashMap<&str, &str> = kids(own_doc.root_element(), "members", "member")
            .into_iter()
            .filter(|m| m.attribute("overrides").is_some())
            .filter_map(|m| Some((m.attribute("name")?, m.attribute("default")?)))
            .collect();
        for from in std::iter::once(class).chain(parents.iter()) {
            let path = src.join("doc/classes").join(format!("{from}.xml"));
            println!("cargo:rerun-if-changed={}", path.display());
            let text = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("missing {}", path.display()));
            let doc = roxmltree::Document::parse(&text).unwrap();
            let root = doc.root_element();
            let mut members: Vec<roxmltree::Node> = kids(root, "members", "member");
            members.sort_by_key(|m| m.attribute("name").unwrap_or(""));
            for m in members {
                let (Some(name), Some(ty)) = (m.attribute("name"), m.attribute("type")) else { continue };
                // Overrides only change a parent's default; deprecated settings are on their way out of Godot.
                if m.attribute("overrides").is_some() || m.attribute("deprecated").is_some() {
                    continue;
                }
                let key = format!("{class}.{name}");
                let source_key = format!("{from}.{name}");
                if skipped(&key) || skipped(&source_key) {
                    continue;
                }
                let enum_name = m.attribute("enum").filter(|_| ty == "int");
                let kind = match (enum_name, ty) {
                    (Some(_), _) => "Enum",
                    (None, "bool") => "Bool",
                    (None, "int") => "Int",
                    (None, "float") => "Float",
                    (None, "Color") => "Color",
                    (None, "Vector3") => "Vec3",
                    _ => continue,
                };
                let def = m
                    .attribute("default")
                    .filter(|_| from == class)
                    .or_else(|| overrides.get(name).copied())
                    .or(m.attribute("default"))
                    .or_else(|| GODOT_PROPS_DEFAULTS.iter().find(|d| d.0 == key || d.0 == source_key).map(|d| d.1))
                    .unwrap_or("");
                let mut v = [0.0f32; 4];
                if kind == "Bool" {
                    v[0] = if def == "true" { 1.0 } else { 0.0 };
                } else {
                    // "Color(1, 1, 1, 1)" or "Vector3(0, 0, 0)" or "0.5": keep only the numbers.
                    let inner = def.split_once('(').map_or(def, |(_, rest)| rest.trim_end_matches(')'));
                    for (slot, n) in v.iter_mut().zip(inner.split(',').filter_map(|n| n.trim().parse::<f32>().ok())) {
                        *slot = n;
                    }
                }
                let mut labels = String::new();
                if let Some(e) = enum_name {
                    // Every enum these classes use is their own ("Class.Enum" or just "Enum").
                    let short = e.rsplit_once('.').map_or(e, |(_, s)| s);
                    for c in root.descendants().filter(|c| c.has_tag_name("constant") && c.attribute("enum") == Some(short)) {
                        labels += &format!("({:?}, {}), ", c.attribute("name").unwrap_or(""), c.attribute("value").unwrap_or("0"));
                    }
                }
                rs += &format!(
                    "    P {{ class: {class:?}, name: {name:?}, ty: T::{kind}, def: [{:?}f32, {:?}f32, {:?}f32, {:?}f32], labels: &[{}] }},\n",
                    v[0],
                    v[1],
                    v[2],
                    v[3],
                    labels.trim_end_matches(", ")
                );
            }
        }
    }
    rs += "];\n";
    std::fs::write(out.join("godot_props_table.rs"), rs).unwrap();
}

fn engine_patches_id() {
    println!("cargo:rerun-if-changed=engine/patches");
    let id = std::process::Command::new("git")
        .args(["rev-parse", "HEAD:engine/patches"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    println!("cargo:rustc-env=KILN_ENGINE_PATCHES={id}");
}
