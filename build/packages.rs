// The game packages in godot/addons/<dir>/ (each with a kiln_plugin.json) become one table,
// packages.rs in OUT_DIR, included by src/project/packages.rs.

use std::path::{Path, PathBuf};

fn files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            files(root, &p, out);
        } else if p.file_name().is_some_and(|n| n != "kiln_plugin.json") {
            out.push((p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), p));
        }
    }
}

pub fn generate() {
    let addons = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("godot/addons");
    println!("cargo:rerun-if-changed={}", addons.display());
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&addons).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    let mut code = String::from("pub const PACKAGES: &[Package] = &[\n");
    for d in dirs {
        let manifest = d.join("kiln_plugin.json");
        println!("cargo:rerun-if-changed={}", d.display());
        let m: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&manifest).unwrap_or_else(|_| panic!("{} needs a kiln_plugin.json", d.display())))
                .unwrap_or_else(|e| panic!("{}: {e}", manifest.display()));
        let s = |k: &str| format!("{:?}", m[k].as_str().unwrap_or_default());
        let requires: Vec<String> =
            m["requires"].as_array().into_iter().flatten().filter_map(|r| r.as_str()).map(|r| format!("{r:?}")).collect();
        let autoload = m["autoload"]
            .as_object()
            .and_then(|a| a.iter().next())
            .map_or("None".to_string(), |(n, f)| format!("Some(({n:?}, {:?}))", f.as_str().unwrap_or_default()));
        let mut list = vec![];
        files(&d, &d, &mut list);
        let fl: Vec<String> = list.iter().map(|(rel, p)| format!("({rel:?}, include_str!({:?}))", p.display().to_string())).collect();
        code += &format!(
            "    Package {{ id: {}, dir: {:?}, name: {}, description: {}, requires: &[{}], reworked: {}, autoload: {autoload}, manifest: include_str!({:?}), files: &[{}] }},\n",
            s("id"),
            d.file_name().unwrap().to_string_lossy(),
            s("name"),
            s("description"),
            requires.join(", "),
            m["reworked"].as_bool().unwrap_or(false),
            manifest.display().to_string(),
            fl.join(", ")
        );
    }
    code += "];\n";
    std::fs::write(PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("packages.rs"), code).unwrap();
}
