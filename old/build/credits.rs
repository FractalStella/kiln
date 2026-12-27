use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// One thing Kiln is built with, as Settings > About and licences lists it (`about.rs` reads the same names).
struct Component {
    name: String,
    /// The licence's short name; empty where the text says it.
    licence: String,
    text: String,
}

/// The entries of credits.txt: a line "# Name | Licence", then the text up to the next one.
fn written_by_hand(text: &str) -> Vec<Component> {
    let entries = text.split("\n# ").skip(1);
    entries
        .map(|entry| {
            let (head, text) = entry.split_once('\n').unwrap_or((entry, ""));
            let (name, licence) = head.split_once(" | ").unwrap_or((head, ""));
            Component { name: name.trim().into(), licence: licence.trim().into(), text: text.trim().into() }
        })
        .collect()
}

// Builds the third-party notices shown in Settings from assets/licenses/ and the crate list, so nothing needs
// running by hand after a dependency changes.
pub fn generate(src: &Path, out: &Path) {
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
        // Our own crates are not a third party's. The patched ones in vendor/ are, though cargo names no source for them.
        let ours = match p["source"].as_str() {
            Some(source) => source.contains("github.com/FractalStella/"),
            None => !Path::new(p["manifest_path"].as_str().unwrap()).starts_with(manifest.with_file_name("vendor")),
        };
        if seen.contains(p["id"].as_str().unwrap()) && !ours {
            pk.insert((p["name"].as_str().unwrap().to_string(), p["version"].as_str().unwrap().to_string()), p);
        }
    }
    let read = |p: &Path| String::from_utf8_lossy(&std::fs::read(p).unwrap_or_else(|_| panic!("missing {}", p.display()))).into_owned();
    let lic = Path::new("assets/licenses");
    let mut all = written_by_hand(&read(&lic.join("credits.txt")));
    // The licence texts of the fonts, under the entry of each.
    for (name, file) in
        [("Inter", "Inter-LICENSE.txt"), ("Chakra Petch and JetBrains Mono", "OFL.txt"), ("Kiln Icons", "KilnIcons-OFL.txt")]
    {
        let entry = all.iter_mut().find(|c| c.name == name).unwrap_or_else(|| panic!("credits.txt has no entry for {name}"));
        entry.text += &format!("\n\n{}", read(&lic.join(file)).trim());
    }
    let authors = src.join("AUTHORS.md");
    assert!(authors.is_file(), "Godot's AUTHORS.md is needed for the credits (run tools/fetch_godot_docs.sh again)");
    all.push(Component { name: "Godot Engine authors".into(), licence: String::new(), text: read(&authors).trim().into() });
    let dir_of = |p: &Value| PathBuf::from(p["manifest_path"].as_str().unwrap()).parent().unwrap().to_path_buf();
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for ((n, v), p) in &pk {
        let license = p["license"].as_str().unwrap_or("see files");
        let mut o: Vec<String> = vec![];
        if let Some(r) = p["repository"].as_str() {
            o.push(format!("Source: {r}"));
        }
        let authors: Vec<&str> = p["authors"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        if !authors.is_empty() {
            o.push(format!("Authors: {}", authors.join(", ")));
        }
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir_of(p)).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        files.sort();
        for f in files {
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            let up = name.to_uppercase();
            if f.is_file() && ["LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT"].iter().any(|k| up.starts_with(k)) {
                let t = read(&f).trim().to_string();
                match texts.get(&t) {
                    Some(k) => o.push(format!("{name}: same text as {k}")),
                    None => {
                        texts.insert(t.clone(), format!("{n} {v}"));
                        o.push(format!("\n{t}"));
                    }
                }
            }
        }
        all.push(Component { name: format!("{n} {v}"), licence: license.into(), text: o.join("\n") });
    }
    let all: Vec<Value> = all.into_iter().map(|c| serde_json::json!({ "name": c.name, "licence": c.licence, "text": c.text })).collect();
    let file = std::fs::File::create(out.join("third_party.json.gz")).unwrap();
    let mut gz = flate2::write::GzEncoder::new(file, flate2::Compression::best());
    serde_json::to_writer(&mut gz, &all).unwrap();
    gz.finish().unwrap();
}
