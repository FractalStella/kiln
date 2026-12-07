// Forge's node icon atlas, from Godot's editor icons.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub fn generate(src: &Path, out: &Path) {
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
