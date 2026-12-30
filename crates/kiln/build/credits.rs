//! The list of everything Kiln is made with: what `assets/credits.txt` says, and every crate with the licences that lie in its
//! folder. So nothing has to be written by hand when a crate comes or goes.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::env::var;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// How the names of files with a licence begin.
const LICENCES: [&str; 6] = ["LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT"];
/// The fonts in `credits.txt`, and the files with their licences.
const FONTS: [(&str, &str); 3] =
    [("Inter", "Inter-LICENSE.txt"), ("Chakra Petch and JetBrains Mono", "OFL.txt"), ("Kiln Icons", "KilnIcons-OFL.txt")];

/// A part of Kiln. `kiln_preferences::about::Part` reads the same names.
struct Part {
    name: String,
    licence: String,
    text: String,
}

/// Writes the list to OUT_DIR. Without it Kiln would not say whose work it holds, so the build fails when it cannot be made.
pub fn write() {
    println!("cargo::rerun-if-changed=../../Cargo.lock");
    println!("cargo::rerun-if-changed=../look/fonts");
    let mut parts = written_by_hand(&read(Path::new("assets/credits.txt")));
    for (name, file) in FONTS {
        let part = parts.iter_mut().find(|part| part.name == name).unwrap_or_else(|| panic!("credits.txt has no entry for {name}"));
        part.text += &format!("\n\n{}", read(&Path::new("../look/fonts").join(file)).trim());
    }
    parts.extend(crates());
    let list: Vec<Value> = parts.iter().map(|part| json!({"name": part.name, "licence": part.licence, "text": part.text})).collect();
    let file = Path::new(&var("OUT_DIR").unwrap()).join("parts.json.gz");
    let mut packed = flate2::write::GzEncoder::new(fs::File::create(file).unwrap(), flate2::Compression::best());
    serde_json::to_writer(&mut packed, &list).unwrap();
    packed.finish().unwrap();
}

/// The entries of `credits.txt`.
fn written_by_hand(text: &str) -> Vec<Part> {
    let entries = text.split("\n# ").skip(1).map(|entry| {
        let (head, text) = entry.split_once('\n').unwrap_or((entry, ""));
        let (name, licence) = head.split_once(" | ").unwrap_or_else(|| panic!("no licence in credits.txt: {head}"));
        Part { name: name.trim().into(), licence: licence.trim().into(), text: text.trim().into() }
    });
    entries.collect()
}

/// Every crate that is in the program or builds it on this system, except Kiln's own.
fn crates() -> Vec<Part> {
    let manifest = Path::new(&var("CARGO_MANIFEST_DIR").unwrap()).join("Cargo.toml");
    let mut cargo = Command::new(var("CARGO").unwrap());
    cargo.args(["metadata", "--format-version", "1", "--offline", "--filter-platform", &var("TARGET").unwrap(), "--manifest-path"]);
    let answer = cargo.arg(&manifest).output().expect("cargo metadata");
    assert!(answer.status.success(), "cargo metadata failed: {}", String::from_utf8_lossy(&answer.stderr));
    let all: Value = serde_json::from_slice(&answer.stdout).unwrap();
    let used = used(&all["resolve"]);
    // The repaired crates in vendor/ are still their authors', though cargo names no source for them.
    let vendor = Path::new(all["workspace_root"].as_str().unwrap()).join("vendor");
    let is_other = |package: &&Value| !package["source"].is_null() || folder_of(package).starts_with(&vendor);
    let mut found: Vec<&Value> =
        list(&all["packages"]).iter().filter(|package| used.contains(words(&package["id"]))).filter(is_other).collect();
    found.sort_by_key(|package| (words(&package["name"]), words(&package["version"])));
    // Each licence text once: hundreds of crates have the same.
    let mut seen = BTreeMap::new();
    found.into_iter().map(|package| part_of(package, &mut seen)).collect()
}

/// The ids of the crates that Kiln leads to, without those that only its tests use.
fn used(resolve: &Value) -> BTreeSet<&str> {
    let nodes: BTreeMap<&str, &Value> = list(&resolve["nodes"]).iter().map(|node| (words(&node["id"]), node)).collect();
    let mut used = BTreeSet::new();
    let mut waiting = vec![words(&resolve["root"])];
    while let Some(id) = waiting.pop() {
        if used.insert(id) {
            let is_in_kiln = |crate_: &&Value| list(&crate_["dep_kinds"]).iter().any(|kind| kind["kind"] != "dev");
            waiting.extend(list(&nodes[id]["deps"]).iter().filter(is_in_kiln).map(|crate_| words(&crate_["pkg"])));
        }
    }
    used
}

/// A crate: where it comes from, who made it, and its licences. `seen` has the licence texts that are already in the list.
fn part_of(package: &Value, seen: &mut BTreeMap<String, String>) -> Part {
    let name = format!("{} {}", words(&package["name"]), words(&package["version"]));
    let mut lines = vec![];
    if let Some(address) = package["repository"].as_str() {
        lines.push(format!("Source: {address}"));
    }
    let authors: Vec<&str> = list(&package["authors"]).iter().map(words).collect();
    if !authors.is_empty() {
        lines.push(format!("Authors: {}", authors.join(", ")));
    }
    let mut files: Vec<PathBuf> = fs::read_dir(folder_of(package)).unwrap().map(|file| file.unwrap().path()).collect();
    files.sort();
    for file in files.iter().filter(|file| file.is_file()) {
        let file_name = file.file_name().unwrap().to_string_lossy();
        if !LICENCES.iter().any(|start| file_name.to_uppercase().starts_with(start)) {
            continue;
        }
        let text = read(file).trim().to_owned();
        match seen.get(&text) {
            Some(other) => lines.push(format!("{file_name}: the same text as in {other}")),
            None => {
                lines.push(format!("\n{text}"));
                seen.insert(text, name.clone());
            }
        }
    }
    let licence = package["license"].as_str().unwrap_or("See its files").to_owned();
    Part { name, licence, text: lines.join("\n") }
}

/// The folder of a crate.
fn folder_of(package: &Value) -> &Path {
    Path::new(words(&package["manifest_path"])).parent().unwrap()
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn words(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// A text in any encoding.
fn read(file: &Path) -> String {
    String::from_utf8_lossy(&fs::read(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))).into_owned()
}
