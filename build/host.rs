// The GDScript half of Forge's host (godot/host/*.gd) becomes one table, host_files.rs in OUT_DIR,
// included by src/modules/forge/tabs/forge.rs. Forge writes every file side by side before it starts the engine.

use std::path::PathBuf;

pub fn generate() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("godot/host");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> =
        std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "gd")).collect();
    files.sort();
    let mut code = String::from("&[\n");
    for p in files {
        println!("cargo:rerun-if-changed={}", p.display());
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        code += &format!("    ({name:?}, include_str!({:?})),\n", p.display().to_string());
    }
    code += "]\n";
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("host_files.rs");
    std::fs::write(out, code).unwrap();
}
