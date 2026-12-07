// Reading Godot's doc XML, shared by the API lists, the class reference, the settings table and the credits.
use std::path::{Path, PathBuf};

pub fn generate() {
    let src = godot_source();
    check_version(&src);
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("godot_api");
    std::fs::create_dir_all(&out).unwrap();
    let main = load(&xml_files(&src, &["doc/classes", "modules/*/doc_classes"]));
    let plat = load(&xml_files(&src, &["platform/*/doc_classes"]));
    crate::godot_api::lists(&main, &plat, &out);
    let mut every: Vec<Class> = main;
    every.extend(plat);
    crate::godot_api::docs_json(&every, &out);
    let icons = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("godot_icons");
    std::fs::create_dir_all(&icons).unwrap();
    crate::godot_icons::generate(&src, &icons);
    crate::credits::generate(&src, &PathBuf::from(std::env::var("OUT_DIR").unwrap()));
    crate::godot_props::generate(&src, &PathBuf::from(std::env::var("OUT_DIR").unwrap()));
}

const GODOT_VERSION: (&str, &str) = ("4", "7");

// Godot's doc XML (API lists, class reference, settings table) and editor icons come from KILN_GODOT_SRC, else
// ../godot-src, else target/godot-docs (filled by tools/fetch_godot_docs.sh). It warns if the docs are not 4.7.
pub fn godot_source() -> PathBuf {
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

pub fn check_version(src: &Path) {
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

pub fn xml_files(src: &Path, pattern_dirs: &[&str]) -> Vec<PathBuf> {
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

pub struct Class {
    pub name: String,
    pub text: String,
}

pub fn load(files: &[PathBuf]) -> Vec<Class> {
    files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .filter_map(|text| {
            let name = roxmltree::Document::parse(&text).ok()?.root_element().attribute("name")?.to_string();
            Some(Class { name, text })
        })
        .collect()
}

pub fn kids<'a, 'b>(n: roxmltree::Node<'a, 'b>, group: &str, item: &str) -> Vec<roxmltree::Node<'a, 'b>> {
    n.children().filter(|c| c.has_tag_name(group)).flat_map(|g| g.children().filter(|c| c.has_tag_name(item)).collect::<Vec<_>>()).collect()
}

pub fn child<'a, 'b>(n: roxmltree::Node<'a, 'b>, tag: &str) -> Option<roxmltree::Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name(tag))
}

pub fn last(e: &str) -> String {
    e.rsplit('.').next().unwrap_or(e).to_string()
}

pub fn doc_text(n: Option<roxmltree::Node>) -> String {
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
