use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

// Builds the third-party notices shown in About from assets/licenses/ and the crate list, so nothing needs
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
