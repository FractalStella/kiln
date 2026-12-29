//! Drawing without a window, and reading the code of the new folders.
// Each test file uses its own part of this.
#![allow(dead_code)]
use egui::{Context, FullOutput, RawInput, Shape, Ui};
use std::path::{Path, PathBuf};

/// egui with Kiln's look, after one frame (which loads the fonts).
pub fn kiln() -> Context {
    let ctx = Context::default();
    kiln_look::apply(&ctx);
    frame(&ctx, |_| {});
    ctx
}

/// The shapes of one frame.
pub fn frame(ctx: &Context, add: impl FnMut(&mut Ui)) -> Vec<Shape> {
    let FullOutput { shapes, mut textures_delta, .. } = ctx.run_ui(RawInput::default(), add);
    // Nothing shows them here, and egui refuses pictures that nobody took.
    textures_delta.clear();
    shapes.into_iter().map(|clipped| clipped.shape).collect()
}

/// Every Rust file in the `src` folders of `crates/`, with its text.
pub fn sources() -> Vec<(PathBuf, String)> {
    fn walk(folder: &Path, out: &mut Vec<PathBuf>) {
        for path in std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()) {
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    for folder in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap() {
        walk(&folder.unwrap().path().join("src"), &mut files);
    }
    assert!(files.len() > 50, "the search finds the files: {}", files.len());
    files.into_iter().map(|file| (file.clone(), std::fs::read_to_string(file).unwrap())).collect()
}
